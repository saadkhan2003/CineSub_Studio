use anyhow::{Context, Result, bail};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::{SystemTime, UNIX_EPOCH};
use vellum_core::glossary::{SeriesPreset, build_initial_prompt_with_options};
use vellum_core::series_memory::SeriesMemory;

/// Resolves `--vocal-mode` and legacy `--no-separate-vocals` into one `VocalIsolationMode`.
pub fn resolve_vocal_mode(
    no_separate_vocals: bool,
    vocal_mode: Option<vellum_core::VocalIsolationMode>,
) -> Result<vellum_core::VocalIsolationMode> {
    match (no_separate_vocals, vocal_mode) {
        (true, Some(vellum_core::VocalIsolationMode::FullVocals)) => {
            bail!("--no-separate-vocals cannot be combined with --vocal-mode full-vocals")
        }
        (true, Some(vellum_core::VocalIsolationMode::SmartAuto)) => {
            bail!("--no-separate-vocals cannot be combined with --vocal-mode smart-auto")
        }
        (true, _) => Ok(vellum_core::VocalIsolationMode::FastGpu),
        (false, Some(mode)) => Ok(mode),
        (false, None) => Ok(vellum_core::VocalIsolationMode::SmartAuto),
    }
}

/// Creates a unique sibling folder `<stem>-transcription-audio-<id>` beside `input`
/// so CLI exports never overwrite existing sidecar files.
fn create_unique_export_dir(input: &Path) -> Result<PathBuf> {
    let parent = input
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("episode");
    std::fs::create_dir_all(parent)
        .with_context(|| format!("Failed to create parent directory {}", parent.display()))?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let pid = std::process::id();
    for attempt in 0u32..1000 {
        let candidate = parent.join(format!(
            "{stem}-transcription-audio-{stamp:x}-{pid:x}-{attempt}"
        ));
        match std::fs::create_dir(&candidate) {
            Ok(()) => return Ok(candidate),
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(err) => {
                return Err(err).with_context(|| {
                    format!("Failed to create export folder {}", candidate.display())
                });
            }
        }
    }
    bail!(
        "Could not create a unique export folder beside {}",
        input.display()
    )
}

fn default_flac_name(input: &Path) -> String {
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("episode");
    format!("{stem}.transcription.flac")
}

/// Resolves the destination `.flac` path. When `output` is `None`, creates a fresh
/// sibling folder and returns `(flac_path, Some(created_dir))` so failed runs can clean up.
pub fn resolve_export_audio_output(
    input: &Path,
    output: Option<PathBuf>,
) -> Result<(PathBuf, Option<PathBuf>)> {
    if let Some(path) = output {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent).with_context(|| {
                format!("Failed to create output directory {}", parent.display())
            })?;
        }
        return Ok((path, None));
    }
    let dir = create_unique_export_dir(input)?;
    let path = dir.join(default_flac_name(input));
    Ok((path, Some(dir)))
}

pub fn build_prompt_text(
    series: SeriesPreset,
    custom_prompt: Option<&str>,
    glossary_file: Option<&Path>,
    extra_prompt: Option<&str>,
    memory_slug: Option<&str>,
) -> Result<Option<String>> {
    let slug = memory_slug.unwrap_or_else(|| series.cli_slug());
    let mem_additions = SeriesMemory::load_for_series(slug).whisper_prompt_additions();
    build_initial_prompt_with_options(
        series,
        custom_prompt,
        glossary_file,
        extra_prompt,
        (!mem_additions.is_empty()).then_some(mem_additions.as_str()),
    )
}

