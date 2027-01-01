use crate::ProgressEvent;
use crate::glossary::normalize_turkish_text;
use crate::subtitle::{TranscriptSegment, WordTimestamp, clean_segments};
use anyhow::{Context, Result, bail};
use std::path::Path;
use std::time::Instant;
use whisper_rs::{
    DtwMode, DtwModelPreset, DtwParameters, FullParams, SamplingStrategy, WhisperContext,
    WhisperContextParameters, WhisperVadContext, WhisperVadContextParams, WhisperVadParams,
};

pub struct TranscribeConfig<'a> {
    pub model_path: &'a Path,
    pub vad_model_path: Option<&'a Path>,
    /// ISO-639-1 language code (`Some("en")`, `Some("tr")`, etc.) or `None` for 99-language Auto-Detect.
    pub language: Option<&'a str>,
    pub initial_prompt: Option<&'a str>,
    pub use_gpu: bool,
    pub gpu_device: i32,
    pub gpu_yield_ms: u64,
    pub n_threads: i32,
    pub beam_size: i32,
    pub enable_dtw: bool,
    pub vad_threshold: f32,
    pub vad_min_speech_ms: i32,
    pub vad_min_silence_ms: i32,
    pub vad_speech_pad_ms: i32,
    pub no_speech_thold: f32,
    pub no_context: bool,
    pub quiet_logs: bool,
}

pub struct TranscribeStats {
    pub segments: Vec<TranscriptSegment>,
    pub audio_duration_s: f64,
    pub elapsed_s: f64,
    pub real_time_factor: f64,
    pub speed_multiplier: f64,
}

#[derive(Copy, Clone, Debug)]
struct SpeechChunk {
    start_sample: usize,
    end_sample: usize,
    start_ms: i64,
    end_ms: i64,
}

pub fn transcribe_samples<F>(
    samples: &[f32],
    audio_duration_s: f64,
    cfg: &TranscribeConfig<'_>,
    on_event: F,
) -> Result<TranscribeStats>
where
    F: FnMut(ProgressEvent),
{
    let ctx = load_whisper_context(cfg)?;
    transcribe_samples_cancellable(samples, audio_duration_s, cfg, &ctx, None, on_event)
}

pub(crate) fn load_whisper_context(cfg: &TranscribeConfig<'_>) -> Result<WhisperContext> {
    if !cfg.model_path.exists() {
        bail!("Whisper model not found at: {}", cfg.model_path.display());
    }

    if cfg.quiet_logs {
        whisper_rs::install_logging_hooks();
    }

    let mut ctx_params = WhisperContextParameters::default();
    let effective_gpu = cfg.use_gpu && crate::gpu_runtime_available();
    ctx_params.use_gpu(effective_gpu);
    ctx_params.gpu_device(cfg.gpu_device);
    ctx_params.flash_attn(true);

    if cfg.enable_dtw {
        let model_name = cfg
            .model_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase();
        let preset = if model_name.contains("turbo") {
            DtwModelPreset::LargeV3Turbo
        } else if model_name.contains("medium") {
            DtwModelPreset::Medium
        } else if model_name.contains("small") {
            DtwModelPreset::Small
        } else {
            DtwModelPreset::LargeV3
        };
        ctx_params.dtw_parameters(DtwParameters {
            mode: DtwMode::ModelPreset {
                model_preset: preset,
            },
            dtw_mem_size: 1024 * 1024 * 128,
        });
    }

    WhisperContext::new_with_params(cfg.model_path, ctx_params)
        .with_context(|| format!("Failed to load Whisper model: {}", cfg.model_path.display()))
}

pub(crate) fn transcribe_samples_cancellable<F>(
    samples: &[f32],
    audio_duration_s: f64,
    cfg: &TranscribeConfig<'_>,
    ctx: &WhisperContext,
    cancel: Option<&std::sync::atomic::AtomicBool>,
    mut on_event: F,
) -> Result<TranscribeStats>
where
    F: FnMut(ProgressEvent),
{
    crate::check_transcription_cancelled(cancel)?;
    let mut state = ctx
        .create_state()
        .context("Failed to create Whisper state")?;

    let start_time = Instant::now();
    let mut raw_segments: Vec<TranscriptSegment> = Vec::new();

    let vad_chunks = match cfg.vad_model_path {
        Some(p) if p.exists() => Some(detect_vad_chunks(
            samples,
            p,
            cfg.vad_threshold,
            cfg.vad_min_speech_ms,
            cfg.vad_min_silence_ms,
            cfg.vad_speech_pad_ms,
            cfg.n_threads,
            cfg.use_gpu,
            cfg.gpu_device,
        )?),
        _ => None,
    };

    if let Some(chunks) = vad_chunks {
        let total_speech_s: f64 = chunks
            .iter()
            .map(|c| (c.end_sample - c.start_sample) as f64 / 16_000.0)
            .sum();
        on_event(ProgressEvent::VadReady {
            chunks: chunks.len(),
            speech_s: total_speech_s,
            total_s: audio_duration_s,
        });

        let total_chunks = chunks.len();
        for (i, chunk) in chunks.iter().enumerate() {
            crate::check_transcription_cancelled(cancel)?;
            let chunk_audio =
                normalize_chunk_for_whisper(&samples[chunk.start_sample..chunk.end_sample]);
            let params = build_full_params(cfg);
            state.full(params, &chunk_audio).with_context(|| {
                format!("Whisper failed on VAD chunk {}/{}", i + 1, total_chunks)
            })?;

            let prev_len = raw_segments.len();
            for seg in state.as_iter() {
                extract_sentence_segments(
                    ctx,
                    &seg,
                    chunk.start_ms,
                    chunk.end_ms,
                    &mut raw_segments,
                )?;
            }

            for new_seg in &raw_segments[prev_len..] {
                on_event(ProgressEvent::LiveSegment(new_seg.clone()));
            }

            let done = i + 1;
            let elapsed = start_time.elapsed().as_secs_f64();
            let eta = elapsed * (total_chunks - done) as f64 / done as f64;
            on_event(ProgressEvent::Transcribing {
                done,
                total: total_chunks,
                elapsed_s: elapsed,
                eta_s: eta,
            });

            if cfg.use_gpu && cfg.gpu_yield_ms > 0 && done < total_chunks {
                std::thread::sleep(std::time::Duration::from_millis(cfg.gpu_yield_ms.min(400)));
            }
        }
    } else {
        let params = build_full_params(cfg);
        state
            .full(params, samples)
            .context("Whisper transcription failed")?;

        let max_end_ms = (audio_duration_s * 1000.0).round() as i64;
        for seg in state.as_iter() {
            extract_sentence_segments(ctx, &seg, 0, max_end_ms, &mut raw_segments)?;
        }
        for s in &raw_segments {
            on_event(ProgressEvent::LiveSegment(s.clone()));
        }
    }

    let elapsed_s = start_time.elapsed().as_secs_f64();
    let segments = clean_segments(raw_segments);
    let rtf = if audio_duration_s > 0.0 {
        elapsed_s / audio_duration_s
    } else {
        0.0
    };
    let speed = if elapsed_s > 0.0 {
        audio_duration_s / elapsed_s
    } else {
        0.0
    };

    Ok(TranscribeStats {
        segments,
        audio_duration_s,
        elapsed_s,
        real_time_factor: rtf,
        speed_multiplier: speed,
    })
}

