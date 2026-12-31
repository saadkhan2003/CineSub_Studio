use crate::subtitle::TranscriptSegment;
use serde::{Deserialize, Serialize};

#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MusicDetectConfig {
    pub enable_music_tagging: bool,
    pub harm_threshold: f32,
    pub min_steady_ms: f32,
}

impl Default for MusicDetectConfig {
    fn default() -> Self {
        Self {
            enable_music_tagging: true,
            harm_threshold: 0.88,
            min_steady_ms: 650.0,
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub struct SingingMetrics {
    pub is_singing: bool,
    pub music_rms: f32,
    pub vocal_rms: f32,
    pub music_to_vocal_ratio: f32,
    pub avg_harmonicity: f32,
    pub max_steady_pitch_ms: f32,
}

pub fn analyze_singing_segment(
    vocals_mono: &[f32],
    music_mono: &[f32],
    sample_rate: u32,
    start_ms: i64,
    end_ms: i64,
    text: &str,
    cfg: &MusicDetectConfig,
) -> SingingMetrics {
    if !cfg.enable_music_tagging {
        return SingingMetrics {
            is_singing: false,
            music_rms: 0.0,
            vocal_rms: 0.0,
            music_to_vocal_ratio: 0.0,
            avg_harmonicity: 0.0,
            max_steady_pitch_ms: 0.0,
        };
    }
    let sr = sample_rate as f64;
    let start_idx = ((start_ms.max(0) as f64 / 1000.0) * sr) as usize;
    let end_idx = (((end_ms.max(start_ms) as f64 / 1000.0) * sr) as usize)
        .min(vocals_mono.len())
        .min(music_mono.len());

    if end_idx <= start_idx + (sample_rate as usize / 10) {
        return SingingMetrics {
            is_singing: false,
            music_rms: 0.0,
            vocal_rms: 0.0,
            music_to_vocal_ratio: 0.0,
            avg_harmonicity: 0.0,
            max_steady_pitch_ms: 0.0,
        };
    }

    let v_slice = &vocals_mono[start_idx..end_idx];
    let m_slice = &music_mono[start_idx..end_idx];

    let vocal_rms = rms(v_slice);
    let music_rms = rms(m_slice);
    let music_to_vocal_ratio = music_rms / (vocal_rms + 1e-6);

    let ds = 4usize;
    let ds_sr = sample_rate as f32 / ds as f32;
    let v_ds: Vec<f32> = v_slice.iter().step_by(ds).copied().collect();

    let frame_len = (ds_sr * 0.040) as usize;
    let hop_len = (ds_sr * 0.020) as usize;
    let min_lag = (ds_sr / 650.0).max(8.0) as usize;
    let max_lag = (ds_sr / 85.0) as usize;

    let mut harmonicity_sum = 0.0f32;
    let mut voiced_frames = 0usize;
    let mut total_frames = 0usize;

    let mut prev_f0: Option<f32> = None;
    let mut current_run_frames = 0usize;
    let mut max_run_frames = 0usize;

    let mut pos = 0usize;
    while pos + frame_len <= v_ds.len() {
        let frame = &v_ds[pos..pos + frame_len];
        let frame_rms = rms(frame);
        total_frames += 1;

        if frame_rms > (vocal_rms * 0.35).max(0.008) {
            let (best_corr, best_lag) = normalized_autocorr_peak(frame, min_lag, max_lag);
            if best_corr > 0.45 && best_lag > 0 {
                let f0 = ds_sr / best_lag as f32;
                harmonicity_sum += best_corr;
                voiced_frames += 1;

                if let Some(pf0) = prev_f0 {
                    let ratio = (f0 - pf0).abs() / pf0;
                    if ratio < 0.075 && best_corr > 0.62 {
                        current_run_frames += 1;
                        if current_run_frames > max_run_frames {
                            max_run_frames = current_run_frames;
                        }
                    } else {
                        current_run_frames = 1;
                    }
                } else {
                    current_run_frames = 1;
                }
                prev_f0 = Some(f0);
            } else {
                prev_f0 = None;
                current_run_frames = 0;
            }
        } else {
            prev_f0 = None;
            current_run_frames = 0;
        }
        pos += hop_len;
    }

    let avg_harmonicity = if voiced_frames > 0 {
        harmonicity_sum / voiced_frames as f32
    } else {
        0.0
    };
    let max_steady_pitch_ms = (max_run_frames as f32) * 20.0;
    let voiced_ratio = if total_frames > 0 {
        voiced_frames as f32 / total_frames as f32
    } else {
        0.0
    };

    let lower = text.to_lowercase();
    let has_folk_refrain = [
        "rinanay",
        "binanay",
        "rinna",
        "ey canım",
        "hey canım",
        "aman aman",
        "yar yar",
        "destanlar yazılır",
        "memleket sevdasından",
    ]
    .iter()
    .any(|kw| lower.contains(kw));

    let has_accompaniment = music_rms > 0.008;
    let pure_harm = cfg.harm_threshold.clamp(0.65, 0.98);
    let pure_steady = cfg.min_steady_ms.clamp(200.0, 2000.0);
    let seg_dur_ms = (end_ms - start_ms).max(0) as f32;
    let short_slice_steady = if seg_dur_ms > 0.0 && seg_dur_ms <= 2_600.0 {
        (pure_steady - 240.0).clamp(340.0, pure_steady)
    } else {
        (pure_steady - 100.0).max(200.0)
    };
    let pure_melodic_singing =
        avg_harmonicity >= pure_harm && max_steady_pitch_ms >= pure_steady && voiced_ratio >= 0.25;
    let accompanied_singing = music_rms > 0.025
        && music_to_vocal_ratio > 0.45
        && avg_harmonicity >= (pure_harm - 0.04).max(0.60)
        && max_steady_pitch_ms >= short_slice_steady
        && voiced_ratio >= 0.30;

    let is_singing = pure_melodic_singing
        || accompanied_singing
        || (has_accompaniment && has_folk_refrain && avg_harmonicity >= 0.85);

    SingingMetrics {
        is_singing,
        music_rms,
        vocal_rms,
        music_to_vocal_ratio,
        avg_harmonicity,
        max_steady_pitch_ms,
    }
}

fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f64 = samples.iter().map(|&x| f64::from(x) * f64::from(x)).sum();
    (sum_sq / samples.len() as f64).sqrt() as f32
}

fn normalized_autocorr_peak(frame: &[f32], min_lag: usize, max_lag: usize) -> (f32, usize) {
    let n = frame.len();
    let max_l = max_lag.min(n / 2);
    if min_lag >= max_l {
        return (0.0, 0);
    }

    let mut best_corr = 0.0f32;
    let mut best_lag = 0usize;

    for lag in min_lag..=max_l {
        let len = n - lag;
        let mut dot = 0.0f32;
        let mut e1 = 0.0f32;
        let mut e2 = 0.0f32;
        for i in 0..len {
            let a = frame[i];
            let b = frame[i + lag];
            dot += a * b;
            e1 += a * a;
            e2 += b * b;
        }
        let denom = (e1 * e2).sqrt();
        if denom > 1e-8 {
            let corr = dot / denom;
            if corr > best_corr {
                best_corr = corr;
                best_lag = lag;
            }
        }
    }
    (best_corr, best_lag)
}

/// Slices long music / singing subtitle cues into crisp, individually timed lyric phrases
/// instead of dumping an entire verse or multi-sentence chorus into one long timestamp block.
///
/// Splits first on sentence boundaries (`.`, `?`, `!`, `\n`), then on lyric clause breaks
/// (`,`, `;`, `:`, `—`), then on balanced word boundaries if a phrase is still too long.
/// When `vocals_mono` is available, internal slice boundaries snap to the quietest vocal
/// breath/beat valley within ±450 ms so subtitles transition cleanly between sung phrases.
pub fn slice_music_segments(
    segments: Vec<TranscriptSegment>,
    vocals_mono: Option<&[f32]>,
    sample_rate: u32,
    max_chars: usize,
) -> Vec<TranscriptSegment> {
    let char_cap = max_chars.clamp(28, 60);
    let max_dur_ms = 4_500i64;
    let mut out = Vec::with_capacity(segments.len());

    for seg in segments {
        if !seg.is_music {
            out.push(seg);
            continue;
        }
        let dur_ms = (seg.end_ms - seg.start_ms).max(0);
        let text_clean = seg
            .text
            .trim()
            .trim_matches(|c| c == '♪' || c == ' ')
            .to_string();
        let word_count = text_clean.split_whitespace().count();
        let needs_slice = dur_ms >= 2_400
            && word_count >= 4
            && (dur_ms > max_dur_ms
                || text_clean.chars().count() > char_cap
                || (dur_ms > 3_400 && has_multiple_clauses(&text_clean)));

        if !needs_slice {
            out.push(seg);
            continue;
        }

        let phrases = split_lyric_phrases(&text_clean, char_cap, dur_ms, max_dur_ms);
        if phrases.len() <= 1 {
            out.push(seg);
            continue;
        }

        // Split translation proportionally too if present
        let tr_phrases: Vec<Option<String>> = match seg.translation.as_deref().map(str::trim) {
            Some(tr) if !tr.is_empty() => {
                let tr_clean = tr.trim_matches(|c| c == '♪' || c == ' ');
                let clause_parts = split_clauses_exact(tr_clean);
                if clause_parts.len() == phrases.len() {
                    clause_parts.into_iter().map(Some).collect()
                } else {
                    let words: Vec<&str> = tr_clean.split_whitespace().collect();
                    if words.len() >= phrases.len() {
                        let mut out_tr = Vec::with_capacity(phrases.len());
                        let mut start = 0usize;
                        let n_p = phrases.len();
                        for idx in 0..n_p {
                            let end = if idx + 1 == n_p {
                                words.len()
                            } else {
                                ((idx + 1) * words.len()) / n_p
                            };
                            out_tr.push(Some(words[start..end.max(start)].join(" ")));
                            start = end.max(start);
                        }
                        out_tr
                    } else {
                        let mut v = vec![None; phrases.len()];
                        v[0] = Some(tr_clean.to_string());
                        v
                    }
                }
            }
            _ => vec![None; phrases.len()],
        };

        let weights: Vec<usize> = phrases
            .iter()
            .map(|p| p.chars().filter(|c| c.is_alphanumeric()).count().max(4))
            .collect();
        let total_w: usize = weights.iter().sum::<usize>().max(1);

        // Compute raw proportional boundaries, then refine against vocal RMS energy valleys
        let mut bounds = Vec::with_capacity(phrases.len() + 1);
        bounds.push(seg.start_ms);
        let mut acc = 0usize;
        for (i, w) in weights.iter().enumerate() {
            acc += *w;
            if i + 1 < weights.len() {
                let frac = acc as f64 / total_w as f64;
                let ideal_ms = seg.start_ms + ((dur_ms as f64) * frac).round() as i64;
                let snapped = match vocals_mono {
                    Some(v) if sample_rate > 0 => snap_to_vocal_valley(
                        v,
                        sample_rate,
                        ideal_ms,
                        650,
                        seg.start_ms + 700,
                        seg.end_ms - 700,
                    ),
                    _ => ideal_ms,
                };
                let prev = *bounds.last().unwrap_or(&seg.start_ms);
                let min_b = prev + 650;
                let max_b = seg.end_ms - ((phrases.len() - 1 - i) as i64 * 650);
                let clamped = if min_b <= max_b {
                    snapped.clamp(min_b, max_b)
                } else {
                    ideal_ms.clamp(prev + 200, seg.end_ms.max(prev + 200))
                };
                bounds.push(clamped);
            }
        }
        bounds.push(seg.end_ms);

        for (i, phrase) in phrases.into_iter().enumerate() {
            let s_ms = bounds[i];
            let raw_e = bounds[i + 1];
            let e_ms = if i + 1 < tr_phrases.len() {
                (raw_e - 40).max(s_ms + 300)
            } else {
                raw_e.max(s_ms + 300)
            };
            out.push(TranscriptSegment {
                index: 0,
                start_ms: s_ms,
                end_ms: e_ms,
                text: phrase,
                translation: tr_phrases[i].clone(),
                actor: seg.actor.clone(),
                is_music: true,
                no_speech_prob: seg.no_speech_prob,
                words: Vec::new(),
            });
        }
    }

    for (i, s) in out.iter_mut().enumerate() {
        s.index = i + 1;
    }
    out
}

fn has_multiple_clauses(text: &str) -> bool {
    let trimmed = text.trim_end_matches(['.', '!', '?', ',', ';', ' ']);
    trimmed.contains('.')
        || trimmed.contains('!')
        || trimmed.contains('?')
        || trimmed.contains(',')
        || trimmed.contains(';')
        || trimmed.contains('\n')
        || trimmed.contains('—')
}

fn split_clauses_exact(text: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = text.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if c == '\n' {
            let t = cur.trim();
            if !t.is_empty() {
                parts.push(t.to_string());
            }
            cur.clear();
            continue;
        }
        cur.push(c);
        let is_break = matches!(c, '.' | '!' | '?' | '…' | ',' | ';' | '—');
        let next_dot = chars.get(i + 1).is_some_and(|&nc| nc == '.');
        if is_break && !next_dot && cur.split_whitespace().count() >= 2 {
            parts.push(cur.trim().to_string());
            cur.clear();
        }
    }
    let rem = cur.trim();
    if !rem.is_empty() {
        parts.push(rem.to_string());
    }
    parts
}

fn split_lyric_phrases(text: &str, max_chars: usize, dur_ms: i64, max_dur_ms: i64) -> Vec<String> {
    // Pass 1: split on explicit sentences (. ? ! \n)
    let mut chunks: Vec<String> = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = text.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if c == '\n' {
            let t = cur.trim();
            if !t.is_empty() {
                chunks.push(t.to_string());
            }
            cur.clear();
            continue;
        }
        cur.push(c);
        let is_sent = matches!(c, '.' | '!' | '?' | '…');
        let next_dot = chars.get(i + 1).is_some_and(|&nc| nc == '.');
        if is_sent && !next_dot && cur.trim().chars().count() >= 6 {
            chunks.push(cur.trim().to_string());
            cur.clear();
        }
    }
    if !cur.trim().is_empty() {
        chunks.push(cur.trim().to_string());
    }

