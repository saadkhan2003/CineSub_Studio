mod browser_cookies;

pub use browser_cookies::{CookieBrowser, installed_cookie_browsers};

use crate::downloads::{DownloadProgress, DownloadableId};
use crate::format_eta;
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

pub const MANAGED_YTDLP_VERSION: &str = "2026.12.12";

fn js_runtimes() -> impl Iterator<Item = (&'static str, PathBuf)> {
    let home = crate::platform::home_dir();
    let path = std::env::var_os("PATH").unwrap_or_default();
    let dirs: Vec<_> = std::env::split_paths(&path)
        .chain([
            home.join(".proto/bin"),
            home.join(".local/node/bin"),
            home.join(".local/bin"),
            home.join(".deno/bin"),
            PathBuf::from("/opt/homebrew/bin"),
            PathBuf::from("/usr/local/bin"),
            PathBuf::from("/usr/bin"),
        ])
        .collect();
    ["deno", "node"]
        .into_iter()
        .flat_map(move |name| {
            let binary = if cfg!(windows) {
                format!("{name}.exe")
            } else {
                name.into()
            };
            dirs.clone()
                .into_iter()
                .map(move |dir| (name, dir.join(&binary)))
        })
        .filter(|(_, path)| path.is_file())
}

pub fn detect_js_runtime() -> Option<(&'static str, PathBuf)> {
    js_runtimes().next()
}

pub fn compatible_js_runtime() -> Option<(&'static str, PathBuf)> {
    js_runtimes().find(|(name, path)| {
        let Some(version) = executable_version(path) else {
            return false;
        };
        let token = version
            .lines()
            .next()
            .unwrap_or_default()
            .split_whitespace()
            .find(|token| numeric_version(token).is_some());
        token.and_then(numeric_version).is_some_and(|version| {
            version
                >= if *name == "deno" {
                    (2, 3, 0)
                } else {
                    (22, 0, 0)
                }
        })
    })
}

fn executable_version(path: &Path) -> Option<String> {
    let output = Command::new(path)
        .arg("--version")
        .stdin(Stdio::null())
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn numeric_version(value: &str) -> Option<(u32, u32, u32)> {
    let mut parts = value.trim_start_matches('v').split('.');
    Some((
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    ))
}

pub fn is_youtube_url(url: &str) -> bool {
    let Ok(uri) = url.trim().parse::<ureq::http::Uri>() else {
        return false;
    };
    let Some(host) = uri.host() else { return false };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    ["youtube.com", "youtu.be", "youtube-nocookie.com"]
        .iter()
        .any(|domain| {
            host == *domain
                || host
                    .strip_suffix(domain)
                    .is_some_and(|prefix| prefix.ends_with('.'))
        })
}

pub fn managed_ytdlp_path_for(version: &str) -> PathBuf {
    crate::storage::managed_bin_dir()
        .join(format!("yt-dlp-{version}"))
        .join(ytdlp_binary_name())
}

pub fn managed_ytdlp_path() -> PathBuf {
    managed_ytdlp_path_for(MANAGED_YTDLP_VERSION)
}

fn ytdlp_binary_name() -> &'static str {
    if cfg!(windows) {
        "yt-dlp.exe"
    } else {
        "yt-dlp"
    }
}

/// Returns the newest installed managed yt-dlp build, if any.
pub fn installed_managed_ytdlp() -> Option<(String, PathBuf)> {
    let entries = std::fs::read_dir(crate::storage::managed_bin_dir()).ok()?;
    let mut best: Option<((u32, u32, u32), String, PathBuf)> = None;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        let Some(version) = name.strip_prefix("yt-dlp-") else {
            continue;
        };
        let Some(parsed) = numeric_version(version) else {
            continue;
        };
        let path = entry.path().join(ytdlp_binary_name());
        if !path.is_file() {
            continue;
        }
        if best
            .as_ref()
            .is_none_or(|(current, _, _)| parsed > *current)
        {
            best = Some((parsed, version.to_string(), path));
        }
    }
    best.map(|(_, version, path)| (version, path))
}