fn build_full_params<'a>(cfg: &'a TranscribeConfig<'a>) -> FullParams<'a, 'a> {
    let strategy = if cfg.beam_size > 1 {
        SamplingStrategy::BeamSearch {
            beam_size: cfg.beam_size,
            patience: 1.0,
        }
    } else {
        SamplingStrategy::Greedy { best_of: 1 }
    };

    let mut params = FullParams::new(strategy);
    params.set_n_threads(cfg.n_threads);
    params.set_language(cfg.language);
    params.set_translate(false);

    params.set_no_context(cfg.no_context);
    params.set_token_timestamps(true);
    params.set_split_on_word(true);
    params.set_suppress_blank(true);
    params.set_suppress_nst(true);
    params.set_no_speech_thold(cfg.no_speech_thold.clamp(0.1, 0.99));
    params.set_entropy_thold(2.4);
    params.set_logprob_thold(-1.2);
    params.set_temperature(0.0);
    params.set_temperature_inc(0.2);

    params.set_print_special(false);
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_timestamps(false);

    if let Some(prompt) = cfg.initial_prompt {
        params.set_initial_prompt(prompt);
    }

    params
}

fn extract_sentence_segments(
    ctx: &WhisperContext,
    seg: &whisper_rs::WhisperSegment<'_>,
    chunk_start_ms: i64,
    chunk_end_ms: i64,
    out: &mut Vec<TranscriptSegment>,
) -> Result<()> {
    let seg_start = (chunk_start_ms + seg.start_timestamp() * 10).min(chunk_end_ms);
    let seg_end = (chunk_start_ms + seg.end_timestamp() * 10).min(chunk_end_ms);
    let no_speech_prob = seg.no_speech_probability();
    let eot = ctx.token_eot();
    let n_tokens = seg.n_tokens();

    // Pre-collect valid non-EOT tokens with clamped millisecond timestamps so we can
    // split cleanly on sentence ends, vocal breath pauses, sung lyric commas, and max duration.
    let mut tokens: Vec<(Vec<u8>, i64, i64)> = Vec::with_capacity(n_tokens as usize);
    for i in 0..n_tokens {
        let Some(tok) = seg.get_token(i) else {
            continue;
        };
        if tok.token_id() >= eot {
            continue;
        }
        let bytes = tok.to_bytes().context("Failed to read token bytes")?;
        if bytes.is_empty() {
            continue;
        }
        let data = tok.token_data();
        let t0 = (chunk_start_ms + data.t0 * 10).clamp(seg_start, seg_end);
        let t1 = (chunk_start_ms + data.t1 * 10).clamp(t0, seg_end);
        tokens.push((bytes.to_vec(), t0, t1));
    }

    let mut cur_bytes: Vec<u8> = Vec::new();
    let mut cur_start: Option<i64> = None;
    let mut cur_end: i64 = seg_start;
    let mut cur_tok_start_idx: usize = 0;
    let mut emitted_any = false;

    for (idx, (bytes, t0, t1)) in tokens.iter().enumerate() {
        let t0 = *t0;
        let t1 = *t1;
        if cur_start.is_none() {
            cur_start = Some(t0);
            cur_tok_start_idx = idx;
        }
        if t1 > cur_end {
            cur_end = t1;
        }
        cur_bytes.extend_from_slice(bytes);

        let next_tok = tokens.get(idx + 1);
        let next_starts_word = match next_tok {
            None => true,
            Some((nb, _, _)) => matches!(
                nb.first(),
                Some(b' ' | b'\n' | b'\t' | b',' | b'.' | b'!' | b'?' | b';' | b':')
            ),
        };
        if !next_starts_word {
            continue;
        }

        if let Ok(s) = std::str::from_utf8(&cur_bytes) {
            let trimmed = s.trim();
            let char_len = trimmed.chars().count();
            let word_count = trimmed.split_whitespace().count();
            let s_ms = cur_start.unwrap_or(seg_start);
            let span_ms = (cur_end - s_ms).max(0);

            let ends_sentence = trimmed.ends_with('.')
                || trimmed.ends_with('?')
                || trimmed.ends_with('!')
                || trimmed.ends_with('…');
            let ends_clause = trimmed.ends_with(',')
                || trimmed.ends_with(';')
                || trimmed.ends_with(':')
                || trimmed.ends_with('—');
            let next_is_dot = next_tok.is_some_and(|(nb, _, _)| nb.starts_with(b"."));

            // 1. Standard sentence boundary (. ? ! …)
            let split_sentence = ends_sentence && !next_is_dot && char_len >= 4;
            // 2. Natural vocal pause / musical breath between sung lines (>= 550 ms gap)
            let pause_gap_ms = next_tok
                .map(|(_, nt0, _)| (*nt0 - cur_end).max(0))
                .unwrap_or(0);
            let split_pause = pause_gap_ms >= 550 && char_len >= 10 && word_count >= 2;
            // 3. Sung lyric / clause break on comma or semicolon when phrase is long enough
            let split_clause =
                ends_clause && word_count >= 2 && (span_ms >= 2_500 || char_len >= 32);
            // 4. Hard duration / length cap so music & long speech stay in crisp readable slices
            let split_cap =
                (span_ms >= 4_800 && word_count >= 3 && char_len >= 20) || char_len >= 68;

            if split_sentence || split_pause || split_clause || split_cap {
                let cleaned_lead = trimmed.trim_start_matches([',', ';', ':', ' ']);
                let normalized = normalize_turkish_text(cleaned_lead);
                if !normalized.is_empty() {
                    let e_ms = cur_end.max(s_ms + 250).min(chunk_end_ms);
                    let word_ts =
                        collect_word_timestamps(&tokens[cur_tok_start_idx..=idx], s_ms, e_ms);
                    out.push(TranscriptSegment {
                        index: out.len() + 1,
                        start_ms: s_ms,
                        end_ms: e_ms,
                        text: normalized,
                        translation: None,
                        actor: None,
                        is_music: false,
                        no_speech_prob,
                        words: word_ts,
                    });
                    emitted_any = true;
                }
                cur_bytes.clear();
                cur_start = None;
                cur_tok_start_idx = idx + 1;
            }
        }
    }

    if !cur_bytes.is_empty() {
        let trailing = String::from_utf8_lossy(&cur_bytes);
        let normalized = normalize_turkish_text(&trailing);
        if !normalized.is_empty() {
            let s_ms = cur_start.unwrap_or(seg_start);
            let e_ms = seg_end.max(cur_end).max(s_ms + 250).min(chunk_end_ms);
            let word_ts = if cur_tok_start_idx < tokens.len() {
                collect_word_timestamps(&tokens[cur_tok_start_idx..], s_ms, e_ms)
            } else {
                Vec::new()
            };
            out.push(TranscriptSegment {
                index: out.len() + 1,
                start_ms: s_ms,
                end_ms: e_ms,
                text: normalized,
                translation: None,
                actor: None,
                is_music: false,
                no_speech_prob,
                words: word_ts,
            });
            emitted_any = true;
        }
    }

    if !emitted_any {
        let text = seg
            .to_str_lossy()
            .context("Failed to decode segment text")?;
        let normalized = normalize_turkish_text(&text);
        if !normalized.is_empty() {
            out.push(TranscriptSegment {
                index: out.len() + 1,
                start_ms: seg_start,
                end_ms: seg_end,
                text: normalized,
                translation: None,
                actor: None,
                is_music: false,
                no_speech_prob,
                words: collect_word_timestamps(&tokens, seg_start, seg_end),
            });
        }
    }

    Ok(())
}