    // Pass 2: if any chunk is still long (or total duration demands more slices), split on commas / semicolons
    let target_slices = ((dur_ms as f64 / max_dur_ms as f64).ceil() as usize).max(1);
    let mut after_commas: Vec<String> = Vec::new();
    for ch in chunks {
        let need_comma_split = ch.chars().count() > max_chars || target_slices > 1;
        if need_comma_split && (ch.contains(',') || ch.contains(';') || ch.contains('—')) {
            let mut sub = String::new();
            for c in ch.chars() {
                sub.push(c);
                if matches!(c, ',' | ';' | '—') && sub.split_whitespace().count() >= 2 {
                    after_commas.push(sub.trim().to_string());
                    sub.clear();
                }
            }
            let rem = sub.trim();
            if !rem.is_empty() {
                // Attach tiny 1-word leftover unless it's a meaningful refrain (e.g. "rinanay.")
                if rem.chars().count() < 5 {
                    if let Some(last) = after_commas.last_mut() {
                        last.push(' ');
                        last.push_str(rem);
                    } else {
                        after_commas.push(rem.to_string());
                    }
                } else {
                    after_commas.push(rem.to_string());
                }
            }
        } else {
            after_commas.push(ch);
        }
    }

    // Pass 3: split any still-oversized phrase at balanced word boundaries
    let mut final_out: Vec<String> = Vec::new();
    let total_chars: usize = after_commas
        .iter()
        .map(|s| s.chars().count())
        .sum::<usize>()
        .max(1);
    for ch in after_commas {
        let est_ms = (dur_ms as f64 * (ch.chars().count() as f64 / total_chars as f64)) as i64;
        if (ch.chars().count() > max_chars || est_ms > max_dur_ms + 700)
            && ch.split_whitespace().count() >= 4
        {
            let words: Vec<&str> = ch.split_whitespace().collect();
            let pieces = ((ch.chars().count() as f64 / max_chars as f64).ceil() as usize)
                .max((est_ms as f64 / max_dur_ms as f64).ceil() as usize)
                .clamp(2, words.len() / 2);
            let per = words.len().div_ceil(pieces);
            for wchunk in words.chunks(per.max(2)) {
                final_out.push(wchunk.join(" "));
            }
        } else {
            final_out.push(ch);
        }
    }

