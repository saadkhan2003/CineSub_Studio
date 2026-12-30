//! Cross-platform OS utilities (home/config directories, file opener, desktop
//! notifications, and native open/save/folder dialogs) for Linux, Windows, and macOS.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Returns the current user's home directory across Linux, macOS, and Windows.
pub fn home_dir() -> PathBuf {
    if let Ok(h) = std::env::var("HOME") {
        let t = h.trim();
        if !t.is_empty() {
            return PathBuf::from(t);
        }
    }
    if let Ok(p) = std::env::var("USERPROFILE") {
        let t = p.trim();
        if !t.is_empty() {
            return PathBuf::from(t);
        }
    }
    if let (Ok(drive), Ok(path)) = (std::env::var("HOMEDRIVE"), std::env::var("HOMEPATH")) {
        let combined = format!("{drive}{path}");
        if !combined.trim().is_empty() {
            return PathBuf::from(combined);
        }
    }
    PathBuf::from(".")
}

/// Returns the per-user configuration directory for CineSub Studio.
pub fn config_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            let t = appdata.trim();
            if !t.is_empty() {
                return PathBuf::from(t).join("cinesub-studio");
            }
        }
        return home_dir().join("AppData").join("Roaming").join("cinesub-studio");
    }

    #[cfg(target_os = "macos")]
    {
        return home_dir()
            .join("Library")
            .join("Application Support")
            .join("cinesub-studio");
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
            let t = xdg.trim();
            if !t.is_empty() {
                return PathBuf::from(t).join("cinesub-studio");
            }
        }
        home_dir().join(".config").join("cinesub-studio")
    }
}

/// Returns the per-user permanent application data directory for CineSub Studio
/// (saved projects, downloaded AI models, managed FFmpeg/FFprobe, Translation Memory).
pub fn data_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let t = local.trim();
            if !t.is_empty() {
                return PathBuf::from(t).join("cinesub-studio");
            }
        }
        return home_dir().join("AppData").join("Local").join("cinesub-studio");
    }

    #[cfg(target_os = "macos")]
    {
        return home_dir()
            .join("Library")
            .join("Application Support")
            .join("cinesub-studio");
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
            let t = xdg.trim();
            if !t.is_empty() {
                return PathBuf::from(t).join("cinesub-studio");
            }
        }
        home_dir().join(".local").join("share").join("cinesub-studio")
    }
}

/// Returns the per-user disposable cache directory for CineSub Studio
/// (unsaved drafts, thumbnails, rolling auto-backups, preview clips).
pub fn cache_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        return data_dir().join("Cache");
    }

    #[cfg(target_os = "macos")]
    {
        return home_dir()
            .join("Library")
            .join("Caches")
            .join("cinesub-studio");
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        if let Ok(xdg) = std::env::var("XDG_CACHE_HOME") {
            let t = xdg.trim();
            if !t.is_empty() {
                return PathBuf::from(t).join("cinesub-studio");
            }
        }
        home_dir().join(".cache").join("cinesub-studio")
    }
}

/// Atomically writes `bytes` to `path` via a sibling temporary file + rename so crashes
/// or power loss can never leave behind a truncated/corrupted settings or project file.
pub fn atomic_write(path: &Path, bytes: impl AsRef<[u8]>) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("file");
    let tmp_path = path.with_file_name(format!(".{file_name}.{}.tmp", std::process::id()));
    std::fs::write(&tmp_path, bytes.as_ref())?;
    if let Err(err) = std::fs::rename(&tmp_path, path) {
        // On Windows, rename over an existing file can fail if locked; fall back safely.
        let _ = std::fs::remove_file(path);
        if std::fs::rename(&tmp_path, path).is_err() {
            let _ = std::fs::remove_file(&tmp_path);
            return Err(err);
        }
    }
    Ok(())
}

/// Opens a file, folder, or URL using the host OS default handler.
pub fn open_path(path: &Path) -> bool {
    #[cfg(target_os = "windows")]
    {
        Command::new("cmd")
            .args(["/C", "start", "", &path.to_string_lossy()])
            .spawn()
            .is_ok()
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open").arg(path).spawn().is_ok()
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Command::new("xdg-open").arg(path).spawn().is_ok()
    }
}

