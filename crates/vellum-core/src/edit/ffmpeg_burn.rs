use super::overlays::{
    LogoOverlayConfig, VideoBlurMask, build_blur_masks_filtergraph, decode_image_rgba,
    is_audio_only_path, probe_video_dimensions,
};
use crate::subtitle::{
    AssStyleConfig, BurnTrackMode, TranscriptSegment, parse_any_subtitle, parse_srt,
    write_ass_for_track, write_ass_styled,
};
use anyhow::{Context, Result, bail};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

#[derive(Clone, Copy)]
struct LogoTimeline {
    duration: f64,
    clip_start: f64,
    sample_at: Option<f64>,
}

impl LogoTimeline {
    fn fade_filter(self, logo: &LogoOverlayConfig) -> String {
        if self.sample_at.is_some() {
            return String::new();
        }
        let start = logo.start_sec.unwrap_or(0.0).max(0.0);
        let end = logo.end_sec.unwrap_or(self.duration.max(start + 0.1));
        let fade_out = f64::from(logo.fade_out_ms) / 1000.0;
        let lead = if fade_out > 0.0 && end > start {
            (fade_out - end).max(0.0)
        } else {
            0.0
        };
        let shift = self.clip_start + lead;
        let mut filters = String::new();
        if logo.fade_in_ms > 0 || (fade_out > 0.0 && end > start) {
            if shift > 0.0 {
                filters.push_str(&format!(",setpts=PTS+{shift:.6}/TB"));
            }
            if logo.fade_in_ms > 0 {
                let start = start + lead;
                let duration = f64::from(logo.fade_in_ms) / 1000.0;
                filters.push_str(&format!(",fade=t=in:st={start:.6}:d={duration:.6}:alpha=1"));
            }
            if fade_out > 0.0 && end > start {
                let start = (end + lead - fade_out).max(0.0);
                filters.push_str(&format!(
                    ",fade=t=out:st={start:.6}:d={fade_out:.6}:alpha=1"
                ));
            }
            if shift > 0.0 {
                filters.push_str(&format!(",setpts=PTS-{shift:.6}/TB"));
            }
        }
        filters
    }

    fn enable_filter(self, logo: &LogoOverlayConfig) -> String {
        if self.sample_at.is_some() {
            return String::new();
        }
        let start = logo.start_sec.unwrap_or(0.0).max(0.0) - self.clip_start;
        match logo.end_sec {
            Some(end) => format!(
                ":enable='between(t,{start:.6},{:.6})'",
                end - self.clip_start
            ),
            None if start > 0.0 => format!(":enable='gte(t,{start:.6})'"),
            None => String::new(),
        }
    }
}

fn rotation_filter(rad: f32) -> String {
    if rad == 0.0 {
        String::new()
    } else {
        format!(",rotate={rad:.8}:c=none:ow=ceil(rotw({rad:.8})):oh=ceil(roth({rad:.8}))")
    }
}

/// Keep odd-pixel coordinates with the normal YUV 4:2:0 compositor. Pad the
/// small RGBA overlay by a transparent pixel instead of converting every video
/// frame to 4:4:4 to work around chroma-aligned overlay origins.
fn overlay_placement(rect: (i32, i32, u32, u32), rad: f32) -> (String, String) {
    let (x, y, w, h) = rect;
    if rad == 0.0 && x % 2 == 0 && y % 2 == 0 {
        return (String::new(), format!("x={x}:y={y}"));
    }
    let left = format!("{x}-floor((iw-{w})/2)");
    let top = format!("{y}-floor((ih-{h})/2)");
    let pad =
        format!(",format=rgba,pad=iw+1:ih+1:x='mod({left},2)':y='mod({top},2)':color=black@0");
    let position = format!("x='{x}-floor((w-1-{w})/2)':y='{y}-floor((h-1-{h})/2)'");
    (pad, position)
}

fn backing_plate_source(
    logo: &LogoOverlayConfig,
    size: (u32, u32),
    opacity: f32,
    transform: &str,
    fade_filter: &str,
) -> String {
    let (w, h) = size;
    let (r, g, b) = logo.backing_rgb_or_fallback();
    let radius = logo.backing_radius_px(w, h);
    let mut source = format!("color=c=0x{r:02X}{g:02X}{b:02X}:s={w}x{h}:r=25:d=0.04,format=rgba");
    if radius > 0.0 {
        let expr = format!(
            "{:.6}*clip({radius}-hypot(max(0,max({radius}-X-0.5,X+0.5-(W-{radius}))),max(0,max({radius}-Y-0.5,Y+0.5-(H-{radius}))))+0.5,0,1)",
            255.0 * opacity,
        );
        source.push_str(&format!(",geq=r={r}:g={g}:b={b}:a='{expr}',format=rgba"));
    } else if opacity < 1.0 {
        source.push_str(&format!(",colorchannelmixer=aa={opacity:.6}"));
    }
    source.push_str(transform);
    // Draw and rotate once. Framesync reuses the last frame for static plates.
    if !fade_filter.is_empty() {
        source.push_str(",loop=-1:size=1:start=0");
        source.push_str(fade_filter);
    }
    source
}

/// Composites the plate and transparent logo in layer order for both export paths.
fn append_logo_filters<'a>(
    fc: &mut Vec<String>,
    mut video: String,
    layers: impl Iterator<Item = (&'a LogoOverlayConfig, f32, usize)>,
    frame: (u32, u32),
    timeline: LogoTimeline,
) -> String {
    for (layer, (logo, aspect, input)) in layers.enumerate() {
        let mul = timeline
            .sample_at
            .map_or(1.0, |t| logo.fade_multiplier_at(t, timeline.duration));
        if mul <= 0.0 {
            fc.push(format!("[{input}:v]nullsink"));
            continue;
        }
        let fade = timeline.fade_filter(logo);
        let enable = timeline.enable_filter(logo);
        let shortest = if fade.is_empty() { "" } else { ":shortest=1" };
        if let Some(rect) = logo.resolve_backing_rect(frame.0, frame.1, aspect)
            && logo.backing_opacity() > 0.0
        {
            let rotation = logo.backing_rotation_radians();
            let (pad, position) = overlay_placement(rect, rotation);
            let transform = rotation_filter(rotation) + &pad;
            let source = backing_plate_source(
                logo,
                (rect.2, rect.3),
                logo.backing_opacity() * mul,
                &transform,
                &fade,
            );
            fc.push(format!("{source}[plate{layer}]"));
            fc.push(format!(
                "{video}[plate{layer}]overlay={position}{shortest}{enable}[vplate{layer}]"
            ));
            video = format!("[vplate{layer}]");
        }

        let rect = logo.resolve_rect(frame.0, frame.1, aspect);
        let (w, h) = (rect.2, rect.3);
        let alpha = logo.base_opacity() * mul;
        let rotation = logo.rotation_radians();
        let (pad, position) = overlay_placement(rect, rotation);
        let transform = rotation_filter(rotation) + &pad;
        let repeat = if fade.is_empty() {
            ""
        } else {
            ",settb=1/25,setpts=0,loop=-1:size=1:start=0,setpts=N"
        };
        let first = if fade.is_empty() {
            ""
        } else {
            "trim=end_frame=1,"
        };
        fc.push(format!(
            "[{input}:v]{first}format=rgba,scale={w}:{h},colorchannelmixer=aa={alpha:.6}{transform}{repeat}{fade}[logo{layer}]"
        ));
        fc.push(format!(
            "{video}[logo{layer}]overlay={position}{shortest}{enable}[vlogo{layer}]"
        ));
        video = format!("[vlogo{layer}]");
    }
    video
}

// ─── FFmpeg Shot-Change Detection, Waveform, Remux, Extract & Burn-In ────────

/// Detects video scene cuts (`shot changes`) in milliseconds via FFmpeg `select='gt(scene,th)'`.
pub fn detect_shot_changes(video_path: &Path, threshold: f32) -> Result<Vec<i64>> {
    if !video_path.exists() || is_audio_only_path(video_path) {
        bail!("Load a video file to detect shot changes.");
    }
    let th = threshold.clamp(0.15, 0.70);
    let out = Command::new(crate::downloads::resolve_ffmpeg_bin())
        .args(["-hide_banner", "-threads", "2", "-i"])
        .arg(video_path)
        .args([
            "-vf",
            &format!("select='gt(scene,{th:.2})',showinfo"),
            "-f",
            "null",
            "-",
        ])
        .output()
        .context("Failed to run ffmpeg shot-change detection")?;

    let stderr = String::from_utf8_lossy(&out.stderr);
    let re = Regex::new(r"pts_time:([0-9]+\.?[0-9]*)").unwrap();
    let mut shots = Vec::new();
    for caps in re.captures_iter(&stderr) {
        if let Ok(sec) = caps[1].parse::<f64>() {
            let ms = (sec * 1000.0).round() as i64;
            if shots.last().is_none_or(|&prev| ms - prev > 250) {
                shots.push(ms);
            }
        }
    }
    Ok(shots)
}

