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

/// Builds the filtergraph fragments that scale and optionally rotate/fade a logo,
/// placing an opaque backing plate behind it when enabled so the plate stays fully solid.
fn build_logo_layer_filters(
    input_spec: &str,
    out_tag: &str,
    logo: &LogoOverlayConfig,
    w: u32,
    h: u32,
    rot_filter: &str,
    fade_filter: &str,
) -> Vec<String> {
    let alpha = (logo.opacity_pct.clamp(10, 100) as f32) / 100.0;
    if let Some((r, g, b)) = logo.resolved_backing_rgb() {
        let raw = format!("[{out_tag}_raw]");
        let plate = format!("[{out_tag}_plate]");
        vec![
            format!("{input_spec}format=rgba,scale={w}:{h},colorchannelmixer=aa={alpha:.2}{raw}"),
            format!("color=c=0x{r:02X}{g:02X}{b:02X}:s={w}x{h},format=rgba{plate}"),
            format!(
                "{plate}{raw}overlay=0:0:format=auto,format=rgba{rot_filter}{fade_filter}[{out_tag}]"
            ),
        ]
    } else {
        vec![format!(
            "{input_spec}format=rgba,scale={w}:{h},colorchannelmixer=aa={alpha:.2}{rot_filter}{fade_filter}[{out_tag}]"
        )]
    }
}

