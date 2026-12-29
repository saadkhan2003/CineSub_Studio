use crate::subtitle::TranscriptSegment;
use anyhow::{Context, Result, bail};
use std::path::Path;
use std::process::{Command, Stdio};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DetectedGender {
    Male,
    Female,
}

impl DetectedGender {
    pub fn tag_suffix(self) -> &'static str {
        match self {
            Self::Male => "(M)",
            Self::Female => "(F)",
        }
    }

    pub fn default_speaker(self) -> &'static str {
        match self {
            Self::Male => "Speaker (M)",
            Self::Female => "Speaker (F)",
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct VoiceGenderReport {
    pub tagged_male: usize,
    pub tagged_female: usize,
    pub skipped_music: usize,
    pub ambiguous: usize,
    pub preserved_existing: usize,
    pub avg_male_hz: f32,
    pub avg_female_hz: f32,
}

/// Estimates fundamental vocal pitch (`F0` in Hz) on a 16 kHz mono frame using YIN-style
/// Cumulative Mean Normalized Difference Function (CMNDF) over `74 Hz .. 355 Hz` (lags `45..215`).
/// Returns `Some(hz)` only for clear, voiced periodic speech frames (rejects silence & noise).
pub fn estimate_frame_pitch_hz(frame: &[f32], sample_rate: f32) -> Option<f32> {
    let n = frame.len();
    if n < 440 {
        return None;
    }

    // 1. Remove DC offset and reject low-energy / silent frames
    let mean = frame.iter().copied().sum::<f32>() / (n as f32);
    let mut energy = 0.0f32;
    let mut centered = vec![0.0f32; n];
    for (i, &s) in frame.iter().enumerate() {
        let v = s - mean;
        centered[i] = v;
        energy += v * v;
    }
    let rms = (energy / (n as f32)).sqrt();
    if rms < 0.012 {
        return None;
    }

    // 2. YIN difference function d(tau) for tau in min_lag..=max_lag (74 Hz .. 355 Hz @ 16 kHz)
    let min_lag = ((sample_rate / 355.0).floor() as usize).max(16);
    let max_lag = ((sample_rate / 74.0).ceil() as usize).min(n / 2);
    if max_lag <= min_lag + 2 {
        return None;
    }
    let win = n - max_lag;

    let mut diff = vec![0.0f32; max_lag + 1];
    for tau in 1..=max_lag {
        let mut sum = 0.0f32;
        for j in 0..win {
            let delta = centered[j] - centered[j + tau];
            sum += delta * delta;
        }
        diff[tau] = sum;
    }

    // 3. Cumulative mean normalized difference function (CMNDF)
    let mut cmndf = vec![1.0f32; max_lag + 1];
    let mut running = 0.0f32;
    for tau in 1..=max_lag {
        running += diff[tau];
        if running > 1e-9 {
            cmndf[tau] = diff[tau] * (tau as f32) / running;
        }
    }

    // 4. Find the first local minimum below strict voicing threshold (0.28 rejects unvoiced/noise)
    const THRESHOLD: f32 = 0.28;
    let mut best_tau: Option<usize> = None;
    let mut tau = min_lag;
    while tau < max_lag {
        if cmndf[tau] < THRESHOLD {
            while tau + 1 < max_lag && cmndf[tau + 1] < cmndf[tau] {
                tau += 1;
            }
            best_tau = Some(tau);
            break;
        }
        tau += 1;
    }

    // Fallback: global minimum if still reasonably periodic (< 0.34)
    let tau_idx = match best_tau {
        Some(t) => t,
        None => {
            let (t, val) = (min_lag..max_lag)
                .map(|t| (t, cmndf[t]))
                .min_by(|a, b| a.1.total_cmp(&b.1))?;
            if val > 0.34 {
                return None;
            }
            t
        }
    };

    // 5. Parabolic interpolation around tau_idx for sub-sample frequency precision
    let refined_tau = if tau_idx > min_lag && tau_idx + 1 < max_lag {
        let a = cmndf[tau_idx - 1];
        let b = cmndf[tau_idx];
        let c = cmndf[tau_idx + 1];
        let denom = 2.0 * (2.0 * b - a - c);
        if denom.abs() > 1e-6 {
            (tau_idx as f32) + (a - c) / denom
        } else {
            tau_idx as f32
        }
    } else {
        tau_idx as f32
    };

    if refined_tau <= 1.0 {
        return None;
    }
    let hz = sample_rate / refined_tau;
    if (75.0..=350.0).contains(&hz) {
        Some(hz)
    } else {
        None
    }
}

/// Classifies a single subtitle cue's audio slice (`16 kHz` mono PCM `f32`) into Male/Female
/// using the median pitch across up to 14 evenly spaced voiced frames.
pub fn classify_cue_pcm_gender(
    pcm: &[f32],
    sample_rate: f32,
) -> Option<(DetectedGender, f32)> {
    const FRAME_LEN: usize = 512; // 32ms @ 16kHz
    if pcm.len() < FRAME_LEN {
        return None;
    }
    let max_start = pcm.len() - FRAME_LEN;
    let num_probes = 14usize.min((pcm.len() / (FRAME_LEN / 2)).max(1));
    let step = if num_probes > 1 {
        max_start / (num_probes - 1)
    } else {
        0
    };

    let mut pitches: Vec<f32> = Vec::with_capacity(num_probes);
    for i in 0..num_probes {
        let start = (i * step).min(max_start);
        if let Some(hz) = estimate_frame_pitch_hz(&pcm[start..start + FRAME_LEN], sample_rate) {
            pitches.push(hz);
        }
    }
    if pitches.len() < 2 {
        return None;
    }
    pitches.sort_by(|a, b| a.total_cmp(b));
    let median_hz = pitches[pitches.len() / 2];

    if median_hz <= 165.0 {
        Some((DetectedGender::Male, median_hz))
    } else if median_hz >= 180.0 {
        Some((DetectedGender::Female, median_hz))
    } else {
        None // 165..180 Hz borderline range — avoid false flips
    }
}

/// Decodes a media file (or its separated `_vocals.wav` stem if present!) into mono 16 kHz PCM
/// and detects Male `(M)` / Female `(F)` speaker gender tags across all non-music cues.
///
/// Returns `(Vec<(cue_index, actor_string)>, VoiceGenderReport)` so callers can apply updates
/// with full Undo support.
pub fn detect_voice_genders_for_segments(
    media_path: &Path,
    segments: &[TranscriptSegment],
    overwrite_existing: bool,
) -> Result<(Vec<(usize, String)>, VoiceGenderReport)> {
    if !media_path.exists() {
        bail!("Media file not found: {}", media_path.display());
    }
    if segments.is_empty() {
        return Ok((Vec::new(), VoiceGenderReport::default()));
    }

    // Prefer already-separated vocals stem if saved next to the video (cleaner pitch!)
    let stem_path = media_path
        .file_stem()
        .and_then(|s| s.to_str())
        .map(|st| media_path.with_file_name(format!("{st}_vocals.wav")))
        .filter(|p| p.exists());
    let audio_src = stem_path.as_deref().unwrap_or(media_path);

    // Decode mono 16 kHz 16-bit PCM via FFmpeg in one fast streaming pass
    let out = Command::new(crate::downloads::resolve_ffmpeg_bin())
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-i",
        ])
        .arg(audio_src)
        .args([
            "-vn",
            "-ac",
            "1",
            "-ar",
            "16000",
            "-f",
            "s16le",
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .context("Failed to run ffmpeg for voice pitch decoding")?;

    if !out.status.success() || out.stdout.len() < 1024 {
        let err = String::from_utf8_lossy(&out.stderr);
        bail!("Could not decode audio for voice gender detection: {}", err.trim());
    }

    let pcm: Vec<f32> = out
        .stdout
        .chunks_exact(2)
        .map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0)
        .collect();

    const SR: f32 = 16000.0;
    let mut updates: Vec<(usize, String)> = Vec::new();
    let mut report = VoiceGenderReport::default();
    let mut male_sum = 0.0f32;
    let mut female_sum = 0.0f32;

    for seg in segments {
        if seg.is_music {
            report.skipped_music += 1;
            continue;
        }
        let existing = seg.actor.as_deref().map(str::trim).unwrap_or("");
        if !overwrite_existing && (existing.ends_with("(M)") || existing.ends_with("(F)")) {
            report.preserved_existing += 1;
            continue;
        }

        let start_s = ((seg.start_ms.max(0) as f64) / 1000.0 * (SR as f64)).round() as usize;
        let end_s = ((seg.end_ms.max(seg.start_ms) as f64) / 1000.0 * (SR as f64)).round() as usize;
        if start_s >= pcm.len() || end_s <= start_s + 512 {
            report.ambiguous += 1;
            continue;
        }
        let slice = &pcm[start_s..end_s.min(pcm.len())];
        match classify_cue_pcm_gender(slice, SR) {
            Some((gender, hz)) => {
                match gender {
                    DetectedGender::Male => {
                        report.tagged_male += 1;
                        male_sum += hz;
                    }
                    DetectedGender::Female => {
                        report.tagged_female += 1;
                        female_sum += hz;
                    }
                }
                let base = existing
                    .trim_end_matches("(M)")
                    .trim_end_matches("(F)")
                    .trim();
                let new_actor = if base.is_empty() {
                    gender.default_speaker().to_string()
                } else {
                    format!("{base} {}", gender.tag_suffix())
                };
                updates.push((seg.index, new_actor));
            }
            None => {
                report.ambiguous += 1;
            }
        }
    }

    if report.tagged_male > 0 {
        report.avg_male_hz = male_sum / (report.tagged_male as f32);
    }
    if report.tagged_female > 0 {
        report.avg_female_hz = female_sum / (report.tagged_female as f32);
    }

    Ok((updates, report))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synth_voice(hz: f32, sr: f32, dur_s: f32) -> Vec<f32> {
        let len = (sr * dur_s) as usize;
        (0..len)
            .map(|i| {
                let t = i as f32 / sr;
                // Fundamental + 2nd & 3rd vocal harmonics
                0.55 * (2.0 * std::f32::consts::PI * hz * t).sin()
                    + 0.25 * (2.0 * std::f32::consts::PI * 2.0 * hz * t).sin()
                    + 0.12 * (2.0 * std::f32::consts::PI * 3.0 * hz * t).sin()
            })
            .collect()
    }

    #[test]
    fn test_voice_gender_pitch_dsp_classifies_male_and_female() {
        let male_pcm = synth_voice(118.0, 16000.0, 1.0);
        let (mg, mhz) = classify_cue_pcm_gender(&male_pcm, 16000.0).expect("male voice");
        assert_eq!(mg, DetectedGender::Male);
        assert!((mhz - 118.0).abs() < 3.0, "expected ~118Hz, got {mhz}");

        let female_pcm = synth_voice(224.0, 16000.0, 1.0);
        let (fg, fhz) = classify_cue_pcm_gender(&female_pcm, 16000.0).expect("female voice");
        assert_eq!(fg, DetectedGender::Female);
        assert!((fhz - 224.0).abs() < 4.0, "expected ~224Hz, got {fhz}");

        let silence = vec![0.0f32; 8000];
        assert!(classify_cue_pcm_gender(&silence, 16000.0).is_none());
    }
}
