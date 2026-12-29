//! Official JSON-RPC 2.0 stdio clients for:
//! - Standard Agent Client Protocol (ACP v1): `opencode acp`, `agy acp --stdio`, `codex-acp`, etc.
//! - OpenAI Codex official `codex app-server --stdio` IDE client protocol.
//!
//! Uses only official, documented client protocols (no credential scraping, no unofficial endpoints).

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveredModel {
    pub id: String,
    pub name: String,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AgentProtocolKind {
    OpenCodeAcp,
    AntigravityAcp,
    CodexAppServer,
}

pub fn resolve_binary(hint: &str, bin_name: &str) -> Option<PathBuf> {
    let trimmed = hint.trim();
    if !trimmed.is_empty()
        && !trimmed.eq_ignore_ascii_case("opencode-acp")
        && !trimmed.eq_ignore_ascii_case("antigravity-acp")
        && !trimmed.eq_ignore_ascii_case("codex-acp")
        && !trimmed.eq_ignore_ascii_case("codex-app-server")
        && !trimmed.eq_ignore_ascii_case("codex-cli")
        && !trimmed.eq_ignore_ascii_case(bin_name)
    {
        let p = PathBuf::from(trimmed);
        if p.is_file() {
            return Some(p);
        }
    }
    let home = crate::platform::home_dir();
    let candidates = [
        home.join(".local/bin").join(bin_name),
        home.join(".opencode/bin").join(bin_name),
        home.join(".npm-global/bin").join(bin_name),
        PathBuf::from("/usr/local/bin").join(bin_name),
        PathBuf::from("/usr/bin").join(bin_name),
    ];
    for c in candidates {
        if c.is_file() {
            return Some(c);
        }
    }
    #[cfg(target_os = "windows")]
    let lookup_cmd = "where";
    #[cfg(not(target_os = "windows"))]
    let lookup_cmd = "which";
    if let Ok(out) = Command::new(lookup_cmd).arg(bin_name).output() {
        if out.status.success() {
            if let Some(first) = String::from_utf8_lossy(&out.stdout)
                .lines()
                .map(str::trim)
                .find(|s| !s.is_empty())
            {
                return Some(PathBuf::from(first));
            }
        }
    }
    None
}

fn spawn_rpc(bin: &Path, args: &[&str]) -> Result<(Child, ChildStdin, BufReader<ChildStdout>)> {
    let mut child = Command::new(bin)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .with_context(|| format!("Failed to start {} {:?}", bin.display(), args))?;
    let stdin = child.stdin.take().context("Missing stdin pipe")?;
    let stdout = child.stdout.take().context("Missing stdout pipe")?;
    Ok((child, stdin, BufReader::new(stdout)))
}

fn send_json(stdin: &mut ChildStdin, v: &Value) -> Result<()> {
    let line = serde_json::to_string(v)?;
    stdin.write_all(line.as_bytes())?;
    stdin.write_all(b"\n")?;
    stdin.flush()?;
    Ok(())
}

fn read_until_id(reader: &mut BufReader<ChildStdout>, expected_id: u64) -> Result<Value> {
    let mut line = String::new();
    loop {
        line.clear();
        let n = reader.read_line(&mut line)?;
        if n == 0 {
            bail!("Agent server closed connection before responding to request #{expected_id}");
        }
        let trimmed = line.trim();
        if trimmed.is_empty() || !trimmed.starts_with('{') {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        if v.get("id").and_then(|x| x.as_u64()) == Some(expected_id) {
            if let Some(err) = v.get("error") {
                let msg = err
                    .get("message")
                    .and_then(|m| m.as_str())
                    .unwrap_or("JSON-RPC error");
                bail!("Agent server error: {msg}");
            }
            return Ok(v);
        }
    }
}

/// Queries the official ACP or Codex App-Server for the live list of models available on this machine.
pub fn discover_models(kind: AgentProtocolKind, endpoint_hint: &str) -> Result<Vec<DiscoveredModel>> {
    match kind {
        AgentProtocolKind::OpenCodeAcp => {
            let bin = resolve_binary(endpoint_hint, "opencode")
                .context("OpenCode CLI not found (`~/.local/bin/opencode`)")?;
            let (mut child, mut stdin, mut reader) = spawn_rpc(&bin, &["acp"])?;
            let res = (|| -> Result<Vec<DiscoveredModel>> {
                send_json(
                    &mut stdin,
                    &json!({
                        "jsonrpc": "2.0",
                        "id": 1,
                        "method": "initialize",
                        "params": {
                            "protocolVersion": 1,
                            "clientCapabilities": {},
                            "clientInfo": { "name": "cinesub-studio", "version": "1.0.0" }
                        }
                    }),
                )?;
                let _ = read_until_id(&mut reader, 1)?;
                send_json(
                    &mut stdin,
                    &json!({
                        "jsonrpc": "2.0",
                        "id": 2,
                        "method": "session/new",
                        "params": { "cwd": "/tmp", "mcpServers": [] }
                    }),
                )?;
                let resp = read_until_id(&mut reader, 2)?;
                Ok(extract_acp_models(&resp))
            })();
            let _ = child.kill();
            let _ = child.wait();
            res
        }
        AgentProtocolKind::AntigravityAcp => {
            let bin = resolve_binary(endpoint_hint, "agy")
                .context("Antigravity CLI (`agy`) not found (`~/.local/bin/agy`)")?;
            let (mut child, mut stdin, mut reader) = spawn_rpc(&bin, &["acp", "--stdio"])?;
            let res = (|| -> Result<Vec<DiscoveredModel>> {
                send_json(
                    &mut stdin,
                    &json!({
                        "jsonrpc": "2.0",
                        "id": 1,
                        "method": "initialize",
                        "params": {
                            "protocolVersion": 1,
                            "clientCapabilities": {},
                            "clientInfo": { "name": "cinesub-studio", "version": "1.0.0" }
                        }
                    }),
                )?;
                let _ = read_until_id(&mut reader, 1)?;
                send_json(
                    &mut stdin,
                    &json!({
                        "jsonrpc": "2.0",
                        "id": 2,
                        "method": "session/new",
                        "params": { "cwd": "/tmp", "mcpServers": [] }
                    }),
                )?;
                let resp = read_until_id(&mut reader, 2)?;
                Ok(extract_acp_models(&resp))
            })();
            let _ = child.kill();
            let _ = child.wait();
            res
        }
        AgentProtocolKind::CodexAppServer => {
            let bin = resolve_binary(endpoint_hint, "codex")
                .context("Codex CLI not found (`~/.local/bin/codex`)")?;
            let (mut child, mut stdin, mut reader) =
                spawn_rpc(&bin, &["app-server", "--stdio"])?;
            let res = (|| -> Result<Vec<DiscoveredModel>> {
                send_json(
                    &mut stdin,
                    &json!({
                        "jsonrpc": "2.0",
                        "id": 1,
                        "method": "initialize",
                        "params": { "clientInfo": { "name": "cinesub-studio", "version": "1.0.0" } }
                    }),
                )?;
                let _ = read_until_id(&mut reader, 1)?;
                send_json(
                    &mut stdin,
                    &json!({ "jsonrpc": "2.0", "method": "initialized", "params": {} }),
                )?;
                send_json(
                    &mut stdin,
                    &json!({ "jsonrpc": "2.0", "id": 2, "method": "model/list", "params": {} }),
                )?;
                let resp = read_until_id(&mut reader, 2)?;
                let mut out = Vec::new();
                if let Some(arr) = resp.pointer("/result/data").and_then(|v| v.as_array()) {
                    for item in arr {
                        if item.get("hidden").and_then(|b| b.as_bool()) == Some(true) {
                            continue;
                        }
                        let id = item
                            .get("model")
                            .or_else(|| item.get("id"))
                            .and_then(|s| s.as_str())
                            .unwrap_or("")
                            .to_string();
                        if id.is_empty() {
                            continue;
                        }
                        let name = item
                            .get("displayName")
                            .and_then(|s| s.as_str())
                            .unwrap_or(&id)
                            .to_string();
                        out.push(DiscoveredModel { id, name });
                    }
                }
                Ok(out)
            })();
            let _ = child.kill();
            let _ = child.wait();
            res
        }
    }
}

fn extract_acp_models(resp: &Value) -> Vec<DiscoveredModel> {
    let mut out = Vec::new();
    // Standard ACP `models.availableModels` (used by Antigravity ACP)
    if let Some(arr) = resp
        .pointer("/result/models/availableModels")
        .and_then(|v| v.as_array())
    {
        for item in arr {
            let id = item
                .get("modelId")
                .or_else(|| item.get("id"))
                .and_then(|s| s.as_str())
                .unwrap_or("")
                .to_string();
            if id.is_empty() {
                continue;
            }
            let name = item
                .get("name")
                .and_then(|s| s.as_str())
                .unwrap_or(&id)
                .to_string();
            out.push(DiscoveredModel { id, name });
        }
    }
    // Standard ACP `configOptions` where `id == "model"` (used by OpenCode ACP)
    if out.is_empty() {
        if let Some(cfg_arr) = resp
            .pointer("/result/configOptions")
            .and_then(|v| v.as_array())
        {
            for cfg in cfg_arr {
                if cfg.get("id").and_then(|s| s.as_str()) != Some("model")
                    && cfg.get("category").and_then(|s| s.as_str()) != Some("model")
                {
                    continue;
                }
                if let Some(opts) = cfg.get("options").and_then(|v| v.as_array()) {
                    for opt in opts {
                        let id = opt
                            .get("value")
                            .and_then(|s| s.as_str())
                            .unwrap_or("")
                            .to_string();
                        if id.is_empty() {
                            continue;
                        }
                        let name = opt
                            .get("name")
                            .and_then(|s| s.as_str())
                            .unwrap_or(&id)
                            .to_string();
                        out.push(DiscoveredModel { id, name });
                    }
                }
            }
        }
    }
    out
}

fn run_with_cancel_killer<F, T>(
    child: Child,
    cancel: Option<&AtomicBool>,
    work: F,
) -> Result<T>
where
    F: FnOnce() -> Result<T>,
{
    let child_slot = Mutex::new(Some(child));
    let done = AtomicBool::new(false);
    let res = std::thread::scope(|s| {
        if let Some(flag) = cancel {
            s.spawn(|| {
                while !done.load(Ordering::Relaxed) {
                    if flag.load(Ordering::Relaxed) {
                        if let Ok(mut g) = child_slot.lock() {
                            if let Some(ref mut c) = *g {
                                let _ = c.kill();
                            }
                        }
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(40));
                }
            });
        }
        let out = work();
        done.store(true, Ordering::Relaxed);
        out
    });
    if let Ok(mut g) = child_slot.lock() {
        if let Some(mut c) = g.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
    if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
        bail!("Cancelled by user.");
    }
    res
}

/// Runs a single prompt turn over official ACP (`opencode acp` or `agy acp --stdio`)
/// and returns the streamed assistant reply text.
/// If `cancel` is set to `true` mid-request, kills the child process within ~40ms.
pub fn run_acp_prompt(
    kind: AgentProtocolKind,
    bin: &Path,
    model: &str,
    prompt_text: &str,
    cancel: Option<&AtomicBool>,
) -> Result<String> {
    if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
        bail!("Cancelled by user.");
    }
    let args: &[&str] = match kind {
        AgentProtocolKind::OpenCodeAcp => &["acp"],
        AgentProtocolKind::AntigravityAcp => &["acp", "--stdio"],
        AgentProtocolKind::CodexAppServer => bail!("Use run_codex_app_server_prompt for Codex"),
    };
    let (child, mut stdin, mut reader) = spawn_rpc(bin, args)?;

    run_with_cancel_killer(child, cancel, || -> Result<String> {
        send_json(
            &mut stdin,
            &json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": {
                    "protocolVersion": 1,
                    "clientCapabilities": {},
                    "clientInfo": { "name": "cinesub-studio", "version": "1.0.0" }
                }
            }),
        )?;
        let _ = read_until_id(&mut reader, 1)?;

        send_json(
            &mut stdin,
            &json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "session/new",
                "params": { "cwd": "/tmp", "mcpServers": [] }
            }),
        )?;
        let new_resp = read_until_id(&mut reader, 2)?;
        let session_id = new_resp
            .pointer("/result/sessionId")
            .and_then(|s| s.as_str())
            .context("ACP session/new did not return a sessionId")?
            .to_string();

        let mut next_id = 3u64;
        let m = model.trim();
        if !m.is_empty() && !m.eq_ignore_ascii_case("default") && !m.eq_ignore_ascii_case("auto") {
            let has_config_model = new_resp
                .pointer("/result/configOptions")
                .and_then(|v| v.as_array())
                .is_some_and(|arr| {
                    arr.iter()
                        .any(|c| c.get("id").and_then(|s| s.as_str()) == Some("model"))
                });
            if has_config_model {
                send_json(
                    &mut stdin,
                    &json!({
                        "jsonrpc": "2.0",
                        "id": next_id,
                        "method": "session/set_config_option",
                        "params": {
                            "sessionId": session_id,
                            "configId": "model",
                            "value": m
                        }
                    }),
                )?;
                let _ = read_until_id(&mut reader, next_id);
                next_id += 1;
            } else {
                send_json(
                    &mut stdin,
                    &json!({
                        "jsonrpc": "2.0",
                        "id": next_id,
                        "method": "session/set_model",
                        "params": {
                            "sessionId": session_id,
                            "modelId": m
                        }
                    }),
                )?;
                let _ = read_until_id(&mut reader, next_id);
                next_id += 1;
            }
        }

        let prompt_id = next_id;
        send_json(
            &mut stdin,
            &json!({
                "jsonrpc": "2.0",
                "id": prompt_id,
                "method": "session/prompt",
                "params": {
                    "sessionId": session_id,
                    "prompt": [{ "type": "text", "text": prompt_text }]
                }
            }),
        )?;

        let mut collected = String::new();
        let mut line = String::new();
        loop {
            line.clear();
            let n = reader.read_line(&mut line)?;
            if n == 0 {
                break;
            }
            let trimmed = line.trim();
            if trimmed.is_empty() || !trimmed.starts_with('{') {
                continue;
            }
            let Ok(v) = serde_json::from_str::<Value>(trimmed) else {
                continue;
            };
            if v.get("method").and_then(|m| m.as_str()) == Some("session/update") {
                if let Some(upd) = v.pointer("/params/update") {
                    if upd.get("sessionUpdate").and_then(|s| s.as_str())
                        == Some("agent_message_chunk")
                    {
                        if let Some(t) = upd.pointer("/content/text").and_then(|s| s.as_str()) {
                            collected.push_str(t);
                        }
                    }
                }
            } else if v.get("id").and_then(|x| x.as_u64()) == Some(prompt_id) {
                if let Some(err) = v.get("error") {
                    let msg = err
                        .get("message")
                        .and_then(|m| m.as_str())
                        .unwrap_or("ACP prompt failed");
                    bail!("{msg}");
                }
                break;
            }
        }

        Ok(collected.trim().to_string())
    })
}

