//! OS-backed secret storage for user credentials (API keys).
//!
//! Backends, in order of preference:
//! - **macOS:** Keychain via the built-in `security` tool.
//! - **Linux:** Freedesktop Secret Service via `secret-tool` (libsecret) when installed.
//! - **Windows:** DPAPI user-scoped encrypted file (via PowerShell `ConvertFrom-SecureString`).
//! - **Fallback:** JSON file in the per-user config directory with mode `0600`.
//!
//! Secrets are never written to `settings.json` or exported studio profiles.

use anyhow::{Context, Result, bail};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const SERVICE: &str = "vellum";

/// Stores or updates a named secret (`name` is e.g. `"api_key"`).
pub fn store_secret(name: &str, value: &str) -> Result<()> {
    let name = validate_name(name)?;
    let value = value.trim();
    if value.is_empty() {
        return clear_secret(name);
    }
    #[cfg(target_os = "macos")]
    if macos_store(name, value).is_ok() {
        return Ok(());
    }
    #[cfg(target_os = "linux")]
    if secret_tool_store(name, value).is_ok() {
        return Ok(());
    }
    #[cfg(target_os = "windows")]
    if windows_dpapi_store(name, value).is_ok() {
        return Ok(());
    }
    fallback_store(&fallback_path(), name, value)
}

/// Loads a named secret, or `None` if it has not been stored.
pub fn load_secret(name: &str) -> Option<String> {
    let name = validate_name(name).ok()?;
    #[cfg(target_os = "macos")]
    if let Some(v) = macos_load(name) {
        return Some(v);
    }
    #[cfg(target_os = "linux")]
    if let Some(v) = secret_tool_load(name) {
        return Some(v);
    }
    #[cfg(target_os = "windows")]
    if let Some(v) = windows_dpapi_load(name) {
        return Some(v);
    }
    fallback_load(&fallback_path(), name)
}

/// Removes a stored secret from all backends.
pub fn clear_secret(name: &str) -> Result<()> {
    let name = validate_name(name)?;
    #[cfg(target_os = "macos")]
    let _ = macos_clear(name);
    #[cfg(target_os = "linux")]
    let _ = secret_tool_clear(name);
    #[cfg(target_os = "windows")]
    let _ = windows_dpapi_clear(name);
    fallback_clear(&fallback_path(), name)
}

fn validate_name(name: &str) -> Result<&str> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
    {
        bail!("Invalid secret name");
    }
    Ok(trimmed)
}

fn fallback_path() -> PathBuf {
    crate::platform::config_dir().join("credentials.json")
}

fn fallback_store(path: &Path, name: &str, value: &str) -> Result<()> {
    let mut map = read_fallback_map(path);
    map.insert(name.to_string(), value.to_string());
    write_fallback_map(path, &map)
}

fn fallback_load(path: &Path, name: &str) -> Option<String> {
    read_fallback_map(path).remove(name)
}

fn fallback_clear(path: &Path, name: &str) -> Result<()> {
    let mut map = read_fallback_map(path);
    if map.remove(name).is_some() {
        write_fallback_map(path, &map)?;
    }
    Ok(())
}

fn read_fallback_map(path: &Path) -> BTreeMap<String, String> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

fn write_fallback_map(path: &Path, map: &BTreeMap<String, String>) -> Result<()> {
    let json = serde_json::to_string_pretty(map)?;
    crate::platform::atomic_write(path, json).map_err(|e| anyhow::anyhow!(e))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
            .context("Failed to restrict credentials file permissions")?;
    }
    Ok(())
}

fn cmd_output_trimmed(cmd: &mut Command) -> Option<String> {
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!text.is_empty()).then_some(text)
}