/// Subtitle Edit pro feature: snaps cue In/Out boundaries within `max_snap_ms`
/// cleanly onto detected video shot changes (respecting 40ms pre-cut margin on Out).
pub fn snap_to_shot_changes(
    segments: &mut [TranscriptSegment],
    shots_ms: &[i64],
    max_snap_ms: i64,
) -> usize {
    if shots_ms.is_empty() {
        return 0;
    }
    let mut snapped = 0usize;
    let len = segments.len();
    for i in 0..len {
        let next_start = segments.get(i + 1).map(|n| n.start_ms);
        let seg = &mut segments[i];
        if let Some(&cut) = shots_ms
            .iter()
            .min_by_key(|&&c| (c - seg.start_ms).abs())
            .filter(|&&c| (c - seg.start_ms).abs() <= max_snap_ms)
        {
            if cut < seg.end_ms - 300 {
                seg.start_ms = cut.max(0);
                snapped += 1;
            }
        }
        if let Some(&cut) = shots_ms
            .iter()
            .min_by_key(|&&c| (c - seg.end_ms).abs())
            .filter(|&&c| (c - seg.end_ms).abs() <= max_snap_ms)
        {
            let target = (cut - 40).max(seg.start_ms + 300);
            let clamped = next_start
                .map(|ns| target.min((ns - 40).max(seg.start_ms + 300)))
                .unwrap_or(target);
            if clamped != seg.end_ms {
                seg.end_ms = clamped;
                snapped += 1;
            }
        }
    }
    snapped
}

/// Instant lossless MKV remux embedding the styled `.ass` track as a soft subtitle stream (0 re-encode!).
pub fn remux_soft_subtitles_mkv(
    media_path: &Path,
    segments: &[TranscriptSegment],
    bilingual: bool,
    max_wrap_chars: usize,
    style: &AssStyleConfig,
) -> Result<PathBuf> {
    let track = if bilingual {
        BurnTrackMode::Bilingual
    } else {
        BurnTrackMode::OriginalOnly
    };
    remux_soft_subtitles_with_track(
        media_path,
        segments,
        track,
        None,
        true,
        max_wrap_chars,
        style,
    )
}

/// Instant lossless MKV remux supporting Original, Translated Only, Bilingual, or an External `.srt`/`.ass` file.
#[allow(clippy::too_many_arguments)]
pub fn remux_soft_subtitles_with_track(
    media_path: &Path,
    segments: &[TranscriptSegment],
    track: BurnTrackMode,
    external_sub_path: Option<&Path>,
    apply_style_to_external: bool,
    max_wrap_chars: usize,
    style: &AssStyleConfig,
) -> Result<PathBuf> {
    remux_soft_subtitles_to_path(
        media_path,
        &default_soft_sub_mkv_path(media_path, track),
        segments,
        track,
        external_sub_path,
        apply_style_to_external,
        max_wrap_chars,
        style,
    )
}

pub fn default_soft_sub_mkv_path(media_path: &Path, track: BurnTrackMode) -> PathBuf {
    let suffix = match track {
        BurnTrackMode::OriginalOnly => "softsub",
        BurnTrackMode::TranslatedOnly => "translated_softsub",
        BurnTrackMode::Bilingual => "bilingual_softsub",
        BurnTrackMode::ExternalFile => "ext_softsub",
    };
    default_video_output_path(media_path, suffix, "mkv")
}

fn default_video_output_path(media_path: &Path, suffix: &str, extension: &str) -> PathBuf {
    let mut name = media_path
        .file_stem()
        .unwrap_or_else(|| "episode".as_ref())
        .to_os_string();
    name.push(format!("_{suffix}.{extension}"));
    media_path.with_file_name(name)
}

#[allow(clippy::too_many_arguments)]
pub fn remux_soft_subtitles_to_path(
    media_path: &Path,
    out_mkv: &Path,
    segments: &[TranscriptSegment],
    track: BurnTrackMode,
    external_sub_path: Option<&Path>,
    apply_style_to_external: bool,
    max_wrap_chars: usize,
    style: &AssStyleConfig,
) -> Result<PathBuf> {
    if !media_path.exists() {
        bail!("Media file not found: {}", media_path.display());
    }
    let tmp_ass_guard = crate::storage::scratch_file("mux", "ass");
    let tmp_ass = tmp_ass_guard.path().to_path_buf();
    let (sub_file, remove_tmp) = prepare_burn_ass_file(
        segments,
        track,
        external_sub_path,
        apply_style_to_external,
        max_wrap_chars,
        style,
        &tmp_ass,
    )?;

    let status = Command::new(crate::downloads::resolve_ffmpeg_bin())
        .args(["-hide_banner", "-loglevel", "error", "-y", "-i"])
        .arg(media_path)
        .arg("-i")
        .arg(&sub_file)
        .args([
            "-map",
            "0:v?",
            "-map",
            "0:a?",
            "-map",
            "1:0",
            "-c",
            "copy",
            "-metadata:s:s:0",
            "language=und",
            "-disposition:s:0",
            "default",
        ])
        .arg(out_mkv)
        .status()
        .context("Failed to remux soft subtitles into MKV")?;

    if remove_tmp {
        let _ = std::fs::remove_file(&tmp_ass);
    }
    if !status.success() {
        bail!("FFmpeg soft-sub MKV remux failed");
    }
    Ok(out_mkv.to_path_buf())
}

/// Embeds one selectable text subtitle track while copying the video and audio streams.
pub fn remux_soft_subtitles_mp4(
    media_path: &Path,
    out_mp4: &Path,
    subtitles: &[TranscriptSegment],
    max_wrap_chars: usize,
    language: Option<&str>,
    cancel: &AtomicBool,
) -> Result<()> {
    let cues: Vec<_> = subtitles
        .iter()
        .filter(|cue| !cue.text.trim().is_empty())
        .cloned()
        .collect();
    if cues.is_empty() {
        bail!("The selected track has no subtitle text to export.");
    }
    let temp = crate::storage::scratch_file("mp4mux", "srt");
    crate::subtitle::write_srt(&cues, temp.path(), max_wrap_chars)?;

    let mut command = Command::new(crate::downloads::resolve_ffmpeg_bin());
    command
        .args(["-hide_banner", "-loglevel", "error", "-nostdin", "-y", "-i"])
        .arg(media_path)
        .arg("-i")
        .arg(temp.path())
        .args([
            "-map",
            "0:v?",
            "-map",
            "0:a?",
            "-map",
            "1:0",
            "-c:v",
            "copy",
            "-c:a",
            "copy",
            "-c:s",
            "mov_text",
            "-movflags",
            "+faststart",
            "-disposition:s:0",
            "default",
        ]);
    if let Some(language) = language {
        let iso3 = match language {
            "en" => "eng",
            "es" => "spa",
            "fr" => "fra",
            "de" => "deu",
            "ar" => "ara",
            "ur" => "urd",
            "hi" => "hin",
            "tr" => "tur",
            "ja" => "jpn",
            "ko" => "kor",
            "zh" => "zho",
            _ => "und",
        };
        command.args(["-metadata:s:s:0", &format!("language={iso3}")]);
    }
    if cancel.load(Ordering::Relaxed) {
        bail!("Video export cancelled");
    }
    let mut worker = command
        .arg(out_mp4)
        .spawn()
        .context("Could not start FFmpeg")?;
    loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = worker.kill();
            let _ = worker.wait();
            bail!("Video export cancelled");
        }
        if let Some(status) = worker.try_wait()? {
            anyhow::ensure!(
                status.success(),
                "Soft-Sub MP4 export failed. Check that the source codecs are MP4-compatible."
            );
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

fn prepare_burn_ass_file(
    segments: &[TranscriptSegment],
    track: BurnTrackMode,
    external_sub_path: Option<&Path>,
    apply_style_to_external: bool,
    max_wrap_chars: usize,
    style: &AssStyleConfig,
    tmp_ass: &Path,
) -> Result<(PathBuf, bool)> {
    if track == BurnTrackMode::ExternalFile {
        let ext = external_sub_path
            .filter(|p| !p.as_os_str().is_empty())
            .ok_or_else(|| {
                anyhow::anyhow!("Choose an external .srt / .ass / .vtt subtitle file first")
            })?;
        if !ext.exists() {
            bail!("External subtitle file not found: {}", ext.display());
        }
        let is_ass = ext
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| matches!(e.to_ascii_lowercase().as_str(), "ass" | "ssa"))
            .unwrap_or(false);
        if is_ass && !apply_style_to_external {
            return Ok((ext.to_path_buf(), false));
        }
        let parsed = parse_any_subtitle(ext)?;
        if parsed.is_empty() {
            bail!("No subtitle cues found in {}", ext.display());
        }
        write_ass_for_track(
            &parsed,
            tmp_ass,
            BurnTrackMode::OriginalOnly,
            max_wrap_chars,
            style,
        )?;
        return Ok((tmp_ass.to_path_buf(), true));
    }

    if segments.is_empty() {
        bail!(
            "No subtitles loaded — transcribe, open a subtitle file, or select External .SRT/.ASS mode"
        );
    }
    write_ass_for_track(segments, tmp_ass, track, max_wrap_chars, style)?;
    Ok((tmp_ass.to_path_buf(), true))
}