/// Runs a single prompt turn over OpenAI's official `codex app-server --stdio` JSON-RPC 2.0 protocol
/// (read-only sandbox, ephemeral thread, low reasoning effort — zero scraping, zero ban risk).
/// If `cancel` is set to `true` mid-request, kills the child process within ~40ms.
pub fn run_codex_app_server_prompt(
    bin: &Path,
    model: &str,
    prompt_text: &str,
    cancel: Option<&AtomicBool>,
) -> Result<String> {
    if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
        bail!("Cancelled by user.");
    }
    let (child, mut stdin, mut reader) = spawn_rpc(bin, &["app-server", "--stdio"])?;

    run_with_cancel_killer(child, cancel, || -> Result<String> {
        send_json(
            &mut stdin,
            &json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": { "clientInfo": { "name": "cinesub-studio", "version": "1.0.0" } }
            }),
        )?;
        let _ = read_until_id(&mut reader, 1)?;
        send_json(
            &mut stdin,
            &json!({ "jsonrpc": "2.0", "method": "initialized", "params": {} }),
        )?;

        let m = model.trim();
        let explicit_model = !m.is_empty()
            && !m.eq_ignore_ascii_case("default")
            && !m.eq_ignore_ascii_case("auto");

        let mut thread_params = json!({
            "cwd": "/tmp",
            "approvalPolicy": "never",
            "sandbox": "read-only",
            "ephemeral": true
        });
        if explicit_model {
            thread_params["model"] = json!(m);
        }

        send_json(
            &mut stdin,
            &json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "thread/start",
                "params": thread_params
            }),
        )?;
        let thread_resp = read_until_id(&mut reader, 2)?;
        let thread_id = thread_resp
            .pointer("/result/thread/id")
            .and_then(|s| s.as_str())
            .context("Codex app-server thread/start did not return thread.id")?
            .to_string();

        let mut turn_params = json!({
            "threadId": thread_id,
            "input": [{ "type": "text", "text": prompt_text }],
            "effort": "low"
        });
        if explicit_model {
            turn_params["model"] = json!(m);
        }

        send_json(
            &mut stdin,
            &json!({
                "jsonrpc": "2.0",
                "id": 3,
                "method": "turn/start",
                "params": turn_params
            }),
        )?;

        let mut streamed = String::new();
        let mut final_item_text = String::new();
        let mut line = String::new();
        loop {
            line.clear();
            let n = reader.read_line(&mut line)?;
            if n == 0 {
                break;
            }
            let trimmed = line.trim();
            if trimmed.is_empty() || !trimmed.starts_with('{') {
                continue;
            }
            let Ok(v) = serde_json::from_str::<Value>(trimmed) else {
                continue;
            };
            if v.get("id").and_then(|x| x.as_u64()) == Some(3) {
                if let Some(err) = v.get("error") {
                    let msg = err
                        .get("message")
                        .and_then(|s| s.as_str())
                        .unwrap_or("Codex turn/start failed");
                    bail!("{msg}");
                }
                continue;
            }
            match v.get("method").and_then(|s| s.as_str()) {
                Some("item/agentMessage/delta") => {
                    if let Some(d) = v.pointer("/params/delta").and_then(|s| s.as_str()) {
                        streamed.push_str(d);
                    }
                }
                Some("item/completed") => {
                    if v.pointer("/params/item/type").and_then(|s| s.as_str())
                        == Some("agentMessage")
                    {
                        if let Some(t) = v.pointer("/params/item/text").and_then(|s| s.as_str()) {
                            final_item_text = t.to_string();
                        } else if let Some(arr) =
                            v.pointer("/params/item/content").and_then(|c| c.as_array())
                        {
                            let mut buf = String::new();
                            for part in arr {
                                if let Some(t) = part.get("text").and_then(|s| s.as_str()) {
                                    buf.push_str(t);
                                }
                            }
                            if !buf.is_empty() {
                                final_item_text = buf;
                            }
                        }
                    }
                }
                Some("turn/completed") => {
                    if v.pointer("/params/turn/status").and_then(|s| s.as_str()) == Some("failed")
                    {
                        let msg = v
                            .pointer("/params/turn/error/message")
                            .and_then(|s| s.as_str())
                            .unwrap_or("Codex turn failed");
                        bail!("Codex App-Server: {msg}");
                    }
                    break;
                }
                Some("turn/failed") => {
                    let msg = v
                        .pointer("/params/error/message")
                        .and_then(|s| s.as_str())
                        .unwrap_or("Codex turn failed");
                    bail!("Codex App-Server: {msg}");
                }
                _ => {}
            }
        }

        let out = if !final_item_text.trim().is_empty() {
            final_item_text
        } else {
            streamed
        };
        Ok(out.trim().to_string())
    })
}

