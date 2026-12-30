use anyhow::{Context, Result, bail};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum UrlQuality {
    #[default]
    Best1080p,
    Hd720p,
    AudioOnly,
}

impl UrlQuality {
    pub const ALL: &'static [Self] = &[Self::Best1080p, Self::Hd720p, Self::AudioOnly];

    pub fn label(self) -> &'static str {
        match self {
            Self::Best1080p => "1080p MP4",
            Self::Hd720p => "720p MP4",
            Self::AudioOnly => "Audio Only",
        }
    }
}

#[derive(Clone, Debug)]
pub struct UrlDownloadProgress {
    pub percent: f32,
    pub detail: String,
}

/// Detects an installed JS runtime (`deno`, `node`, or `bun`) so `yt-dlp` solves YouTube's
/// EJS `n` challenge cleanly without missing formats or reload errors.
pub fn detect_js_runtime() -> Option<(&'static str, PathBuf)> {
    let home = crate::platform::home_dir();
    let extra_dirs = [
        home.join(".proto/bin"),
        home.join(".local/node/bin"),
        home.join(".local/bin"),
        home.join(".deno/bin"),
        home.join(".bun/bin"),
        PathBuf::from("/usr/local/bin"),
        PathBuf::from("/usr/bin"),
    ];

    #[cfg(target_os = "windows")]
    let runtimes = [
        ("deno", "deno.exe"),
        ("node", "node.exe"),
        ("bun", "bun.exe"),
    ];
    #[cfg(not(target_os = "windows"))]
    let runtimes = [("deno", "deno"), ("node", "node"), ("bun", "bun")];

    for &(name, bin) in &runtimes {
        if let Some(path_env) = std::env::var_os("PATH") {
            for dir in std::env::split_paths(&path_env) {
                let p = dir.join(bin);
                if p.is_file() {
                    return Some((name, p));
                }
            }
        }
        for dir in &extra_dirs {
            let p = dir.join(bin);
            if p.is_file() {
                return Some((name, p));
            }
        }
    }
    None
}