/// Extracts embedded subtitle track `0:s:0` from any `.mkv` or `.mp4` container directly into Studio!
pub fn extract_embedded_subtitles(media_path: &Path) -> Result<Vec<TranscriptSegment>> {
    if !media_path.exists() {
        bail!("Media file not found: {}", media_path.display());
    }
    let tmp_srt_guard = crate::storage::scratch_file("ext", "srt");
    let tmp_srt = tmp_srt_guard.path();
    let status = Command::new(crate::downloads::resolve_ffmpeg_bin())
        .args(["-hide_banner", "-loglevel", "error", "-y", "-i"])
        .arg(media_path)
        .args(["-map", "0:s:0", "-c:s", "srt"])
        .arg(tmp_srt)
        .status()
        .context("Failed to run ffmpeg for embedded subtitle extraction")?;

    if !status.success() || !tmp_srt.exists() {
        bail!("No embedded text subtitle track found in this video.");
    }
    parse_srt(tmp_srt)
}

/// Fast lightweight audio waveform envelope (0.0..=1.0 per bar) extracted via FFmpeg
/// at 2 kHz mono s16le for crisp native GPU waveform display in Studio.
pub fn extract_waveform_peaks(media_path: &Path, num_bars: usize) -> Result<(Vec<f32>, f64)> {
    if !media_path.exists() {
        bail!("Media file not found: {}", media_path.display());
    }
    let out = Command::new(crate::downloads::resolve_ffmpeg_bin())
        .args(["-hide_banner", "-loglevel", "error", "-threads", "2", "-i"])
        .arg(media_path)
        .args(["-vn", "-ac", "1", "-ar", "2000", "-f", "s16le", "-"])
        .output()
        .context("Failed to run ffmpeg for waveform extraction")?;

    if !out.status.success() || out.stdout.len() < 4 {
        bail!("FFmpeg could not decode audio waveform");
    }

    let n_samples = out.stdout.len() / 2;
    let duration_s = n_samples as f64 / 2000.0;
    let bars = num_bars.clamp(64, 32768);
    let step = (n_samples / bars).max(1);

    let mut peaks = Vec::with_capacity(bars);
    let mut global_max = 1e-5f32;

    for b in 0..bars {
        let start = b * step;
        let end = ((b + 1) * step).min(n_samples);
        let mut sum_sq = 0.0f64;
        let mut max_abs = 0.0f32;
        let mut cnt = 0usize;
        for idx in start..end {
            let lo = out.stdout[idx * 2];
            let hi = out.stdout[idx * 2 + 1];
            let s = i16::from_le_bytes([lo, hi]) as f32 / 32768.0;
            let a = s.abs();
            if a > max_abs {
                max_abs = a;
            }
            sum_sq += f64::from(s) * f64::from(s);
            cnt += 1;
        }
        let rms = if cnt > 0 {
            (sum_sq / cnt as f64).sqrt() as f32
        } else {
            0.0
        };
        let env = 0.55 * max_abs + 0.45 * rms;
        if env > global_max {
            global_max = env;
        }
        peaks.push(env);
    }

    for p in &mut peaks {
        *p = (*p / global_max).powf(0.72).clamp(0.02, 1.0);
    }

    Ok((peaks, duration_s))
}

/// Launches `mpv` (or falls back to `vlc` / `ffplay`) starting at `start_ms`
/// with a temporary live `.ass` subtitle file loaded.
pub fn preview_video_at_cue(
    media_path: &Path,
    segments: &[TranscriptSegment],
    start_ms: i64,
    bilingual: bool,
    max_wrap_chars: usize,
    style: &AssStyleConfig,
) -> Result<String> {
    if !media_path.exists() {
        bail!("Media file not found: {}", media_path.display());
    }
    let prev_dir = crate::storage::previews_dir();
    let _ = std::fs::create_dir_all(&prev_dir);
    let tmp_ass = prev_dir.join("live_preview.ass");
    write_ass_styled(segments, &tmp_ass, bilingual, max_wrap_chars, style)?;

    let start_s = (start_ms.max(0) as f64) / 1000.0;

    if Command::new("mpv")
        .arg(format!("--start={start_s:.3}"))
        .arg(format!("--sub-file={}", tmp_ass.display()))
        .arg("--force-window=yes")
        .arg("--keep-open=yes")
        .arg("--title=Vellum Preview")
        .arg(media_path)
        .spawn()
        .is_ok()
    {
        return Ok(format!("Opened mpv at {:.2}s", start_s));
    }

    if Command::new("vlc")
        .arg(format!("--start-time={start_s:.2}"))
        .arg(format!("--sub-file={}", tmp_ass.display()))
        .arg(media_path)
        .spawn()
        .is_ok()
    {
        return Ok(format!("Opened VLC at {:.2}s", start_s));
    }

    if Command::new("ffplay")
        .arg("-ss")
        .arg(format!("{start_s:.3}"))
        .arg(media_path)
        .spawn()
        .is_ok()
    {
        return Ok(format!("Opened ffplay at {:.2}s", start_s));
    }

    bail!("No video player found (install mpv, vlc, or ffplay)")
}

/// Burns styled `.ass` subtitles + pixel/percent/anchor-exact rotated/timed custom logo watermark
/// directly into `_subbed.mp4`. Works for BOTH video files AND audio-only files!
#[allow(clippy::too_many_arguments)]
pub fn burn_subtitles_and_logo_mp4(
    media_path: &Path,
    segments: &[TranscriptSegment],
    bilingual: bool,
    max_wrap_chars: usize,
    style: &AssStyleConfig,
    logo: &LogoOverlayConfig,
    logo_aspect: f32,
    threads: i32,
) -> Result<PathBuf> {
    let track = if bilingual {
        BurnTrackMode::Bilingual
    } else {
        BurnTrackMode::OriginalOnly
    };
    burn_subtitles_and_logo_with_track(
        media_path,
        segments,
        track,
        None,
        true,
        max_wrap_chars,
        style,
        logo,
        logo_aspect,
        threads,
    )
}

/// Real-time telemetry emitted by FFmpeg while burning subtitles + logo into MP4.
#[derive(Clone, Debug)]
pub struct BurnProgress {
    pub percent: f32,
    pub out_time_s: f64,
    pub total_s: f64,
    pub fps: f32,
    pub speed: String,
    pub eta_s: f64,
    pub size_kb: u64,
    pub output_path: PathBuf,
}

pub fn probe_media_duration_s(media_path: &Path) -> f64 {
    if let Ok(out) = Command::new(crate::downloads::resolve_ffprobe_bin())
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(media_path)
        .output()
    {
        if out.status.success() {
            if let Ok(d) = String::from_utf8_lossy(&out.stdout).trim().parse::<f64>() {
                if d.is_finite() && d > 0.1 {
                    return d;
                }
            }
        }
    }
    0.0
}

/// Full 4-mode MP4 Burn-In Renderer: burns Original Only, Translated Only, Bilingual, or ANY External
/// `.srt`/`.ass`/`.vtt` file (optionally styled with your custom ASSA Designer style) + custom logo!
#[allow(clippy::too_many_arguments)]
pub fn burn_subtitles_and_logo_with_track(
    media_path: &Path,
    segments: &[TranscriptSegment],
    track: BurnTrackMode,
    external_sub_path: Option<&Path>,
    apply_style_to_external: bool,
    max_wrap_chars: usize,
    style: &AssStyleConfig,
    logo: &LogoOverlayConfig,
    logo_aspect: f32,
    threads: i32,
) -> Result<PathBuf> {
    burn_subtitles_and_logo_with_progress(
        media_path,
        segments,
        track,
        external_sub_path,
        apply_style_to_external,
        max_wrap_chars,
        style,
        logo,
        logo_aspect,
        &[],
        threads,
        None,
        |_| {},
    )
}