/// Sends a best-effort native desktop notification (non-blocking, silent on failure).
pub fn notify(title: &str, body: &str) {
    #[cfg(target_os = "macos")]
    {
        let t = title.replace('"', "'");
        let b = body.replace('"', "'");
        let script = format!("display notification \"{b}\" with title \"{t}\"");
        let _ = Command::new("osascript").args(["-e", &script]).spawn();
    }
    #[cfg(target_os = "windows")]
    {
        // Native Windows Toast notification via PowerShell WinRT (non-blocking, silent on failure)
        let t = title.replace('\'', "''").replace('<', "").replace('>', "");
        let b = body.replace('\'', "''").replace('<', "").replace('>', "");
        let script = format!(
            "[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null; \
             $xml = [Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02); \
             $xml.GetElementsByTagName('text')[0].AppendChild($xml.CreateTextNode('{t}')) | Out-Null; \
             $xml.GetElementsByTagName('text')[1].AppendChild($xml.CreateTextNode('{b}')) | Out-Null; \
             [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('CineSub Studio').Show([Windows.UI.Notifications.ToastNotification]::new($xml))"
        );
        let _ = Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
            .spawn();
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = Command::new("notify-send")
            .args(["-a", "CineSub Studio", "-i", "cinesub-studio", title, body])
            .spawn();
    }
}

/// Cross-platform native folder picker dialog.
pub fn pick_folder(title: &str) -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        let t = title.replace('"', "'");
        let script = format!("POSIX path of (choose folder with prompt \"{t}\")");
        let out = Command::new("osascript").args(["-e", &script]).output().ok()?;
        if out.status.success() {
            let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !p.is_empty() {
                return Some(PathBuf::from(p));
            }
        }
        return None;
    }

    #[cfg(target_os = "windows")]
    {
        let t = title.replace('\'', "''");
        let ps = format!(
            "Add-Type -AssemblyName System.Windows.Forms; \
             $d = New-Object System.Windows.Forms.FolderBrowserDialog; \
             $d.Description = '{t}'; \
             if ($d.ShowDialog() -eq 'OK') {{ Write-Output $d.SelectedPath }}"
        );
        let out = Command::new("powershell")
            .args(["-NoProfile", "-STA", "-Command", &ps])
            .output()
            .ok()?;
        if out.status.success() {
            let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !p.is_empty() {
                return Some(PathBuf::from(p));
            }
        }
        return None;
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        if let Ok(out) = Command::new("zenity")
            .args(["--file-selection", "--directory", &format!("--title={title}")])
            .output()
        {
            if out.status.success() {
                let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !p.is_empty() {
                    return Some(PathBuf::from(p));
                }
            }
            return None;
        }
        if let Ok(out) = Command::new("kdialog")
            .args(["--getexistingdirectory", "."])
            .output()
        {
            if out.status.success() {
                let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !p.is_empty() {
                    return Some(PathBuf::from(p));
                }
            }
        }
        None
    }
}