pub fn resolve_ytdlp_bin() -> Option<PathBuf> {
    if let Some((_, managed)) = installed_managed_ytdlp() {
        return Some(managed);
    }
    let home = crate::platform::home_dir();
    let bin = ytdlp_binary_name();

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

fn ytdlp_asset_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "yt-dlp.exe"
    } else if cfg!(target_os = "macos") {
        "yt-dlp_macos"
    } else {
        "yt-dlp_linux"
    }
}

fn checksum_for_asset(sums: &str, asset: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next()?;
        (name == asset && hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .then(|| hash.to_ascii_lowercase())
    })
}

#[derive(Deserialize)]
struct LatestRelease {
    tag_name: String,
}

/// Fetches the latest official yt-dlp release metadata and its published checksum.
pub fn latest_ytdlp_release() -> Result<(String, String, String)> {
    let agent = crate::http::agent_builder()
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_global(Some(Duration::from_secs(30)))
        .build()
        .new_agent();
    let mut resp = agent
        .get("https://api.github.com/repos/yt-dlp/yt-dlp/releases/latest")
        .header("User-Agent", "Vellum/2.1")
        .header("Accept", "application/vnd.github+json")
        .call()
        .context("Could not check the latest yt-dlp release on GitHub")?;
    let body = resp
        .body_mut()
        .read_to_string()
        .context("Could not read the yt-dlp release metadata")?;
    let release: LatestRelease =
        serde_json::from_str(&body).context("GitHub returned invalid yt-dlp release metadata")?;
    let tag = release.tag_name.trim();
    let version = tag.trim_start_matches('v');
    if version.is_empty() || numeric_version(version).is_none() {
        bail!("GitHub returned an unexpected yt-dlp release tag: {tag}");
    }
    let sums_url = format!("https://github.com/yt-dlp/yt-dlp/releases/download/{tag}/SHA2-256SUMS");
    let mut sums_resp = agent
        .get(&sums_url)
        .header("User-Agent", "Vellum/2.1")
        .call()
        .with_context(|| format!("Could not fetch checksums for yt-dlp {version}"))?;
    let sums = sums_resp
        .body_mut()
        .read_to_string()
        .with_context(|| format!("Could not read checksums for yt-dlp {version}"))?;
    let asset = ytdlp_asset_name();
    let sha256 = checksum_for_asset(&sums, asset)
        .with_context(|| format!("yt-dlp {version} does not publish a checksum for {asset}"))?;
    let url = format!("https://github.com/yt-dlp/yt-dlp/releases/download/{tag}/{asset}");
    Ok((version.to_string(), url, sha256))
}

/// Downloads and installs the latest official yt-dlp build after verifying its published checksum.
pub fn download_latest_ytdlp_with_progress<F>(
    cancel: Option<&AtomicBool>,
    mut on_progress: F,
) -> Result<PathBuf>
where
    F: FnMut(DownloadProgress),
{
    on_progress(DownloadProgress {
        id: DownloadableId::YtDlp,
        label: DownloadableId::YtDlp.title().to_string(),
        downloaded_bytes: 0,
        total_bytes: 0,
        percent: 0.01,
        speed_mbps: 0.0,
        eta_s: 0.0,
        status_text: "Checking latest yt-dlp release...".to_string(),
    });
    let (version, url, sha256) = latest_ytdlp_release()?;
    let dest = managed_ytdlp_path_for(&version);
    crate::downloads::download_verified_ytdlp(&url, &sha256, &dest, cancel, on_progress)
}