/// Hardware or software video encoder backend for MP4 Burn-In rendering across all OSes.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum VideoEncoderMode {
    /// Automatically chooses the fastest detected GPU encoder (NVENC / AMF / VAAPI / QSV / VideoToolbox), falling back to CPU x264.
    AutoGpu,
    /// Software `libx264` CPU encoder (universal compatibility).
    #[default]
    CpuX264,
    /// NVIDIA GTX/RTX hardware H.264 encoder (`h264_nvenc` — Windows & Linux, 5–10× faster).
    GpuNvencH264,
    /// AMD Radeon Windows hardware H.264 encoder (`h264_amf` — Windows, 4–8× faster).
    GpuAmfH264,
    /// AMD / Intel Linux VAAPI hardware H.264 encoder (`h264_vaapi` — 3–5× faster, low CPU heat).
    GpuVaapiH264,
    /// AMD / Intel Linux VAAPI hardware H.265/HEVC encoder (`hevc_vaapi` — smaller files, GPU speed).
    GpuVaapiHevc,
    /// Intel QuickSync hardware H.264 encoder (`h264_qsv` — Windows & Linux).
    GpuQsvH264,
    /// Apple Silicon / macOS hardware H.264 encoder (`h264_videotoolbox` — 5–10× faster).
    GpuVideoToolboxH264,
}

impl VideoEncoderMode {
    pub const ALL: &'static [Self] = &[
        Self::AutoGpu,
        Self::CpuX264,
        Self::GpuNvencH264,
        Self::GpuAmfH264,
        Self::GpuVaapiH264,
        Self::GpuVaapiHevc,
        Self::GpuQsvH264,
        Self::GpuVideoToolboxH264,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::AutoGpu => "Auto GPU",
            Self::CpuX264 => "CPU x264",
            Self::GpuNvencH264 => "NVIDIA NVENC",
            Self::GpuAmfH264 => "AMD AMF",
            Self::GpuVaapiH264 => "VAAPI H.264",
            Self::GpuVaapiHevc => "VAAPI HEVC",
            Self::GpuQsvH264 => "Intel QSV",
            Self::GpuVideoToolboxH264 => "Apple VideoToolbox",
        }
    }

    pub fn is_gpu(self) -> bool {
        !matches!(self, Self::CpuX264)
    }

    pub fn is_vaapi(self) -> bool {
        matches!(self, Self::GpuVaapiH264 | Self::GpuVaapiHevc)
    }
}

/// Output quality / bitrate preset for MP4 Burn-In rendering.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RenderQualityPreset {
    /// Fast smaller file (CRF 25 / VAAPI QP 28).
    FastDraft,
    /// Recommended broadcast balance (CRF 20 / VAAPI QP 23).
    #[default]
    Balanced,
    /// High-bitrate TV/YouTube broadcast (CRF 18 / VAAPI QP 20).
    BroadcastHigh,
    /// Archival master quality (CRF 15 / VAAPI QP 17).
    ArchiveMaster,
}

impl RenderQualityPreset {
    pub const ALL: &'static [Self] = &[
        Self::FastDraft,
        Self::Balanced,
        Self::BroadcastHigh,
        Self::ArchiveMaster,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::FastDraft => "Draft",
            Self::Balanced => "Balanced",
            Self::BroadcastHigh => "Broadcast",
            Self::ArchiveMaster => "Master",
        }
    }

    pub fn crf(self) -> &'static str {
        match self {
            Self::FastDraft => "25",
            Self::Balanced => "20",
            Self::BroadcastHigh => "18",
            Self::ArchiveMaster => "15",
        }
    }

    pub fn x264_preset(self) -> &'static str {
        match self {
            Self::FastDraft => "ultrafast",
            Self::Balanced => "veryfast",
            Self::BroadcastHigh => "fast",
            Self::ArchiveMaster => "medium",
        }
    }

    pub fn vaapi_qp(self) -> &'static str {
        match self {
            Self::FastDraft => "28",
            Self::Balanced => "23",
            Self::BroadcastHigh => "20",
            Self::ArchiveMaster => "17",
        }
    }
}

/// Commercial delivery target preset for MP4 Burn-In rendering.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExportPlatformPreset {
    /// Native source aspect ratio and resolution (16:9 HD/4K).
    #[default]
    Standard16x9,
    /// Broadcast YouTube 1920×1080 H.264/HEVC master.
    YouTube1080p,
    /// Vertical 1080×1920 (TikTok / Reels / YouTube Shorts) with cinematic blurred backdrop.
    Vertical9x16,
    /// Compact 1280×720 high-efficiency delivery (Telegram / WhatsApp <2GB episodes).
    TelegramCompact,
}

impl ExportPlatformPreset {
    pub const ALL: &'static [Self] = &[
        Self::Standard16x9,
        Self::YouTube1080p,
        Self::Vertical9x16,
        Self::TelegramCompact,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Standard16x9 => "16:9 Native",
            Self::YouTube1080p => "YouTube 1080p",
            Self::Vertical9x16 => "9:16 Reels",
            Self::TelegramCompact => "720p Compact",
        }
    }

    pub fn file_tag(self) -> &'static str {
        match self {
            Self::Standard16x9 => "",
            Self::YouTube1080p => "_yt1080",
            Self::Vertical9x16 => "_9x16",
            Self::TelegramCompact => "_720p",
        }
    }
}

/// Commercial extra render options (platform preset, -14 LUFS loudness normalization,
/// 10-second test clip range, extra secondary logos, and intro/outro clip concatenation).
#[derive(Clone, Debug, Default)]
pub struct RenderExtraOptions {
    pub platform: ExportPlatformPreset,
    pub normalize_loudness: bool,
    pub clip_range_s: Option<(f64, f64)>,
    pub extra_logos: Vec<(LogoOverlayConfig, f32)>,
    pub intro_clip_path: Option<PathBuf>,
    pub outro_clip_path: Option<PathBuf>,
    /// Optional 9:16 Social / Shorts / TikTok / Reels word-pop karaoke caption style + language.
    pub social_karaoke: Option<(
        crate::subtitle::SocialCaptionStyle,
        crate::languages::TargetLanguage,
    )>,
}

/// Losslessly muxes multiple translated subtitle files (`.srt` / `.ass`) with proper ISO-639-2
/// language metadata tags into a single commercial multi-track `.mkv` container (zero video re-encode!).
pub fn remux_multilang_mkv(
    media_path: &Path,
    out_mkv: &Path,
    tracks: &[(crate::languages::TargetLanguage, PathBuf)],
) -> Result<PathBuf> {
    if !media_path.exists() {
        bail!("Media file not found: {}", media_path.display());
    }
    if tracks.is_empty() {
        bail!("No translated subtitle tracks provided for multi-language MKV muxing.");
    }
    let mut cmd = Command::new(crate::downloads::resolve_ffmpeg_bin());
    cmd.args(["-hide_banner", "-loglevel", "error", "-y", "-i"])
        .arg(media_path);
    for (_, path) in tracks {
        cmd.arg("-i").arg(path);
    }
    cmd.args(["-map", "0:v?", "-map", "0:a?"]);
    for idx in 0..tracks.len() {
        cmd.args(["-map", &format!("{}:0", idx + 1)]);
    }
    cmd.args(["-c:v", "copy", "-c:a", "copy"]);
    for (idx, (lang, path)) in tracks.iter().enumerate() {
        let is_ass = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("ass") || e.eq_ignore_ascii_case("ssa"));
        cmd.args([
            format!("-c:s:{idx}"),
            (if is_ass { "ass" } else { "srt" }).to_string(),
            format!("-metadata:s:s:{idx}"),
            format!("language={}", lang.iso639_2()),
            format!("-metadata:s:s:{idx}"),
            format!("title={}", lang.display_name()),
        ]);
        if idx == 0 {
            cmd.args([format!("-disposition:s:{idx}"), "default".to_string()]);
        }
    }
    cmd.arg(out_mkv);
    let out = cmd
        .output()
        .context("Failed to spawn ffmpeg for multi-language MKV muxing")?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        bail!("FFmpeg multi-language MKV mux failed: {}", err.trim());
    }
    Ok(out_mkv.to_path_buf())
}

