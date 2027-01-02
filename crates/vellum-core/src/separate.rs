use anyhow::{Context, Result, bail};
use ort::session::Session;
use ort::session::builder::GraphOptimizationLevel;
use ort::value::TensorRef;
use rustfft::num_complex::Complex32;
use rustfft::{Fft, FftPlanner};
use std::f32::consts::PI;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::{Arc, OnceLock, atomic::AtomicBool};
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
    _intra_threads: usize,
    _use_gpu: bool,
    _gpu_device: i32,
    _gpu_yield_ms: u64,
    on_progress: F,
) -> Result<SeparatedStems>
where
    F: FnMut(usize, usize, f64, f64),
{
    VocalSeparator::new(model_path).separate(left, right, None, on_progress)
}

/// Holds one lazy ONNX session and spectral workspace for a transcription job.
/// Silent and clean speech chunks can pass through without allocating the engine.
pub(crate) struct VocalSeparator<'a> {
    model_path: &'a Path,
    engine: Option<MdxEngine>,
}

impl<'a> VocalSeparator<'a> {
    pub(crate) fn new(model_path: &'a Path) -> Self {
        Self {
            model_path,
            engine: None,
        }
    }

    pub(crate) fn separate(
        &mut self,
        left: &[f32],
        right: &[f32],
        cancel: Option<&AtomicBool>,
        mut on_progress: impl FnMut(usize, usize, f64, f64),
    ) -> Result<SeparatedStems> {
        let model_path = self.model_path;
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

        let n_chunks = orig_len.div_ceil(GEN_SIZE);
        let padded_len = TRIM + n_chunks * GEN_SIZE + TRIM;

        let mut pad_l = vec![0.0f32; padded_len];
        let mut pad_r = vec![0.0f32; padded_len];
        pad_l[TRIM..TRIM + orig_len].copy_from_slice(left);
        pad_r[TRIM..TRIM + orig_len].copy_from_slice(right);

        let mut vocals_l = Vec::with_capacity(n_chunks * GEN_SIZE);
        let mut vocals_r = Vec::with_capacity(n_chunks * GEN_SIZE);

        for chunk_idx in 0..n_chunks {
            crate::check_transcription_cancelled(cancel)?;
            let offset = chunk_idx * GEN_SIZE;
            let chunk_l = &pad_l[offset..offset + CHUNK_SIZE];
            let chunk_r = &pad_r[offset..offset + CHUNK_SIZE];

            self.isolate_chunk(chunk_l, chunk_r, GEN_SIZE, |l, r| {
                vocals_l.push(l);
                vocals_r.push(r);
            })?;

            let done = chunk_idx + 1;
            let elapsed = start.elapsed().as_secs_f64();
            let eta = elapsed * (n_chunks - done) as f64 / done as f64;
            on_progress(done, n_chunks, elapsed, eta);
        }

        crate::check_transcription_cancelled(cancel)?;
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
            used_gpu: false,
        })
    }

    /// Reads 44.1 kHz stereo PCM and writes mono PCM using a single reusable model window.
    /// Only the two context margins cross chunk boundaries. Every source frame has
    /// one output frame, including silence and the final partial chunk.
    pub(crate) fn stream_mono_s16(
        &mut self,
        mut input: impl Read,
        mut output: impl Write,
        cancel: &AtomicBool,
        mut on_progress: impl FnMut(f64),
    ) -> Result<u64> {
        const FRAME_BYTES: usize = 4;
        let mut raw = vec![0; TRIM * FRAME_BYTES];
        let mut left = vec![0.0; CHUNK_SIZE];
        let mut right = vec![0.0; CHUNK_SIZE];
        let mut mono = Vec::with_capacity(GEN_SIZE * 2);
        let mut total = 0u64;

        loop {
            crate::check_transcription_cancelled(Some(cancel))?;
            input
                .by_ref()
                .take((CHUNK_SIZE * FRAME_BYTES - raw.len()) as u64)
                .read_to_end(&mut raw)
                .context("Could not read decoded audio")?;
            let valid_bytes = raw.len();
            anyhow::ensure!(
                valid_bytes % FRAME_BYTES == 0,
                "Incomplete decoded audio frame."
            );
            let available = valid_bytes / FRAME_BYTES - TRIM;
            if available == 0 {
                return Ok(total);
            }
            let frames = available.min(GEN_SIZE);

            raw.resize(CHUNK_SIZE * FRAME_BYTES, 0);
            for ((l, r), frame) in left
                .iter_mut()
                .zip(&mut right)
                .zip(raw.chunks_exact(FRAME_BYTES))
            {
                *l = f32::from(i16::from_le_bytes([frame[0], frame[1]])) / 32768.0;
                *r = f32::from(i16::from_le_bytes([frame[2], frame[3]])) / 32768.0;
            }
            mono.clear();
            self.isolate_chunk(&left, &right, frames, |l, r| {
                let sample = ((l + r) * 0.5 * 32767.0) as i16;
                mono.extend_from_slice(&sample.to_le_bytes());
            })?;
            output
                .write_all(&mono)
                .context("Could not encode isolated vocals")?;
            total += frames as u64;
            on_progress(total as f64 / 44_100.0);

            if available <= GEN_SIZE {
                return Ok(total);
            }
            raw.copy_within(GEN_SIZE * FRAME_BYTES..valid_bytes, 0);
            raw.truncate(valid_bytes - GEN_SIZE * FRAME_BYTES);
        }
    }

    fn isolate_chunk(
        &mut self,
        left: &[f32],
        right: &[f32],
        frames: usize,
        mut write_frame: impl FnMut(f32, f32),
    ) -> Result<()> {
        let center = TRIM..TRIM + GEN_SIZE;
        let range = TRIM..TRIM + frames;
        match classify_chunk(&left[center.clone()], &right[center]) {
            ChunkKind::Silence => {
                for _ in range {
                    write_frame(0.0, 0.0);
                }
            }
            ChunkKind::CleanSpeech => {
                for i in range {
                    write_frame(left[i], right[i]);
                }
            }
            ChunkKind::MusicOrMixed => {
                if self.engine.is_none() {
                    self.engine = Some(MdxEngine::new(self.model_path)?);
                }
                let engine = self.engine.as_mut().expect("the engine was initialized");
                engine.separate_chunk(left, right)?;
                for i in range {
                    write_frame(
                        (engine.recon_l[i] * COMPENSATE).clamp(-1.0, 1.0),
                        (engine.recon_r[i] * COMPENSATE).clamp(-1.0, 1.0),
                    );
                }
                // Yield between model runs to keep the desktop responsive.
                std::thread::sleep(Duration::from_millis(4));
            }
        }
        Ok(())
    }
}