/// Persistent warm official ACP / Codex App-Server session reused across every batch in an episode.
/// Eliminates ~2s cold startup per batch, keeps server prompt caches warm, streams live progress,
/// and kills the subprocess within ~40ms when cancelled.
pub struct PersistentAgentSession {
    kind: AgentProtocolKind,
    child: Mutex<Option<Child>>,
    stdin: ChildStdin,
    reader: BufReader<ChildStdout>,
    session_id: String,
    model: String,
    next_id: u64,
}

impl PersistentAgentSession {
    pub fn start(
        kind: AgentProtocolKind,
        bin: &Path,
        model: &str,
        cancel: Option<&AtomicBool>,
        mut on_status: Option<&mut dyn FnMut(&str)>,
    ) -> Result<Self> {
        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            bail!("Cancelled by user.");
        }
        if let Some(cb) = on_status.as_mut() {
            cb("Starting official agent session...");
        }
        let args: &[&str] = match kind {
            AgentProtocolKind::OpenCodeAcp => &["acp"],
            AgentProtocolKind::AntigravityAcp => &["acp", "--stdio"],
            AgentProtocolKind::CodexAppServer => &["app-server", "--stdio"],
        };
        let (child, mut stdin, mut reader) = spawn_rpc(bin, args)?;
        let child_slot = Mutex::new(Some(child));
        let done = AtomicBool::new(false);

