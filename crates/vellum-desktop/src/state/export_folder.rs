use std::path::{Path, PathBuf};

/// Creates a unique output folder beside `anchor` so automatic saves never overwrite an existing
/// subtitle or media file next to the source.
pub(super) fn create_dir(anchor: &Path, label: &str) -> std::io::Result<tempfile::TempDir> {
    let parent = anchor
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let stem = anchor
        .file_stem()
        .unwrap_or_else(|| std::ffi::OsStr::new("episode"))
        .to_string_lossy();
    tempfile::Builder::new()
        .prefix(&format!("{stem}-{label}-"))
        .tempdir_in(parent)
}

/// Builds the output base path inside `directory`, keeping the source file's stem.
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
}