struct MdxEngine {
    session: Session,
    fft_fwd: Arc<dyn Fft<f32>>,
    fft_inv: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    window_overlap: Vec<f32>,
    fft_buf: Vec<Complex32>,
    fft_scratch: Vec<Complex32>,
    input_tensor: Vec<f32>,
    istft_y: Vec<f32>,
    recon_l: Vec<f32>,
    recon_r: Vec<f32>,
}

impl MdxEngine {
    fn new(model_path: &Path) -> Result<Self> {
        let logical_cpus = std::thread::available_parallelism()
            .map(usize::from)
            .unwrap_or(4);
        let phys_cores = (logical_cpus / 2).clamp(2, 8);
        let session = build_cpu_ort_session(shared_ort_env()?, model_path, phys_cores)?;
        let mut planner = FftPlanner::new();
        let fft_fwd = planner.plan_fft_forward(N_FFT);
        let fft_inv = planner.plan_fft_inverse(N_FFT);
        let mut window_overlap = vec![0.0; CHUNK_SIZE + N_FFT];
        let window: Vec<f32> = (0..N_FFT)
            .map(|i| 0.5 * (1.0 - (2.0 * PI * i as f32 / N_FFT as f32).cos()))
            .collect();
        for frame in 0..DIM_T {
            for (sum, &w) in window_overlap[frame * HOP_LENGTH..].iter_mut().zip(&window) {
                *sum += w * w;
            }
        }
        let fft_scratch_len = fft_fwd
            .get_inplace_scratch_len()
            .max(fft_inv.get_inplace_scratch_len());
        Ok(Self {
            session,
            fft_fwd,
            fft_inv,
            window,
            window_overlap,
            fft_buf: vec![Complex32::new(0.0, 0.0); N_FFT],
            fft_scratch: vec![Complex32::new(0.0, 0.0); fft_scratch_len],
            input_tensor: vec![0.0; 4 * DIM_F * DIM_T],
            istft_y: vec![0.0; CHUNK_SIZE + N_FFT],
            recon_l: vec![0.0; CHUNK_SIZE],
            recon_r: vec![0.0; CHUNK_SIZE],
        })
    }