pub fn resolve_ytdlp_bin() -> Option<PathBuf> {
    let home = crate::platform::home_dir();
    #[cfg(target_os = "windows")]
    let bin = "yt-dlp.exe";
    #[cfg(not(target_os = "windows"))]
    let bin = "yt-dlp";

    if let Some(path_env) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_env) {
            let p = dir.join(bin);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    for dir in [
        home.join(".local/bin"),
        PathBuf::from("/usr/local/bin"),
        PathBuf::from("/usr/bin"),
    ] {
        let p = dir.join(bin);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

/// Parses a `yt-dlp --newline` progress line (e.g. `[download]  42.3% of  150.2MiB at 4.82MiB/s ETA 00:18`).
pub fn parse_ytdlp_progress_line(line: &str) -> Option<UrlDownloadProgress> {
    if !line.contains("[download]") || !line.contains('%') {
        return None;
    }
    let re = Regex::new(r"(\d+(?:\.\d+)?)%").ok()?;
    let caps = re.captures(line)?;
    let pct = caps.get(1)?.as_str().parse::<f32>().ok()?;
    let detail = line.trim_start_matches("[download]").trim().to_string();
    Some(UrlDownloadProgress {
        percent: (pct / 100.0).clamp(0.0, 1.0),
        detail,
    })
}

/// Downloads a video or audio file from YouTube / TRT1 / direct media URL using `yt-dlp`,
/// auto-configuring a JS runtime (`node` / `deno` / `bun`) + `ejs:github` solver and optional
/// Firefox cookies, streaming live progress, and returning the final downloaded file path.
pub fn download_media_from_url_with_progress<F>(
    url: &str,
    output_dir: &Path,
    quality: UrlQuality,
    use_firefox_cookies: bool,
    cancel: Option<&AtomicBool>,
    mut on_progress: F,
) -> Result<PathBuf>
where
    F: FnMut(UrlDownloadProgress),
{
    let trimmed = url.trim();
    if trimmed.is_empty() || !(trimmed.starts_with("http://") || trimmed.starts_with("https://")) {
        bail!("Enter a valid http:// or https:// video URL.");
    }
    let ytdlp = resolve_ytdlp_bin().context(
        "yt-dlp not found on PATH. Install it (e.g. `pipx install yt-dlp` or `/usr/bin/yt-dlp`).",
    )?;
    std::fs::create_dir_all(output_dir)
        .with_context(|| format!("Failed to create download folder {}", output_dir.display()))?;

    let mut cmd = Command::new(&ytdlp);
    cmd.args([
        "--newline",
        "--progress",
        "--no-playlist",
        "--no-warnings",
        "--write-description",
        "--print",
        "after_move:filepath",
    ]);

    if let Some((rt_name, rt_path)) = detect_js_runtime() {
        cmd.args([
            "--js-runtimes",
            &format!("{rt_name}:{}", rt_path.display()),
            "--remote-components",
            "ejs:github",
        ]);
    }
    if use_firefox_cookies {
        cmd.args(["--cookies-from-browser", "firefox"]);
    }

    match quality {
        UrlQuality::Best1080p => {
            cmd.args([
                "-f",
                "bestvideo[height<=1080][ext=mp4]+bestaudio[ext=m4a]/bestvideo[height<=1080]+bestaudio/best[height<=1080]/best",
                "--merge-output-format",
                "mp4",
            ]);
        }
        UrlQuality::Hd720p => {
            cmd.args([
                "-f",
                "bestvideo[height<=720][ext=mp4]+bestaudio[ext=m4a]/bestvideo[height<=720]+bestaudio/best[height<=720]/best",
                "--merge-output-format",
                "mp4",
            ]);
        }
        UrlQuality::AudioOnly => {
            cmd.args(["-x", "--audio-format", "m4a"]);
        }
    }

    let out_tmpl = output_dir.join("%(title).110B [%(id)s].%(ext)s");
    cmd.arg("-o")
        .arg(&out_tmpl)
        .arg(trimmed)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    on_progress(UrlDownloadProgress {
        percent: 0.02,
        detail: "Starting yt-dlp (JS solver + metadata)...".to_string(),
    });

    let mut child = cmd.spawn().context("Failed to spawn yt-dlp")?;
    let stdout = child.stdout.take().context("Missing yt-dlp stdout")?;
    let stderr = child.stderr.take();
    let stderr_handle = std::thread::spawn(move || {
        let mut err_buf = String::new();
        if let Some(se) = stderr {
            let reader = BufReader::new(se);
            for line in reader.lines().map_while(Result::ok) {
                err_buf.push_str(&line);
                err_buf.push('\n');
            }
        }
        err_buf
    });

    let reader = BufReader::new(stdout);
    let mut final_path: Option<PathBuf> = None;
    let mut cancelled = false;
    for line in reader.lines().map_while(Result::ok) {
        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            let _ = child.kill();
            cancelled = true;
            break;
        }
        if let Some(prog) = parse_ytdlp_progress_line(&line) {
            on_progress(prog);
        } else if line.contains("[Merger]") || line.contains("[ExtractAudio]") {
            on_progress(UrlDownloadProgress {
                percent: 0.96,
                detail: "Merging audio & video streams...".to_string(),
            });
        } else {
            let candidate = PathBuf::from(line.trim());
            if candidate.is_file() {
                final_path = Some(candidate);
            }
        }
    }

    let status = child.wait().context("Failed to wait on yt-dlp")?;
    let err_text = stderr_handle.join().unwrap_or_default();
    if cancelled {
        bail!("URL download cancelled.");
    }
    if !status.success() {
        let tail = err_text
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("yt-dlp failed");
        bail!("URL download failed: {tail}");
    }
    let path = final_path.context("yt-dlp finished but did not report output file path")?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_ytdlp_progress_line() {
        let p =
            parse_ytdlp_progress_line("[download]  42.5% of  150.20MiB at    5.10MiB/s ETA 00:18")
                .expect("should parse yt-dlp percentage");
        assert!((p.percent - 0.425).abs() < 0.001);
        assert!(p.detail.contains("42.5%"));
        assert!(parse_ytdlp_progress_line("[youtube] Extracting URL").is_none());
    }
}
