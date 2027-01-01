//! Cross-platform OS utilities (home/config directories, file opener, desktop
//! notifications, and native open/save/folder dialogs) for Linux, Windows, and macOS.

use std::io::Write;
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

/// Returns the per-user configuration directory for Vellum.
pub fn config_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            let t = appdata.trim();
            if !t.is_empty() {
                return PathBuf::from(t).join("Vellum");
            }
        }
        return home_dir().join("AppData").join("Roaming").join("Vellum");
    }

    #[cfg(target_os = "macos")]
    {
        return home_dir()
            .join("Library")
            .join("Application Support")
            .join("Vellum");
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
            let t = xdg.trim();
            if !t.is_empty() {
                return PathBuf::from(t).join("vellum");
            }
        }
        home_dir().join(".config").join("vellum")
    }
}

/// Returns the per-user permanent application data directory for Vellum
/// (saved projects, downloaded AI models, managed FFmpeg/FFprobe, Translation Memory).
pub fn data_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let t = local.trim();
            if !t.is_empty() {
                return PathBuf::from(t).join("Vellum");
            }
        }
        return home_dir().join("AppData").join("Local").join("Vellum");
    }

    #[cfg(target_os = "macos")]
    {
        return home_dir()
            .join("Library")
            .join("Application Support")
            .join("Vellum");
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
            let t = xdg.trim();
            if !t.is_empty() {
                return PathBuf::from(t).join("vellum");
            }
        }
        home_dir().join(".local").join("share").join("vellum")
    }
}

/// Returns the per-user disposable cache directory for Vellum
/// (unsaved drafts, thumbnails, rolling auto-backups, preview clips).
pub fn cache_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        return data_dir().join("Cache");
    }

    #[cfg(target_os = "macos")]
    {
        return home_dir().join("Library").join("Caches").join("Vellum");
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        if let Ok(xdg) = std::env::var("XDG_CACHE_HOME") {
            let t = xdg.trim();
            if !t.is_empty() {
                return PathBuf::from(t).join("vellum");
            }
        }
        home_dir().join(".cache").join("vellum")
    }
}

/// Writes and syncs a private sibling file before replacing the destination.
/// A failed write or replacement leaves the previous file in place.
pub fn atomic_write(path: &Path, bytes: impl AsRef<[u8]>) -> std::io::Result<()> {
    atomic_write_with(path, |file| file.write_all(bytes.as_ref()))
}

pub(crate) fn atomic_write_with(
    path: &Path,
    write: impl FnOnce(&mut std::fs::File) -> std::io::Result<()>,
) -> std::io::Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    std::fs::create_dir_all(parent)?;
    let mut pending = tempfile::NamedTempFile::new_in(parent)?;
    write(pending.as_file_mut())?;
    pending.as_file().sync_all()?;
    // Close the staging handle before publishing it. Windows can reject a
    // second replacement while the first writer still holds its file open.
    let pending = pending.into_temp_path();
    #[cfg(not(windows))]
    return pending.persist(path).map_err(|error| error.error);
    #[cfg(windows)]
    {
        let mut pending = pending;
        for attempt in 0..=6 {
            match pending.persist(path) {
                Ok(()) => return Ok(()),
                Err(error)
                    if attempt < 6 && matches!(error.error.raw_os_error(), Some(5 | 32 | 33)) =>
                {
                    pending = error.path;
                    std::thread::sleep(std::time::Duration::from_millis(5 << attempt));
                }
                Err(error) => return Err(error.error),
            }
        }
        unreachable!("the final attempt returns its result")
    }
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
             [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('Vellum').Show([Windows.UI.Notifications.ToastNotification]::new($xml))"
        );
        let _ = Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
            .spawn();
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = Command::new("notify-send")
            .args(["-a", "Vellum", "-i", "vellum", title, body])
            .spawn();
    }
}