/// Extracts a single crisp PNG thumbnail frame from a video file (used by Dashboard Recent Projects).
pub fn extract_video_thumbnail(
    video_path: &Path,
    out_png: &Path,
    at_s: f64,
    width: u32,
) -> Result<()> {
    if !video_path.exists() || is_audio_only_path(video_path) {
        bail!("Not a video file");
    }
    if let Some(parent) = out_png.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let w = width.clamp(80, 640);
    let st = Command::new(crate::downloads::resolve_ffmpeg_bin())
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-ss",
            &format!("{:.2}", at_s.max(0.0)),
            "-i",
        ])
        .arg(video_path)
        .args(["-frames:v", "1", "-vf", &format!("scale={w}:-2")])
        .arg(out_png)
        .status()
        .context("Failed running ffmpeg thumbnail extract")?;
    if !st.success() || !out_png.exists() {
        bail!("FFmpeg could not extract thumbnail");
    }
    Ok(())
}

/// Detects the Linux DRM VAAPI render node (e.g. `/dev/dri/renderD128`) when present & accessible.
pub fn detect_vaapi_device() -> Option<String> {
    for idx in 128..=131 {
        let dev = format!("/dev/dri/renderD{idx}");
        if Path::new(&dev).exists() {
            return Some(dev);
        }
    }
    None
}

/// Full 4-mode MP4 Burn-In Renderer with localized Blur/Frosted-Glass masks, logo watermark,
/// live FFmpeg `-progress pipe:1` telemetry, and cancellation!
#[allow(clippy::too_many_arguments)]
pub fn burn_subtitles_and_logo_with_progress<F>(
    media_path: &Path,
    segments: &[TranscriptSegment],
    track: BurnTrackMode,
    external_sub_path: Option<&Path>,
    apply_style_to_external: bool,
    max_wrap_chars: usize,
    style: &AssStyleConfig,
    logo: &LogoOverlayConfig,
    logo_aspect: f32,
    blur_masks: &[VideoBlurMask],
    threads: i32,
    cancel_flag: Option<&AtomicBool>,
    on_progress: F,
) -> Result<PathBuf>
where
    F: FnMut(BurnProgress),
{
    burn_subtitles_and_logo_with_options(
        media_path,
        segments,
        track,
        external_sub_path,
        apply_style_to_external,
        max_wrap_chars,
        style,
        logo,
        logo_aspect,
        blur_masks,
        VideoEncoderMode::CpuX264,
        RenderQualityPreset::Balanced,
        threads,
        cancel_flag,
        on_progress,
    )
}

/// Full 4-mode MP4 Burn-In Renderer with selectable CPU (`libx264`) or GPU (`h264_vaapi` / `hevc_vaapi`)
/// hardware encoding, quality presets, localized Mosaic/Blur masks, logo watermark, and live progress!
#[allow(clippy::too_many_arguments)]
pub fn burn_subtitles_and_logo_with_options<F>(
    media_path: &Path,
    segments: &[TranscriptSegment],
    track: BurnTrackMode,
    external_sub_path: Option<&Path>,
    apply_style_to_external: bool,
    max_wrap_chars: usize,
    style: &AssStyleConfig,
    logo: &LogoOverlayConfig,
    logo_aspect: f32,
    blur_masks: &[VideoBlurMask],
    encoder: VideoEncoderMode,
    quality: RenderQualityPreset,
    threads: i32,
    cancel_flag: Option<&AtomicBool>,
    on_progress: F,
) -> Result<PathBuf>
where
    F: FnMut(BurnProgress),
{
    burn_subtitles_and_logo_to_path(
        media_path,
        &default_burn_mp4_path(media_path, track),
        segments,
        track,
        external_sub_path,
        apply_style_to_external,
        max_wrap_chars,
        style,
        logo,
        logo_aspect,
        blur_masks,
        encoder,
        quality,
        threads,
        cancel_flag,
        on_progress,
    )
}

pub fn default_burn_mp4_path(media_path: &Path, track: BurnTrackMode) -> PathBuf {
    default_video_output_path(media_path, track.file_suffix(), "mp4")
}