/// Groups sub-word BPE Whisper tokens into frame-accurate per-word timestamps clamped to `seg_start..=seg_end`.
fn collect_word_timestamps(
    tokens: &[(Vec<u8>, i64, i64)],
    seg_start: i64,
    seg_end: i64,
) -> Vec<WordTimestamp> {
    let mut words: Vec<WordTimestamp> = Vec::new();
    let mut buf: Vec<u8> = Vec::new();
    let mut w_start: Option<i64> = None;
    let mut w_end: i64 = seg_start;

    let flush = |buf: &mut Vec<u8>,
                 w_start: &mut Option<i64>,
                 w_end: i64,
                 words: &mut Vec<WordTimestamp>| {
        if buf.is_empty() {
            *w_start = None;
            return;
        }
        let raw = String::from_utf8_lossy(buf);
        let cleaned = raw.trim();
        if !cleaned.is_empty() {
            let s = w_start.unwrap_or(seg_start).clamp(seg_start, seg_end);
            let e = w_end.max(s + 40).min(seg_end.max(s + 40));
            words.push(WordTimestamp {
                start_ms: s,
                end_ms: e,
                text: cleaned.to_string(),
            });
        }
        buf.clear();
        *w_start = None;
    };

    for (bytes, t0, t1) in tokens {
        let starts_ws = bytes.first().is_some_and(|b| b.is_ascii_whitespace());
        if starts_ws && !buf.is_empty() {
            flush(&mut buf, &mut w_start, w_end, &mut words);
        }
        if w_start.is_none() {
            w_start = Some(*t0);
        }
        if *t1 > w_end {
            w_end = *t1;
        }
        buf.extend_from_slice(bytes);
    }
    flush(&mut buf, &mut w_start, w_end, &mut words);
    words
}

