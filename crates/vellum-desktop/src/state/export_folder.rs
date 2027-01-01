use std::path::{Path, PathBuf};

fn parent_dir(anchor: &Path) -> &Path {
    anchor
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}

fn stem_for(anchor: &Path) -> String {
    anchor
        .file_stem()
        .and_then(|stem| stem.to_str())
        .map(str::trim)
        .filter(|stem| !stem.is_empty())
        .unwrap_or("episode")
        .to_string()
}

/// Creates a unique output folder named `<stem>-<label>-XXXX` inside `parent`.
pub(super) fn create_dir_in(
    parent: &Path,
    stem: &str,
    label: &str,
) -> std::io::Result<tempfile::TempDir> {
    std::fs::create_dir_all(parent)?;
    let stem = stem.trim();
    let stem = if stem.is_empty() { "episode" } else { stem };
    tempfile::Builder::new()
        .prefix(&format!("{stem}-{label}-"))
        .tempdir_in(parent)
}

/// Creates a unique output folder beside `anchor` so automatic saves never overwrite an existing
/// subtitle or media file next to the source.
pub(super) fn create_dir(anchor: &Path, label: &str) -> std::io::Result<tempfile::TempDir> {
    create_dir_in(parent_dir(anchor), &stem_for(anchor), label)
}

/// Creates a unique output folder beside the source when one is loaded, or under Vellum's own
/// exports folder when no source path is available.
pub(super) fn create_for_source(
    source: Option<&Path>,
    stem_hint: &str,
    label: &str,
) -> std::io::Result<tempfile::TempDir> {
    match source.filter(|path| !path.as_os_str().is_empty()) {
        Some(anchor) => create_dir(anchor, label),
        None => create_dir_in(
            &vellum_core::platform::data_dir().join("exports"),
            stem_hint,
            label,
        ),
    }
}

/// Builds the output base path inside `directory`, keeping the source file's name (and therefore
/// its stem and extension).
pub(super) fn base_in(directory: &Path, anchor: &Path) -> PathBuf {
    directory.join(
        anchor
            .file_name()
            .unwrap_or_else(|| std::ffi::OsStr::new("episode")),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use vellum_core::subtitle::{TranscriptSegment, write_translated_srt_with_wrap};

    #[test]
    fn output_folders_are_unique_beside_the_source() {
        let directory = tempfile::tempdir().unwrap();
        let source = directory.path().join("episode.mp4");
        std::fs::write(&source, []).unwrap();
        let sidecar = directory.path().join("episode.srt");
        std::fs::write(&sidecar, "original").unwrap();

        let first = create_dir(&source, "translated").unwrap();
        let second = create_dir(&source, "translated").unwrap();
        assert_ne!(first.path(), second.path());
        assert_eq!(first.path().parent(), Some(directory.path()));
        let base = base_in(first.path(), &source);
        assert_eq!(base.with_extension("srt").parent(), Some(first.path()));
        assert_eq!(std::fs::read_to_string(&sidecar).unwrap(), "original");
    }

    #[test]
    fn automatic_translation_saves_leave_existing_sidecars_untouched() {
        let directory = tempfile::tempdir().unwrap();
        let source = directory.path().join("episode.mp4");
        std::fs::write(&source, []).unwrap();
        let sidecar = directory.path().join("episode.srt");
        std::fs::write(&sidecar, "original sidecar").unwrap();

        let output_dir = create_dir(&source, "translated").unwrap();
        let base = base_in(output_dir.path(), &source);
        let segment = TranscriptSegment {
            index: 1,
            start_ms: 0,
            end_ms: 1_000,
            text: "Hello".into(),
            translation: Some("Hola".into()),
            actor: None,
            is_music: false,
            no_speech_prob: 0.0,
            words: Vec::new(),
        };
        let saved = write_translated_srt_with_wrap(&[segment], &base, "es", false, 42).unwrap();

        assert_eq!(saved.parent(), Some(output_dir.path()));
        assert!(saved.exists());
        assert_eq!(
            std::fs::read_to_string(&sidecar).unwrap(),
            "original sidecar"
        );
        assert!(!directory.path().join("episode.es.srt").exists());
    }

    #[test]
    fn dotted_stems_and_nested_sources_keep_descriptive_folders() {
        let directory = tempfile::tempdir().unwrap();
        let season = directory.path().join("Show").join("Season 1");
        std::fs::create_dir_all(&season).unwrap();
        let source = season.join("Episode.1080p.WEB-DL.mkv");
        std::fs::write(&source, []).unwrap();
        for name in [
            "Episode.1080p.WEB-DL.srt",
            "Episode.1080p.WEB-DL.en.srt",
            "Episode.1080p.WEB-DL.tr-en.srt",
        ] {
            std::fs::write(season.join(name), "existing sidecar").unwrap();
        }

        let output = create_dir(&source, "multilang").unwrap();
        assert_eq!(output.path().parent(), Some(season.as_path()));
        let folder_name = output
            .path()
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap();
        assert!(
            folder_name.starts_with("Episode.1080p.WEB-DL-multilang-"),
            "{folder_name}"
        );
        assert_eq!(
            base_in(output.path(), &source).file_name(),
            source.file_name()
        );
        for name in [
            "Episode.1080p.WEB-DL.srt",
            "Episode.1080p.WEB-DL.en.srt",
            "Episode.1080p.WEB-DL.tr-en.srt",
            "Episode.1080p.WEB-DL.srt",
        ] {
            assert_eq!(
                std::fs::read_to_string(season.join(name)).unwrap(),
                "existing sidecar"
            );
        }
    }

    #[test]
    fn create_dir_in_creates_missing_parent_folders() {
        let directory = tempfile::tempdir().unwrap();
        let nested = directory.path().join("missing").join("outputs");
        let output = create_dir_in(&nested, "Episode.02", "split").unwrap();
        assert_eq!(output.path().parent(), Some(nested.as_path()));
        let folder_name = output
            .path()
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap();
        assert!(
            folder_name.starts_with("Episode.02-split-"),
            "{folder_name}"
        );
    }
}
