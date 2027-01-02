mod export;

use anyhow::Result;
use clap::{Parser, Subcommand, ValueEnum};
use std::io::Write;
use std::path::PathBuf;
use vellum_core::glossary::SeriesPreset;
use vellum_core::languages::SourceLanguage;
use vellum_core::subtitle::{
    OutputFormat, parse_srt, write_outputs_with_wrap, write_translated_srt,
};
use vellum_core::translate::{
    ProviderPreset, TargetLanguage, TranslateConfig, proofread_original_segments,
    translate_segments,
};
use vellum_core::{PipelineRequest, ProgressEvent, SystemInfo, format_eta, run_pipeline};

fn parse_source_language(value: &str) -> Result<SourceLanguage, String> {
    let language = SourceLanguage::from_code(value);
    if language == SourceLanguage::Auto && !value.trim().eq_ignore_ascii_case("auto") {
        return Err(format!(
            "Unsupported source language {value:?}. Enter a language code or 'auto'."
        ));
    }
    Ok(language)
}

#[derive(Copy, Clone, Debug, ValueEnum)]
enum CliLang {
    En,
    Ur,
    Ar,
    Id,
    Es,
}

impl From<CliLang> for TargetLanguage {
    fn from(v: CliLang) -> Self {
        match v {
            CliLang::En => Self::English,
            CliLang::Ur => Self::Urdu,
            CliLang::Ar => Self::Arabic,
            CliLang::Id => Self::Indonesian,
            CliLang::Es => Self::Spanish,
        }
    }
}

#[derive(Copy, Clone, Debug, ValueEnum)]
enum CliSeries {
    HollywoodCinema,
    AnimeJapanese,
    KDramaKorean,
    DocumentaryYouTube,
    Ottoman,
    KurulusOsman,
    DirilisErtugrul,
    Mehmed,
    Selahaddin,
    Alparslan,
    MuhtesemYuzyil,
    None,
}

impl From<CliSeries> for SeriesPreset {
    fn from(v: CliSeries) -> Self {
        match v {
            CliSeries::HollywoodCinema => Self::HollywoodCinema,
            CliSeries::AnimeJapanese => Self::AnimeJapanese,
            CliSeries::KDramaKorean => Self::KDramaKorean,
            CliSeries::DocumentaryYouTube => Self::DocumentaryYouTube,
            CliSeries::Ottoman => Self::Ottoman,
            CliSeries::KurulusOsman => Self::KurulusOsman,
            CliSeries::DirilisErtugrul => Self::DirilisErtugrul,
            CliSeries::Mehmed => Self::Mehmed,
            CliSeries::Selahaddin => Self::Selahaddin,
            CliSeries::Alparslan => Self::Alparslan,
            CliSeries::MuhtesemYuzyil => Self::MuhtesemYuzyil,
            CliSeries::None => Self::None,
        }
    }
}

#[derive(Copy, Clone, Debug, ValueEnum)]
enum CliFormat {
    Srt,
    Vtt,
    Ass,
    Sbv,
    Ttml,
    Csv,
    Txt,
    Json,
    All,
}

impl From<CliFormat> for OutputFormat {
    fn from(v: CliFormat) -> Self {
        match v {
            CliFormat::Srt => Self::Srt,
            CliFormat::Vtt => Self::Vtt,
            CliFormat::Ass => Self::Ass,
            CliFormat::Sbv => Self::Sbv,
            CliFormat::Ttml => Self::Ttml,
            CliFormat::Csv => Self::Csv,
            CliFormat::Txt => Self::Txt,
            CliFormat::Json => Self::Json,
            CliFormat::All => Self::All,
        }
    }
}

#[derive(Copy, Clone, Debug, ValueEnum)]
enum CliVocalMode {
    SmartAuto,
    FastGpu,
    FullVocals,
}

impl From<CliVocalMode> for vellum_core::VocalIsolationMode {
    fn from(v: CliVocalMode) -> Self {
        match v {
            CliVocalMode::SmartAuto => Self::SmartAuto,
            CliVocalMode::FastGpu => Self::FastGpu,
            CliVocalMode::FullVocals => Self::FullVocals,
        }
    }
}

