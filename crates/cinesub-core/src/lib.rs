pub mod acp;
pub mod audio;
pub mod downloads;
pub mod edit;
pub mod entity_grounding;
pub mod glossary;
pub mod languages;
pub mod music;
pub mod platform;
pub mod separate;
pub mod series_memory;
pub mod speaker;
pub mod subtitle;
pub mod transcribe;
pub mod translate;
pub mod updater;
pub mod watch_folder;
pub mod ytdl;

use anyhow::Result;
use glossary::{SeriesPreset, build_initial_prompt};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Instant;
use subtitle::{OutputFormat, TranscriptSegment, write_outputs_with_wrap};
use transcribe::{TranscribeConfig, transcribe_samples};

/// Safely probes whether the host GPU acceleration runtime is loadable
/// (`vulkan-1.dll` on Windows, `libvulkan.so.1` on Linux, native Metal on macOS).
/// Combined with `/DELAYLOAD:vulkan-1.dll` on Windows, this guarantees zero startup
/// crashes on bare VMs or PCs without Vulkan drivers (clean automatic CPU fallback).
pub fn gpu_runtime_available() -> bool {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    *AVAILABLE.get_or_init(|| {
        #[cfg(target_os = "macos")]
        {
            true
        }
        #[cfg(target_os = "windows")]
        {
            unsafe { libloading::Library::new("vulkan-1.dll").is_ok() }
        }
        #[cfg(target_os = "linux")]
        {
            unsafe {
                libloading::Library::new("libvulkan.so.1").is_ok()
                    || libloading::Library::new("libvulkan.so").is_ok()
            }
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
        {
            false
        }
    })
}

#[derive(Clone, Debug)]
pub struct GpuDeviceSummary {
    pub id: i32,
    pub name: String,
    pub free_mb: usize,
    pub total_mb: usize,
}

#[derive(Clone, Debug)]
pub struct SystemInfo {
    pub whisper_cpp_version: &'static str,
    pub cpu_threads: usize,
    pub gpus: Vec<GpuDeviceSummary>,
    pub whisper_model_ready: bool,
    pub vad_model_ready: bool,
    pub vocal_model_ready: bool,
}

impl SystemInfo {
    pub fn detect(whisper_model: &Path, vad_model: &Path, vocal_model: &Path) -> Self {
        let cpu_threads = std::thread::available_parallelism()
            .map(usize::from)
            .unwrap_or(1);
        #[cfg(any(target_os = "linux", target_os = "windows"))]
        let gpus = if gpu_runtime_available() {
            whisper_rs::vulkan::list_devices()
                .into_iter()
                .map(|d| GpuDeviceSummary {
                    id: d.id,
                    name: d.name,
                    free_mb: d.vram.free / (1024 * 1024),
                    total_mb: d.vram.total / (1024 * 1024),
                })
                .collect()
        } else {
            Vec::new()
        };
        #[cfg(target_os = "macos")]
        let gpus = vec![GpuDeviceSummary {
            id: 0,
            name: "Apple Metal GPU".to_string(),
            free_mb: 0,
            total_mb: 0,
        }];
        #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
        let gpus = Vec::new();

        Self {
            whisper_cpp_version: whisper_rs::WHISPER_CPP_VERSION,
            cpu_threads,
            gpus,
            whisper_model_ready: whisper_model.exists(),
            vad_model_ready: vad_model.exists(),
            vocal_model_ready: vocal_model.exists(),
        }
    }
}

#[derive(Clone, Debug)]
pub enum ProgressEvent {
    Stage(String),
    VocalSeparation {
        done: usize,
        total: usize,
        elapsed_s: f64,
        eta_s: f64,
    },
    VadReady {
        chunks: usize,
        speech_s: f64,
        total_s: f64,
    },
    Transcribing {
        done: usize,
        total: usize,
        elapsed_s: f64,
        eta_s: f64,
    },
    LiveSegment(TranscriptSegment),
    Finished(PipelineResult),
    Failed(String),
}

#[derive(Clone, Debug)]
pub struct PipelineRequest {
    pub input: PathBuf,
    pub output_base: Option<PathBuf>,
    pub format: OutputFormat,
    pub source_lang: languages::SourceLanguage,
    pub series: SeriesPreset,
    pub glossary_file: Option<PathBuf>,
    pub extra_prompt: Option<String>,
    pub whisper_model: PathBuf,
    pub vad_model: PathBuf,
    pub vocal_model: PathBuf,
    pub separate_vocals: bool,
    pub vocal_use_gpu: bool,
    pub save_stems: bool,
    pub use_vad: bool,
    pub vad_threshold: f32,
    pub vad_min_speech_ms: i32,
    pub vad_min_silence_ms: i32,
    pub vad_speech_pad_ms: i32,
    pub beam_size: i32,
    pub no_speech_thold: f32,
    pub no_context: bool,
    pub threads: i32,
    pub use_gpu: bool,
    pub gpu_device: i32,
    pub gpu_yield_ms: u64,
    pub dialogue_filter: bool,
    pub start_sec: Option<f64>,
    pub duration_sec: Option<f64>,
    pub enable_dtw: bool,
    pub music_config: music::MusicDetectConfig,
    pub max_wrap_chars: usize,
    /// Maximum words allowed per transcribed cue before auto-splitting (0 = disabled, default 10).
    pub max_words_per_cue: usize,
    pub quiet_logs: bool,
    pub music_debug: bool,
}

#[derive(Clone, Debug)]
pub struct PipelineResult {
    pub segments: Vec<TranscriptSegment>,
    pub music_segments: usize,
    pub audio_duration_s: f64,
    pub vocal_sep_s: f64,
    pub vocal_sep_gpu: bool,
    pub whisper_s: f64,
    pub total_s: f64,
    pub saved_files: Vec<PathBuf>,
}

/// Runs the complete end-to-end Turkish historical series transcription pipeline
/// and streams real-time `ProgressEvent` updates to the caller (CLI or Rune Desktop UI).
pub fn run_pipeline<F>(req: &PipelineRequest, mut on_event: F) -> Result<PipelineResult>
where
    F: FnMut(ProgressEvent),
{
    let base_out = req.output_base.clone().unwrap_or_else(|| req.input.clone());
    let total_start = Instant::now();

    let (samples_16k, audio_dur, stems_mono, sep_elapsed, sep_used_gpu) =
        if req.separate_vocals && req.vocal_model.exists() {
            on_event(ProgressEvent::Stage(
                "Extracting 44.1 kHz stereo audio...".to_string(),
            ));
            let (left, right, dur) =
                audio::extract_stereo_44k(&req.input, req.start_sec, req.duration_sec)?;

            on_event(ProgressEvent::Stage(
                "Separating vocals (Kim_Vocal_2 · fast multi-core)...".to_string(),
            ));
            let stems = separate::separate_vocals_mdx(
                &left,
                &right,
                &req.vocal_model,
                req.threads.max(1) as usize,
                req.vocal_use_gpu,
                req.gpu_device,
                req.gpu_yield_ms,
                |done, total, elapsed_s, eta_s| {
                    on_event(ProgressEvent::VocalSeparation {
                        done,
                        total,
                        elapsed_s,
                        eta_s,
                    });
                },
            )?;

            let vocals_mono = stems.vocals_mono();
            let music_mono = stems.music_mono();

            if req.save_stems {
                let v_path = base_out.with_extension("vocals.wav");
                let m_path = base_out.with_extension("music.wav");
                audio::write_mono_wav(&v_path, &vocals_mono, stems.sample_rate)?;
                audio::write_mono_wav(&m_path, &music_mono, stems.sample_rate)?;
            }

            on_event(ProgressEvent::Stage(
                "Leveling & resampling isolated vocals to 16 kHz...".to_string(),
            ));
            let s16 = audio::resample_mono_44k_to_16k(&vocals_mono, true)?;
            let sr = stems.sample_rate;
            let sep_s = stems.elapsed_s;
            let used_gpu = stems.used_gpu;
            (s16, dur, Some((vocals_mono, music_mono, sr)), sep_s, used_gpu)
        } else {
            on_event(ProgressEvent::Stage(
                "Extracting 16 kHz mono audio...".to_string(),
            ));
            let (s16, dur) = audio::extract_audio_to_f32(
                &req.input,
                req.start_sec,
                req.duration_sec,
                req.dialogue_filter,
            )?;
            (s16, dur, None, 0.0, false)
        };

    let mem_additions = series_memory::SeriesMemory::load_for_series(req.series.cli_slug())
        .whisper_prompt_additions();
    let merged_extra = match (req.extra_prompt.as_deref(), mem_additions.is_empty()) {
        (Some(ex), false) => Some(format!("{ex}, {mem_additions}")),
        (None, false) => Some(mem_additions),
        (Some(ex), true) => Some(ex.to_string()),
        (None, true) => None,
    };
    let initial_prompt = build_initial_prompt(
        req.series,
        req.glossary_file.as_deref(),
        merged_extra.as_deref(),
    )?;

    on_event(ProgressEvent::Stage(
        "Loading Whisper Large-v3-Turbo on Vulkan GPU...".to_string(),
    ));

    let cfg = TranscribeConfig {
        model_path: &req.whisper_model,
        vad_model_path: if req.use_vad {
            Some(&req.vad_model)
        } else {
            None
        },
        language: req.source_lang.whisper_code(),
        initial_prompt: initial_prompt.as_deref(),
        use_gpu: req.use_gpu,
        gpu_device: req.gpu_device,
        gpu_yield_ms: req.gpu_yield_ms,
        n_threads: req.threads,
        beam_size: req.beam_size,
        enable_dtw: req.enable_dtw,
        vad_threshold: req.vad_threshold,
        vad_min_speech_ms: req.vad_min_speech_ms,
        vad_min_silence_ms: req.vad_min_silence_ms,
        vad_speech_pad_ms: req.vad_speech_pad_ms,
        no_speech_thold: req.no_speech_thold,
        no_context: req.no_context,
        quiet_logs: req.quiet_logs,
    };

    let music_cfg = req.music_config;
    let mut stats = transcribe_samples(&samples_16k, audio_dur, &cfg, |ev| match ev {
        ProgressEvent::LiveSegment(mut seg) => {
            if let Some((ref v_mono, ref m_mono, sr)) = stems_mono {
                let m = music::analyze_singing_segment(
                    v_mono,
                    m_mono,
                    sr,
                    seg.start_ms,
                    seg.end_ms,
                    &seg.text,
                    &music_cfg,
                );
                seg.is_music =
                    m.is_singing && !glossary::is_quran_or_religious_recitation(&seg.text);
            }
            on_event(ProgressEvent::LiveSegment(seg));
        }
        other => on_event(other),
    })?;

    let mut music_count = 0usize;
    if let Some((ref v_mono, ref m_mono, sr)) = stems_mono {
        for seg in &mut stats.segments {
            let metrics = music::analyze_singing_segment(
                v_mono,
                m_mono,
                sr,
                seg.start_ms,
                seg.end_ms,
                &seg.text,
                &music_cfg,
            );
            seg.is_music =
                metrics.is_singing && !glossary::is_quran_or_religious_recitation(&seg.text);
            if req.music_debug {
                eprintln!(
                    "  [seg {:02} {:6.2}s-{:6.2}s] music={} | m_rms={:.3} v_rms={:.3} ratio={:.2} harm={:.2} steady={:.0}ms | {}",
                    seg.index,
                    seg.start_ms as f64 / 1000.0,
                    seg.end_ms as f64 / 1000.0,
                    metrics.is_singing,
                    metrics.music_rms,
                    metrics.vocal_rms,
                    metrics.music_to_vocal_ratio,
                    metrics.avg_harmonicity,
                    metrics.max_steady_pitch_ms,
                    seg.text
                );
            }
        }
        // Slice any long multi-phrase singing/music cues into individually timed lyric slices
        // aligned to vocal breath pauses so verses appear line-by-line instead of one giant block.
        stats.segments = music::slice_music_segments(
            stats.segments,
            Some(v_mono),
            sr,
            req.max_wrap_chars,
        );
        music_count = stats.segments.iter().filter(|s| s.is_music).count();
    }

    // Enforce max words per transcribed cue (e.g. 8-10 words) so no sentence overflows the screen
    if req.max_words_per_cue >= 3 {
        stats.segments =
            subtitle::split_segments_by_max_words(stats.segments, req.max_words_per_cue);
        music_count = stats.segments.iter().filter(|s| s.is_music).count();
    }

    on_event(ProgressEvent::Stage("Writing subtitle files...".to_string()));
    let saved_files = write_outputs_with_wrap(
        &stats.segments,
        &base_out,
        req.format,
        req.max_wrap_chars,
    )?;

    let result = PipelineResult {
        segments: stats.segments,
        music_segments: music_count,
        audio_duration_s: stats.audio_duration_s,
        vocal_sep_s: sep_elapsed,
        vocal_sep_gpu: sep_used_gpu,
        whisper_s: stats.elapsed_s,
        total_s: total_start.elapsed().as_secs_f64(),
        saved_files,
    };

    Ok(result)
}