fn detect_vad_chunks(
    samples: &[f32],
    vad_model_path: &Path,
    threshold: f32,
    min_speech_ms: i32,
    min_silence_ms: i32,
    speech_pad_ms: i32,
    n_threads: i32,
    use_gpu: bool,
    gpu_device: i32,
) -> Result<Vec<SpeechChunk>> {
    let mut vad_ctx_params = WhisperVadContextParams::new();
    vad_ctx_params.set_n_threads(n_threads.clamp(1, 2));
    // whisper.cpp 1.8.3 Silero VAD uses a tiny LSTM op not supported on ggml-vulkan;
    // running the 865 KB VAD on 2 CPU threads takes <0.2s while Kim_Vocal_2 + Whisper run on Vulkan GPU.
    let _ = (use_gpu, gpu_device);
    vad_ctx_params.set_use_gpu(false);

    let vad_path_str = vad_model_path.to_string_lossy();
    let mut vad_ctx =
        WhisperVadContext::new(vad_path_str.as_ref(), vad_ctx_params).with_context(|| {
            format!(
                "Failed to load Silero VAD model: {}",
                vad_model_path.display()
            )
        })?;

    let mut vad_params = WhisperVadParams::new();
    vad_params.set_threshold(threshold.clamp(0.05, 0.95));
    vad_params.set_min_speech_duration(min_speech_ms.clamp(50, 2000));
    vad_params.set_min_silence_duration(min_silence_ms.clamp(100, 3000));
    vad_params.set_max_speech_duration(12.0);
    vad_params.set_speech_pad(speech_pad_ms.clamp(0, 1000));
    vad_params.set_samples_overlap(0.10);

    let segments = vad_ctx
        .segments_from_samples(vad_params, samples)
        .context("Silero VAD segmentation failed")?;

    let mut chunks: Vec<SpeechChunk> = Vec::new();
    for seg in segments {
        let start_ms = (seg.start * 10.0).round() as i64;
        let end_ms = (seg.end * 10.0).round() as i64;
        let start_sample = ((start_ms.max(0) as usize) * 16).min(samples.len());
        let end_sample = ((end_ms.max(0) as usize) * 16).min(samples.len());
        if end_sample <= start_sample + 1600 {
            continue;
        }

        if let Some(prev) = chunks.last_mut() {
            let gap_samples = start_sample.saturating_sub(prev.end_sample);
            let merged_len = end_sample.saturating_sub(prev.start_sample);
            if gap_samples < 5_600 && merged_len <= 13 * 16_000 {
                prev.end_sample = end_sample;
                prev.end_ms = (end_sample as i64) / 16;
                continue;
            }
        }

        chunks.push(SpeechChunk {
            start_sample,
            end_sample,
            start_ms: (start_sample as i64) / 16,
            end_ms: (end_sample as i64) / 16,
        });
    }

    Ok(chunks)
}

fn normalize_chunk_for_whisper(chunk: &[f32]) -> Vec<f32> {
    let peak = chunk.iter().fold(0.0f32, |acc, &x| acc.max(x.abs()));
    if peak < 0.015 {
        return chunk.to_vec();
    }
    let target_peak = 0.85f32;
    let gain = (target_peak / peak).min(3.5);
    if (gain - 1.0).abs() < 0.08 {
        chunk.to_vec()
    } else {
        chunk.iter().map(|&x| (x * gain).clamp(-1.0, 1.0)).collect()
    }
}

/// An uncovered audio region on the timeline where speech/audio energy is present but no subtitle exists.
#[derive(Clone, Debug)]
pub struct MissingSpeechGap {
    pub start_ms: i64,
    pub end_ms: i64,
    pub peak_energy: f32,
    pub avg_energy: f32,
}

impl MissingSpeechGap {
    pub fn duration_s(&self) -> f64 {
        (self.end_ms - self.start_ms).max(0) as f64 / 1000.0
    }
}

/// Computes normalized `[0.0, 1.0]` peak-energy bars directly from 16 kHz mono samples
/// (<2 ms for a 2.5-hour episode) for Smart Auto missing-speech / singing gap detection.
pub fn peaks_from_16k_samples(samples: &[f32], target_bars: usize) -> Vec<f32> {
    if samples.is_empty() || target_bars == 0 {
        return Vec::new();
    }
    let bars = target_bars.min(samples.len()).max(1);
    let step = (samples.len() as f64) / (bars as f64);
    let mut peaks = Vec::with_capacity(bars);
    let mut global_max = 0.0f32;
    for i in 0..bars {
        let a = (i as f64 * step).floor() as usize;
        let b = (((i + 1) as f64 * step).ceil() as usize)
            .min(samples.len())
            .max(a + 1);
        let mut p = 0.0f32;
        for &s in &samples[a..b] {
            let v = s.abs();
            if v > p {
                p = v;
            }
        }
        if p > global_max {
            global_max = p;
        }
        peaks.push(p);
    }
    if global_max > 1e-4 {
        let inv = 1.0 / global_max;
        for p in &mut peaks {
            *p = (*p * inv).clamp(0.0, 1.0);
        }
    }
    peaks
}

/// Scans decoded waveform peaks (<2ms for a 2.5-hour episode) to locate non-silent audio regions
/// lasting at least `min_gap_ms` (default 1,800 ms) that have NO subtitle coverage.
pub fn detect_missing_speech_gaps(
    peaks: &[f32],
    duration_s: f64,
    segments: &[TranscriptSegment],
    min_gap_ms: i64,
) -> Vec<MissingSpeechGap> {
    if peaks.is_empty() || duration_s <= 1.0 {
        return Vec::new();
    }
    let total_ms = (duration_s * 1000.0).round() as i64;
    let min_gap = min_gap_ms.max(800);
    let n = peaks.len();
    let ms_per_bar = (total_ms as f64) / (n as f64);

    // Mark every waveform bar covered by an existing subtitle (with ±250ms boundary margin)
    let mut covered = vec![false; n];
    for seg in segments {
        let a_ms = (seg.start_ms - 250).max(0);
        let b_ms = (seg.end_ms + 250).min(total_ms);
        let i0 = ((a_ms as f64) / ms_per_bar)
            .floor()
            .clamp(0.0, (n - 1) as f64) as usize;
        let i1 = ((b_ms as f64) / ms_per_bar).ceil().clamp(0.0, n as f64) as usize;
        for flag in &mut covered[i0..i1.min(n)] {
            *flag = true;
        }
    }

    // Threshold for active (non-silent) audio bar
    const ACTIVE_BAR_THOLD: f32 = 0.11;
    const MIN_PEAK_ENERGY: f32 = 0.16;
    const MIN_AVG_ENERGY: f32 = 0.08;

    let mut gaps: Vec<MissingSpeechGap> = Vec::new();
    let mut i = 0usize;
    while i < n {
        if covered[i] || peaks[i] < ACTIVE_BAR_THOLD {
            i += 1;
            continue;
        }
        // Start of an uncovered active audio burst — bridge brief dips (< 750ms) inside same sentence
        let run_start = i;
        let mut run_end = i + 1;
        let mut quiet_bars = 0usize;
        let max_bridge_bars = ((750.0 / ms_per_bar).ceil() as usize).max(1);
        let mut j = i + 1;
        while j < n && !covered[j] {
            if peaks[j] >= ACTIVE_BAR_THOLD {
                run_end = j + 1;
                quiet_bars = 0;
            } else {
                quiet_bars += 1;
                if quiet_bars > max_bridge_bars {
                    break;
                }
            }
            j += 1;
        }

        let start_ms = ((run_start as f64) * ms_per_bar).round() as i64;
        let end_ms = (((run_end as f64) * ms_per_bar).round() as i64).min(total_ms);
        let dur_ms = end_ms - start_ms;

        if dur_ms >= min_gap {
            let slice = &peaks[run_start..run_end];
            let peak_e = slice.iter().copied().fold(0.0f32, f32::max);
            let avg_e = slice.iter().copied().sum::<f32>() / (slice.len().max(1) as f32);
            let active_frac = slice.iter().filter(|&&v| v >= ACTIVE_BAR_THOLD).count() as f32
                / (slice.len().max(1) as f32);
            if peak_e >= MIN_PEAK_ENERGY && avg_e >= MIN_AVG_ENERGY && active_frac >= 0.30 {
                // Keep individual rescue regions <= 22s for snappy high-accuracy Whisper decoding
                let mut cur_s = start_ms;
                while cur_s < end_ms {
                    let next_e = (cur_s + 22_000).min(end_ms);
                    if next_e - cur_s >= 900 {
                        gaps.push(MissingSpeechGap {
                            start_ms: cur_s,
                            end_ms: next_e,
                            peak_energy: peak_e,
                            avg_energy: avg_e,
                        });
                    }
                    cur_s = next_e;
                }
            }
        }
        i = j.max(run_end);
    }

    gaps
}