#[derive(Parser, Debug)]
#[command(
    name = "vellum-cli",
    version,
    about = "100% Native Rust + Vulkan GPU Universal Subtitle Transcriber & AI Localizer (99 Languages)"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Inspect Vulkan GPUs, CPU threads, and downloaded model files
    Info {
        #[arg(long, default_value = "models/ggml-large-v3-turbo-q5_0.bin")]
        model: PathBuf,
        #[arg(long, default_value = "models/ggml-silero-v5.1.2.bin")]
        vad_model: PathBuf,
        #[arg(long, default_value = "models/Kim_Vocal_2.onnx")]
        vocal_model: PathBuf,
    },

    /// Transcribe an episode or clip
    Run {
        input: PathBuf,

        #[arg(short, long)]
        output: Option<PathBuf>,

        #[arg(short, long, value_enum, default_value_t = CliFormat::Srt)]
        format: CliFormat,

        #[arg(short, long, value_enum, default_value_t = CliSeries::HollywoodCinema)]
        series: CliSeries,

        /// Spoken language (e.g. tr, en, ar). Use auto for mixed-language audio.
        #[arg(long, default_value = "auto", value_parser = parse_source_language)]
        source_language: SourceLanguage,

        #[arg(long)]
        glossary_file: Option<PathBuf>,

        #[arg(long)]
        prompt: Option<String>,

        #[arg(long, default_value = "models/ggml-large-v3-turbo-q5_0.bin")]
        model: PathBuf,

        #[arg(long, default_value = "models/ggml-silero-v5.1.2.bin")]
        vad_model: PathBuf,

        #[arg(long, default_value = "models/Kim_Vocal_2.onnx")]
        vocal_model: PathBuf,

        /// Vocal isolation mode: smart-auto (default), fast-gpu, or full-vocals (full-clip Kim_Vocal_2)
        #[arg(long, value_enum)]
        vocal_mode: Option<CliVocalMode>,

        #[arg(long, default_value_t = false)]
        no_separate_vocals: bool,

        #[arg(long, default_value_t = false)]
        save_stems: bool,

        #[arg(long, default_value_t = false)]
        no_vad: bool,

        #[arg(long, default_value_t = 0.22)]
        vad_threshold: f32,

        #[arg(long, default_value_t = 3)]
        beam_size: i32,

        #[arg(long, default_value_t = 4)]
        threads: i32,

        #[arg(long, default_value_t = false)]
        cpu_only: bool,

        #[arg(long, default_value_t = 0)]
        gpu_device: i32,

        #[arg(long, default_value_t = false)]
        no_dialogue_filter: bool,

        #[arg(long)]
        start: Option<f64>,

        #[arg(long)]
        duration: Option<f64>,

        #[arg(long, default_value_t = false)]
        dtw: bool,

        #[arg(long, default_value_t = false)]
        music_debug: bool,

        #[arg(long, default_value_t = false)]
        verbose: bool,
    },

    /// Translate an existing .srt subtitle file into English, Urdu, Arabic, Indonesian, or Spanish
    Translate {
        /// Path to source .srt file
        srt: PathBuf,

        /// Target language (en, ur, ar, id, es)
        #[arg(short, long, value_enum, default_value_t = CliLang::En)]
        lang: CliLang,

        /// Film / series preset for tone & glossary
        #[arg(short, long, value_enum, default_value_t = CliSeries::HollywoodCinema)]
        series: CliSeries,

        /// OpenAI-compatible endpoint (defaults to local Ollama)
        #[arg(long, default_value = "http://localhost:11434/v1/chat/completions")]
        endpoint: String,

        /// Model name
        #[arg(long, default_value = "qwen2.5:7b")]
        model: String,

        /// API key (optional for local Ollama; also reads OPENAI_API_KEY / GEMINI_API_KEY)
        #[arg(long, default_value = "")]
        api_key: String,

        /// Export bilingual (Original + Translated) SRT
        #[arg(long, default_value_t = false)]
        bilingual: bool,
    },

    /// AI-proofread and correct Whisper ASR errors, proper names & punctuation across an entire .srt
    Proofread {
        /// Path to source .srt file
        srt: PathBuf,

        /// Film / series preset for glossary & canonical spellings
        #[arg(short, long, value_enum, default_value_t = CliSeries::HollywoodCinema)]
        series: CliSeries,

        /// Provider endpoint (`codex-cli` for ChatGPT Plus, or any OpenAI-compatible URL)
        #[arg(long, default_value = "codex-cli")]
        endpoint: String,

        /// Model name (`default` uses ~/.codex/config.toml for Codex CLI)
        #[arg(long, default_value = "default")]
        model: String,

        /// API key (not needed for Codex CLI or local Ollama)
        #[arg(long, default_value = "")]
        api_key: String,

        /// Optional: also translate the corrected subtitles into a target language (en, ur, ar, id, es)
        #[arg(long, value_enum)]
        translate_lang: Option<CliLang>,

        /// Export bilingual SRT when --translate-lang is set
        #[arg(long, default_value_t = false)]
        bilingual: bool,
    },

    /// Isolate, filter rumble, level vocals, and export a 16 kHz mono FLAC for external transcribers (e.g. Kaggle)
    ExportAudio {
        /// Path to source video or audio file
        input: PathBuf,

        /// Optional output .flac path (defaults to a new sibling folder beside the source)
        #[arg(short, long)]
        output: Option<PathBuf>,

        /// Path to Kim_Vocal_2.onnx vocal separation model
        #[arg(long, default_value = "models/Kim_Vocal_2.onnx")]
        vocal_model: PathBuf,

        /// Series preset for optional sibling Whisper prompt export
        #[arg(short, long, value_enum, default_value_t = CliSeries::None)]
        series: CliSeries,

        /// Optional glossary text file to include in the Whisper prompt sidecar
        #[arg(long)]
        glossary_file: Option<PathBuf>,

        /// Optional extra terms to append to the Whisper prompt sidecar
        #[arg(long)]
        prompt: Option<String>,

        /// Also write a sibling .whisper-prompt.txt containing glossary & character hints
        #[arg(long, default_value_t = false)]
        write_prompt: bool,
    },

    /// Export a series glossary & character list as a Whisper initial_prompt text hint
    ExportPrompt {
        /// Series preset to export hints for
        #[arg(short, long, value_enum, default_value_t = CliSeries::HollywoodCinema)]
        series: CliSeries,

        /// Optional custom base prompt overriding the preset's built-in prompt
        #[arg(long)]
        custom_prompt: Option<String>,

        /// Optional glossary file (`Term => Target` or plain terms)
        #[arg(long)]
        glossary_file: Option<PathBuf>,

        /// Optional extra character names or domain terms
        #[arg(long)]
        prompt: Option<String>,

        /// Optional Living Series Memory slug override (defaults to preset slug)
        #[arg(long)]
        memory_slug: Option<String>,

        /// Optional output text file (prints to stdout when omitted)
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Info {
            model,
            vad_model,
            vocal_model,
        } => {
            let info = SystemInfo::detect(&model, &vad_model, &vocal_model);
            println!("=== Vellum System Info ===");
            println!("whisper.cpp:   {}", info.whisper_cpp_version);
            println!("CPU threads:   {}", info.cpu_threads);
            if info.gpus.is_empty() {
                println!("Vulkan GPUs:   NONE (CPU fallback)");
            } else {
                for g in &info.gpus {
                    println!(
                        "Vulkan GPU [{}]: {} ({} MB free / {} MB total)",
                        g.id, g.name, g.free_mb, g.total_mb
                    );
                }
            }
            println!(
                "Whisper model: {}",
                if info.whisper_model_ready {
                    "READY"
                } else {
                    "MISSING"
                }
            );
            println!(
                "Silero VAD:    {}",
                if info.vad_model_ready {
                    "READY"
                } else {
                    "MISSING"
                }
            );
            println!(
                "Kim_Vocal_2:   {}",
                if info.vocal_model_ready {
                    "READY"
                } else {
                    "MISSING"
                }
            );
            Ok(())
        }
        Commands::Run {
            input,
            output,
            format,
            series,
            source_language,
            glossary_file,
            prompt,
            model,
            vad_model,
            vocal_model,
            vocal_mode,
            no_separate_vocals,
            save_stems,
            no_vad,
            vad_threshold,
            beam_size,
            threads,
            cpu_only,
            gpu_device,
            no_dialogue_filter,
            start,
            duration,
            dtw,
            music_debug,
            verbose,
        } => {
            let resolved_vocal_mode =
                export::resolve_vocal_mode(no_separate_vocals, vocal_mode.map(Into::into))?;
            let req = PipelineRequest {
                input,
                output_base: output,
                format: format.into(),
                source_lang: source_language,
                series: series.into(),
                glossary_file,
                extra_prompt: prompt,
                whisper_model: model,
                vad_model,
                vocal_model,
                vocal_mode: resolved_vocal_mode,
                separate_vocals: resolved_vocal_mode == vellum_core::VocalIsolationMode::FullVocals,
                vocal_use_gpu: false,
                save_stems,
                use_vad: !no_vad,
                vad_threshold,
                vad_min_speech_ms: 180,
                vad_min_silence_ms: 350,
                vad_speech_pad_ms: 180,
                beam_size,
                no_speech_thold: 0.85,
                no_context: true,
                threads,
                use_gpu: !cpu_only,
                gpu_device,
                gpu_yield_ms: 100,
                dialogue_filter: !no_dialogue_filter,
                start_sec: start,
                duration_sec: duration,
                enable_dtw: dtw,
                music_config: vellum_core::music::MusicDetectConfig::default(),
                max_wrap_chars: 42,
                max_words_per_cue: vellum_core::subtitle::DEFAULT_MAX_WORDS_PER_CUE,
                quiet_logs: !verbose,
                music_debug,
            };

            let res = run_pipeline(&req, |ev| match ev {
                ProgressEvent::Stage(msg) => eprintln!("\n{msg}"),
                ProgressEvent::VocalSeparation {
                    done,
                    total,
                    elapsed_s,
                    eta_s,
                } => {
                    let pct = (done * 100) / total.max(1);
                    eprint!(
                        "\rVocal Separation: {:3}% ({}/{}) | {:5.1}s | ETA {:<12}   ",
                        pct,
                        done,
                        total,
                        elapsed_s,
                        format_eta(eta_s)
                    );
                    let _ = std::io::stderr().flush();
                }
                ProgressEvent::VadReady {
                    chunks,
                    speech_s,
                    total_s,
                } => {
                    eprintln!(
                        "\nSilero VAD: {} active chunks ({:.1}s speech/singing out of {:.1}s)",
                        chunks, speech_s, total_s
                    );
                }
                ProgressEvent::Transcribing {
                    done,
                    total,
                    elapsed_s,
                    eta_s,
                } => {
                    let pct = (done * 100) / total.max(1);
                    eprint!(
                        "\rTranscribing:     {:3}% ({}/{}) | {:5.1}s | ETA {:<12}   ",
                        pct,
                        done,
                        total,
                        elapsed_s,
                        format_eta(eta_s)
                    );
                    let _ = std::io::stderr().flush();
                }
                ProgressEvent::LiveSegment(_)
                | ProgressEvent::Finished(_)
                | ProgressEvent::Failed(_) => {}
            })?;

            println!("\n\nDone!");
            println!(
                "  Segments:   {} ({} ♪ music)",
                res.segments.len(),
                res.music_segments
            );
            println!("  Audio:      {:.1}s", res.audio_duration_s);
            if res.vocal_sep_s > 0.0 {
                println!(
                    "  Vocal sep:  {:.1}s ({})",
                    res.vocal_sep_s,
                    if res.vocal_sep_gpu {
                        "Vulkan WebGPU"
                    } else {
                        "CPU"
                    }
                );
            }
            println!("  Whisper:    {:.1}s", res.whisper_s);
            if res.smart_rescue_s > 0.0 {
                println!("  Gap rescue: {:.1}s", res.smart_rescue_s);
            }
            println!("  Total time: {:.1}s", res.total_s);
            for p in &res.saved_files {
                println!("  Saved:      {}", p.display());
            }
            Ok(())
        }
        Commands::Translate {
            srt,
            lang,
            series,
            endpoint,
            model,
            api_key,
            bilingual,
        } => {
            let mut segs = parse_srt(&srt)?;
            let target: TargetLanguage = lang.into();
            let key = if api_key.is_empty()
                && endpoint != ProviderPreset::OllamaLocal.default_endpoint()
                && !vellum_core::translate::is_codex_cli_endpoint(&endpoint)
            {
                std::env::var("GEMINI_API_KEY")
                    .or_else(|_| std::env::var("OPENAI_API_KEY"))
                    .or_else(|_| std::env::var("GROQ_API_KEY"))
                    .unwrap_or_default()
            } else {
                api_key
            };
            let s_preset: SeriesPreset = series.into();
            let cfg = TranslateConfig {
                endpoint,
                api_key: key,
                model,
                source_lang: s_preset.default_source_lang(),
                target,
                genre: s_preset.default_genre(),
                series: s_preset,
                batch_size: 25,
                single_line_chars: None,
                custom_glossary: String::new(),
                episode_title: srt
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_string(),
                episode_notes: String::new(),
            };
            let pairs = translate_segments(&segs, &cfg, |done, total, _| {
                eprint!("\rTranslating: {done}/{total} cues   ");
                let _ = std::io::stderr().flush();
            })?;
            eprintln!();
            for (idx, tr) in pairs {
                if let Some(s) = segs.iter_mut().find(|x| x.index == idx) {
                    s.translation = Some(tr);
                }
            }
            let out = write_translated_srt(&segs, &srt, target.code(), bilingual)?;
            println!("Saved translated subtitles: {}", out.display());
            Ok(())
        }
        Commands::Proofread {
            srt,
            series,
            endpoint,
            model,
            api_key,
            translate_lang,
            bilingual,
        } => {
            let mut segs = parse_srt(&srt)?;
            let target: TargetLanguage = translate_lang
                .map(Into::into)
                .unwrap_or(TargetLanguage::English);
            let key = if api_key.is_empty()
                && endpoint != ProviderPreset::OllamaLocal.default_endpoint()
                && !vellum_core::translate::is_codex_cli_endpoint(&endpoint)
            {
                std::env::var("GEMINI_API_KEY")
                    .or_else(|_| std::env::var("OPENAI_API_KEY"))
                    .or_else(|_| std::env::var("GROQ_API_KEY"))
                    .unwrap_or_default()
            } else {
                api_key
            };
            let s_preset: SeriesPreset = series.into();
            let cfg = TranslateConfig {
                endpoint,
                api_key: key,
                model,
                source_lang: s_preset.default_source_lang(),
                target,
                genre: s_preset.default_genre(),
                series: s_preset,
                batch_size: 25,
                single_line_chars: None,
                custom_glossary: String::new(),
                episode_title: srt
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_string(),
                episode_notes: String::new(),
            };
            let fixed = proofread_original_segments(&segs, &cfg, None, |done, total, _| {
                eprint!("\rProofreading cues: {done}/{total}   ");
                let _ = std::io::stderr().flush();
            })?;
            eprintln!();
            let mut changed = 0usize;
            for (idx, txt) in fixed {
                if let Some(s) = segs.iter_mut().find(|x| x.index == idx) {
                    if s.text != txt {
                        s.text = txt;
                        changed += 1;
                    }
                }
            }
            let fixed_base = srt.with_file_name(format!(
                "{}.fixed",
                srt.file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("episode")
            ));
            let saved = write_outputs_with_wrap(&segs, &fixed_base, OutputFormat::Srt, 42)?;
            println!(
                "Proofread complete: corrected {changed}/{} cues -> {}",
                segs.len(),
                saved
                    .first()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default()
            );
            if translate_lang.is_some() {
                let pairs = translate_segments(&segs, &cfg, |done, total, _| {
                    eprint!("\rTranslating ({}): {done}/{total} cues   ", target.code());
                    let _ = std::io::stderr().flush();
                })?;
                eprintln!();
                for (idx, tr) in pairs {
                    if let Some(s) = segs.iter_mut().find(|x| x.index == idx) {
                        s.translation = Some(tr);
                    }
                }
                let out = write_translated_srt(&segs, &srt, target.code(), bilingual)?;
                println!("Saved translated subtitles: {}", out.display());
            }
            Ok(())
        }
        Commands::ExportAudio {
            input,
            output,
            vocal_model,
            series,
            glossary_file,
            prompt,
            write_prompt,
        } => export::run_export_audio(
            input,
            output,
            vocal_model,
            series.into(),
            glossary_file,
            prompt,
            write_prompt,
        ),
        Commands::ExportPrompt {
            series,
            custom_prompt,
            glossary_file,
            prompt,
            memory_slug,
            output,
        } => export::run_export_prompt(
            series.into(),
            custom_prompt,
            glossary_file,
            prompt,
            memory_slug,
            output,
        ),
    }
}
