pub mod acp;
pub mod audio;
pub mod downloads;
pub mod edit;
pub mod entity_grounding;
pub mod glossary;
pub mod http;
pub mod languages;
pub mod music;
pub mod platform;
pub mod secrets;
pub mod separate;
pub mod series_memory;
pub mod speaker;
pub mod storage;
pub mod subtitle;
pub mod transcribe;
pub mod translate;
pub mod updater;
pub mod watch_folder;
pub mod ytdl;

use anyhow::Result;
use glossary::{SeriesPreset, build_initial_prompt};
use std::path::{Path, PathBuf};
use std::sync::{
    OnceLock,
    atomic::{AtomicBool, Ordering},
};
use std::time::Instant;
use subtitle::{OutputFormat, TranscriptSegment, write_outputs_with_wrap};
use transcribe::TranscribeConfig;

/// Safely probes whether a usable Vulkan GPU device (driver + >=1 physical device) is available
/// via raw C Vulkan 1.0 symbols (`vkCreateInstance` + `vkEnumeratePhysicalDevices`) — which return
/// integer status codes and NEVER throw C++ exceptions across FFI.
/// Prevents startup/test SIGABRT crashes on bare VMs, CI runners, or PCs where `libvulkan.so.1`
/// / `vulkan-1.dll` exists on disk without an active hardware ICD.
#[cfg(any(target_os = "linux", target_os = "windows"))]
fn probe_vulkan_device_present(lib_names: &[&str]) -> bool {
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};

    if std::env::var_os("VELLUM_NO_GPU").is_some() || std::env::var_os("CINESUB_NO_GPU").is_some() {
        return false;
    }

    #[repr(C)]
    struct VkInstanceCreateInfo {
        s_type: u32,
        p_next: *const c_void,
        flags: u32,
        p_application_info: *const c_void,
        enabled_layer_count: u32,
        pp_enabled_layer_names: *const *const i8,
        enabled_extension_count: u32,
        pp_enabled_extension_names: *const *const i8,
    }

    type FnCreateInstance = unsafe extern "system" fn(
        *const VkInstanceCreateInfo,
        *const c_void,
        *mut *mut c_void,
    ) -> i32;
    type FnEnumeratePhysicalDevices =
        unsafe extern "system" fn(*mut c_void, *mut u32, *mut *mut c_void) -> i32;
    type FnDestroyInstance = unsafe extern "system" fn(*mut c_void, *const c_void);

    for name in lib_names {
        let Ok(lib) = (unsafe { libloading::Library::new(*name) }) else {
            continue;
        };
        unsafe {
            let Ok(create_inst) = lib.get::<FnCreateInstance>(b"vkCreateInstance\0") else {
                continue;
            };
            let Ok(enum_devs) =
                lib.get::<FnEnumeratePhysicalDevices>(b"vkEnumeratePhysicalDevices\0")
            else {
                continue;
            };
            let Ok(destroy_inst) = lib.get::<FnDestroyInstance>(b"vkDestroyInstance\0") else {
                continue;
            };

            let info = VkInstanceCreateInfo {
                s_type: 1, // VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO
                p_next: null(),
                flags: 0,
                p_application_info: null(),
                enabled_layer_count: 0,
                pp_enabled_layer_names: null(),
                enabled_extension_count: 0,
                pp_enabled_extension_names: null(),
            };
            let mut instance: *mut c_void = null_mut();
            if create_inst(&info, null(), &mut instance) != 0 || instance.is_null() {
                return false;
            }
            let mut count: u32 = 0;
            let rc = enum_devs(instance, &mut count, null_mut());
            destroy_inst(instance, null());
            return rc == 0 && count > 0;
        }
    }
    false
}

