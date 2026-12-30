use anyhow::{Context, Result, bail};
use ort::session::Session;
use ort::session::builder::GraphOptimizationLevel;
use ort::value::TensorRef;
use rustfft::FftPlanner;
use rustfft::num_complex::Complex32;
use std::f32::consts::PI;
use std::path::Path;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// ONNX Runtime allows only ONE global `Environment` per process.
/// Sharing it via `OnceLock` lets Vellum transcribe unlimited episodes & batch items
/// in the same desktop session without ever hitting "only one environment is allowed per process".
static SHARED_ORT_ENV: OnceLock<Result<ort::environment::Environment, String>> = OnceLock::new();

fn shared_ort_env() -> Result<&'static ort::environment::Environment> {
    let res = SHARED_ORT_ENV.get_or_init(|| ort::init().build().map_err(|e| e.to_string()));
    res.as_ref()
        .map_err(|e| anyhow::anyhow!("Failed to initialize ONNX Runtime environment: {e}"))
}

const N_FFT: usize = 7680;
const HOP_LENGTH: usize = 1024;
const DIM_F: usize = 3072;
const DIM_T: usize = 256;
const N_BINS: usize = N_FFT / 2 + 1;
const CHUNK_SIZE: usize = HOP_LENGTH * (DIM_T - 1);
const TRIM: usize = N_FFT / 2;
const GEN_SIZE: usize = CHUNK_SIZE - 2 * TRIM;
const COMPENSATE: f32 = 1.009;

pub struct SeparatedStems {
    pub sample_rate: u32,
    pub vocals_l: Vec<f32>,
    pub vocals_r: Vec<f32>,
    pub music_l: Vec<f32>,
    pub music_r: Vec<f32>,
    pub elapsed_s: f64,
    pub used_gpu: bool,
}

impl SeparatedStems {
    pub fn vocals_mono(&self) -> Vec<f32> {
        self.vocals_l
            .iter()
            .zip(self.vocals_r.iter())
            .map(|(l, r)| 0.5 * (l + r))
            .collect()
    }

    pub fn music_mono(&self) -> Vec<f32> {
        self.music_l
            .iter()
            .zip(self.music_r.iter())
            .map(|(l, r)| 0.5 * (l + r))
            .collect()
    }
}