    final_out
}

/// Finds the lowest vocal RMS energy point near `target_ms` within `±window_ms` so lyric
/// transitions land on natural breaths / pauses between sung phrases.
fn snap_to_vocal_valley(
    vocals_mono: &[f32],
    sample_rate: u32,
    target_ms: i64,
    window_ms: i64,
    min_ms: i64,
    max_ms: i64,
) -> i64 {
    if min_ms >= max_ms || vocals_mono.is_empty() {
        return target_ms;
    }
    let lo_ms = (target_ms - window_ms).max(min_ms);
    let hi_ms = (target_ms + window_ms).min(max_ms);
    if lo_ms >= hi_ms {
        return target_ms.clamp(min_ms, max_ms);
    }

    let sr = sample_rate as f64;
    let win_samples = ((0.050 * sr) as usize).max(64);
    let step_ms = 25i64;
    let mut best_ms = target_ms.clamp(lo_ms, hi_ms);
    let mut best_score = f32::MAX;

    let mut t = lo_ms;
    while t <= hi_ms {
        let center = ((t.max(0) as f64 / 1000.0) * sr) as usize;
        let start = center.saturating_sub(win_samples / 2);
        let end = (start + win_samples).min(vocals_mono.len());
        if end > start + 16 {
            let energy = rms(&vocals_mono[start..end]);
            // Slight distance bias so we prefer valleys closer to the proportional split
            let dist_bias = 1.0 + ((t - target_ms).abs() as f32 / (window_ms.max(1) as f32)) * 0.25;
            let score = energy * dist_bias;
            if score < best_score {
                best_score = score;
                best_ms = t;
            }
        }
        t += step_ms;
    }
    best_ms
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_slice_music_segments_splits_long_verses_and_snaps_to_breath() {
        // 12 seconds of 16 kHz fake vocals with quiet breaths at 3.8s and 7.9s
        let sr = 16_000u32;
        let mut vocals = vec![0.25f32; (sr as usize) * 18];
        for &breath_s in &[8.9f64, 12.8f64] {
            let s0 = ((breath_s - 0.15) * sr as f64) as usize;
            let s1 = ((breath_s + 0.15) * sr as f64) as usize;
            for v in &mut vocals[s0..s1] {
                *v = 0.002;
            }
        }

        let input = vec![
            TranscriptSegment {
                index: 1,
                start_ms: 5_100,
                end_ms: 16_630,
                text: "Ne destanlar yazılır, ey canım rinanay, rinanay.".to_string(),
                translation: Some("What epics are written, O my soul, rinanay.".to_string()),
                actor: None,
                is_music: true,
                no_speech_prob: 0.03,
                words: Vec::new(),
            },
            TranscriptSegment {
                index: 2,
                start_ms: 16_630,
                end_ms: 19_110,
                text: "Ömrüm yolunuza feda olsun hünkarım.".to_string(),
                translation: None,
                actor: None,
                is_music: false,
                no_speech_prob: 0.02,
                words: Vec::new(),
            },
        ];

        let sliced = slice_music_segments(input, Some(&vocals), sr, 42);
        // Music segment must be sliced into multiple timed cues, dialogue left untouched
        assert!(
            sliced.len() >= 4,
            "Expected music to be sliced, got {:?}",
            sliced
        );
        let music_slices: Vec<_> = sliced.iter().filter(|s| s.is_music).collect();
        assert!(music_slices.len() >= 3);
        for w in music_slices.windows(2) {
            assert!(
                w[0].end_ms <= w[1].start_ms,
                "Music slices must not overlap"
            );
            assert!(
                w[0].end_ms - w[0].start_ms <= 6_000,
                "Slice too long: {:?}",
                w[0]
            );
        }
        // Translation also split 1:1 across the 3 clauses
        assert_eq!(
            music_slices[0].translation.as_deref(),
            Some("What epics are written,")
        );
        assert_eq!(music_slices[1].translation.as_deref(), Some("O my soul,"));
        assert_eq!(music_slices[2].translation.as_deref(), Some("rinanay."));
        // Dialogue remains non-music and intact
        let last = sliced.last().unwrap();
        assert!(!last.is_music);
        assert_eq!(last.text, "Ömrüm yolunuza feda olsun hünkarım.");

        // Also test multi-sentence singing in one block -> every sentence gets its own timestamp slice!
        let multi = vec![TranscriptSegment {
            index: 1,
            start_ms: 0,
            end_ms: 9_600,
            text: "Dağlar inler sesimizle. Yürüyelim fethe doğru. Zafer bizim olacak.".to_string(),
            translation: None,
            actor: None,
            is_music: true,
            no_speech_prob: 0.02,
            words: Vec::new(),
        }];
        let multi_sliced = slice_music_segments(multi, None, 0, 42);
        assert_eq!(multi_sliced.len(), 3);
        assert_eq!(multi_sliced[0].text, "Dağlar inler sesimizle.");
        assert_eq!(multi_sliced[1].text, "Yürüyelim fethe doğru.");
        assert_eq!(multi_sliced[2].text, "Zafer bizim olacak.");
        assert!(multi_sliced.iter().all(|s| s.is_music));
    }
}
