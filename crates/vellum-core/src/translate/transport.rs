use super::cache::{ChatMessage, ChatRequest, ChatResponse, estimate_bpe_tokens};
use super::config::{
    TranslateConfig, detect_agent_protocol, resolve_antigravity_binary, resolve_codex_binary,
    resolve_opencode_binary,
};
use crate::acp::{AgentProtocolKind, PersistentAgentSession};
use anyhow::{Context, Result, bail};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub(super) const MAX_WARM_SESSION_TURNS: usize = 8;

pub(super) struct PreparedProvider {
    agent_proto: Option<(AgentProtocolKind, PathBuf)>,
    pub(super) session: Option<PersistentAgentSession>,
    pub(super) session_turns: usize,
    agent: ureq::Agent,
    pub(super) total_prompt_tokens: u64,
    pub(super) total_completion_tokens: u64,
    pub(super) total_cached_tokens: u64,
}

pub(super) fn prepare_provider(cfg: &TranslateConfig) -> Result<PreparedProvider> {
    if cfg.endpoint.trim().is_empty() {
        bail!("AI provider endpoint is empty.");
    }
    let proto_kind = detect_agent_protocol(&cfg.endpoint);
    if proto_kind.is_none() && cfg.model.trim().is_empty() {
        bail!("AI model name is empty.");
    }
    let agent_proto = match proto_kind {
        Some(AgentProtocolKind::OpenCodeAcp) => {
            let bin = resolve_opencode_binary(&cfg.endpoint).ok_or_else(|| {
                anyhow::anyhow!(
                    "OpenCode CLI not found (checked {}, ~/.local/bin/opencode, and PATH).",
                    cfg.endpoint
                )
            })?;
            Some((AgentProtocolKind::OpenCodeAcp, bin))
        }
        Some(AgentProtocolKind::AntigravityAcp) => {
            let bin = resolve_antigravity_binary(&cfg.endpoint).ok_or_else(|| {
                anyhow::anyhow!(
                    "Antigravity CLI (`agy`) not found (checked {}, ~/.local/bin/agy, and PATH).",
                    cfg.endpoint
                )
            })?;
            Some((AgentProtocolKind::AntigravityAcp, bin))
        }
        Some(AgentProtocolKind::CodexAppServer) => {
            let bin = resolve_codex_binary(&cfg.endpoint).ok_or_else(|| {
                anyhow::anyhow!(
                    "Codex CLI not found (checked {}, ~/.local/bin/codex, and PATH).",
                    cfg.endpoint
                )
            })?;
            Some((AgentProtocolKind::CodexAppServer, bin))
        }
        None => None,
    };

    let agent = crate::http::agent_builder()
        .timeout_global(Some(Duration::from_secs(150)))
        .build()
        .new_agent();

    Ok(PreparedProvider {
        agent_proto,
        session: None,
        session_turns: 0,
        agent,
        total_prompt_tokens: 0,
        total_completion_tokens: 0,
        total_cached_tokens: 0,
    })
}

pub(super) fn call_llm_batch(
    provider: &mut PreparedProvider,
    cfg: &TranslateConfig,
    system_prompt: &str,
    user_payload: &str,
    est_output_tokens: u32,
    cancel: Option<&AtomicBool>,
    mut on_status: Option<&mut dyn FnMut(&str)>,
) -> Result<String> {
    if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
        bail!("AI request cancelled by user.");
    }
    if let Some((kind, ref bin)) = provider.agent_proto {
        // Rotate warm session every 8 batches so conversation history never bloats context cost
        if provider.session.is_some() && provider.session_turns >= MAX_WARM_SESSION_TURNS {
            provider.session = None;
            provider.session_turns = 0;
        }
        let is_first_turn = provider.session.is_none();
        let prompt = if is_first_turn {
            format!(
                "{system_prompt}\n\
                 NO tools, NO files, NO commentary, NO markdown fences.\n\n\
                 {user_payload}"
            )
        } else {
            // Warm session already has system_prompt + Series Bible in Turn 1 (zero duplicate tokens!)
            format!("Next batch (same rules & exact pipe format):\n{user_payload}")
        };
        if provider.session.is_none() {
            let sess = PersistentAgentSession::start(
                kind,
                bin,
                cfg.model.trim(),
                cancel,
                match on_status.as_mut() {
                    Some(cb) => Some(*cb),
                    None => None,
                },
            )?;
            provider.session = Some(sess);
            provider.session_turns = 0;
        }
        let res = provider.session.as_mut().unwrap().prompt(
            &prompt,
            cancel,
            match on_status.as_mut() {
                Some(cb) => Some(*cb),
                None => None,
            },
        );
        match res {
            Ok(out) => {
                provider.session_turns += 1;
                provider.total_prompt_tokens += estimate_bpe_tokens(&prompt);
                provider.total_completion_tokens += estimate_bpe_tokens(&out);
                Ok(out)
            }
            Err(e) => {
                provider.session = None;
                provider.session_turns = 0;
                Err(e)
            }
        }
    } else {
        if let Some(cb) = on_status.as_mut() {
            cb("Waiting for API response...");
        }
        let req_body = ChatRequest {
            model: cfg.model.trim(),
            temperature: 0.1,
            max_tokens: Some(est_output_tokens.clamp(512, 8192)),
            messages: vec![
                ChatMessage {
                    role: "system",
                    content: system_prompt.to_string(),
                },
                ChatMessage {
                    role: "user",
                    content: user_payload.to_string(),
                },
            ],
        };

        let mut req = provider
            .agent
            .post(cfg.endpoint.trim())
            .header("Content-Type", "application/json");

        if !cfg.api_key.trim().is_empty() {
            req = req.header("Authorization", &format!("Bearer {}", cfg.api_key.trim()));
        }

        let mut resp = req.send_json(&req_body).map_err(|e| {
            anyhow::anyhow!(
                "AI request failed ({}): {e}. Check endpoint, API key, or local Ollama status.",
                cfg.endpoint
            )
        })?;

        let parsed: ChatResponse = resp
            .body_mut()
            .read_json()
            .context("Failed to parse AI provider JSON response")?;

        if let Some(u) = parsed.usage {
            provider.total_prompt_tokens += u.prompt_tokens;
            provider.total_completion_tokens += u.completion_tokens;
            if let Some(d) = u.prompt_tokens_details {
                provider.total_cached_tokens += d.cached_tokens;
            }
        }

        Ok(parsed
            .choices
            .first()
            .and_then(|c| c.message.content.as_deref())
            .unwrap_or("")
            .trim()
            .to_string())
    }
}