#[allow(clippy::too_many_arguments)]
pub fn burn_subtitles_and_logo_to_path<F>(
    media_path: &Path,
    out_mp4: &Path,
    segments: &[TranscriptSegment],
    track: BurnTrackMode,
    external_sub_path: Option<&Path>,
    apply_style_to_external: bool,
    max_wrap_chars: usize,
    style: &AssStyleConfig,
    logo: &LogoOverlayConfig,
    logo_aspect: f32,
    blur_masks: &[VideoBlurMask],
    encoder: VideoEncoderMode,
    quality: RenderQualityPreset,
    threads: i32,
    cancel_flag: Option<&AtomicBool>,
    on_progress: F,
) -> Result<PathBuf>
where
    F: FnMut(BurnProgress),
{
    burn_subtitles_and_logo_with_render_options(
        media_path,
        out_mp4,
        segments,
        track,
        external_sub_path,
        apply_style_to_external,
        max_wrap_chars,
        style,
        logo,
        logo_aspect,
        blur_masks,
        encoder,
        quality,
        &RenderExtraOptions::default(),
        threads,
        cancel_flag,
        on_progress,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn burn_subtitles_and_logo_with_render_options<F>(
    media_path: &Path,
    out_mp4: &Path,
    segments: &[TranscriptSegment],
    track: BurnTrackMode,
    external_sub_path: Option<&Path>,
    apply_style_to_external: bool,
    max_wrap_chars: usize,
    style: &AssStyleConfig,
    logo: &LogoOverlayConfig,
    logo_aspect: f32,
    blur_masks: &[VideoBlurMask],
    encoder: VideoEncoderMode,
    quality: RenderQualityPreset,
    extra: &RenderExtraOptions,
    threads: i32,
    cancel_flag: Option<&AtomicBool>,
    mut on_progress: F,
) -> Result<PathBuf>
where
    F: FnMut(BurnProgress),
{
    if !media_path.exists() {
        bail!("Media file not found: {}", media_path.display());
    }

    // When rendering a short test clip (e.g. 10s around playhead), slice & shift segments,
    // logos, and masks relative to clip_start_s so burned subtitles/overlays align 1:1!
    let clip_start_s = extra.clip_range_s.map(|(s, _)| s.max(0.0)).unwrap_or(0.0);
    let clip_dur_s = extra.clip_range_s.map(|(s, e)| (e - s).clamp(1.0, 120.0));
    let shifted_segments: Vec<TranscriptSegment> = if let Some(dur) = clip_dur_s {
        let s_ms = (clip_start_s * 1000.0).round() as i64;
        let e_ms = ((clip_start_s + dur) * 1000.0).round() as i64;
        clip_subtitle_segments(segments, s_ms, e_ms)
    } else {
        segments.to_vec()
    };

    let tmp_ass_guard = crate::storage::scratch_file("burn", "ass");
    let tmp_ass = tmp_ass_guard.path().to_path_buf();
    let (ass_path, remove_tmp) = if let Some((social_style, target_lang)) = extra.social_karaoke {
        let use_translation = matches!(
            track,
            BurnTrackMode::TranslatedOnly | BurnTrackMode::Bilingual
        );
        let ass_bytes = crate::subtitle::build_vertical_karaoke_ass(
            &shifted_segments,
            use_translation,
            social_style,
            target_lang,
        );
        std::fs::write(&tmp_ass, ass_bytes).context("Failed writing 9:16 social karaoke .ASS")?;
        (tmp_ass.clone(), true)
    } else {
        prepare_burn_ass_file(
            &shifted_segments,
            track,
            if clip_dur_s.is_some() {
                None
            } else {
                external_sub_path
            },
            apply_style_to_external,
            max_wrap_chars,
            style,
            &tmp_ass,
        )?
    };

    let probed_s = probe_media_duration_s(media_path);
    let total_s = clip_dur_s.unwrap_or(probed_s).max(0.1);
    let ass_escaped = ass_path
        .to_string_lossy()
        .replace('\\', "\\\\")
        .replace(':', "\\:")
        .replace('\'', "\\'");

    let audio_only = is_audio_only_path(media_path);

    let active_logos: Vec<_> = std::iter::once((logo, logo_aspect))
        .chain(
            extra
                .extra_logos
                .iter()
                .map(|(logo, aspect)| (logo, *aspect)),
        )
        .filter(|(logo, _)| logo_input_exists(logo))
        .collect();

    let shifted_masks: Vec<VideoBlurMask> = blur_masks
        .iter()
        .map(|m| {
            let mut cm = m.clone();
            if clip_dur_s.is_some() {
                cm.start_sec = cm.start_sec.map(|v| (v - clip_start_s).max(0.0));
                cm.end_sec = cm.end_sec.map(|v| (v - clip_start_s).max(0.0));
                for kf in &mut cm.keyframes {
                    kf.time_s = (kf.time_s - clip_start_s).max(0.0);
                }
            }
            cm
        })
        .collect();

    let use_intro =
        clip_dur_s.is_none() && extra.intro_clip_path.as_ref().is_some_and(|p| p.exists());
    let use_outro =
        clip_dur_s.is_none() && extra.outro_clip_path.as_ref().is_some_and(|p| p.exists());

    let effective_encoder = super::hw_encode::resolve_effective_encoder(encoder);
    let vaapi_dev = if effective_encoder.is_vaapi() {
        detect_vaapi_device()
    } else {
        None
    };
    let use_vaapi = effective_encoder.is_vaapi() && vaapi_dev.is_some();

    let mut cmd = Command::new(crate::downloads::resolve_ffmpeg_bin());
    cmd.args([
        "-hide_banner",
        "-loglevel",
        "error",
        "-nostats",
        "-progress",
        "pipe:1",
        "-y",
        "-threads",
        &threads.clamp(1, 4).to_string(),
    ]);
    if let Some(ref dev) = vaapi_dev {
        cmd.args(["-vaapi_device", dev]);
    }

    let mut next_input_idx = 0usize;
    let video_in_idx;
    let audio_in_idx;
    if audio_only {
        cmd.args(["-f", "lavfi", "-i", "color=c=0x0B0B10:s=1920x1080:r=25"]);
        video_in_idx = next_input_idx;
        next_input_idx += 1;
        if let Some(dur) = clip_dur_s {
            cmd.args([
                "-ss",
                &format!("{clip_start_s:.3}"),
                "-t",
                &format!("{dur:.3}"),
            ]);
        }
        cmd.arg("-i").arg(media_path);
        audio_in_idx = next_input_idx;
        next_input_idx += 1;
    } else {
        if let Some(dur) = clip_dur_s {
            cmd.args([
                "-ss",
                &format!("{clip_start_s:.3}"),
                "-t",
                &format!("{dur:.3}"),
            ]);
        }
        cmd.arg("-i").arg(media_path);
        video_in_idx = next_input_idx;
        audio_in_idx = next_input_idx;
        next_input_idx += 1;
    }

    let mut logo_input_indices = Vec::new();
    for (lg, _) in &active_logos {
        cmd.arg("-i").arg(lg.logo_path.trim());
        logo_input_indices.push(next_input_idx);
        next_input_idx += 1;
    }

    let intro_idx = if use_intro {
        cmd.arg("-i").arg(extra.intro_clip_path.as_ref().unwrap());
        let idx = next_input_idx;
        next_input_idx += 1;
        Some(idx)
    } else {
        None
    };
    let outro_idx = if use_outro {
        cmd.arg("-i").arg(extra.outro_clip_path.as_ref().unwrap());
        let idx = next_input_idx;
        let _ = next_input_idx;
        Some(idx)
    } else {
        None
    };

    let video_in = format!("[{video_in_idx}:v]");
    let has_blurs = shifted_masks.iter().any(|m| m.enabled);
    let (vw, vh) = if has_blurs || !active_logos.is_empty() || use_intro || use_outro {
        if audio_only {
            (1920, 1080)
        } else {
            probe_video_dimensions(media_path)
        }
    } else {
        (1920, 1080)
    };

    let (mut fc_parts, mut cur_v) = build_blur_masks_filtergraph(&video_in, &shifted_masks, vw, vh);

    cur_v = append_logo_filters(
        &mut fc_parts,
        cur_v,
        active_logos
            .into_iter()
            .zip(logo_input_indices)
            .map(|((logo, aspect), index)| (logo, aspect, index)),
        (vw, vh),
        LogoTimeline {
            duration: probed_s.max(0.1),
            clip_start: clip_start_s,
            sample_at: None,
        },
    );

    // Burn styled .ASS subtitles
    fc_parts.push(format!("{cur_v}ass={ass_escaped}[vsub]"));
    cur_v = "[vsub]".to_string();

    // Platform preset scaling / 9:16 Reels cinematic vertical reframe
    let (target_w, target_h) = match extra.platform {
        ExportPlatformPreset::Standard16x9 => (vw, vh),
        ExportPlatformPreset::YouTube1080p => {
            fc_parts.push(format!(
                "{cur_v}scale=1920:1080:force_original_aspect_ratio=decrease,pad=1920:1080:(ow-iw)/2:(oh-ih)/2:black[vplat]"
            ));
            cur_v = "[vplat]".to_string();
            (1920, 1080)
        }
        ExportPlatformPreset::Vertical9x16 => {
            fc_parts.push(format!(
                "{cur_v}split=2[v9bg][v9fg];[v9bg]scale=1080:1920:force_original_aspect_ratio=increase,crop=1080:1920,gblur=sigma=28:steps=2[v9blur];[v9fg]scale=1080:-2[v9main];[v9blur][v9main]overlay=(W-w)/2:(H-h)/2[vplat]"
            ));
            cur_v = "[vplat]".to_string();
            (1080, 1920)
        }
        ExportPlatformPreset::TelegramCompact => {
            fc_parts.push(format!(
                "{cur_v}scale=1280:720:force_original_aspect_ratio=decrease,pad=1280:720:(ow-iw)/2:(oh-ih)/2:black[vplat]"
            ));
            cur_v = "[vplat]".to_string();
            (1280, 720)
        }
    };

    let hw_tail = if use_vaapi {
        ",format=nv12,hwupload"
    } else {
        ""
    };

    // Audio chain (loudness normalization and/or intro+outro concat)
    let needs_audio_reencode = audio_only || extra.normalize_loudness || use_intro || use_outro;

    let mapped_audio: String = if use_intro || use_outro {
        let mut concat_inputs = String::new();
        let mut seg_cnt = 0usize;
        if let Some(ii) = intro_idx {
            fc_parts.push(format!(
                "[{ii}:v]scale={target_w}:{target_h}:force_original_aspect_ratio=decrease,pad={target_w}:{target_h}:(ow-iw)/2:(oh-ih)/2,setsar=1,fps=25[cvi];[{ii}:a]aformat=sample_rates=48000:channel_layouts=stereo[cai]"
            ));
            concat_inputs.push_str("[cvi][cai]");
            seg_cnt += 1;
        }
        let main_a_filter = if extra.normalize_loudness {
            "loudnorm=I=-14:TP=-1.5:LRA=11,aformat=sample_rates=48000:channel_layouts=stereo"
        } else {
            "aformat=sample_rates=48000:channel_layouts=stereo"
        };
        fc_parts.push(format!(
            "{cur_v}setsar=1,fps=25[cvm];[{audio_in_idx}:a]{main_a_filter}[cam]"
        ));
        concat_inputs.push_str("[cvm][cam]");
        seg_cnt += 1;
        if let Some(oi) = outro_idx {
            fc_parts.push(format!(
                "[{oi}:v]scale={target_w}:{target_h}:force_original_aspect_ratio=decrease,pad={target_w}:{target_h}:(ow-iw)/2:(oh-ih)/2,setsar=1,fps=25[cvo];[{oi}:a]aformat=sample_rates=48000:channel_layouts=stereo[cao]"
            ));
            concat_inputs.push_str("[cvo][cao]");
            seg_cnt += 1;
        }
        fc_parts.push(format!(
            "{concat_inputs}concat=n={seg_cnt}:v=1:a=1[vcat][aout];[vcat]null{hw_tail}[vout]"
        ));
        "[aout]".to_string()
    } else if extra.normalize_loudness {
        fc_parts.push(format!("{cur_v}null{hw_tail}[vout]"));
        fc_parts.push(format!(
            "[{audio_in_idx}:a]loudnorm=I=-14:TP=-1.5:LRA=11[aout]"
        ));
        "[aout]".to_string()
    } else {
        fc_parts.push(format!("{cur_v}null{hw_tail}[vout]"));
        format!("{audio_in_idx}:a?")
    };

    let fc = fc_parts.join(";");
    cmd.args([
        "-filter_complex",
        &fc,
        "-map",
        "[vout]",
        "-map",
        &mapped_audio,
    ]);

    if audio_only {
        cmd.arg("-shortest");
    }

    let audio_codec = if needs_audio_reencode { "aac" } else { "copy" };
    let enc_args = super::hw_encode::build_video_encoder_args(
        if use_vaapi {
            effective_encoder
        } else if effective_encoder.is_vaapi() {
            VideoEncoderMode::CpuX264
        } else {
            effective_encoder
        },
        quality,
        extra.platform,
    );
    cmd.args(&enc_args);
    cmd.args(["-c:a", audio_codec]);
    if needs_audio_reencode {
        cmd.args(["-b:a", "192k"]);
    }
    cmd.args(["-movflags", "+faststart"]);
    cmd.arg(out_mp4)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd
        .spawn()
        .context("Failed to spawn ffmpeg for subtitle/logo burn-in")?;

    let start_t = Instant::now();
    let mut cur_out_s = 0.0f64;
    let mut cur_fps = 0.0f32;
    let mut cur_speed = String::new();
    let mut cur_size_kb = 0u64;
    let mut cancelled = false;

    // Emit initial 1% frame immediately so the UI shows the live Render Monitor right away
    on_progress(BurnProgress {
        percent: 0.01,
        out_time_s: 0.0,
        total_s,
        fps: 0.0,
        speed: "starting...".to_string(),
        eta_s: 0.0,
        size_kb: 0,
        output_path: out_mp4.to_path_buf(),
    });

    if let Some(stdout) = child.stdout.take() {
        let reader = BufReader::new(stdout);
        for line in reader.lines().map_while(Result::ok) {
            if cancel_flag.is_some_and(|f| f.load(Ordering::Relaxed)) {
                let _ = child.kill();
                cancelled = true;
                break;
            }
            if let Some((k, v)) = line.split_once('=') {
                let v = v.trim();
                match k.trim() {
                    "out_time_us" | "out_time_ms" => {
                        if let Ok(us) = v.parse::<i64>() {
                            if us > 0 {
                                cur_out_s = (us as f64) / 1_000_000.0;
                            }
                        }
                    }
                    "fps" => {
                        if let Ok(f) = v.parse::<f32>() {
                            cur_fps = f;
                        }
                    }
                    "speed" => {
                        cur_speed = v.to_string();
                    }
                    "total_size" => {
                        if let Ok(b) = v.parse::<u64>() {
                            cur_size_kb = b / 1024;
                        }
                    }
                    "progress" => {
                        let pct = if v == "end" {
                            1.0
                        } else if total_s > 0.1 {
                            (cur_out_s / total_s).clamp(0.01, 0.99) as f32
                        } else {
                            0.50
                        };
                        let elapsed = start_t.elapsed().as_secs_f64();
                        let eta_s = if pct > 0.02 && pct < 1.0 && total_s > 0.1 {
                            (elapsed * ((1.0 - pct as f64) / pct as f64)).max(0.0)
                        } else {
                            0.0
                        };
                        on_progress(BurnProgress {
                            percent: pct,
                            out_time_s: cur_out_s,
                            total_s,
                            fps: cur_fps,
                            speed: if cur_speed.is_empty() {
                                "...".to_string()
                            } else {
                                cur_speed.clone()
                            },
                            eta_s,
                            size_kb: cur_size_kb,
                            output_path: out_mp4.to_path_buf(),
                        });
                    }
                    _ => {}
                }
            }
        }
    }

    let status = child
        .wait()
        .context("Failed waiting on ffmpeg burn-in process")?;

    if remove_tmp {
        let _ = std::fs::remove_file(&tmp_ass);
    }
    if cancelled {
        let _ = std::fs::remove_file(out_mp4);
        bail!("Render cancelled by user");
    }
    if !status.success() {
        bail!("FFmpeg burn-in failed (exit {:?})", status.code());
    }
    Ok(out_mp4.to_path_buf())
}

fn logo_input_exists(logo: &LogoOverlayConfig) -> bool {
    logo.enabled && Path::new(logo.logo_path.trim()).is_file()
}

fn clip_subtitle_segments(
    segments: &[TranscriptSegment],
    start_ms: i64,
    end_ms: i64,
) -> Vec<TranscriptSegment> {
    let clip_end = end_ms - start_ms;
    segments
        .iter()
        .filter(|cue| cue.end_ms > start_ms && cue.start_ms < end_ms)
        .enumerate()
        .map(|(index, cue)| {
            let mut clipped = cue.clone();
            clipped.index = index + 1;
            clipped.start_ms = (cue.start_ms - start_ms).max(0);
            let minimum_end = (clipped.start_ms + 100).min(clip_end);
            clipped.end_ms = (cue.end_ms - start_ms).clamp(minimum_end, clip_end);
            clipped
        })
        .collect()
}

/// Renders a single preview frame using the export compositor.
#[allow(clippy::too_many_arguments)]
pub fn render_exact_burn_preview_frame(
    media_path: &Path,
    timestamp_s: f64,
    segments: &[TranscriptSegment],
    track: BurnTrackMode,
    external_sub_path: Option<&Path>,
    apply_style_to_external: bool,
    max_wrap_chars: usize,
    style: &AssStyleConfig,
    logo: &LogoOverlayConfig,
    logo_aspect: f32,
    blur_masks: &[VideoBlurMask],
) -> Result<(Vec<u8>, u32, u32)> {
    render_exact_burn_preview_frame_with_logos(
        media_path,
        timestamp_s,
        segments,
        track,
        external_sub_path,
        apply_style_to_external,
        max_wrap_chars,
        style,
        logo,
        logo_aspect,
        blur_masks,
        &[],
    )
}

#[allow(clippy::too_many_arguments)]
pub fn render_exact_burn_preview_frame_with_logos(
    media_path: &Path,
    timestamp_s: f64,
    segments: &[TranscriptSegment],
    track: BurnTrackMode,
    external_sub_path: Option<&Path>,
    apply_style_to_external: bool,
    max_wrap_chars: usize,
    style: &AssStyleConfig,
    logo: &LogoOverlayConfig,
    logo_aspect: f32,
    blur_masks: &[VideoBlurMask],
    extra_logos: &[(LogoOverlayConfig, f32)],
) -> Result<(Vec<u8>, u32, u32)> {
    if !media_path.exists() {
        bail!("Media file not found: {}", media_path.display());
    }
    let tmp_ass_guard = crate::storage::scratch_file("prev", "ass");
    let tmp_png_guard = crate::storage::scratch_file("prev", "png");
    let tmp_ass = tmp_ass_guard.path().to_path_buf();
    let tmp_png = tmp_png_guard.path().to_path_buf();
    let (ass_path, remove_tmp) = prepare_burn_ass_file(
        segments,
        track,
        external_sub_path,
        apply_style_to_external,
        max_wrap_chars,
        style,
        &tmp_ass,
    )?;

    let ass_escaped = ass_path
        .to_string_lossy()
        .replace('\\', "\\\\")
        .replace(':', "\\:")
        .replace('\'', "\\'");

    let audio_only = is_audio_only_path(media_path);
    let ts = timestamp_s.max(0.0);
    let duration = probe_media_duration_s(media_path).max(0.1);
    let logos: Vec<_> = std::iter::once((logo, logo_aspect))
        .chain(extra_logos.iter().map(|(logo, aspect)| (logo, *aspect)))
        .filter(|(logo, _)| logo_input_exists(logo))
        .collect();

    let mut cmd = Command::new(crate::downloads::resolve_ffmpeg_bin());
    cmd.args(["-hide_banner", "-loglevel", "error", "-y"]);

    if audio_only {
        cmd.args([
            "-f",
            "lavfi",
            "-i",
            &format!("color=c=0x0B0B10:s=1920x1080:r=25:d={:.3}", ts + 1.0),
        ]);
    } else {
        cmd.args(["-ss", &format!("{ts:.3}"), "-copyts"]);
        cmd.arg("-i").arg(media_path);
    }
    for (logo, _) in &logos {
        cmd.arg("-i").arg(logo.logo_path.trim());
    }

    let (vw, vh) = if audio_only || (logos.is_empty() && !blur_masks.iter().any(|m| m.enabled)) {
        (1920, 1080)
    } else {
        probe_video_dimensions(media_path)
    };
    let (mut fc_parts, video) = build_blur_masks_filtergraph("[0:v]", blur_masks, vw, vh);
    let video = append_logo_filters(
        &mut fc_parts,
        video,
        logos
            .into_iter()
            .enumerate()
            .map(|(index, (logo, aspect))| (logo, aspect, index + 1)),
        (vw, vh),
        LogoTimeline {
            duration,
            clip_start: 0.0,
            sample_at: Some(ts),
        },
    );
    fc_parts.push(format!("{video}ass={ass_escaped},scale=960:-2[vout]"));
    let fc = fc_parts.join(";");

    if audio_only {
        cmd.args(["-ss", &format!("{ts:.3}")]);
    }
    cmd.args(["-filter_complex", &fc, "-map", "[vout]", "-frames:v", "1"])
        .arg(&tmp_png);

    let output = cmd
        .output()
        .context("Failed running ffmpeg preview frame")?;
    if remove_tmp {
        let _ = std::fs::remove_file(&tmp_ass);
    }
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        let _ = std::fs::remove_file(&tmp_png);
        bail!("FFmpeg preview frame failed: {}", err.trim());
    }

    let (w, h, rgba) = decode_image_rgba(&tmp_png, 960)?;
    let _ = std::fs::remove_file(&tmp_png);
    Ok((rgba, w, h))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clip_keeps_the_last_fifty_milliseconds_of_an_overlapping_cue() {
        let cue = TranscriptSegment {
            index: 4,
            start_ms: 9_950,
            end_ms: 10_100,
            text: "Boundary".into(),
            translation: None,
            is_music: false,
            no_speech_prob: 0.0,
            actor: None,
            words: Vec::new(),
        };
        let clips = clip_subtitle_segments(&[cue], 0, 10_000);
        assert_eq!(clips.len(), 1);
        assert_eq!(
            (clips[0].index, clips[0].start_ms, clips[0].end_ms),
            (1, 9_950, 10_000)
        );
    }

    #[test]
    fn backing_plate_is_rasterized_once_before_fade() {
        let logo = LogoOverlayConfig {
            backing_radius_pct: 20.0,
            ..LogoOverlayConfig::default()
        };
        let filters = backing_plate_source(
            &logo,
            (241, 123),
            1.0,
            &rotation_filter(0.25),
            ",fade=t=in:st=0:d=1:alpha=1",
        );
        assert!(filters.contains("s=241x123"));
        assert!(filters.contains("geq=r=30:g=30:b=34:"));
        assert!(filters.contains("rotate=0.25000000"));
        assert!(filters.ends_with(",loop=-1:size=1:start=0,fade=t=in:st=0:d=1:alpha=1"));
        assert!(!backing_plate_source(&logo, (80, 40), 1.0, "", "").contains("loop"));
    }
    #[test]
    #[ignore = "requires FFmpeg with libass and libx264"]
    fn backing_plate_matches_exact_preview_and_mp4() {
        use crate::edit::{LogoPlacementMode, LogoSizeMode, decode_logo_image};

        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("video.mp4");
        let asset = dir.path().join("logo.png");
        let raw = dir.path().join("logo.rgba");
        let out = dir.path().join("burned.mp4");
        let subtitles = dir.path().join("inactive.srt");
        std::fs::write(&subtitles, "1\n00:00:05,000 --> 00:00:06,000\nTest\n").unwrap();

        let ffmpeg = |args: &[&str], path: &Path| {
            let run = Command::new(crate::downloads::resolve_ffmpeg_bin())
                .args(["-hide_banner", "-loglevel", "error", "-y"])
                .args(args)
                .arg(path)
                .output()
                .unwrap();
            assert!(
                run.status.success(),
                "{}",
                String::from_utf8_lossy(&run.stderr)
            );
            run.stdout
        };
        ffmpeg(
            &[
                "-f",
                "lavfi",
                "-i",
                "color=c=blue:s=320x180:r=25:d=2",
                "-c:v",
                "libx264",
            ],
            &input,
        );

        let mut pixels = vec![0u8; 80 * 60 * 4];
        for y in 8..28 {
            for x in 16..46 {
                let i = (y * 80 + x) * 4;
                pixels[i..i + 4].copy_from_slice(&[255, 255, 255, 255]);
            }
        }
        std::fs::write(&raw, pixels).unwrap();
        ffmpeg(
            &[
                "-f",
                "rawvideo",
                "-pixel_format",
                "rgba",
                "-video_size",
                "80x60",
                "-i",
                raw.to_str().unwrap(),
                "-frames:v",
                "1",
                "-threads",
                "1",
            ],
            &asset,
        );
        // A tiny texture still uses the original image's precise visible bounds.
        let image = decode_logo_image(&asset, 12).unwrap();
        assert_eq!(image.visible_bounds, [0.2, 8.0 / 60.0, 0.375, 20.0 / 60.0]);
        let logo = LogoOverlayConfig {
            enabled: true,
            logo_path: asset.to_string_lossy().into_owned(),
            placement_mode: LogoPlacementMode::Pixels,
            size_mode: LogoSizeMode::ExactPixels,
            x_px: 51,
            y_px: 37,
            width_px: 80,
            opacity_pct: 50,
            backing_enabled: true,
            backing_color_hex: "#000000".into(),
            backing_padding_pct: 100.0,
            backing_radius_pct: 35.0,
            logo_visible_bounds: image.visible_bounds,
            start_sec: Some(0.2),
            end_sec: Some(1.6),
            fade_in_ms: 400,
            fade_out_ms: 400,
            ..LogoOverlayConfig::default()
        };
        let mut secondary = logo.clone();
        secondary.x_px = 200;
        secondary.y_px = 75;
        secondary.rotation_deg = 90.0;
        secondary.backing_padding_pct = 75.0;
        secondary.backing_opacity_pct = 50;
        let extra = RenderExtraOptions {
            extra_logos: vec![(secondary, image.aspect)],
            ..RenderExtraOptions::default()
        };
        let style = AssStyleConfig::default();

        burn_subtitles_and_logo_with_render_options(
            &input,
            &out,
            &[],
            BurnTrackMode::ExternalFile,
            Some(&subtitles),
            true,
            42,
            &style,
            &logo,
            image.aspect,
            &[],
            VideoEncoderMode::CpuX264,
            RenderQualityPreset::ArchiveMaster,
            &extra,
            2,
            None,
            |_| {},
        )
        .unwrap();
        assert!((probe_media_duration_s(&out) - 2.0).abs() < 0.05);

        let pixel = |rgba: &[u8], (x, y): (usize, usize)| {
            let offset = ((y * 3 + 1) * 960 + x * 3 + 1) * 4;
            [rgba[offset], rgba[offset + 1], rgba[offset + 2]]
        };
        for ts in [0.0, 0.4, 0.8, 1.4, 1.8] {
            let (preview, w, h) = render_exact_burn_preview_frame_with_logos(
                &input,
                ts,
                &[],
                BurnTrackMode::ExternalFile,
                Some(&subtitles),
                true,
                42,
                &style,
                &logo,
                image.aspect,
                &[],
                &extra.extra_logos,
            )
            .unwrap();
            assert_eq!((w, h), (960, 540));
            let export = ffmpeg(
                &[
                    "-ss",
                    &format!("{ts:.3}"),
                    "-i",
                    out.to_str().unwrap(),
                    "-vf",
                    "scale=960:540",
                    "-frames:v",
                    "1",
                    "-threads",
                    "1",
                    "-f",
                    "rawvideo",
                    "-pix_fmt",
                    "rgba",
                ],
                Path::new("-"),
            );

            let points = [(10, 10), (42, 27), (48, 55), (80, 55), (270, 96)];
            for point in points {
                let a = pixel(&preview, point);
                let b = pixel(&export, point);
                assert!(
                    a.into_iter().zip(b).all(|(a, b)| a.abs_diff(b) < 24),
                    "At {ts}s, pixel {point:?}: preview {a:?}, export {b:?}",
                );
            }
            let background = pixel(&preview, points[0]);
            let corner = pixel(&preview, points[1]);
            let plate = pixel(&preview, points[2]);
            let foreground = pixel(&preview, points[3]);
            let second_plate = pixel(&preview, points[4]);
            assert!(background[2] > 230 && corner[2] > 230);
            if ts == 0.8 {
                assert!(plate.iter().all(|&v| v < 12), "opaque plate: {plate:?}");
                assert!(
                    foreground.iter().all(|&v| (115..145).contains(&v)),
                    "logo alpha: {foreground:?}"
                );
                assert!(
                    (105..150).contains(&second_plate[2]),
                    "second plate alpha: {second_plate:?}"
                );
            } else if ts == 0.4 || ts == 1.4 {
                assert!((105..150).contains(&plate[2]), "faded plate: {plate:?}");
            } else {
                assert!(plate[2] > 230, "plate outside its time range: {plate:?}");
            }
        }
    }
}