/// Safely probes whether the host GPU acceleration runtime is loadable and has a working GPU
/// (`vulkan-1.dll` on Windows, `libvulkan.so.1` on Linux, native Metal on macOS).
/// Combined with `/DELAYLOAD:vulkan-1.dll` on Windows, this guarantees zero startup
/// crashes on bare VMs, CI runners, or PCs without Vulkan drivers (clean automatic CPU fallback).
pub fn gpu_runtime_available() -> bool {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    *AVAILABLE.get_or_init(|| {
        #[cfg(target_os = "macos")]
        {
            std::env::var_os("VELLUM_NO_GPU").is_none()
                && std::env::var_os("CINESUB_NO_GPU").is_none()
        }
        #[cfg(target_os = "windows")]
        {
            probe_vulkan_device_present(&["vulkan-1.dll"])
        }
        #[cfg(target_os = "linux")]
        {
            probe_vulkan_device_present(&["libvulkan.so.1", "libvulkan.so"])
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
            whisper_model_ready: downloads::inspect_model(whisper_model).installed,
            vad_model_ready: downloads::inspect_model(vad_model).installed,
            vocal_model_ready: downloads::inspect_model(vocal_model).installed,
        }
    }
}

/// Formats an estimate in whole seconds with minutes and hours as needed.
pub fn format_eta(seconds: f64) -> String {
    if !seconds.is_finite() || seconds < 0.0 {
        return "—".into();
    }
    let seconds = seconds.round() as u64;
    match (seconds / 3600, (seconds / 60) % 60, seconds % 60) {
        (0, 0, seconds) => format!("{seconds}s"),
        (0, minutes, seconds) => format!("{minutes}m {seconds}s"),
        (hours, minutes, seconds) => format!("{hours}h {minutes}m {seconds}s"),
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

/// Audio vocal-isolation strategy for Whisper transcription.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum VocalIsolationMode {
    /// Transcribes with Whisper and runs vocal isolation and sensitive decoding on uncovered gaps.
    #[default]
    SmartAuto,
    /// Pure Fast GPU Whisper (Silero VAD + Whisper GPU, skips Kim_Vocal_2 completely).
    FastGpu,
    /// Runs Kim_Vocal_2 across the entire episode before Whisper (best for wall-to-wall musicals).
    FullVocals,
}

impl VocalIsolationMode {
    pub const ALL: &'static [Self] = &[Self::SmartAuto, Self::FastGpu, Self::FullVocals];

    pub fn label(self) -> &'static str {
        match self {
            Self::SmartAuto => "Smart Auto ★",
            Self::FastGpu => "Fast GPU",
            Self::FullVocals => "Full Vocals",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::SmartAuto => "Smart Auto",
            Self::FastGpu => "Fast GPU",
            Self::FullVocals => "Full Vocals",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::SmartAuto => {
                "Runs Whisper first, then checks uncovered audio gaps with a second pass"
            }
            Self::FastGpu => {
                "Runs Whisper without vocal separation or gap rescue. Best for clean dialogue"
            }
            Self::FullVocals => {
                "Separates vocals across the entire video before Whisper (best for wall-to-wall music videos)"
            }
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::SmartAuto => Self::FastGpu,
            Self::FastGpu => Self::FullVocals,
            Self::FullVocals => Self::SmartAuto,
        }
    }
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
    pub vocal_mode: VocalIsolationMode,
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
    pub smart_rescue_s: f64,
    pub whisper_s: f64,
    pub total_s: f64,
    pub saved_files: Vec<PathBuf>,
}

/// Runs the complete end-to-end Turkish historical series transcription pipeline
/// and streams real-time `ProgressEvent` updates to the caller (CLI or Rune Desktop UI).
pub fn run_pipeline<F>(req: &PipelineRequest, on_event: F) -> Result<PipelineResult>
where
    F: FnMut(ProgressEvent),
{
    run_pipeline_inner(req, true, None, on_event)
}

/// Transcribe into the project without creating subtitle sidecars beside the media.
pub fn transcribe_for_project(
    req: &PipelineRequest,
    cancel: &AtomicBool,
    on_event: impl FnMut(ProgressEvent),
) -> Result<PipelineResult> {
    run_pipeline_inner(req, false, Some(cancel), on_event)
}

pub(crate) fn check_transcription_cancelled(cancel: Option<&AtomicBool>) -> Result<()> {
    anyhow::ensure!(
        !cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)),
        "Transcription cancelled"
    );
    Ok(())
}