/// Cross-platform native file open dialog (`filters` in zenity `"Label | *.ext *.ext2"` format).
pub fn pick_files(title: &str, multi: bool, filters: &[&str]) -> Vec<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        let _ = filters;
        let t = title.replace('"', "'");
        let script = if multi {
            format!(
                "set fs to choose file with prompt \"{t}\" with multiple selections allowed\n\
                 set out to \"\"\n\
                 repeat with f in fs\n\
                   set out to out & (POSIX path of f) & linefeed\n\
                 end repeat\n\
                 return out"
            )
        } else {
            format!("POSIX path of (choose file with prompt \"{t}\")")
        };
        if let Ok(out) = Command::new("osascript").args(["-e", &script]).output() {
            if out.status.success() {
                return String::from_utf8_lossy(&out.stdout)
                    .lines()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(PathBuf::from)
                    .collect();
            }
        }
        return Vec::new();
    }

    #[cfg(target_os = "windows")]
    {
        let t = title.replace('\'', "''");
        let mut win_filters = Vec::new();
        for f in filters {
            if let Some((label, exts)) = f.split_once('|') {
                let semi = exts
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(";");
                win_filters.push(format!("{}|{}", label.trim().replace('\'', ""), semi));
            }
        }
        win_filters.push("All files|*.*".to_string());
        let filter_str = win_filters.join("|");
        let multi_flag = if multi { "$true" } else { "$false" };
        let ps = format!(
            "Add-Type -AssemblyName System.Windows.Forms; \
             $d = New-Object System.Windows.Forms.OpenFileDialog; \
             $d.Title = '{t}'; $d.Filter = '{filter_str}'; $d.Multiselect = {multi_flag}; \
             if ($d.ShowDialog() -eq 'OK') {{ $d.FileNames | ForEach-Object {{ Write-Output $_ }} }}"
        );
        if let Ok(out) = Command::new("powershell")
            .args(["-NoProfile", "-STA", "-Command", &ps])
            .output()
        {
            if out.status.success() {
                return String::from_utf8_lossy(&out.stdout)
                    .lines()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(PathBuf::from)
                    .collect();
            }
        }
        return Vec::new();
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let mut args = vec!["--file-selection".to_string(), format!("--title={title}")];
        for f in filters {
            args.push(format!("--file-filter={f}"));
        }
        args.push("--file-filter=All files | *".to_string());
        if multi {
            args.push("--multiple".to_string());
            args.push("--separator=\n".to_string());
        }
        if let Ok(out) = Command::new("zenity").args(&args).output() {
            if out.status.success() {
                return String::from_utf8_lossy(&out.stdout)
                    .lines()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(PathBuf::from)
                    .collect();
            }
            return Vec::new();
        }
        let mut kargs = vec!["--getopenfilename", "."];
        if multi {
            kargs.push("--multiple");
            kargs.push("--separate-output");
        }
        if let Ok(out) = Command::new("kdialog").args(&kargs).output() {
            if out.status.success() {
                return String::from_utf8_lossy(&out.stdout)
                    .lines()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(PathBuf::from)
                    .collect();
            }
        }
        Vec::new()
    }
}

/// Cross-platform native save-file dialog.
pub fn save_file(title: &str, suggested_name: &str, filters: &[&str]) -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        let _ = filters;
        let t = title.replace('"', "'");
        let n = suggested_name.replace('"', "'");
        let script = format!("POSIX path of (choose file name with prompt \"{t}\" default name \"{n}\")");
        let out = Command::new("osascript").args(["-e", &script]).output().ok()?;
        if out.status.success() {
            let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !p.is_empty() {
                return Some(PathBuf::from(p));
            }
        }
        return None;
    }

    #[cfg(target_os = "windows")]
    {
        let t = title.replace('\'', "''");
        let n = suggested_name.replace('\'', "''");
        let mut win_filters = Vec::new();
        for f in filters {
            if let Some((label, exts)) = f.split_once('|') {
                let semi = exts.split_whitespace().collect::<Vec<_>>().join(";");
                win_filters.push(format!("{}|{}", label.trim().replace('\'', ""), semi));
            }
        }
        win_filters.push("All files|*.*".to_string());
        let filter_str = win_filters.join("|");
        let ps = format!(
            "Add-Type -AssemblyName System.Windows.Forms; \
             $d = New-Object System.Windows.Forms.SaveFileDialog; \
             $d.Title = '{t}'; $d.FileName = '{n}'; $d.Filter = '{filter_str}'; \
             if ($d.ShowDialog() -eq 'OK') {{ Write-Output $d.FileName }}"
        );
        let out = Command::new("powershell")
            .args(["-NoProfile", "-STA", "-Command", &ps])
            .output()
            .ok()?;
        if out.status.success() {
            let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !p.is_empty() {
                return Some(PathBuf::from(p));
            }
        }
        return None;
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let mut args = vec![
            "--file-selection".to_string(),
            "--save".to_string(),
            "--confirm-overwrite".to_string(),
            format!("--title={title}"),
            format!("--filename={suggested_name}"),
        ];
        for f in filters {
            args.push(format!("--file-filter={f}"));
        }
        if let Ok(out) = Command::new("zenity").args(&args).output() {
            if out.status.success() {
                let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !p.is_empty() {
                    return Some(PathBuf::from(p));
                }
            }
            return None;
        }
        if let Ok(out) = Command::new("kdialog")
            .args(["--getsavefilename", suggested_name])
            .output()
        {
            if out.status.success() {
                let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !p.is_empty() {
                    return Some(PathBuf::from(p));
                }
            }
        }
        None
    }
}