/// Optional audio-enhancement settings for high-sensitivity region rescue.
#[derive(Clone, Copy, Debug, Default)]
pub struct RescueVocalOptions<'a> {
    /// If no pre-saved `<media>_vocals.wav` stem exists, run Kim_Vocal_2 MDX vocal separation
    /// on each extracted slice before Whisper (slower; helps speech buried under loud music/drums).
    pub separate_vocals: bool,
    pub vocal_model_path: Option<&'a Path>,
    pub vocal_use_gpu: bool,
    pub vocal_gpu_device: i32,
}

fn extract_mono_16k_slice(
    ffmpeg_bin: &Path,
    audio_src: &Path,
    ss_s: f64,
    dur_s: f64,
) -> Result<Option<Vec<f32>>> {
    let out = std::process::Command::new(ffmpeg_bin)
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-ss",
            &format!("{ss_s:.3}"),
            "-t",
            &format!("{dur_s:.3}"),
            "-i",
        ])
        .arg(audio_src)
        .args(["-vn", "-ac", "1", "-ar", "16000", "-f", "s16le", "pipe:1"])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .output()
        .context("Failed to extract audio slice with ffmpeg")?;
    if !out.status.success() || out.stdout.len() < 1600 {
        return Ok(None);
    }
    Ok(Some(
        out.stdout
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0)
            .collect(),
    ))
}

fn extract_separated_vocals_16k_slice(
    ffmpeg_bin: &Path,
    media_path: &Path,
    separator: &mut crate::separate::VocalSeparator<'_>,
    ss_s: f64,
    dur_s: f64,
    cancel: Option<&std::sync::atomic::AtomicBool>,
) -> Result<Option<Vec<f32>>> {
    let out = std::process::Command::new(ffmpeg_bin)
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-ss",
            &format!("{ss_s:.3}"),
            "-t",
            &format!("{dur_s:.3}"),
            "-i",
        ])
        .arg(media_path)
        .args(["-vn", "-ac", "2", "-ar", "44100", "-f", "s16le", "pipe:1"])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .output()
        .context("Failed to extract stereo audio slice for vocal separation")?;
    if !out.status.success() || out.stdout.len() < 6400 {
        return Ok(None);
    }
    let mut left = Vec::with_capacity(out.stdout.len() / 4);
    let mut right = Vec::with_capacity(out.stdout.len() / 4);
    for frame in out.stdout.as_chunks::<4>().0 {
        left.push(i16::from_le_bytes([frame[0], frame[1]]) as f32 / 32768.0);
        right.push(i16::from_le_bytes([frame[2], frame[3]]) as f32 / 32768.0);
    }
    let stems = separator.separate(&left, &right, cancel, |_, _, _, _| {})?;
    let vocals_mono = stems.vocals_mono();
    match crate::audio::resample_mono_44k_to_16k(&vocals_mono, true) {
        Ok(s) if s.len() >= 800 => Ok(Some(s)),
        _ => Ok(None),
    }
}

/// High-Sensitivity Whisper Region Rescue: loads the Whisper model ONCE and transcribes ONLY
/// the specified `(start_ms, end_ms)` time ranges (bypassing Silero VAD, using `beam_size >= 5`
/// and high `no_speech_thold` so quiet whispers and speech over loud drums/music are recovered).
pub fn rescue_transcribe_regions<F>(
    media_path: &Path,
    regions_ms: &[(i64, i64)],
    cfg: &TranscribeConfig<'_>,
    vocal: &RescueVocalOptions<'_>,
    cancel: Option<&std::sync::atomic::AtomicBool>,
    on_progress: F,
) -> Result<Vec<TranscriptSegment>>
where
    F: FnMut(usize, usize, &str),
{
    rescue_transcribe_with_context(
        media_path,
        regions_ms,
        cfg,
        vocal,
        cancel,
        None,
        on_progress,
    )
}