fn run_pipeline_inner(
    req: &PipelineRequest,
    export_subtitles: bool,
    cancel: Option<&AtomicBool>,
    mut on_event: impl FnMut(ProgressEvent),
) -> Result<PipelineResult> {
    check_transcription_cancelled(cancel)?;
    let whisper = downloads::inspect_model(&req.whisper_model);
    if !whisper.installed {
        anyhow::bail!(
            "Whisper model unavailable at {}. {}",
            req.whisper_model.display(),
            whisper.detail
        );
    }
    let base_out = req.output_base.clone().unwrap_or_else(|| req.input.clone());
    let total_start = Instant::now();

    let run_full_vocals =
        req.vocal_mode == VocalIsolationMode::FullVocals && req.vocal_model.exists();
    let (samples_16k, audio_dur, stems_mono, sep_elapsed, sep_used_gpu) = if run_full_vocals {
        on_event(ProgressEvent::Stage(
            "Extracting 44.1 kHz stereo audio...".to_string(),
        ));
        let (left, right, dur) =
            audio::extract_stereo_44k(&req.input, req.start_sec, req.duration_sec)?;

        on_event(ProgressEvent::Stage(
            "Separating vocals (Kim_Vocal_2 · fast multi-core)...".to_string(),
        ));
        let stems = separate::VocalSeparator::new(&req.vocal_model).separate(
            &left,
            &right,
            cancel,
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

        check_transcription_cancelled(cancel)?;
        if req.save_stems && (export_subtitles || req.output_base.is_some()) {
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
        (
            s16,
            dur,
            Some((vocals_mono, music_mono, sr)),
            sep_s,
            used_gpu,
        )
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

    let model_file = req.whisper_model.file_name().unwrap_or_default();
    let filename = model_file.to_string_lossy();
    let model = downloads::DownloadableId::active_whisper_id(&filename)
        .map(downloads::DownloadableId::whisper_short_label)
        .unwrap_or(&filename);
    on_event(ProgressEvent::Stage(format!(
        "Loading Whisper · {model}..."
    )));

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

    check_transcription_cancelled(cancel)?;
    let context = transcribe::load_whisper_context(&cfg)?;
    let music_cfg = req.music_config;
    let mut stats = transcribe::transcribe_samples_cancellable(
        &samples_16k,
        audio_dur,
        &cfg,
        &context,
        cancel,
        |ev| match ev {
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
        },
    )?;

    check_transcription_cancelled(cancel)?;
    // Rescue uses a fresh decoder and the non-DTW model configuration.
    let rescue_context =
        (req.vocal_mode == VocalIsolationMode::SmartAuto && !cfg.enable_dtw).then_some(context);
    let mut rescue_elapsed = 0.0;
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
        stats.segments =
            music::slice_music_segments(stats.segments, Some(v_mono), sr, req.max_wrap_chars);
        music_count = stats.segments.iter().filter(|s| s.is_music).count();
    } else if req.vocal_mode == VocalIsolationMode::SmartAuto && audio_dur >= 4.0 {
        // Smart Auto Pass 2: fast peak scan (<2ms) to find uncovered loud-music / singing /
        // quiet-speech gaps and isolate vocals ONLY on those slices!
        let target_bars = ((audio_dur * 4.0).round() as usize).clamp(400, 4800);
        let peaks = transcribe::peaks_from_16k_samples(&samples_16k, target_bars);
        let gaps = transcribe::detect_missing_speech_gaps(&peaks, audio_dur, &stats.segments, 1800);
        if !gaps.is_empty() {
            let start_offset_ms = (req.start_sec.unwrap_or(0.0) * 1000.0).round() as i64;
            let max_slices = 48usize;
            let regions: Vec<(i64, i64)> = gaps
                .iter()
                .take(max_slices)
                .map(|g| (g.start_ms + start_offset_ms, g.end_ms + start_offset_ms))
                .collect();
            let rescue_t0 = Instant::now();
            let vocal_opts = transcribe::RescueVocalOptions {
                separate_vocals: req.vocal_model.exists(),
                vocal_model_path: req
                    .vocal_model
                    .exists()
                    .then_some(req.vocal_model.as_path()),
                vocal_use_gpu: req.vocal_use_gpu,
                vocal_gpu_device: req.gpu_device,
            };
            on_event(ProgressEvent::Stage(format!(
                "Smart Auto Rescue: checking {} uncovered audio gap(s)...",
                regions.len()
            )));
            if let Ok(mut rescued) = transcribe::rescue_transcribe_with_context(
                &req.input,
                &regions,
                &cfg,
                &vocal_opts,
                cancel,
                rescue_context.as_ref(),
                |done, total, detail| {
                    on_event(ProgressEvent::Stage(format!(
                        "Smart Auto Rescue ({done}/{total}) · {detail}"
                    )));
                },
            ) {
                if start_offset_ms > 0 {
                    for seg in &mut rescued {
                        seg.start_ms = (seg.start_ms - start_offset_ms).max(0);
                        seg.end_ms = (seg.end_ms - start_offset_ms).max(seg.start_ms + 200);
                    }
                }
                if !rescued.is_empty() {
                    for seg in &rescued {
                        on_event(ProgressEvent::LiveSegment(seg.clone()));
                    }
                    let _ = transcribe::merge_rescued_segments(&mut stats.segments, rescued);
                    subtitle::clean_segments_punctuation(&mut stats.segments);
                }
            }
            rescue_elapsed = rescue_t0.elapsed().as_secs_f64();
        }
        music_count = stats.segments.iter().filter(|s| s.is_music).count();
    }

    // Enforce max words per transcribed cue (e.g. 8-10 words) so no sentence overflows the screen
    if req.max_words_per_cue >= 3 {
        stats.segments =
            subtitle::split_segments_by_max_words(stats.segments, req.max_words_per_cue);
        music_count = stats.segments.iter().filter(|s| s.is_music).count();
    }

    check_transcription_cancelled(cancel)?;
    let saved_files = if export_subtitles {
        on_event(ProgressEvent::Stage("Writing subtitle files...".into()));
        write_outputs_with_wrap(&stats.segments, &base_out, req.format, req.max_wrap_chars)?
    } else {
        Vec::new()
    };

    let result = PipelineResult {
        segments: stats.segments,
        music_segments: music_count,
        audio_duration_s: stats.audio_duration_s,
        vocal_sep_s: sep_elapsed,
        vocal_sep_gpu: sep_used_gpu,
        smart_rescue_s: rescue_elapsed,
        whisper_s: stats.elapsed_s,
        total_s: total_start.elapsed().as_secs_f64(),
        saved_files,
    };

    Ok(result)
}

#[cfg(test)]
mod progress_tests {
    use super::format_eta;

    #[test]
    fn eta_switches_units_after_rounding() {
        for (seconds, expected) in [
            (0.0, "0s"),
            (18.4, "18s"),
            (59.4, "59s"),
            (59.6, "1m 0s"),
            (411.0, "6m 51s"),
            (3599.6, "1h 0m 0s"),
            (4329.0, "1h 12m 9s"),
            (90000.0, "25h 0m 0s"),
            (f64::INFINITY, "—"),
            (f64::NAN, "—"),
            (-1.0, "—"),
        ] {
            assert_eq!(format_eta(seconds), expected);
        }
    }
}