fn friendly_import_failure(tail: &str, youtube: bool, browser: Option<CookieBrowser>) -> String {
    let low = tail.to_ascii_lowercase();
    if low.contains("ffmpeg") || low.contains("ffprobe") {
        return format!(
            "Import failed because FFmpeg or FFprobe is unavailable. Check Downloads & Setup. yt-dlp said: {tail}"
        );
    }
    if let Some(browser) = browser
        && (low.contains("cookie database")
            || low.contains("cookies database")
            || low.contains("cookie file")
            || low.contains("cookies.binarycookies")
            || low.contains("failed to decrypt"))
    {
        let browser = browser.label();
        return format!(
            "Could not read {browser} cookies. Open {browser} and sign in to YouTube, then close the browser and retry. You can also choose another browser or turn cookies off. yt-dlp said: {tail}"
        );
    }
    if youtube
        && (low.contains("sign in") || low.contains("not a bot") || low.contains("confirm you"))
    {
        return if let Some(browser) = browser {
            let browser = browser.label();
            format!(
                "YouTube rejected the {browser} session for this link. Check that you are signed in to YouTube in {browser}, choose another browser, or try another link. yt-dlp said: {tail}"
            )
        } else {
            format!(
                "YouTube requested sign-in or verification. Choose a browser under YouTube cookies if you are signed in there, try another public link, or update yt-dlp. yt-dlp said: {tail}"
            )
        };
    }
    if low.contains("unsupported url") {
        return format!("This site or URL is not supported by yt-dlp. yt-dlp said: {tail}");
    }
    if low.contains("http error 429") || low.contains("too many requests") {
        return format!(
            "The site rate-limited this download. Wait a few minutes and retry. yt-dlp said: {tail}"
        );
    }
    if low.contains("http error 403") || low.contains("403: forbidden") || low.contains("forbidden")
    {
        return format!(
            "The site refused access to this download. The link may be private, age-restricted, region-blocked, or expired. yt-dlp said: {tail}"
        );
    }
    if low.contains("unable to extract")
        || low.contains("failed to parse")
        || low.contains("player response")
        || low.contains("challenge")
        || low.contains("requested format is not available")
        || low.contains("no video formats found")
    {
        let hint = if youtube {
            " YouTube may have changed or the downloader may be outdated. Click Update verified yt-dlp and retry, and make sure Node.js 22+ or Deno 2.3+ is installed."
        } else {
            " The downloader may be outdated or the link may have changed. Click Update verified yt-dlp and retry."
        };
        return format!("{hint} yt-dlp said: {tail}");
    }
    format!("Import failed: {tail}")
}

/// Parses a `yt-dlp --newline` progress line (e.g. `[download]  42.3% of  150.2MiB at 4.82MiB/s ETA 00:18`).
pub fn parse_ytdlp_progress_line(line: &str) -> Option<UrlDownloadProgress> {
    if !line.contains("[download]") || !line.contains('%') {
        return None;
    }
    let re = Regex::new(r"(\d+(?:\.\d+)?)%").ok()?;
    let caps = re.captures(line)?;
    let pct = caps.get(1)?.as_str().parse::<f32>().ok()?;
    let detail = line.trim_start_matches("[download]").trim();
    let detail = format_ytdlp_eta(detail).unwrap_or_else(|| detail.to_owned());
    Some(UrlDownloadProgress {
        percent: (pct / 100.0).clamp(0.0, 1.0),
        detail,
    })
}

fn format_ytdlp_eta(detail: &str) -> Option<String> {
    let (before, tail) = detail.rsplit_once(" ETA ")?;
    let tail = tail.trim_start();
    let end = tail.find(char::is_whitespace).unwrap_or(tail.len());
    let mut parts = tail[..end].split(':').rev();
    let seconds = parts.next()?.parse::<u64>().ok()?;
    let minutes = parts.next()?.parse::<u64>().ok()?;
    let hours = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    if seconds >= 60 || minutes >= 60 || parts.next().is_some() {
        return None;
    }
    let total_seconds = hours
        .checked_mul(3600)?
        .checked_add(minutes * 60 + seconds)?;
    let eta = format_eta(total_seconds as f64);
    Some(format!("{before} ETA {eta}{}", &tail[end..]))
}

/// Downloads a video or audio file, with optional Firefox cookies for YouTube.
pub fn download_media_from_url_with_progress<F>(
    url: &str,
    output_dir: &Path,
    quality: UrlQuality,
    use_firefox_cookies: bool,
    cancel: Option<&AtomicBool>,
    on_progress: F,
) -> Result<PathBuf>
where
    F: FnMut(UrlDownloadProgress),
{
    download_media_from_url_with_cookie_browser(
        url,
        output_dir,
        quality,
        use_firefox_cookies.then_some(CookieBrowser::Firefox),
        cancel,
        on_progress,
    )
}