#[cfg(target_os = "linux")]
fn secret_tool_store(name: &str, value: &str) -> Result<()> {
    let mut child = Command::new("secret-tool")
        .args([
            "store",
            "--label=Vellum API Key",
            "service",
            SERVICE,
            "username",
            name,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .context("secret-tool unavailable")?;
    {
        use std::io::Write;
        let mut stdin = child
            .stdin
            .take()
            .context("secret-tool stdin unavailable")?;
        stdin.write_all(value.as_bytes())?;
    }
    let status = child.wait()?;
    if !status.success() {
        bail!("secret-tool store failed");
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn secret_tool_load(name: &str) -> Option<String> {
    cmd_output_trimmed(
        Command::new("secret-tool").args(["lookup", "service", SERVICE, "username", name]),
    )
}

#[cfg(target_os = "linux")]
fn secret_tool_clear(name: &str) -> Result<()> {
    let _ = Command::new("secret-tool")
        .args(["clear", "service", SERVICE, "username", name])
        .output();
    Ok(())
}

#[cfg(target_os = "macos")]
fn macos_store(name: &str, value: &str) -> Result<()> {
    let status = Command::new("security")
        .args([
            "add-generic-password",
            "-U",
            "-s",
            "Vellum",
            "-a",
            name,
            "-w",
            value,
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    if !status.success() {
        bail!("macOS Keychain store failed");
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn macos_load(name: &str) -> Option<String> {
    cmd_output_trimmed(Command::new("security").args([
        "find-generic-password",
        "-s",
        "Vellum",
        "-a",
        name,
        "-w",
    ]))
}

#[cfg(target_os = "macos")]
fn macos_clear(name: &str) -> Result<()> {
    let _ = Command::new("security")
        .args(["delete-generic-password", "-s", "Vellum", "-a", name])
        .output();
    Ok(())
}

#[cfg(target_os = "windows")]
fn dpapi_file(name: &str) -> PathBuf {
    crate::platform::config_dir()
        .join("secrets")
        .join(format!("{name}.dpapi"))
}

#[cfg(target_os = "windows")]
fn windows_dpapi_store(name: &str, value: &str) -> Result<()> {
    let file = dpapi_file(name);
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let out = Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "$s = ConvertTo-SecureString -String $env:VELLUM_SECRET -AsPlainText -Force; ConvertFrom-SecureString $s",
        ])
        .env("VELLUM_SECRET", value)
        .output()?;
    if !out.status.success() {
        bail!("DPAPI encryption failed");
    }
    let encrypted = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if encrypted.is_empty() {
        bail!("DPAPI encryption returned no data");
    }
    std::fs::write(&file, encrypted)?;
    Ok(())
}

#[cfg(target_os = "windows")]
fn windows_dpapi_load(name: &str) -> Option<String> {
    let file = dpapi_file(name);
    let encrypted = std::fs::read_to_string(&file).ok()?;
    let script = "$s = ConvertTo-SecureString $env:VELLUM_BLOB; $b = [Runtime.InteropServices.Marshal]::SecureStringToBSTR($s); [Runtime.InteropServices.Marshal]::PtrToStringAuto($b)";
    let out = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("VELLUM_BLOB", encrypted.trim())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!text.is_empty()).then_some(text)
}

#[cfg(target_os = "windows")]
fn windows_dpapi_clear(name: &str) -> Result<()> {
    let _ = std::fs::remove_file(dpapi_file(name));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_credentials_roundtrip_and_delete() {
        let dir = std::env::temp_dir().join(format!(
            "vellum-secrets-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("credentials.json");
        fallback_store(&path, "api_key", "sk-test-123").unwrap();
        assert_eq!(
            fallback_load(&path, "api_key").as_deref(),
            Some("sk-test-123")
        );
        assert!(fallback_load(&path, "other").is_none());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
        fallback_clear(&path, "api_key").unwrap();
        assert!(fallback_load(&path, "api_key").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_unsafe_secret_names() {
        assert!(validate_name("api_key").is_ok());
        assert!(validate_name("../escape").is_err());
        assert!(validate_name("").is_err());
        assert!(store_secret("bad name", "x").is_err());
    }
}