/// Cross-platform native folder picker dialog.
pub fn pick_folder(title: &str) -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        let t = title.replace('"', "'");
        let script = format!("POSIX path of (choose folder with prompt \"{t}\")");
        let out = Command::new("osascript")
            .args(["-e", &script])
            .output()
            .ok()?;
        if out.status.success() {
            let p = String::from_utf8_lossy(&out.stdout)
                .trim_end_matches(['\r', '\n'])
                .to_string();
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
            "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; \
             Add-Type -AssemblyName System.Windows.Forms; \
             $d = New-Object System.Windows.Forms.FolderBrowserDialog; \
             $d.Description = '{t}'; \
             if ($d.ShowDialog() -eq 'OK') {{ Write-Output $d.SelectedPath }}"
        );
        let out = Command::new("powershell")
            .args(["-NoProfile", "-STA", "-Command", &ps])
            .output()
            .ok()?;
        if out.status.success() {
            let p = String::from_utf8_lossy(&out.stdout)
                .trim_end_matches(['\r', '\n'])
                .to_string();
            if !p.is_empty() {
                return Some(PathBuf::from(p));
            }
        }
        return None;
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        if let Ok(out) = Command::new("zenity")
            .args([
                "--file-selection",
                "--directory",
                &format!("--title={title}"),
            ])
            .output()
        {
            if out.status.success() {
                let p = String::from_utf8_lossy(&out.stdout)
                    .trim_end_matches(['\r', '\n'])
                    .to_string();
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
                let p = String::from_utf8_lossy(&out.stdout)
                    .trim_end_matches(['\r', '\n'])
                    .to_string();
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
                let semi = exts.split_whitespace().collect::<Vec<_>>().join(";");
                win_filters.push(format!("{}|{}", label.trim().replace('\'', ""), semi));
            }
        }
        win_filters.push("All files|*.*".to_string());
        let filter_str = win_filters.join("|");
        let multi_flag = if multi { "$true" } else { "$false" };
        let ps = format!(
            "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; \
             Add-Type -AssemblyName System.Windows.Forms; \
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
        let script =
            format!("POSIX path of (choose file name with prompt \"{t}\" default name \"{n}\")");
        let out = Command::new("osascript")
            .args(["-e", &script])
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

#[cfg(test)]
mod atomic_write_tests {
    use super::*;

    #[test]
    fn concurrent_writes_publish_complete_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("project.json");
        atomic_write(&path, "original").unwrap();
        std::thread::scope(|scope| {
            for byte in b'a'..=b'd' {
                let path = &path;
                scope.spawn(move || {
                    for _ in 0..4 {
                        atomic_write(path, vec![byte; 4096]).unwrap();
                    }
                });
            }
        });
        let result = std::fs::read(path).unwrap();
        assert_eq!(result.len(), 4096);
        assert!(result.iter().all(|byte| *byte == result[0]));
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn failed_replacement_keeps_destination_and_cleans_staging_file() {
        let dir = tempfile::tempdir().unwrap();
        let destination = dir.path().join("project.json");
        std::fs::create_dir(&destination).unwrap();
        std::fs::write(destination.join("saved"), "original").unwrap();
        assert!(atomic_write(&destination, "replacement").is_err());
        assert_eq!(
            std::fs::read_to_string(destination.join("saved")).unwrap(),
            "original"
        );
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[cfg(windows)]
    #[test]
    fn locked_windows_destination_preserves_original_bytes() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = tempfile::tempdir().unwrap();
        let destination = dir.path().join("project.json");
        atomic_write(&destination, "original").unwrap();
        let lock = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&destination)
            .unwrap();
        assert!(atomic_write(&destination, "replacement").is_err());
        drop(lock);
        assert_eq!(std::fs::read_to_string(destination).unwrap(), "original");
    }

    #[test]
    fn disk_full_after_a_partial_write_keeps_the_previous_file() {
        use std::io::ErrorKind;
        let dir = tempfile::tempdir().unwrap();
        let destination = dir.path().join("project.json");
        atomic_write(&destination, "original").unwrap();
        let error = atomic_write_with(&destination, |file| {
            file.write_all(b"partial")?;
            Err(std::io::Error::from(ErrorKind::StorageFull))
        })
        .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::StorageFull);
        assert_eq!(std::fs::read_to_string(destination).unwrap(), "original");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