pub(crate) fn rescue_transcribe_with_context<F>(
    media_path: &Path,
    regions_ms: &[(i64, i64)],
    cfg: &TranscribeConfig<'_>,
    vocal: &RescueVocalOptions<'_>,
    cancel: Option<&std::sync::atomic::AtomicBool>,
    shared_context: Option<&WhisperContext>,
    mut on_progress: F,
) -> Result<Vec<TranscriptSegment>>
where
    F: FnMut(usize, usize, &str),
{
    if !media_path.exists() {
        bail!("Media file not found: {}", media_path.display());
    }
    if !cfg.model_path.exists() {
        bail!("Whisper model not found at: {}", cfg.model_path.display());
    }
    if regions_ms.is_empty() {
        return Ok(Vec::new());
    }

    crate::check_transcription_cancelled(cancel)?;

    // Prefer already-separated vocals stem if saved next to the video; otherwise, if requested
    // and the Kim_Vocal_2 model is present, isolate vocals per slice on the fly before Whisper.
    let stem_path = media_path
        .file_stem()
        .and_then(|s| s.to_str())
        .map(|st| media_path.with_file_name(format!("{st}_vocals.wav")))
        .filter(|p| p.exists());
    let mut separator = vocal
        .vocal_model_path
        .filter(|path| stem_path.is_none() && vocal.separate_vocals && path.is_file())
        .map(crate::separate::VocalSeparator::new);
    let audio_src = stem_path.as_deref().unwrap_or(media_path);

    // High-Sensitivity Rescue config: VAD OFF, beam_size >= 5, permissive no_speech_thold
    let rescue_cfg = TranscribeConfig {
        model_path: cfg.model_path,
        vad_model_path: None,
        language: cfg.language,
        initial_prompt: cfg.initial_prompt,
        use_gpu: cfg.use_gpu,
        gpu_device: cfg.gpu_device,
        gpu_yield_ms: cfg.gpu_yield_ms,
        n_threads: cfg.n_threads,
        beam_size: cfg.beam_size.max(5),
        enable_dtw: false,
        vad_threshold: cfg.vad_threshold,
        vad_min_speech_ms: cfg.vad_min_speech_ms,
        vad_min_silence_ms: cfg.vad_min_silence_ms,
        vad_speech_pad_ms: cfg.vad_speech_pad_ms,
        no_speech_thold: cfg.no_speech_thold.max(0.95),
        no_context: true,
        quiet_logs: cfg.quiet_logs,
    };

    let owned_context;
    let ctx = if let Some(ctx) = shared_context {
        ctx
    } else {
        on_progress(0, regions_ms.len(), "Loading Whisper Rescue Engine...");
        owned_context = load_whisper_context(&rescue_cfg)?;
        &owned_context
    };
    // A fresh decoder state preserves the separation between primary cues and rescue cues.
    let mut state = ctx
        .create_state()
        .context("Failed to create Whisper state")?;

    let mut all_rescued: Vec<TranscriptSegment> = Vec::new();
    let total = regions_ms.len();
    let ffmpeg_bin = crate::downloads::resolve_ffmpeg_bin();

    for (idx, &(req_start_ms, req_end_ms)) in regions_ms.iter().enumerate() {
        crate::check_transcription_cancelled(cancel)?;
        let start_ms = req_start_ms.max(0);
        let end_ms = req_end_ms.max(start_ms + 500);
        // Add 0.4s context padding on both sides for crisp word onset/offset
        let pad_start_ms = (start_ms - 400).max(0);
        let pad_end_ms = end_ms + 400;
        let dur_s = ((pad_end_ms - pad_start_ms) as f64) / 1000.0;
        let ss_s = (pad_start_ms as f64) / 1000.0;

        on_progress(
            idx + 1,
            total,
            &format!(
                "{} {}/{} ({:.1}s → {:.1}s)...",
                if separator.is_some() {
                    "Separating vocals + rescuing region"
                } else {
                    "Rescuing region"
                },
                idx + 1,
                total,
                start_ms as f64 / 1000.0,
                end_ms as f64 / 1000.0
            ),
        );

        let samples_opt = if let Some(separator) = separator.as_mut() {
            match extract_separated_vocals_16k_slice(
                &ffmpeg_bin,
                media_path,
                separator,
                ss_s,
                dur_s,
                cancel,
            ) {
                Ok(Some(s)) => Some(s),
                _ => {
                    crate::check_transcription_cancelled(cancel)?;
                    extract_mono_16k_slice(&ffmpeg_bin, audio_src, ss_s, dur_s)?
                }
            }
        } else {
            extract_mono_16k_slice(&ffmpeg_bin, audio_src, ss_s, dur_s)?
        };
        let Some(mut samples) = samples_opt else {
            continue;
        };

        crate::check_transcription_cancelled(cancel)?;

        // Extra-sensitive gain normalization (up to 4.5x for quiet whispers!)
        let peak = samples.iter().fold(0.0f32, |acc, &x| acc.max(x.abs()));
        if peak >= 0.008 {
            let gain = (0.88 / peak).min(4.5);
            if (gain - 1.0).abs() > 0.08 {
                for s in &mut samples {
                    *s = (*s * gain).clamp(-1.0, 1.0);
                }
            }
        }

        let params = build_full_params(&rescue_cfg);
        if state.full(params, &samples).is_err() {
            continue;
        }

        let mut raw_slice: Vec<TranscriptSegment> = Vec::new();
        for seg in state.as_iter() {
            let _ = extract_sentence_segments(ctx, &seg, pad_start_ms, pad_end_ms, &mut raw_slice);
        }

        let cleaned = clean_segments(raw_slice);
        for mut seg in cleaned {
            // Keep cues whose midpoint lies inside the requested window (±300ms tolerance)
            let mid = (seg.start_ms + seg.end_ms) / 2;
            if mid >= start_ms - 300 && mid <= end_ms + 300 && !seg.text.trim().is_empty() {
                seg.start_ms = seg.start_ms.clamp(start_ms.saturating_sub(200), end_ms);
                let min_end = seg.start_ms + 400;
                let max_end = (end_ms + 250).max(min_end);
                seg.end_ms = seg.end_ms.clamp(min_end, max_end);
                all_rescued.push(seg);
            }
        }
    }

    Ok(all_rescued)
}