pub fn run_export_audio(
    input: PathBuf,
    output: Option<PathBuf>,
    vocal_model: PathBuf,
    series: SeriesPreset,
    glossary_file: Option<PathBuf>,
    extra_prompt: Option<String>,
    write_prompt: bool,
) -> Result<()> {
    if !input.is_file() {
        bail!("Input file not found: {}", input.display());
    }
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let resolved_model = vellum_core::downloads::resolve_model_path(&cwd, &vocal_model);
    if !resolved_model.is_file() {
        bail!(
            "Kim_Vocal_2 model not found at {}. Run `./scripts/download-models.sh` or install it in Downloads & Setup.",
            resolved_model.display()
        );
    }

    let (flac_out, created_dir) = resolve_export_audio_output(&input, output)?;
    let duration_s = vellum_core::edit::probe_media_duration_s(&input);
    let cancel = AtomicBool::new(false);
    let result = vellum_core::audio::export_transcription_audio(
        &input,
        &flac_out,
        &resolved_model,
        &cancel,
        |processed_s| {
            if duration_s > 0.0 {
                let pct = ((processed_s / duration_s) * 100.0).clamp(0.0, 100.0);
                eprint!(
                    "\rExporting transcription audio: {:5.1}% ({:.1}s / {:.1}s)   ",
                    pct, processed_s, duration_s
                );
            } else {
                eprint!("\rExporting transcription audio: {:.1}s   ", processed_s);
            }
            let _ = std::io::stderr().flush();
        },
    );
    eprintln!();

    if let Err(err) = result {
        if let Some(dir) = created_dir {
            let _ = std::fs::remove_dir(&dir);
        }
        return Err(err);
    }

    println!("Saved transcription audio: {}", flac_out.display());
    if write_prompt {
        if let Some(prompt) = build_prompt_text(
            series,
            None,
            glossary_file.as_deref(),
            extra_prompt.as_deref(),
            None,
        )? {
            let prompt_path = flac_out.with_extension("whisper-prompt.txt");
            std::fs::write(&prompt_path, format!("{prompt}\n"))
                .with_context(|| format!("Failed writing {}", prompt_path.display()))?;
            println!("Saved Whisper prompt:      {}", prompt_path.display());
        } else {
            eprintln!("Note: no glossary/character prompt terms configured for this series.");
        }
    }
    Ok(())
}

pub fn run_export_prompt(
    series: SeriesPreset,
    custom_prompt: Option<String>,
    glossary_file: Option<PathBuf>,
    extra_prompt: Option<String>,
    memory_slug: Option<String>,
    output: Option<PathBuf>,
) -> Result<()> {
    let prompt = build_prompt_text(
        series,
        custom_prompt.as_deref(),
        glossary_file.as_deref(),
        extra_prompt.as_deref(),
        memory_slug.as_deref(),
    )?
    .unwrap_or_default();

    if let Some(path) = output {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent).with_context(|| {
                format!("Failed to create output directory {}", parent.display())
            })?;
        }
        std::fs::write(&path, format!("{prompt}\n"))
            .with_context(|| format!("Failed writing {}", path.display()))?;
        println!("Saved Whisper prompt: {}", path.display());
    } else if !prompt.is_empty() {
        println!("{prompt}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use vellum_core::VocalIsolationMode;

    #[test]
    fn vocal_mode_resolution_supports_full_vocals_and_legacy_flag() {
        assert_eq!(
            resolve_vocal_mode(false, None).unwrap(),
            VocalIsolationMode::SmartAuto
        );
        assert_eq!(
            resolve_vocal_mode(false, Some(VocalIsolationMode::FullVocals)).unwrap(),
            VocalIsolationMode::FullVocals
        );
        assert_eq!(
            resolve_vocal_mode(true, None).unwrap(),
            VocalIsolationMode::FastGpu
        );
        assert_eq!(
            resolve_vocal_mode(true, Some(VocalIsolationMode::FastGpu)).unwrap(),
            VocalIsolationMode::FastGpu
        );
        assert!(resolve_vocal_mode(true, Some(VocalIsolationMode::FullVocals)).is_err());
    }

    #[test]
    fn default_flac_name_keeps_source_stem() {
        assert_eq!(
            default_flac_name(Path::new("/tmp/Episode.01.mkv")),
            "Episode.01.transcription.flac"
        );
    }

    #[test]
    fn auto_export_output_creates_unique_sibling_directory() {
        let base =
            std::env::temp_dir().join(format!("vellum-cli-export-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let input = base.join("ep01.mp4");
        std::fs::write(&input, []).unwrap();

        let (first, dir1) = resolve_export_audio_output(&input, None).unwrap();
        let (second, dir2) = resolve_export_audio_output(&input, None).unwrap();
        assert_ne!(first, second);
        assert_eq!(first.file_name().unwrap(), "ep01.transcription.flac");
        assert!(dir1.unwrap().is_dir());
        assert!(dir2.unwrap().is_dir());

        let _ = std::fs::remove_dir_all(&base);
    }
}
