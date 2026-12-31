use anyhow::{Context, Result, bail};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;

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
            Self::Best1080p => "Video with audio · 1080p",
            Self::Hd720p => "Video with audio · 720p",
            Self::AudioOnly => "Audio only",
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
        "--no-simulate",
        "--socket-timeout",
        "20",
        "--write-description",
        "--print",
        "after_move:VELLUM_FILE:%(filepath)s",
    ]);

    let ffmpeg = crate::downloads::resolve_ffmpeg_bin();
    if ffmpeg.is_file() {
        cmd.arg("--ffmpeg-location").arg(ffmpeg);
    }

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
            cmd.args(["-f", "bestaudio/best", "-x", "--audio-format", "m4a"]);
        }
    }

    let out_tmpl = output_dir.join("%(title).110B [%(id)s].%(ext)s");
    cmd.arg("-o")
        .arg(&out_tmpl)
        .arg("--")
        .arg(trimmed)
        .stdin(Stdio::null())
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

    let (sender, lines) = mpsc::sync_channel(64);
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if sender.send(line).is_err() {
                break;
            }
        }
    });
    let mut final_path = None;
    let mut stdout_closed = false;
    let status = loop {
        if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            let _ = child.kill();
            let _ = child.wait();
            bail!("URL download cancelled.");
        }
        if stdout_closed {
            if let Some(status) = child.try_wait().context("Failed to wait on yt-dlp")? {
                break status;
            }
            std::thread::sleep(Duration::from_millis(100));
            continue;
        }
        let line = match lines.recv_timeout(Duration::from_millis(100)) {
            Ok(line) => line,
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                stdout_closed = true;
                continue;
            }
        };
        if let Some(file) = line.strip_prefix("VELLUM_FILE:") {
            final_path = Some(PathBuf::from(file.trim_end()));
        } else if let Some(progress) = parse_ytdlp_progress_line(&line) {
            on_progress(progress);
        } else if line.contains("[Merger]") || line.contains("[ExtractAudio]") {
            on_progress(UrlDownloadProgress {
                percent: 0.96,
                detail: if quality == UrlQuality::AudioOnly {
                    "Preparing audio…".into()
                } else {
                    "Merging video and audio…".into()
                },
            });
        }
    };
    let err_text = stderr_handle.join().unwrap_or_default();
    if !status.success() {
        let tail = err_text
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("yt-dlp failed");
        let hint = if tail.contains("ffmpeg") || tail.contains("ffprobe") {
            " Check FFmpeg and FFprobe in Downloads & Setup."
        } else if tail.contains("Sign in") || tail.contains("sign in") {
            " Open the link in your browser to check whether you have access."
        } else if tail.contains("format") || tail.contains("challenge") {
            " Check your yt-dlp and JavaScript runtime versions, then retry."
        } else {
            ""
        };
        bail!("Import failed: {tail}{hint}");
    }
    let path = final_path.filter(|path| path.is_file()).context(
        "yt-dlp finished but did not report an existing output file. Update yt-dlp and retry.",
    )?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires local FFmpeg and yt-dlp"]
    fn imports_audio_and_video_from_local_media_url() {
        use std::io::{Read, Write};
        use std::net::TcpListener;

        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("synthetic.mp4");
        let output = Command::new(crate::downloads::resolve_ffmpeg_bin())
            .args([
                "-nostdin",
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "color=s=64x64:d=1",
                "-f",
                "lavfi",
                "-i",
                "anullsrc=r=48000:cl=stereo",
                "-shortest",
                "-c:v",
                "mpeg4",
                "-c:a",
                "aac",
            ])
            .arg(&source)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let bytes = std::fs::read(&source).unwrap();

        let extracted = crate::audio::extract_project_audio(&source, &dir.path().join("extracted"))
            .expect("extract audio from local video");
        assert!(std::fs::read(extracted).unwrap().starts_with(b"fLaC"));

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let url = format!("http://{address}/synthetic.mp4");
        let server = std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                let mut head = Vec::new();
                for byte in BufReader::new(&mut stream).bytes().map_while(Result::ok) {
                    head.push(byte);
                    if head.ends_with(b"\r\n\r\n") || head.len() >= 8192 {
                        break;
                    }
                }
                if head.is_empty() {
                    break;
                }
                let response = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: video/mp4\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    bytes.len()
                );
                if response.is_ok() && head.starts_with(b"GET ") {
                    let _ = stream.write_all(&bytes);
                }
            }
        });
        for (quality, extension) in [
            (UrlQuality::Best1080p, "mp4"),
            (UrlQuality::AudioOnly, "m4a"),
        ] {
            let mut updates = Vec::new();
            let result = download_media_from_url_with_progress(
                &url,
                &dir.path().join(extension),
                quality,
                false,
                None,
                |update| updates.push(update),
            )
            .unwrap();
            assert_eq!(
                result.extension().and_then(|ext| ext.to_str()),
                Some(extension)
            );
            assert!(updates.len() > 1);
        }
        drop(std::net::TcpStream::connect(address).unwrap());
        server.join().unwrap();
        assert!(source.is_file());
    }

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
