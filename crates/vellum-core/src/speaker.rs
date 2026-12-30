use crate::subtitle::TranscriptSegment;
use anyhow::{Context, Result, bail};
use rustfft::{FftPlanner, num_complex::Complex};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::process::{Command, Stdio};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
pub fn classify_cue_pcm_gender(pcm: &[f32], sample_rate: f32) -> Option<(DetectedGender, f32)> {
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
        .args(["-hide_banner", "-loglevel", "error", "-i"])
        .arg(audio_src)
        .args(["-vn", "-ac", "1", "-ar", "16000", "-f", "s16le", "pipe:1"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .context("Failed to run ffmpeg for voice pitch decoding")?;

    if !out.status.success() || out.stdout.len() < 1024 {
        let err = String::from_utf8_lossy(&out.stderr);
        bail!(
            "Could not decode audio for voice gender detection: {}",
            err.trim()
        );
    }

    let pcm: Vec<f32> = out
        .stdout
        .as_chunks::<2>()
        .0
        .iter()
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

// ─── Named-Character Speaker Diarization (Acoustic Voice Embeddings & Clustering) ─

/// High-contrast broadcast speaker palette (RGB + `#RRGGBB`) for UI pills & optional `.ASS` color-coding.
pub const SPEAKER_PALETTE: &[((u8, u8, u8), &str)] = &[
    ((255, 214, 92), "#FFD65C"),  // Gold
    ((96, 205, 255), "#60CDFF"),  // Sky
    ((94, 234, 160), "#5EEAA0"),  // Emerald
    ((251, 130, 168), "#FB82A8"), // Rose
    ((186, 148, 255), "#BA94FF"), // Lavender
    ((255, 168, 92), "#FFA85C"),  // Amber
    ((94, 234, 212), "#5EEAD4"),  // Teal
    ((253, 164, 114), "#FDA472"), // Coral
];

/// Deterministic RGB color for any character/speaker label (strips trailing `(M)`/`(F)` so
/// `"Sultan Mehmed (M)"` and `"Sultan Mehmed"` always map to the same color!).
pub fn speaker_palette_color(actor: &str) -> (u8, u8, u8) {
    let clean = strip_gender_suffix(actor).to_lowercase();
    if clean.is_empty() {
        return (220, 220, 230);
    }
    // FNV-1a 32-bit hash for stable deterministic speaker colors across sessions
    let mut hash: u32 = 2166136261;
    for b in clean.as_bytes() {
        hash ^= *b as u32;
        hash = hash.wrapping_mul(16777619);
    }
    SPEAKER_PALETTE[(hash as usize) % SPEAKER_PALETTE.len()].0
}

/// Returns an `.ASS` primary color override tag (`{\1c&H00BBGGRR&}`) for `actor`.
pub fn speaker_ass_color_tag(actor: &str) -> String {
    let (r, g, b) = speaker_palette_color(actor);
    format!("{{\\1c&H00{b:02X}{g:02X}{r:02X}&}}")
}

pub fn strip_gender_suffix(actor: &str) -> &str {
    actor
        .trim()
        .trim_end_matches("(M)")
        .trim_end_matches("(F)")
        .trim()
}

pub fn extract_gender_suffix(actor: &str) -> Option<DetectedGender> {
    let t = actor.trim();
    if t.ends_with("(M)") {
        Some(DetectedGender::Male)
    } else if t.ends_with("(F)") {
        Some(DetectedGender::Female)
    } else {
        None
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SpeakerCluster {
    pub id: usize,
    pub label: String,
    pub gender: Option<DetectedGender>,
    pub cue_indices: Vec<usize>,
    pub avg_hz: f32,
    pub rgb: (u8, u8, u8),
}

#[derive(Clone, Debug, Default)]
pub struct DiarizationReport {
    pub clusters: Vec<SpeakerCluster>,
    pub tagged_cues: usize,
    pub skipped_music: usize,
}

/// 16-dimensional L2-normalized acoustic voice timbre embedding (log-F0, spectral centroid,
/// rolloff, ZCR, and 12 Bark/Mel-spaced log-energy vocal-tract formant bands).
#[derive(Clone, Debug)]
pub struct VoiceEmbedding {
    pub vec: [f32; 16],
    pub pitch_hz: Option<f32>,
    pub gender: Option<DetectedGender>,
}

impl VoiceEmbedding {
    pub fn cosine(&self, other: &Self) -> f32 {
        self.vec
            .iter()
            .zip(other.vec.iter())
            .map(|(a, b)| a * b)
            .sum::<f32>()
    }
}

/// Extracts a pure-Rust 16-dim acoustic voice embedding from 16 kHz mono PCM using FFT formant bands + YIN pitch.
pub fn extract_voice_embedding(pcm: &[f32], sample_rate: f32) -> Option<VoiceEmbedding> {
    const N: usize = 512; // 32ms @ 16kHz -> 31.25 Hz / bin
    if pcm.len() < N {
        return None;
    }
    let pitch_info = classify_cue_pcm_gender(pcm, sample_rate);
    let (gender, pitch_hz) = match pitch_info {
        Some((g, hz)) => (Some(g), Some(hz)),
        None => (None, None),
    };

    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(N);
    let hann: Vec<f32> = (0..N)
        .map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * (i as f32) / (N as f32)).cos())
        .collect();

    // 12 vocal formant frequency band edges (Hz) from 120 Hz up to 7400 Hz
    const EDGES_HZ: [f32; 13] = [
        120.0, 220.0, 360.0, 540.0, 780.0, 1100.0, 1500.0, 2000.0, 2650.0, 3450.0, 4450.0, 5750.0,
        7400.0,
    ];
    let bin_hz = sample_rate / (N as f32);

    let max_start = pcm.len() - N;
    let num_frames = 18usize.min((pcm.len() / (N / 2)).max(1));
    let step = if num_frames > 1 {
        max_start / (num_frames - 1)
    } else {
        0
    };

    let mut band_acc = [0.0f32; 12];
    let mut centroid_acc = 0.0f32;
    let mut rolloff_acc = 0.0f32;
    let mut zcr_acc = 0.0f32;
    let mut active_frames = 0usize;

    let mut buf = vec![Complex::new(0.0f32, 0.0); N];
    for fi in 0..num_frames {
        let s0 = (fi * step).min(max_start);
        let frame = &pcm[s0..s0 + N];
        let rms = (frame.iter().map(|x| x * x).sum::<f32>() / (N as f32)).sqrt();
        if rms < 0.012 {
            continue;
        }
        active_frames += 1;

        let mut zc = 0usize;
        for j in 1..N {
            if (frame[j - 1] >= 0.0) != (frame[j] >= 0.0) {
                zc += 1;
            }
        }
        zcr_acc += zc as f32 / (N as f32);

        for j in 0..N {
            buf[j] = Complex::new(frame[j] * hann[j], 0.0);
        }
        fft.process(&mut buf);

        let mut mags = [0.0f32; N / 2];
        let mut mag_sum = 0.0f32;
        let mut weighted_hz = 0.0f32;
        for k in 1..(N / 2) {
            let m = buf[k].norm();
            mags[k] = m;
            mag_sum += m;
            weighted_hz += m * (k as f32) * bin_hz;
        }
        if mag_sum > 1e-6 {
            centroid_acc += (weighted_hz / mag_sum) / 4000.0;
            let thresh = mag_sum * 0.85;
            let mut run = 0.0f32;
            let mut ro_hz = 4000.0f32;
            for k in 1..(N / 2) {
                run += mags[k];
                if run >= thresh {
                    ro_hz = (k as f32) * bin_hz;
                    break;
                }
            }
            rolloff_acc += ro_hz / 6000.0;
        }

        // Log-energy in each formant band (normalized per-frame to be volume-invariant!)
        let mut frame_bands = [0.0f32; 12];
        let mut fb_mean = 0.0f32;
        for b in 0..12 {
            let k0 = ((EDGES_HZ[b] / bin_hz).floor() as usize).clamp(1, N / 2 - 1);
            let k1 = ((EDGES_HZ[b + 1] / bin_hz).ceil() as usize).clamp(k0 + 1, N / 2);
            let mut e = 0.0f32;
            for k in k0..k1 {
                e += mags[k] * mags[k];
            }
            let log_e = (e / ((k1 - k0) as f32) + 1e-7).ln();
            frame_bands[b] = log_e;
            fb_mean += log_e;
        }
        fb_mean /= 12.0;
        for b in 0..12 {
            band_acc[b] += frame_bands[b] - fb_mean;
        }
    }

    if active_frames == 0 {
        return None;
    }
    let inv = 1.0 / (active_frames as f32);
    let mut raw = [0.0f32; 16];
    // Pitch feature weighted strongly so voices with distinct register separate cleanly
    let norm_pitch = pitch_hz
        .map(|hz| ((hz.ln() - 165.0f32.ln()) / 0.35).clamp(-2.5, 2.5) * 2.2)
        .unwrap_or(0.0);
    raw[0] = norm_pitch;
    raw[1] = (centroid_acc * inv - 0.35) * 2.0;
    raw[2] = (rolloff_acc * inv - 0.45) * 1.5;
    raw[3] = (zcr_acc * inv - 0.08) * 3.0;
    for b in 0..12 {
        raw[4 + b] = band_acc[b] * inv * 0.45;
    }

    let norm = raw.iter().map(|v| v * v).sum::<f32>().sqrt();
    if norm < 1e-6 {
        return None;
    }
    for v in &mut raw {
        *v /= norm;
    }
    Some(VoiceEmbedding {
        vec: raw,
        pitch_hz,
        gender,
    })
}

/// Clusters `(cue_index, VoiceEmbedding)` pairs into distinct speaker clusters using gender-aware
/// cosine-similarity centroid clustering + 1 refinement assignment pass.
pub fn cluster_voice_embeddings(
    items: &[(usize, VoiceEmbedding)],
    max_speakers: usize,
    similarity_threshold: f32,
) -> Vec<SpeakerCluster> {
    if items.is_empty() {
        return Vec::new();
    }
    let max_k = max_speakers.clamp(2, 16);
    let thresh = similarity_threshold.clamp(0.55, 0.96);

    struct AccCluster {
        centroid: [f32; 16],
        sum_vec: [f32; 16],
        members: Vec<usize>, // index into `items`
        male_votes: usize,
        female_votes: usize,
        hz_sum: f32,
        hz_cnt: usize,
    }

    impl AccCluster {
        fn new(item_i: usize, emb: &VoiceEmbedding) -> Self {
            Self {
                centroid: emb.vec,
                sum_vec: emb.vec,
                members: vec![item_i],
                male_votes: usize::from(emb.gender == Some(DetectedGender::Male)),
                female_votes: usize::from(emb.gender == Some(DetectedGender::Female)),
                hz_sum: emb.pitch_hz.unwrap_or(0.0),
                hz_cnt: usize::from(emb.pitch_hz.is_some()),
            }
        }

        fn add(&mut self, item_i: usize, emb: &VoiceEmbedding) {
            self.members.push(item_i);
            for (s, v) in self.sum_vec.iter_mut().zip(emb.vec.iter()) {
                *s += *v;
            }
            let norm = self
                .sum_vec
                .iter()
                .map(|v| v * v)
                .sum::<f32>()
                .sqrt()
                .max(1e-6);
            for (c, s) in self.centroid.iter_mut().zip(self.sum_vec.iter()) {
                *c = *s / norm;
            }
            if emb.gender == Some(DetectedGender::Male) {
                self.male_votes += 1;
            } else if emb.gender == Some(DetectedGender::Female) {
                self.female_votes += 1;
            }
            if let Some(hz) = emb.pitch_hz {
                self.hz_sum += hz;
                self.hz_cnt += 1;
            }
        }

        fn gender(&self) -> Option<DetectedGender> {
            if self.male_votes > self.female_votes {
                Some(DetectedGender::Male)
            } else if self.female_votes > self.male_votes {
                Some(DetectedGender::Female)
            } else {
                None
            }
        }

        fn sim(&self, emb: &VoiceEmbedding) -> f32 {
            let dot = self
                .centroid
                .iter()
                .zip(emb.vec.iter())
                .map(|(a, b)| a * b)
                .sum::<f32>();
            // Penalize cross-gender assignment so male & female actors never merge into one cluster!
            match (self.gender(), emb.gender) {
                (Some(a), Some(b)) if a != b => dot - 0.55,
                _ => dot,
            }
        }
    }

    let mut clusters: Vec<AccCluster> = Vec::new();
    for (idx, (_, emb)) in items.iter().enumerate() {
        let best = clusters
            .iter()
            .enumerate()
            .map(|(ci, cl)| (ci, cl.sim(emb)))
            .max_by(|a, b| a.1.total_cmp(&b.1));
        match best {
            Some((ci, score)) if score >= thresh || clusters.len() >= max_k => {
                clusters[ci].add(idx, emb);
            }
            _ => {
                clusters.push(AccCluster::new(idx, emb));
            }
        }
    }

    // One k-means-style refinement pass using final centroids for crisper speaker boundaries
    if clusters.len() > 1 {
        let centroids: Vec<([f32; 16], Option<DetectedGender>)> =
            clusters.iter().map(|c| (c.centroid, c.gender())).collect();
        let mut refined: Vec<Option<AccCluster>> = (0..centroids.len()).map(|_| None).collect();
        for (idx, (_, emb)) in items.iter().enumerate() {
            let best_ci = centroids
                .iter()
                .enumerate()
                .map(|(ci, (cen, cg))| {
                    let mut dot: f32 = cen.iter().zip(emb.vec.iter()).map(|(a, b)| a * b).sum();
                    if let (Some(a), Some(b)) = (*cg, emb.gender) {
                        if a != b {
                            dot -= 0.55;
                        }
                    }
                    (ci, dot)
                })
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(ci, _)| ci)
                .unwrap_or(0);
            if let Some(ref mut cl) = refined[best_ci] {
                cl.add(idx, emb);
            } else {
                refined[best_ci] = Some(AccCluster::new(idx, emb));
            }
        }
        clusters = refined.into_iter().flatten().collect();
    }

    // Sort clusters by cue count descending so Speaker 1 is the lead character!
    clusters.sort_by_key(|c| std::cmp::Reverse(c.members.len()));

    clusters
        .into_iter()
        .enumerate()
        .map(|(i, cl)| {
            let gender = cl.gender();
            let suffix = gender
                .map(|g| format!(" {}", g.tag_suffix()))
                .unwrap_or_default();
            let label = format!("Speaker {}{suffix}", i + 1);
            let cue_indices = cl.members.iter().map(|&mi| items[mi].0).collect();
            let avg_hz = if cl.hz_cnt > 0 {
                cl.hz_sum / (cl.hz_cnt as f32)
            } else {
                0.0
            };
            let rgb = speaker_palette_color(&label);
            SpeakerCluster {
                id: i + 1,
                label,
                gender,
                cue_indices,
                avg_hz,
                rgb,
            }
        })
        .collect()
}

/// Runs full local speaker diarization on `media_path` (preferring `_vocals.wav` stem if present),
/// clustering dialogue cues by acoustic voice embeddings into `Speaker 1 (M)`, `Speaker 2 (F)`, etc.
pub fn diarize_speakers_for_segments(
    media_path: &Path,
    segments: &[TranscriptSegment],
    max_speakers: usize,
    similarity_threshold: f32,
) -> Result<(Vec<(usize, String)>, DiarizationReport)> {
    if !media_path.exists() {
        bail!("Media file not found: {}", media_path.display());
    }
    if segments.is_empty() {
        return Ok((Vec::new(), DiarizationReport::default()));
    }

    let stem_path = media_path
        .file_stem()
        .and_then(|s| s.to_str())
        .map(|st| media_path.with_file_name(format!("{st}_vocals.wav")))
        .filter(|p| p.exists());
    let audio_src = stem_path.as_deref().unwrap_or(media_path);

    let out = Command::new(crate::downloads::resolve_ffmpeg_bin())
        .args(["-hide_banner", "-loglevel", "error", "-i"])
        .arg(audio_src)
        .args(["-vn", "-ac", "1", "-ar", "16000", "-f", "s16le", "pipe:1"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .context("Failed to run ffmpeg for speaker diarization")?;

    if !out.status.success() || out.stdout.len() < 1024 {
        let err = String::from_utf8_lossy(&out.stderr);
        bail!(
            "Could not decode audio for speaker diarization: {}",
            err.trim()
        );
    }

    let pcm: Vec<f32> = out
        .stdout
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0)
        .collect();

    const SR: f32 = 16000.0;
    let mut skipped_music = 0usize;
    let mut embedded: Vec<(usize, VoiceEmbedding)> = Vec::new();

    for seg in segments {
        if seg.is_music {
            skipped_music += 1;
            continue;
        }
        let start_s = ((seg.start_ms.max(0) as f64) / 1000.0 * (SR as f64)).round() as usize;
        let end_s = ((seg.end_ms.max(seg.start_ms) as f64) / 1000.0 * (SR as f64)).round() as usize;
        if start_s >= pcm.len() || end_s <= start_s + 512 {
            continue;
        }
        let slice = &pcm[start_s..end_s.min(pcm.len())];
        if let Some(emb) = extract_voice_embedding(slice, SR) {
            embedded.push((seg.index, emb));
        }
    }

    let clusters = cluster_voice_embeddings(&embedded, max_speakers, similarity_threshold);
    let mut updates = Vec::new();
    for cl in &clusters {
        for &cue_idx in &cl.cue_indices {
            updates.push((cue_idx, cl.label.clone()));
        }
    }
    let tagged_cues = updates.len();
    Ok((
        updates,
        DiarizationReport {
            clusters,
            tagged_cues,
            skipped_music,
        },
    ))
}

/// Renames all cues assigned to `old_label` into `new_name` (preserving `(M)`/`(F)` suffix
/// automatically if `new_name` doesn't already specify one). Returns number of cues updated.
pub fn rename_speaker_in_segments(
    segments: &mut [TranscriptSegment],
    old_label: &str,
    new_name: &str,
) -> usize {
    let old_trim = old_label.trim();
    let new_trim = new_name.trim();
    if old_trim.is_empty() || new_trim.is_empty() {
        return 0;
    }
    let final_actor = if extract_gender_suffix(new_trim).is_some() {
        new_trim.to_string()
    } else if let Some(g) = extract_gender_suffix(old_trim) {
        format!("{new_trim} {}", g.tag_suffix())
    } else {
        new_trim.to_string()
    };

    let mut count = 0usize;
    for seg in segments.iter_mut() {
        if seg
            .actor
            .as_deref()
            .map(str::trim)
            .is_some_and(|a| a.eq_ignore_ascii_case(old_trim))
        {
            seg.actor = Some(final_actor.clone());
            count += 1;
        }
    }
    count
}

/// Summarizes all distinct speakers currently tagged across `segments` (sorted by cue count desc).
pub fn summarize_speakers(segments: &[TranscriptSegment]) -> Vec<SpeakerCluster> {
    let mut map: HashMap<String, Vec<usize>> = HashMap::new();
    for seg in segments {
        if let Some(actor) = seg
            .actor
            .as_deref()
            .map(str::trim)
            .filter(|a| !a.is_empty())
        {
            map.entry(actor.to_string()).or_default().push(seg.index);
        }
    }
    let mut out: Vec<SpeakerCluster> = map
        .into_iter()
        .map(|(label, cue_indices)| {
            let gender = extract_gender_suffix(&label);
            let rgb = speaker_palette_color(&label);
            SpeakerCluster {
                id: 0,
                label,
                gender,
                cue_indices,
                avg_hz: 0.0,
                rgb,
            }
        })
        .collect();
    out.sort_by(|a, b| {
        b.cue_indices
            .len()
            .cmp(&a.cue_indices.len())
            .then_with(|| a.label.cmp(&b.label))
    });
    for (i, cl) in out.iter_mut().enumerate() {
        cl.id = i + 1;
    }
    out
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

    fn synth_formant_voice(hz: f32, formant_hz: f32, sr: f32, dur_s: f32) -> Vec<f32> {
        let len = (sr * dur_s) as usize;
        (0..len)
            .map(|i| {
                let t = i as f32 / sr;
                0.50 * (2.0 * std::f32::consts::PI * hz * t).sin()
                    + 0.22 * (2.0 * std::f32::consts::PI * 2.0 * hz * t).sin()
                    + 0.35 * (2.0 * std::f32::consts::PI * formant_hz * t).sin()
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

    #[test]
    fn test_speaker_diarization_clustering_rename_and_color_tags() {
        // Two distinct speakers: Deep Male (105 Hz, dark formant 650 Hz) vs Female (235 Hz, bright formant 2400 Hz)
        let v1_a =
            extract_voice_embedding(&synth_formant_voice(105.0, 650.0, 16000.0, 0.8), 16000.0)
                .expect("v1_a");
        let v1_b =
            extract_voice_embedding(&synth_formant_voice(108.0, 680.0, 16000.0, 0.8), 16000.0)
                .expect("v1_b");
        let v2_a =
            extract_voice_embedding(&synth_formant_voice(235.0, 2400.0, 16000.0, 0.8), 16000.0)
                .expect("v2_a");

        let clusters = cluster_voice_embeddings(&[(1, v1_a), (2, v2_a), (3, v1_b)], 8, 0.82);
        assert_eq!(
            clusters.len(),
            2,
            "expected 2 distinct speaker clusters, got {clusters:?}"
        );
        assert_eq!(clusters[0].cue_indices, vec![1, 3]);
        assert_eq!(clusters[0].gender, Some(DetectedGender::Male));
        assert_eq!(clusters[1].cue_indices, vec![2]);
        assert_eq!(clusters[1].gender, Some(DetectedGender::Female));

        let mut segs = vec![
            TranscriptSegment {
                index: 1,
                start_ms: 0,
                end_ms: 2000,
                text: "Ferman benimdir.".into(),
                translation: None,
                is_music: false,
                no_speech_prob: 0.0,
                actor: Some("Speaker 1 (M)".into()),
                words: Vec::new(),
            },
            TranscriptSegment {
                index: 2,
                start_ms: 2100,
                end_ms: 4000,
                text: "Hünkarım!".into(),
                translation: None,
                is_music: false,
                no_speech_prob: 0.0,
                actor: Some("Speaker 2 (F)".into()),
                words: Vec::new(),
            },
        ];
        let renamed = rename_speaker_in_segments(&mut segs, "Speaker 1 (M)", "Sultan Mehmed");
        assert_eq!(renamed, 1);
        assert_eq!(segs[0].actor.as_deref(), Some("Sultan Mehmed (M)"));

        // Color tag should be deterministic and valid ASS override
        let tag_a = speaker_ass_color_tag("Sultan Mehmed (M)");
        let tag_b = speaker_ass_color_tag("Sultan Mehmed");
        assert_eq!(tag_a, tag_b);
        assert!(tag_a.starts_with("{\\1c&H00") && tag_a.ends_with("&}"));
    }
}