        let init_res = std::thread::scope(|s| {
            if let Some(flag) = cancel {
                s.spawn(|| {
                    while !done.load(Ordering::Relaxed) {
                        if flag.load(Ordering::Relaxed) {
                            if let Ok(mut g) = child_slot.lock() {
                                if let Some(ref mut c) = *g {
                                    let _ = c.kill();
                                }
                            }
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(40));
                    }
                });
            }

            let out = (|| -> Result<(String, u64)> {
                let m = model.trim();
                let explicit_model = !m.is_empty()
                    && !m.eq_ignore_ascii_case("default")
                    && !m.eq_ignore_ascii_case("auto");

                match kind {
                    AgentProtocolKind::OpenCodeAcp | AgentProtocolKind::AntigravityAcp => {
                        send_json(
                            &mut stdin,
                            &json!({
                                "jsonrpc": "2.0",
                                "id": 1,
                                "method": "initialize",
                                "params": {
                                    "protocolVersion": 1,
                                    "clientCapabilities": {},
                                    "clientInfo": { "name": "cinesub-studio", "version": "1.0.0" }
                                }
                            }),
                        )?;
                        let _ = read_until_id(&mut reader, 1)?;
                        send_json(
                            &mut stdin,
                            &json!({
                                "jsonrpc": "2.0",
                                "id": 2,
                                "method": "session/new",
                                "params": { "cwd": "/tmp", "mcpServers": [] }
                            }),
                        )?;
                        let new_resp = read_until_id(&mut reader, 2)?;
                        let session_id = new_resp
                            .pointer("/result/sessionId")
                            .and_then(|s| s.as_str())
                            .context("ACP session/new did not return a sessionId")?
                            .to_string();

                        let mut next_id = 3u64;
                        if explicit_model {
                            let has_config_model = new_resp
                                .pointer("/result/configOptions")
                                .and_then(|v| v.as_array())
                                .is_some_and(|arr| {
                                    arr.iter().any(|c| {
                                        c.get("id").and_then(|s| s.as_str()) == Some("model")
                                    })
                                });
                            if has_config_model {
                                send_json(
                                    &mut stdin,
                                    &json!({
                                        "jsonrpc": "2.0",
                                        "id": next_id,
                                        "method": "session/set_config_option",
                                        "params": {
                                            "sessionId": session_id,
                                            "configId": "model",
                                            "value": m
                                        }
                                    }),
                                )?;
                            } else {
                                send_json(
                                    &mut stdin,
                                    &json!({
                                        "jsonrpc": "2.0",
                                        "id": next_id,
                                        "method": "session/set_model",
                                        "params": {
                                            "sessionId": session_id,
                                            "modelId": m
                                        }
                                    }),
                                )?;
                            }
                            let _ = read_until_id(&mut reader, next_id);
                            next_id += 1;
                        }
                        Ok((session_id, next_id))
                    }
                    AgentProtocolKind::CodexAppServer => {
                        send_json(
                            &mut stdin,
                            &json!({
                                "jsonrpc": "2.0",
                                "id": 1,
                                "method": "initialize",
                                "params": { "clientInfo": { "name": "cinesub-studio", "version": "1.0.0" } }
                            }),
                        )?;
                        let _ = read_until_id(&mut reader, 1)?;
                        send_json(
                            &mut stdin,
                            &json!({ "jsonrpc": "2.0", "method": "initialized", "params": {} }),
                        )?;
                        let mut thread_params = json!({
                            "cwd": "/tmp",
                            "approvalPolicy": "never",
                            "sandbox": "read-only",
                            "ephemeral": true
                        });
                        if explicit_model {
                            thread_params["model"] = json!(m);
                        }
                        send_json(
                            &mut stdin,
                            &json!({
                                "jsonrpc": "2.0",
                                "id": 2,
                                "method": "thread/start",
                                "params": thread_params
                            }),
                        )?;
                        let thread_resp = read_until_id(&mut reader, 2)?;
                        let thread_id = thread_resp
                            .pointer("/result/thread/id")
                            .and_then(|s| s.as_str())
                            .context("Codex app-server thread/start did not return thread.id")?
                            .to_string();
                        Ok((thread_id, 3))
                    }
                }
            })();

            done.store(true, Ordering::Relaxed);
            out
        });