    fn separate_chunk(&mut self, left: &[f32], right: &[f32]) -> Result<()> {
        for (channel, samples) in [(0, left), (2, right)] {
            compute_stft_into(
                samples,
                &self.window,
                &*self.fft_fwd,
                &mut self.fft_buf,
                &mut self.fft_scratch,
                &mut self.input_tensor,
                channel,
            );
        }

        let tensor =
            TensorRef::from_array_view(([1usize, 4, DIM_F, DIM_T], self.input_tensor.as_slice()))
                .context("Failed to construct ONNX input tensor view")?;
        let outputs = self
            .session
            .run(ort::inputs![tensor])
            .context("Kim_Vocal_2.onnx inference failed")?;
        let (_shape, data) = outputs[0]
            .try_extract_tensor::<f32>()
            .context("Failed to extract float32 output tensor from Kim_Vocal_2.onnx")?;

        for (channel, output) in [(0, &mut self.recon_l), (2, &mut self.recon_r)] {
            compute_istft_into(
                data,
                channel,
                &self.window,
                &*self.fft_inv,
                &mut self.fft_buf,
                &mut self.fft_scratch,
                &mut self.istft_y,
                &self.window_overlap,
                output,
            );
        }

        Ok(())
    }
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
    fft_fwd: &dyn Fft<f32>,
    buf: &mut [Complex32],
    scratch: &mut [Complex32],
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

        fft_fwd.process_with_scratch(buf, scratch);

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
    fft_inv: &dyn Fft<f32>,
    buf: &mut [Complex32],
    scratch: &mut [Complex32],
    y: &mut [f32],
    win_sq: &[f32],
    out: &mut [f32],
) {
    let half = N_FFT / 2;
    y.fill(0.0);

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

        fft_inv.process_with_scratch(buf, scratch);

        let frame_start = t * HOP_LENGTH;
        for i in 0..N_FFT {
            let w = window[i];
            y[frame_start + i] += (buf[i].re * inv_n) * w;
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
    fn streaming_vocals_match_full_separation_at_chunk_boundaries() {
        let model = tempfile::NamedTempFile::new().unwrap();
        let mut pcm = Vec::new();
        let mut channel = Vec::new();
        // Leave quiet regions in each chunk so the shared clean-speech path can
        // pass these samples through without loading ONNX.
        for i in 0..2 * GEN_SIZE + 509 {
            let sample: i16 = if i % GEN_SIZE < 500 {
                5200 - (i % 300) as i16
            } else {
                0
            };
            pcm.extend_from_slice(&sample.to_le_bytes());
            pcm.extend_from_slice(&sample.to_le_bytes());
            channel.push(f32::from(sample) / 32768.0);
        }

        let expected = VocalSeparator::new(model.path())
            .separate(&channel, &channel, None, |_, _, _, _| {})
            .unwrap()
            .vocals_mono()
            .iter()
            .flat_map(|&sample| ((sample * 32767.0) as i16).to_le_bytes())
            .collect::<Vec<_>>();
        let mut streamed = Vec::new();
        let samples = VocalSeparator::new(model.path())
            .stream_mono_s16(&pcm[..], &mut streamed, &AtomicBool::new(false), |_| {})
            .unwrap();

        assert_eq!(samples as usize, channel.len());
        assert_eq!(streamed, expected);
    }

    #[test]
    fn test_shared_ort_env_reusable_across_calls() {
        let e1 = shared_ort_env().expect("1st ORT init should succeed");
        let e2 = shared_ort_env().expect("2nd ORT init in same process must reuse singleton");
        assert!(std::ptr::eq(e1, e2));
    }

    #[test]
    fn silent_chunks_skip_engine_initialization_and_honor_cancellation() {
        let directory = tempfile::tempdir().unwrap();
        let model = directory.path().join("unused.onnx");
        std::fs::write(&model, []).unwrap();
        let mut separator = VocalSeparator::new(&model);
        let silent = vec![0.0; GEN_SIZE + 1];
        let cancel = AtomicBool::new(false);

        let outputs = separator.separate(&silent, &silent, Some(&cancel), |done, _, _, _| {
            if done == 1 {
                cancel.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        });
        assert!(outputs.is_err());
        assert!(separator.engine.is_none());

        let output = separator
            .separate(&silent, &silent, None, |_, _, _, _| {})
            .unwrap();
        assert_eq!(output.vocals_l, silent);
        assert_eq!(output.vocals_r, silent);
        assert!(separator.engine.is_none());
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