fn add_browser_cookie_option(
    cmd: &mut Command,
    youtube: bool,
    selected: Option<CookieBrowser>,
) -> Option<CookieBrowser> {
    cmd.arg("--no-cookies");
    if let Some(browser) = selected.filter(|_| youtube) {
        cmd.arg("--cookies-from-browser")
            .arg(browser.ytdlp_argument());
        Some(browser)
    } else {
        cmd.arg("--no-cookies-from-browser");
        None
    }
}

/// Downloads a media URL, using the selected browser's session for YouTube only.
pub fn download_media_from_url_with_cookie_browser<F>(
    url: &str,
    output_dir: &Path,
    quality: UrlQuality,
    selected_browser: Option<CookieBrowser>,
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
        "yt-dlp not found on PATH. Install it (use “Install yt-dlp” in Projects or install it on PATH).",
    )?;
    let youtube = is_youtube_url(trimmed);
    let js_runtime = if youtube {
        let min_version = numeric_version(MANAGED_YTDLP_VERSION).expect("valid release version");
        if executable_version(&ytdlp)
            .as_deref()
            .and_then(numeric_version)
            .is_none_or(|version| version < min_version)
        {
            bail!(
                "YouTube needs yt-dlp {MANAGED_YTDLP_VERSION} or newer. Install the verified build from Projects."
            );
        }
        Some(compatible_js_runtime().context(
            "Install Node.js 22+ or Deno 2.3+ to import YouTube links. Direct media URLs do not need a JavaScript runtime.",
        )?)
    } else {
        None
    };
    std::fs::create_dir_all(output_dir)
        .with_context(|| format!("Failed to create download folder {}", output_dir.display()))?;

    let mut cmd = Command::new(&ytdlp);
    cmd.args([
        "--ignore-config",
        "--no-plugin-dirs",
        "--no-js-runtimes",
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

    if let Some((rt_name, rt_path)) = js_runtime {
        cmd.args([
            "--js-runtimes",
            &format!("{rt_name}:{}", rt_path.display()),
            "--remote-components",
            "ejs:github",
        ]);
    }
    let cookie_browser = add_browser_cookie_option(&mut cmd, youtube, selected_browser);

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
            .find(|line| !line.trim().is_empty())
            .map(str::trim)
            .unwrap_or("yt-dlp failed");
        bail!("{}", friendly_import_failure(tail, youtube, cookie_browser));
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
    fn detects_youtube_hosts_but_not_lookalikes() {
        for url in [
            "https://www.youtube.com/watch?v=abc",
            "https://youtu.be/abc",
            "https://music.youtube.com/watch?v=abc",
            "https://WWW.YOUTUBE-NOCOOKIE.COM/embed/abc",
            "https://youtube.com./watch?v=abc",
        ] {
            assert!(is_youtube_url(url), "{url} should be treated as YouTube");
        }
        for url in [
            "https://youtube.com.example/watch?v=abc",
            "https://notyoutube.com/watch?v=abc",
            "https://example.com/youtube.com/watch?v=abc",
            "http://127.0.0.1:8080/media.mp4",
            "not a url",
        ] {
            assert!(
                !is_youtube_url(url),
                "{url} should not be treated as YouTube"
            );
        }
    }

    #[test]
    fn parses_release_and_runtime_versions() {
        assert_eq!(numeric_version("2026.12.12"), Some((2026, 12, 12)));
        assert_eq!(numeric_version("v22.4.1"), Some((22, 4, 1)));
        assert_eq!(numeric_version("2.3.0"), Some((2, 3, 0)));
        assert_eq!(numeric_version("nightly"), None);
        assert_eq!(numeric_version("2.3"), None);
    }

    #[test]
    fn parses_published_ytdlp_checksum_for_current_platform() {
        let sums = "aaaa  yt-dlp\n4ecf269cf8d492df9a1e5c8b52658a2b531bb18cb7739045229707fa3d8c76b6  yt-dlp.exe\n57fb976d662123be366065e364f0f4a8924007c2988c7b1ca3b309201333cc7a  yt-dlp_linux\n";
        assert_eq!(
            checksum_for_asset(sums, "yt-dlp_linux").as_deref(),
            Some("57fb976d662123be366065e364f0f4a8924007c2988c7b1ca3b309201333cc7a")
        );
        assert_eq!(checksum_for_asset(sums, "missing"), None);
        assert_eq!(
            checksum_for_asset("not-a-hash  yt-dlp_linux\n", "yt-dlp_linux"),
            None
        );
    }

    #[test]
    fn explains_common_stale_downloader_failures() {
        let challenge = friendly_import_failure(
            "ERROR: [youtube] abc: Unable to extract player response",
            true,
            None,
        );
        assert!(challenge.contains("YouTube may have changed"));
        assert!(challenge.contains("Update verified yt-dlp"));
        assert!(challenge.contains("Unable to extract player response"));
        let bot = friendly_import_failure(
            "ERROR: [youtube] abc: Sign in to confirm you're not a bot",
            true,
            None,
        );
        assert!(bot.contains("Choose a browser under YouTube cookies"));
        assert!(bot.contains("Sign in to confirm"));
        let locked = friendly_import_failure(
            "ERROR: Could not copy Chrome cookie database",
            true,
            Some(CookieBrowser::Edge),
        );
        assert!(locked.contains("Could not read Microsoft Edge cookies"));
        let rejected = friendly_import_failure(
            "ERROR: Sign in to confirm your account",
            true,
            Some(CookieBrowser::Brave),
        );
        assert!(rejected.contains("YouTube rejected the Brave session"));
        assert!(
            friendly_import_failure("ERROR: Unsupported URL: https://example.com", false, None)
                .contains("not supported")
        );
        assert!(
            friendly_import_failure("ERROR: HTTP Error 429: Too Many Requests", false, None)
                .contains("rate-limited")
        );
    }

    #[test]
    fn only_youtube_uses_the_explicit_browser_selection() {
        for (youtube, selected, expected) in [
            (true, None, None),
            (false, Some(CookieBrowser::Brave), None),
            (
                true,
                Some(CookieBrowser::Firefox),
                Some(CookieBrowser::Firefox),
            ),
            (
                true,
                Some(CookieBrowser::Vivaldi),
                Some(CookieBrowser::Vivaldi),
            ),
        ] {
            let mut cmd = Command::new("yt-dlp");
            assert_eq!(
                add_browser_cookie_option(&mut cmd, youtube, selected),
                expected
            );
            let args: Vec<_> = cmd.get_args().collect();
            assert_eq!(args.first().unwrap().to_str(), Some("--no-cookies"));
            if let Some(browser) = expected {
                assert_eq!(args[1], "--cookies-from-browser");
                assert_eq!(
                    args[2].to_string_lossy().split(':').next(),
                    Some(browser.id())
                );
            } else {
                assert_eq!(args, ["--no-cookies", "--no-cookies-from-browser"]);
            }
        }
    }

    #[test]
    fn test_parse_ytdlp_progress_line() {
        let p =
            parse_ytdlp_progress_line("[download]  42.5% of  150.20MiB at    5.10MiB/s ETA 00:18")
                .expect("should parse yt-dlp percentage");
        assert!((p.percent - 0.425).abs() < 0.001);
        assert!(p.detail.contains("42.5%"));
        assert!(p.detail.ends_with("ETA 18s"));

        let fragments =
            parse_ytdlp_progress_line("[download] 42.5% at 5.10MiB/s ETA 01:12:09 (frag 5/12)")
                .unwrap();
        assert!(fragments.detail.ends_with("ETA 1h 12m 9s (frag 5/12)"));

        let unknown =
            parse_ytdlp_progress_line("[download] 42.5% at 5.10MiB/s ETA Unknown").unwrap();
        assert!(unknown.detail.ends_with("ETA Unknown"));
        assert!(parse_ytdlp_progress_line("[youtube] Extracting URL").is_none());
    }
}