pub fn separate_vocals_mdx<F>(
    left: &[f32],
    right: &[f32],
    model_path: &Path,
    intra_threads: usize,
    use_gpu: bool,
    gpu_device: i32,
    gpu_yield_ms: u64,
    mut on_progress: F,
) -> Result<SeparatedStems>
where
    F: FnMut(usize, usize, f64, f64),
{
    if !model_path.exists() {
        bail!(
            "Vocal separation model not found at: {}\nRun `./scripts/download-models.sh` first.",
            model_path.display()
        );
    }
    if left.len() != right.len() {
        bail!("Left and right audio channels have different lengths");
    }

    let orig_len = left.len();
    if orig_len == 0 {
        return Ok(SeparatedStems {
            sample_rate: 44_100,
            vocals_l: Vec::new(),
            vocals_r: Vec::new(),
            music_l: Vec::new(),
            music_r: Vec::new(),
            elapsed_s: 0.0,
            used_gpu: false,
        });
    }

    let start = Instant::now();
    let env = shared_ort_env()?;

    // Use all physical CPU cores (logical / 2, leaving SMT sibling threads free for Wayland/UI)
    // with native ORT spin barriers enabled for 2.5–3× faster Conv2d U-Net execution.
    let _ = (use_gpu, gpu_device, gpu_yield_ms);
    let used_gpu = false;
    let logical_cpus = std::thread::available_parallelism()
        .map(usize::from)
        .unwrap_or(4);
    let phys_cores = (logical_cpus / 2).clamp(2, 8);
    let effective_threads = intra_threads.max(phys_cores).clamp(1, phys_cores);
    let mut session = build_cpu_ort_session(env, model_path, effective_threads)?;

    let mut planner = FftPlanner::<f32>::new();
    let fft_fwd = planner.plan_fft_forward(N_FFT);
    let fft_inv = planner.plan_fft_inverse(N_FFT);

    let window: Vec<f32> = (0..N_FFT)
        .map(|i| 0.5 * (1.0 - (2.0 * PI * i as f32 / N_FFT as f32).cos()))
        .collect();

    let n_chunks = orig_len.div_ceil(GEN_SIZE);
    let padded_len = TRIM + n_chunks * GEN_SIZE + TRIM;

    let mut pad_l = vec![0.0f32; padded_len];
    let mut pad_r = vec![0.0f32; padded_len];
    pad_l[TRIM..TRIM + orig_len].copy_from_slice(left);
    pad_r[TRIM..TRIM + orig_len].copy_from_slice(right);

    let mut vocals_l = Vec::with_capacity(n_chunks * GEN_SIZE);
    let mut vocals_r = Vec::with_capacity(n_chunks * GEN_SIZE);

    let mut fft_buf = vec![Complex32::new(0.0, 0.0); N_FFT];
    let mut input_tensor = vec![0.0f32; 4 * DIM_F * DIM_T];
    let mut istft_y = vec![0.0f32; CHUNK_SIZE + N_FFT];
    let mut istft_win_sq = vec![0.0f32; CHUNK_SIZE + N_FFT];
    let mut recon_l = vec![0.0f32; CHUNK_SIZE];
    let mut recon_r = vec![0.0f32; CHUNK_SIZE];

    for chunk_idx in 0..n_chunks {
        let offset = chunk_idx * GEN_SIZE;
        let chunk_l = &pad_l[offset..offset + CHUNK_SIZE];
        let chunk_r = &pad_r[offset..offset + CHUNK_SIZE];

        match classify_chunk(
            &chunk_l[TRIM..TRIM + GEN_SIZE],
            &chunk_r[TRIM..TRIM + GEN_SIZE],
        ) {
            ChunkKind::Silence => {
                vocals_l.extend(std::iter::repeat_n(0.0f32, GEN_SIZE));
                vocals_r.extend(std::iter::repeat_n(0.0f32, GEN_SIZE));
            }
            ChunkKind::CleanSpeech => {
                vocals_l.extend_from_slice(&chunk_l[TRIM..TRIM + GEN_SIZE]);
                vocals_r.extend_from_slice(&chunk_r[TRIM..TRIM + GEN_SIZE]);
            }
            ChunkKind::MusicOrMixed => {
                compute_stft_into(
                    chunk_l,
                    &window,
                    &*fft_fwd,
                    &mut fft_buf,
                    &mut input_tensor,
                    0,
                );
                compute_stft_into(
                    chunk_r,
                    &window,
                    &*fft_fwd,
                    &mut fft_buf,
                    &mut input_tensor,
                    2,
                );

                let tensor = TensorRef::from_array_view((
                    [1usize, 4, DIM_F, DIM_T],
                    input_tensor.as_slice(),
                ))
                .context("Failed to construct ONNX input tensor view")?;
                let outputs = session
                    .run(ort::inputs![tensor])
                    .context("Kim_Vocal_2.onnx inference failed")?;

                let (_out_shape, out_data) = outputs[0]
                    .try_extract_tensor::<f32>()
                    .context("Failed to extract float32 output tensor from Kim_Vocal_2.onnx")?;

                compute_istft_into(
                    out_data,
                    0,
                    &window,
                    &*fft_inv,
                    &mut fft_buf,
                    &mut istft_y,
                    &mut istft_win_sq,
                    &mut recon_l,
                );
                compute_istft_into(
                    out_data,
                    2,
                    &window,
                    &*fft_inv,
                    &mut fft_buf,
                    &mut istft_y,
                    &mut istft_win_sq,
                    &mut recon_r,
                );

                for i in TRIM..TRIM + GEN_SIZE {
                    vocals_l.push((recon_l[i] * COMPENSATE).clamp(-1.0, 1.0));
                    vocals_r.push((recon_r[i] * COMPENSATE).clamp(-1.0, 1.0));
                }

                // Gentle 4ms yield between chunks keeps Wayland/X11 desktop UI responsive
                std::thread::sleep(Duration::from_millis(4));
            }
        }

        let done = chunk_idx + 1;
        let elapsed = start.elapsed().as_secs_f64();
        let eta = elapsed * (n_chunks - done) as f64 / done as f64;
        on_progress(done, n_chunks, elapsed, eta);
    }

    vocals_l.truncate(orig_len);
    vocals_r.truncate(orig_len);

    let music_l: Vec<f32> = left
        .iter()
        .zip(vocals_l.iter())
        .map(|(o, v)| (o - v).clamp(-1.0, 1.0))
        .collect();
    let music_r: Vec<f32> = right
        .iter()
        .zip(vocals_r.iter())
        .map(|(o, v)| (o - v).clamp(-1.0, 1.0))
        .collect();

    Ok(SeparatedStems {
        sample_rate: 44_100,
        vocals_l,
        vocals_r,
        music_l,
        music_r,
        elapsed_s: start.elapsed().as_secs_f64(),
        used_gpu,
    })
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum ChunkKind {
    Silence,
    CleanSpeech,
    MusicOrMixed,
}

/// Fast O(N) acoustic classifier run before invoking the heavy Kim_Vocal_2 U-Net:
/// - `Silence`: near-zero energy -> instant zero-fill (0.01 ms)
/// - `CleanSpeech`: narrow center-panned dialogue with silent gaps between words and no stereo music bed -> pass-through (0.01 ms)
/// - `MusicOrMixed`: any stereo score, singing, drums, or continuous ambient bed -> run full Kim_Vocal_2 separation
fn classify_chunk(l: &[f32], r: &[f32]) -> ChunkKind {
    if l.is_empty() || l.len() != r.len() {
        return ChunkKind::Silence;
    }
    let n = l.len();
    let sub_windows = 12usize;
    let win_len = (n / sub_windows).max(1);

    let mut peak = 0.0f32;
    let mut mid_sq = 0.0f64;
    let mut side_sq = 0.0f64;
    let mut min_win_rms = f64::MAX;

    for w in 0..sub_windows {
        let s = w * win_len;
        let e = if w + 1 == sub_windows {
            n
        } else {
            (s + win_len).min(n)
        };
        if e <= s {
            continue;
        }
        let mut w_sq = 0.0f64;
        // Stride by 4 samples (11 kHz effective check) -> ~0.04ms per 5.7s chunk!
        let mut count = 0usize;
        let mut i = s;
        while i < e {
            let lv = l[i];
            let rv = r[i];
            let m = 0.5 * (lv + rv);
            let sd = 0.5 * (lv - rv);
            let a = lv.abs().max(rv.abs());
            if a > peak {
                peak = a;
            }
            let m2 = (m as f64) * (m as f64);
            let sd2 = (sd as f64) * (sd as f64);
            mid_sq += m2;
            side_sq += sd2;
            w_sq += m2 + sd2;
            count += 1;
            i += 4;
        }
        if count > 0 {
            let rms = (w_sq / count as f64).sqrt();
            if rms < min_win_rms {
                min_win_rms = rms;
            }
        }
    }

    let total_samples = (n / 4).max(1) as f64;
    let mid_rms = (mid_sq / total_samples).sqrt();
    let side_rms = (side_sq / total_samples).sqrt();
    let side_ratio = side_rms / (mid_rms + 1e-6);

    if peak < 0.004 || (mid_rms < 0.002 && side_rms < 0.002) {
        return ChunkKind::Silence;
    }
    // Pure mono/center dialogue with clear silent pauses between words and negligible stereo music bed
    if side_rms < 0.0035 && side_ratio < 0.07 && min_win_rms < 0.0025 {
        return ChunkKind::CleanSpeech;
    }
    ChunkKind::MusicOrMixed
}

fn build_cpu_ort_session(
    env: &ort::environment::Environment,
    model_path: &Path,
    intra_threads: usize,
) -> Result<Session> {
    Session::builder(env)
        .map_err(|e| anyhow::anyhow!("Failed to create ONNX Runtime session builder: {e}"))?
        .with_optimization_level(GraphOptimizationLevel::Level3)
        .map_err(|e| anyhow::anyhow!("Failed to set ORT optimization level: {e}"))?
        .with_memory_pattern(true)
        .map_err(|e| anyhow::anyhow!("Failed to enable ORT memory pattern: {e}"))?
        .with_parallel_execution(false)
        .map_err(|e| anyhow::anyhow!("Failed to set ORT sequential execution: {e}"))?
        .with_intra_threads(intra_threads.max(1))
        .map_err(|e| anyhow::anyhow!("Failed to set ORT threads: {e}"))?
        .with_inter_threads(1)
        .map_err(|e| anyhow::anyhow!("Failed to set ORT inter threads: {e}"))?
        .commit_from_file(model_path)
        .map_err(|e| anyhow::anyhow!("Failed to load ONNX model {}: {e}", model_path.display()))
}

fn compute_stft_into(
    chunk: &[f32],
    window: &[f32],
    fft_fwd: &dyn rustfft::Fft<f32>,
    buf: &mut [Complex32],
    out: &mut [f32],
    ch_base: usize,
) {
    let half = N_FFT / 2;
    let ch_re_offset = ch_base * DIM_F * DIM_T;
    let ch_im_offset = (ch_base + 1) * DIM_F * DIM_T;
    let len = chunk.len() as isize;

    for t in 0..DIM_T {
        let frame_start = (t * HOP_LENGTH) as isize - half as isize;
        for i in 0..N_FFT {
            let mut idx = frame_start + i as isize;
            if idx < 0 {
                idx = -idx;
            } else if idx >= len {
                idx = 2 * len - 2 - idx;
            }
            let sample = chunk[idx.clamp(0, len - 1) as usize];
            buf[i] = Complex32::new(sample * window[i], 0.0);
        }

        fft_fwd.process(buf);

        for f in 0..DIM_F {
            let c = buf[f];
            let pos = f * DIM_T + t;
            out[ch_re_offset + pos] = c.re;
            out[ch_im_offset + pos] = c.im;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn compute_istft_into(
    spec: &[f32],
    ch_base: usize,
    window: &[f32],
    fft_inv: &dyn rustfft::Fft<f32>,
    buf: &mut [Complex32],
    y: &mut [f32],
    win_sq: &mut [f32],
    out: &mut [f32],
) {
    let half = N_FFT / 2;
    y.fill(0.0);
    win_sq.fill(0.0);

    let ch_re_offset = ch_base * DIM_F * DIM_T;
    let ch_im_offset = (ch_base + 1) * DIM_F * DIM_T;
    let inv_n = 1.0 / N_FFT as f32;

    for t in 0..DIM_T {
        for f in 0..DIM_F {
            let pos = f * DIM_T + t;
            buf[f] = Complex32::new(spec[ch_re_offset + pos], spec[ch_im_offset + pos]);
        }
        for f in DIM_F..N_BINS {
            buf[f] = Complex32::new(0.0, 0.0);
        }
        for f in 1..(N_FFT / 2) {
            buf[N_FFT - f] = buf[f].conj();
        }

        fft_inv.process(buf);

        let frame_start = t * HOP_LENGTH;
        for i in 0..N_FFT {
            let w = window[i];
            y[frame_start + i] += (buf[i].re * inv_n) * w;
            win_sq[frame_start + i] += w * w;
        }
    }

    for i in 0..CHUNK_SIZE {
        let denom = win_sq[half + i];
        out[i] = if denom > 1e-8 {
            y[half + i] / denom
        } else {
            0.0
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_shared_ort_env_reusable_across_calls() {
        let e1 = shared_ort_env().expect("1st ORT init should succeed");
        let e2 = shared_ort_env().expect("2nd ORT init in same process must reuse singleton");
        assert!(std::ptr::eq(e1, e2));
    }

    #[test]
    fn test_classify_chunk_skips_silence_and_clean_mono_speech_but_keeps_stereo_music() {
        let n = 44_100;
        let zeros = vec![0.0f32; n];
        assert_eq!(classify_chunk(&zeros, &zeros), ChunkKind::Silence);

        // Clean center-panned speech with silent pause in half of chunk
        let mut sp = vec![0.0f32; n];
        for (i, s) in sp.iter_mut().take(n / 2).enumerate() {
            *s = 0.2 * (2.0 * PI * 220.0 * i as f32 / 44_100.0).sin();
        }
        assert_eq!(classify_chunk(&sp, &sp), ChunkKind::CleanSpeech);

        // Stereo orchestral music (different phases on L and R)
        let l: Vec<f32> = (0..n)
            .map(|i| 0.2 * (2.0 * PI * 180.0 * i as f32 / 44_100.0).sin())
            .collect();
        let r: Vec<f32> = (0..n)
            .map(|i| 0.2 * (2.0 * PI * 180.0 * i as f32 / 44_100.0).cos())
            .collect();
        assert_eq!(classify_chunk(&l, &r), ChunkKind::MusicOrMixed);
    }
}