fn logo_rotation_filter(logo: &LogoOverlayConfig) -> String {
    let rot = logo.rotation_deg.clamp(-180.0, 180.0);
    if rot.abs() > 0.5 {
        let rad = rot.to_radians();
        format!(",rotate={rad:.5}:c=none:ow=rotw({rad:.5}):oh=roth({rad:.5})")
    } else {
        String::new()
    }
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

/// Losslessly muxes Original (+ Translated if present) subtitle tracks into a universal `.mp4`
/// container using `mov_text` soft subtitles (zero video re-encoding; selectable in QuickTime,
/// VLC, Apple TV, iOS, Android, and browsers).
pub fn remux_multitrack_mp4(
    media_path: &Path,
    segments: &[TranscriptSegment],
    out_mp4: &Path,
    max_wrap_chars: usize,
    target_lang_code: &str,
) -> Result<PathBuf> {
    if !media_path.exists() {
        bail!("Media file not found: {}", media_path.display());
    }
    if segments.is_empty() {
        bail!("No subtitles loaded to mux.");
    }
    let orig_guard = crate::storage::scratch_file("mp4mux_orig", "srt");
    crate::subtitle::write_srt(segments, orig_guard.path(), max_wrap_chars)?;

    let has_tr = segments.iter().any(|s| {
        s.translation
            .as_deref()
            .is_some_and(|t| !t.trim().is_empty())
    });
    let tr_guard = if has_tr {
        let g = crate::storage::scratch_file("mp4mux_tr", "srt");
        let tr_only: Vec<TranscriptSegment> = segments
            .iter()
            .map(|s| {
                let mut c = s.clone();
                if let Some(ref t) = s.translation {
                    if !t.trim().is_empty() {
                        c.text = t.clone();
                    }
                }
                c
            })
            .collect();
        crate::subtitle::write_srt(&tr_only, g.path(), max_wrap_chars)?;
        Some(g)
    } else {
        None
    };

    let mut cmd = Command::new(crate::downloads::resolve_ffmpeg_bin());
    cmd.args(["-hide_banner", "-loglevel", "error", "-y", "-i"])
        .arg(media_path)
        .arg("-i")
        .arg(orig_guard.path());
    if let Some(ref tg) = tr_guard {
        cmd.arg("-i").arg(tg.path());
    }
    cmd.args(["-map", "0:v?", "-map", "0:a?", "-map", "1:0"]);
    if tr_guard.is_some() {
        cmd.args(["-map", "2:0"]);
    }
    cmd.args([
        "-c:v",
        "copy",
        "-c:a",
        "copy",
        "-c:s",
        "mov_text",
        "-movflags",
        "+faststart",
        "-metadata:s:s:0",
        "title=Original",
    ]);
    if tr_guard.is_some() {
        let iso3 = match target_lang_code {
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
        cmd.args([
            "-metadata:s:s:1",
            &format!("language={iso3}"),
            "-metadata:s:s:1",
            "title=Translated",
            "-disposition:s:1",
            "default",
        ]);
    } else {
        cmd.args(["-disposition:s:0", "default"]);
    }
    cmd.arg(out_mp4);

    let status = cmd
        .status()
        .context("Failed to execute ffmpeg for multi-track soft-sub MP4 muxing")?;
    if !status.success() {
        bail!("FFmpeg soft-sub MP4 remux failed (ensure input codecs are MP4-compatible).");
    }
    Ok(out_mp4.to_path_buf())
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
        segments
            .iter()
            .filter(|seg| seg.end_ms > s_ms && seg.start_ms < e_ms)
            .enumerate()
            .map(|(i, seg)| {
                let mut c = seg.clone();
                c.index = i + 1;
                c.start_ms = (seg.start_ms - s_ms).max(0);
                c.end_ms =
                    (seg.end_ms - s_ms).clamp(c.start_ms + 100, (dur * 1000.0).round() as i64);
                c
            })
            .collect()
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

    // Collect primary + extra active logos (shifting timing if clip_range_s is set)
    let mut active_logos: Vec<(LogoOverlayConfig, f32)> = Vec::new();
    let shift_logo = |orig: &LogoOverlayConfig| -> LogoOverlayConfig {
        let mut l = orig.clone();
        if clip_dur_s.is_some() {
            l.start_sec = l.start_sec.map(|v| (v - clip_start_s).max(0.0));
            l.end_sec = l.end_sec.map(|v| (v - clip_start_s).max(0.0));
        }
        l
    };
    if logo.enabled
        && !logo.logo_path.trim().is_empty()
        && Path::new(logo.logo_path.trim()).exists()
    {
        active_logos.push((shift_logo(logo), logo_aspect));
    }
    for (elg, easp) in &extra.extra_logos {
        if elg.enabled
            && !elg.logo_path.trim().is_empty()
            && Path::new(elg.logo_path.trim()).exists()
        {
            active_logos.push((shift_logo(elg), *easp));
        }
    }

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
        if lg.fade_in_ms > 0 || lg.fade_out_ms > 0 {
            cmd.args(["-loop", "1", "-framerate", "25"]);
        }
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

    // Overlay primary + any secondary watermarks with smooth alpha fade-in / fade-out!
    for (li, ((lg, lasp), &in_idx)) in active_logos
        .iter()
        .zip(logo_input_indices.iter())
        .enumerate()
    {
        let (x, y, w, h) = lg.resolve_rect(vw, vh, *lasp);
        let rot_filter = logo_rotation_filter(lg);
        let mut fade_filter = String::new();
        let has_fade = lg.fade_in_ms > 0 || lg.fade_out_ms > 0;
        if lg.fade_in_ms > 0 {
            let st = lg.start_sec.unwrap_or(0.0).max(0.0);
            let d = (lg.fade_in_ms as f64) / 1000.0;
            fade_filter.push_str(&format!(",fade=t=in:st={st:.3}:d={d:.3}:alpha=1"));
        }
        if lg.fade_out_ms > 0 {
            let en = lg.end_sec.unwrap_or(total_s);
            let d = (lg.fade_out_ms as f64) / 1000.0;
            let fo_st = (en - d).max(0.0);
            fade_filter.push_str(&format!(",fade=t=out:st={fo_st:.3}:d={d:.3}:alpha=1"));
        }
        let enable_expr = match (lg.start_sec, lg.end_sec) {
            (Some(st), Some(en)) if en > st => format!(":enable='between(t,{st:.3},{en:.3})'"),
            (Some(st), None) if st > 0.0 => format!(":enable='gte(t,{st:.3})'"),
            (None, Some(en)) if en > 0.0 => format!(":enable='lte(t,{en:.3})'"),
            _ => String::new(),
        };
        let shortest_flag = if has_fade || lg.resolved_backing_rgb().is_some() {
            ":shortest=1"
        } else {
            ""
        };
        let lg_tag = format!("lg{li}");
        let lg_pad = format!("[{lg_tag}]");
        let next_v = format!("[vlg{li}]");
        fc_parts.extend(build_logo_layer_filters(
            &format!("[{in_idx}:v]"),
            &lg_tag,
            lg,
            w,
            h,
            &rot_filter,
            &fade_filter,
        ));
        fc_parts.push(format!(
            "{cur_v}{lg_pad}overlay=x={x}:y={y}{shortest_flag}{enable_expr}{next_v}"
        ));
        cur_v = next_v;
    }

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

/// Renders a single pixel-exact preview frame at `timestamp_s` using the EXACT same FFmpeg
/// `libass` subtitle + logo overlay filtergraph as `burn_subtitles_and_logo_with_progress`,
/// returning decoded RGBA pixels `(rgba, width, height)` in ~0.35s.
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
    let use_logo = logo.enabled
        && !logo.logo_path.trim().is_empty()
        && Path::new(logo.logo_path.trim()).exists();

    let ts = timestamp_s.max(0.0);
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
    if use_logo {
        cmd.arg("-i").arg(logo.logo_path.trim());
    }

    let video_in = "[0:v]";
    let logo_idx = 1;
    let has_blurs = blur_masks.iter().any(|m| m.enabled);
    let (vw, vh) = if has_blurs || use_logo {
        if audio_only {
            (1920, 1080)
        } else {
            probe_video_dimensions(media_path)
        }
    } else {
        (1920, 1080)
    };
    let (mut fc_parts, cur_v) = build_blur_masks_filtergraph(video_in, blur_masks, vw, vh);
    if use_logo {
        let (x, y, w, h) = logo.resolve_rect(vw, vh, logo_aspect);
        let rot_filter = logo_rotation_filter(logo);
        let enable_expr = match (logo.start_sec, logo.end_sec) {
            (Some(st), Some(en)) if en > st => format!(":enable='between(t,{st:.3},{en:.3})'"),
            (Some(st), None) if st > 0.0 => format!(":enable='gte(t,{st:.3})'"),
            (None, Some(en)) if en > 0.0 => format!(":enable='lte(t,{en:.3})'"),
            _ => String::new(),
        };
        fc_parts.extend(build_logo_layer_filters(
            &format!("[{logo_idx}:v]"),
            "lg",
            logo,
            w,
            h,
            &rot_filter,
            "",
        ));
        fc_parts.push(format!(
            "{cur_v}[lg]overlay=x={x}:y={y}{enable_expr},ass={ass_escaped},scale=960:-2[vout]"
        ));
    } else {
        fc_parts.push(format!("{cur_v}ass={ass_escaped},scale=960:-2[vout]"));
    }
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
    fn logo_backing_plate_filters_stay_opaque() {
        let mut logo = LogoOverlayConfig::default();
        logo.backing_enabled = true;
        logo.backing_color_hex = "#1E1E22".to_string();
        logo.opacity_pct = 60;
        let parts = build_logo_layer_filters("[1:v]", "lg0", &logo, 240, 120, "", "");
        let joined = parts.join(";");
        assert!(joined.contains("color=c=0x1E1E22:s=240x120"));
        assert!(joined.contains("colorchannelmixer=aa=0.60[lg0_raw]"));
        assert!(joined.contains("[lg0_plate][lg0_raw]overlay=0:0"));
        assert!(joined.ends_with("[lg0]"));

        logo.backing_color_hex = "#B91C1C".to_string();
        let crimson = build_logo_layer_filters("[1:v]", "lg", &logo, 100, 50, "", "").join(";");
        assert!(crimson.contains("color=c=0xB91C1C:s=100x50"));

        logo.backing_enabled = false;
        let plain = build_logo_layer_filters("[1:v]", "lg", &logo, 100, 50, "", "").join(";");
        assert!(!plain.contains("color=c="));
        assert!(plain.contains("colorchannelmixer=aa=0.60"));
    }
}