fn norm_cue_alpha(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

/// Merges newly rescued subtitle cues into `existing`, deduplicating identical/heavy-overlap
/// cues, clamping minor edge overlaps to preserve a ≥10ms QC gap, sorting chronologically
/// by `start_ms`, and reindexing `1..=N`. Returns count added.
pub fn merge_rescued_segments(
    existing: &mut Vec<TranscriptSegment>,
    rescued: Vec<TranscriptSegment>,
) -> usize {
    let mut added = 0usize;
    for mut seg in rescued {
        let norm_new = norm_cue_alpha(&seg.text);
        if norm_new.is_empty() || seg.end_ms <= seg.start_ms {
            continue;
        }
        let mut skip = false;
        for e in existing.iter() {
            let ov_start = e.start_ms.max(seg.start_ms);
            let ov_end = e.end_ms.min(seg.end_ms);
            let overlap = (ov_end - ov_start).max(0);
            if overlap <= 0 {
                continue;
            }
            let e_len = (e.end_ms - e.start_ms).max(1);
            let s_len = (seg.end_ms - seg.start_ms).max(1);
            let shorter = e_len.min(s_len);
            if norm_cue_alpha(&e.text) == norm_new || (overlap as f32 / shorter as f32) >= 0.60 {
                skip = true;
                break;
            }
            // Trim partial boundary overlap to keep a clean ≥10ms gap for Netflix QC.
            if seg.start_ms < e.end_ms && seg.end_ms > e.end_ms {
                seg.start_ms = e.end_ms + 10;
            } else if seg.end_ms > e.start_ms && seg.start_ms < e.start_ms {
                seg.end_ms = e.start_ms - 10;
            }
        }
        if !skip && seg.end_ms - seg.start_ms >= 350 {
            existing.push(seg);
            added += 1;
        }
    }
    if added > 0 {
        existing.sort_by_key(|s| (s.start_ms, s.end_ms));
        for (i, s) in existing.iter_mut().enumerate() {
            s.index = i + 1;
        }
    }
    added
}

#[cfg(test)]
mod rescue_tests {
    use super::*;

    #[test]
    fn test_detect_missing_speech_gaps_and_merge() {
        // 20-second audio represented by 200 waveform bars (100ms per bar)
        let mut peaks = vec![0.02f32; 200];
        // Active speech at 1.0s..4.0s (covered by cue #1)
        for p in &mut peaks[10..40] {
            *p = 0.55;
        }
        // Active speech at 8.0s..11.5s (MISSING subtitle!)
        for p in &mut peaks[80..115] {
            *p = 0.48;
        }
        // Active speech at 15.0s..18.0s (covered by cue #2)
        for p in &mut peaks[150..180] {
            *p = 0.60;
        }

        let mut segs = vec![
            TranscriptSegment {
                index: 1,
                start_ms: 1000,
                end_ms: 4000,
                text: "Merhaba.".to_string(),
                translation: None,
                actor: None,
                is_music: false,
                no_speech_prob: 0.01,
                words: Vec::new(),
            },
            TranscriptSegment {
                index: 2,
                start_ms: 15000,
                end_ms: 18000,
                text: "Devam edelim.".to_string(),
                translation: None,
                actor: None,
                is_music: false,
                no_speech_prob: 0.01,
                words: Vec::new(),
            },
        ];

        let gaps = detect_missing_speech_gaps(&peaks, 20.0, &segs, 1800);
        assert_eq!(
            gaps.len(),
            1,
            "should find exactly 1 uncovered speech gap: {gaps:?}"
        );
        assert!(gaps[0].start_ms >= 7800 && gaps[0].start_ms <= 8200);
        assert!(gaps[0].end_ms >= 11300 && gaps[0].end_ms <= 11700);

        // Merge rescued cue right into the middle and verify chronological order + reindex
        let rescued = vec![TranscriptSegment {
            index: 1,
            start_ms: 8100,
            end_ms: 11200,
            text: "Sessiz olun, sultan geliyor!".to_string(),
            translation: None,
            actor: None,
            is_music: false,
            no_speech_prob: 0.05,
            words: Vec::new(),
        }];
        let added = merge_rescued_segments(&mut segs, rescued);
        assert_eq!(added, 1);
        assert_eq!(segs.len(), 3);
        assert_eq!(segs[1].index, 2);
        assert_eq!(segs[1].text, "Sessiz olun, sultan geliyor!");
        assert_eq!(segs[2].index, 3);
    }

    #[test]
    fn test_long_gap_splits_into_rescue_regions_and_skips_quiet() {
        // 60-second audio, 600 bars (100ms each). Active uncovered audio from 10s..50s.
        let mut peaks = vec![0.02f32; 600];
        for p in &mut peaks[100..500] {
            *p = 0.55;
        }
        // Quiet low-energy uncovered bump that must not be flagged (music tail below threshold).
        for p in &mut peaks[520..580] {
            *p = 0.05;
        }
        let gaps = detect_missing_speech_gaps(&peaks, 60.0, &[], 1800);
        // 40s gap is split into <=22s rescue regions.
        assert!(gaps.len() >= 2, "expected long gap to split: {gaps:?}");
        assert!(gaps.iter().all(|g| g.end_ms - g.start_ms <= 22_000));
        assert!(
            gaps.iter()
                .all(|g| g.start_ms >= 9_500 && g.end_ms <= 50_500)
        );
        // Merging a duplicate overlapping cue should not add twice.
        let mut segs = vec![TranscriptSegment {
            index: 1,
            start_ms: 10_000,
            end_ms: 12_000,
            text: "Merhaba.".to_string(),
            translation: None,
            actor: None,
            is_music: false,
            no_speech_prob: 0.05,
            words: Vec::new(),
        }];
        let dup = vec![segs[0].clone()];
        assert_eq!(merge_rescued_segments(&mut segs, dup), 0);
    }

    #[test]
    fn test_merge_rescued_dedups_punctuation_heavy_overlap_and_clamps_boundary() {
        let mut segs = vec![TranscriptSegment {
            index: 1,
            start_ms: 1_000,
            end_ms: 4_000,
            text: "Merhaba.".to_string(),
            translation: None,
            actor: None,
            is_music: false,
            no_speech_prob: 0.02,
            words: Vec::new(),
        }];

        let rescued = vec![
            // Punctuation-only variation overlapping existing cue -> skipped
            TranscriptSegment {
                index: 1,
                start_ms: 1_100,
                end_ms: 3_800,
                text: "merhaba!".to_string(),
                translation: None,
                actor: None,
                is_music: false,
                no_speech_prob: 0.03,
                words: Vec::new(),
            },
            // >= 60% overlap with slightly altered words -> skipped
            TranscriptSegment {
                index: 2,
                start_ms: 1_200,
                end_ms: 3_900,
                text: "Selamlar efendim".to_string(),
                translation: None,
                actor: None,
                is_music: false,
                no_speech_prob: 0.03,
                words: Vec::new(),
            },
            // Minor boundary overlap at tail -> trimmed cleanly to >= 4_010
            TranscriptSegment {
                index: 3,
                start_ms: 3_850,
                end_ms: 6_200,
                text: "Hemen içeri gelin.".to_string(),
                translation: None,
                actor: None,
                is_music: false,
                no_speech_prob: 0.03,
                words: Vec::new(),
            },
        ];

        let added = merge_rescued_segments(&mut segs, rescued);
        assert_eq!(added, 1);
        assert_eq!(segs.len(), 2);
        assert_eq!(segs[1].start_ms, 4_010);
        assert_eq!(segs[1].end_ms, 6_200);
        assert_eq!(segs[1].index, 2);

        // Pre-set cancellation aborts cleanly before opening media.
        let cancel = std::sync::atomic::AtomicBool::new(true);
        let cfg = TranscribeConfig {
            model_path: Path::new("/nonexistent-model.bin"),
            vad_model_path: None,
            language: Some("tr"),
            initial_prompt: None,
            use_gpu: false,
            gpu_device: 0,
            gpu_yield_ms: 0,
            n_threads: 2,
            beam_size: 5,
            enable_dtw: false,
            vad_threshold: 0.1,
            vad_min_speech_ms: 100,
            vad_min_silence_ms: 250,
            vad_speech_pad_ms: 200,
            no_speech_thold: 0.95,
            no_context: true,
            quiet_logs: true,
        };
        let vocal = RescueVocalOptions::default();
        let res = rescue_transcribe_regions(
            Path::new("/nonexistent-media.mp4"),
            &[(1000, 3000)],
            &cfg,
            &vocal,
            Some(&cancel),
            |_, _, _| {},
        );
        assert!(res.is_err());
    }

    #[test]
    #[ignore = "Requires local ggml-large-v3-turbo-q5_0.bin and sample Turkish MP4"]
    fn live_rescue_transcribe_real_video_and_dsp_audit() {
        let models = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../models");
        let model = models.join("ggml-large-v3-turbo-q5_0.bin");
        let vocal_model = models.join("Kim_Vocal_2.onnx");
        let media = Path::new(
            "/home/saad/Downloads/YTSave.to_YouTube_Media_MrQbEWXTTKQ_Mehmed-Fetihler-Sultanı-96-Bölüm-2-Fragmanı-trt1_001_1080p.mp4",
        );
        assert!(model.exists(), "missing whisper model");
        assert!(media.exists(), "missing sample media");

        let cfg = TranscribeConfig {
            model_path: &model,
            vad_model_path: None,
            language: Some("tr"),
            initial_prompt: Some("Mehmed: Fetihler Sultanı. Hünkârım, sultanım."),
            use_gpu: true,
            gpu_device: 0,
            gpu_yield_ms: 0,
            n_threads: 4,
            beam_size: 5,
            enable_dtw: false,
            vad_threshold: 0.10,
            vad_min_speech_ms: 100,
            vad_min_silence_ms: 250,
            vad_speech_pad_ms: 200,
            no_speech_thold: 0.95,
            no_context: true,
            quiet_logs: true,
        };
        let vocal = RescueVocalOptions {
            separate_vocals: vocal_model.exists(),
            vocal_model_path: Some(&vocal_model),
            vocal_use_gpu: false,
            vocal_gpu_device: 0,
        };
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let t0 = Instant::now();
        let mut rescued = rescue_transcribe_regions(
            media,
            &[(16_200, 23_000)],
            &cfg,
            &vocal,
            Some(&cancel),
            |done, total, detail| eprintln!("[rescue {done}/{total}] {detail}"),
        )
        .expect("live rescue should succeed");
        eprintln!(
            "Rescued {} cue(s) in {:.2}s: {:#?}",
            rescued.len(),
            t0.elapsed().as_secs_f64(),
            rescued
        );
        assert!(
            !rescued.is_empty(),
            "expected rescued Turkish dialogue in 16.2s..23.0s"
        );

        let (voice_tags, voice_report) =
            crate::speaker::detect_voice_genders_for_segments(media, &rescued, true)
                .expect("speaker DSP should succeed");
        eprintln!("Detected voice genders: {voice_tags:?} | report: {voice_report:?}");
        for (idx, tag) in voice_tags {
            if let Some(seg) = rescued.iter_mut().find(|s| s.index == idx) {
                seg.actor = Some(tag);
            }
        }
        let issues = crate::edit::audit_episode_consistency(
            &rescued,
            crate::translate::TargetLanguage::Urdu,
            "",
        );
        eprintln!("Consistency audit issues: {issues:?}");
    }

    #[test]
    fn test_peaks_from_16k_samples_detects_uncovered_bursts_only() {
        let mut samples = vec![0.0f32; 160_000];
        for s in &mut samples[0..48_000] {
            *s = 0.6;
        }
        for s in &mut samples[80_000..128_000] {
            *s = 0.7;
        }
        let peaks = peaks_from_16k_samples(&samples, 200);
        assert_eq!(peaks.len(), 200);
        let existing = vec![TranscriptSegment {
            index: 1,
            start_ms: 0,
            end_ms: 3000,
            text: "Dialogue".into(),
            translation: None,
            actor: None,
            is_music: false,
            no_speech_prob: 0.05,
            words: Vec::new(),
        }];
        let gaps = detect_missing_speech_gaps(&peaks, 10.0, &existing, 1800);
        assert_eq!(gaps.len(), 1);
        assert!(gaps[0].start_ms >= 4800 && gaps[0].start_ms <= 5200);
        assert!(gaps[0].end_ms >= 7800 && gaps[0].end_ms <= 8200);
    }
}