        match init_res {
            Ok((session_id, next_id)) => {
                if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
                    if let Ok(mut g) = child_slot.lock() {
                        if let Some(mut c) = g.take() {
                            let _ = c.kill();
                            let _ = c.wait();
                        }
                    }
                    bail!("Cancelled by user.");
                }
                Ok(Self {
                    kind,
                    child: child_slot,
                    stdin,
                    reader,
                    session_id,
                    model: model.trim().to_string(),
                    next_id,
                })
            }
            Err(e) => {
                if let Ok(mut g) = child_slot.lock() {
                    if let Some(mut c) = g.take() {
                        let _ = c.kill();
                        let _ = c.wait();
                    }
                }
                if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
                    bail!("Cancelled by user.");
                }
                Err(e)
            }
        }
    }

    pub fn prompt(
        &mut self,
        prompt_text: &str,
        cancel: Option<&AtomicBool>,
        mut on_status: Option<&mut dyn FnMut(&str)>,
    ) -> Result<String> {
        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            bail!("Cancelled by user.");
        }
        let req_id = self.next_id;
        self.next_id += 1;

        let done = AtomicBool::new(false);
        let child_slot = &self.child;
        let stdin = &mut self.stdin;
        let reader = &mut self.reader;
        let kind = self.kind;
        let session_id = &self.session_id;
        let model = &self.model;

        let res = std::thread::scope(|s| {
            if let Some(flag) = cancel {
                s.spawn(|| {
                    while !done.load(Ordering::Relaxed) {
                        if flag.load(Ordering::Relaxed) {
                            if let Ok(mut g) = child_slot.lock() {
                                if let Some(ref mut c) = *g {
                                    let _ = c.kill();
                                }
                            }
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(40));
                    }
                });
            }

            let out = (|| -> Result<String> {
                if let Some(cb) = on_status.as_mut() {
                    cb("Sending batch to model...");
                }
                let t0 = Instant::now();
                let mut last_emit = Instant::now() - Duration::from_secs(1);
                let mut emit = |msg: String| {
                    if last_emit.elapsed() >= Duration::from_millis(350) {
                        last_emit = Instant::now();
                        if let Some(cb) = on_status.as_mut() {
                            cb(&msg);
                        }
                    }
                };

                match kind {
                    AgentProtocolKind::OpenCodeAcp | AgentProtocolKind::AntigravityAcp => {
                        send_json(
                            stdin,
                            &json!({
                                "jsonrpc": "2.0",
                                "id": req_id,
                                "method": "session/prompt",
                                "params": {
                                    "sessionId": session_id,
                                    "prompt": [{ "type": "text", "text": prompt_text }]
                                }
                            }),
                        )?;
                        let mut collected = String::new();
                        let mut thought_chunks = 0usize;
                        let mut line = String::new();
                        loop {
                            line.clear();
                            let n = reader.read_line(&mut line)?;
                            if n == 0 {
                                break;
                            }
                            let trimmed = line.trim();
                            if trimmed.is_empty() || !trimmed.starts_with('{') {
                                continue;
                            }
                            let Ok(v) = serde_json::from_str::<Value>(trimmed) else {
                                continue;
                            };
                            if v.get("method").and_then(|m| m.as_str()) == Some("session/update") {
                                if let Some(upd) = v.pointer("/params/update") {
                                    match upd.get("sessionUpdate").and_then(|s| s.as_str()) {
                                        Some("agent_thought_chunk") => {
                                            thought_chunks += 1;
                                            emit(format!(
                                                "Model thinking ({}s · {} steps · tip: pick a -low/Fast model for 3-5x speed)",
                                                t0.elapsed().as_secs(),
                                                thought_chunks
                                            ));
                                        }
                                        Some("agent_message_chunk") => {
                                            if let Some(t) =
                                                upd.pointer("/content/text").and_then(|s| s.as_str())
                                            {
                                                collected.push_str(t);
                                                emit(format!(
                                                    "Streaming reply ({} chars · {}s)...",
                                                    collected.len(),
                                                    t0.elapsed().as_secs()
                                                ));
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                            } else if v.get("id").and_then(|x| x.as_u64()) == Some(req_id) {
                                if let Some(err) = v.get("error") {
                                    let msg = err
                                        .get("message")
                                        .and_then(|m| m.as_str())
                                        .unwrap_or("ACP prompt failed");
                                    bail!("{msg}");
                                }
                                break;
                            }
                        }
                        Ok(collected.trim().to_string())
                    }
                    AgentProtocolKind::CodexAppServer => {
                        let explicit_model = !model.is_empty()
                            && !model.eq_ignore_ascii_case("default")
                            && !model.eq_ignore_ascii_case("auto");
                        let mut turn_params = json!({
                            "threadId": session_id,
                            "input": [{ "type": "text", "text": prompt_text }],
                            "effort": "low"
                        });
                        if explicit_model {
                            turn_params["model"] = json!(model);
                        }
                        send_json(
                            stdin,
                            &json!({
                                "jsonrpc": "2.0",
                                "id": req_id,
                                "method": "turn/start",
                                "params": turn_params
                            }),
                        )?;
                        let mut streamed = String::new();
                        let mut final_item_text = String::new();
                        let mut line = String::new();
                        loop {
                            line.clear();
                            let n = reader.read_line(&mut line)?;
                            if n == 0 {
                                break;
                            }
                            let trimmed = line.trim();
                            if trimmed.is_empty() || !trimmed.starts_with('{') {
                                continue;
                            }
                            let Ok(v) = serde_json::from_str::<Value>(trimmed) else {
                                continue;
                            };
                            if v.get("id").and_then(|x| x.as_u64()) == Some(req_id) {
                                if let Some(err) = v.get("error") {
                                    let msg = err
                                        .get("message")
                                        .and_then(|s| s.as_str())
                                        .unwrap_or("Codex turn/start failed");
                                    bail!("{msg}");
                                }
                                continue;
                            }
                            match v.get("method").and_then(|s| s.as_str()) {
                                Some("item/agentMessage/delta") => {
                                    if let Some(d) =
                                        v.pointer("/params/delta").and_then(|s| s.as_str())
                                    {
                                        streamed.push_str(d);
                                        emit(format!(
                                            "Streaming reply ({} chars · {}s)...",
                                            streamed.len(),
                                            t0.elapsed().as_secs()
                                        ));
                                    }
                                }
                                Some("item/completed") => {
                                    if let Some(item) = v.pointer("/params/item") {
                                        if item.get("type").and_then(|s| s.as_str())
                                            == Some("agentMessage")
                                        {
                                            if let Some(t) =
                                                item.get("text").and_then(|s| s.as_str())
                                            {
                                                final_item_text = t.to_string();
                                            }
                                        }
                                    }
                                }
                                Some("turn/completed") => {
                                    if v.pointer("/params/turn/status").and_then(|s| s.as_str())
                                        == Some("failed")
                                    {
                                        let msg = v
                                            .pointer("/params/turn/error/message")
                                            .and_then(|s| s.as_str())
                                            .unwrap_or("Codex turn failed");
                                        bail!("Codex App-Server: {msg}");
                                    }
                                    break;
                                }
                                Some("turn/failed") => {
                                    let msg = v
                                        .pointer("/params/error/message")
                                        .and_then(|s| s.as_str())
                                        .unwrap_or("Codex turn failed");
                                    bail!("Codex App-Server: {msg}");
                                }
                                _ => {}
                            }
                        }
                        let out = if !final_item_text.trim().is_empty() {
                            final_item_text
                        } else {
                            streamed
                        };
                        Ok(out.trim().to_string())
                    }
                }
            })();

            done.store(true, Ordering::Relaxed);
            out
        });

        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            bail!("Cancelled by user.");
        }
        res
    }
}

impl Drop for PersistentAgentSession {
    fn drop(&mut self) {
        if let Ok(mut g) = self.child.lock() {
            if let Some(mut c) = g.take() {
                let _ = c.kill();
                let _ = c.wait();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::time::Instant;

    #[test]
    fn test_cancel_killer_terminates_blocked_child_immediately() {
        let mut child = Command::new("sleep")
            .arg("30")
            .stdout(Stdio::piped())
            .spawn()
            .expect("spawn sleep");
        let stdout = child.stdout.take().unwrap();
        let mut reader = BufReader::new(stdout);
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_bg = Arc::clone(&cancel);

        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(80));
            cancel_bg.store(true, Ordering::Relaxed);
        });

        let t0 = Instant::now();
        let res = run_with_cancel_killer(child, Some(cancel.as_ref()), || {
            let mut line = String::new();
            let _ = reader.read_line(&mut line);
            Ok(line)
        });
        let elapsed = t0.elapsed();

        assert!(res.is_err(), "expected cancellation error");
        assert!(
            elapsed < Duration::from_secs(2),
            "expected immediate kill (<2s), took {elapsed:?}"
        );
    }
}
