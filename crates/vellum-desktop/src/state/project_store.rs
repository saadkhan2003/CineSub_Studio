use super::types::VideoProjectState;
use std::{fs, io, io::Write, path::Path};

pub(super) const SCHEMA_VERSION: u32 = 1;

/// Legacy project fields use serde defaults. An invalid file must never be treated as absent.
pub(super) fn load(path: &Path) -> io::Result<Option<VideoProjectState>> {
    match fs::read(path) {
        Ok(bytes) => {
            let project: VideoProjectState = serde_json::from_slice(&bytes)?;
            if project.schema_version > SCHEMA_VERSION {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "This project needs a newer version of Vellum.",
                ));
            }
            Ok(Some(project))
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

pub(super) fn save(path: &Path, state: &VideoProjectState) -> io::Result<()> {
    vellum_core::platform::atomic_write(path, serde_json::to_vec(state)?)
}

/// Publishes a new snapshot without replacing any file already at the destination.
pub(super) fn save_new(path: &Path, state: &VideoProjectState) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("No project folder"))?;
    fs::create_dir_all(parent)?;
    let mut stage = tempfile::NamedTempFile::new_in(parent)?;
    stage.write_all(&serde_json::to_vec(state)?)?;
    stage.as_file().sync_all()?;
    stage
        .into_temp_path()
        .persist_noclobber(path)
        .map_err(|error| error.error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_reads_legacy_fields_and_reports_corrupt_json() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("episode.json");
        assert!(load(&path).unwrap().is_none());
        fs::write(&path, br#"{"media_path":"clip.mp4"}"#).unwrap();
        let legacy = load(&path).unwrap().unwrap();
        assert_eq!(legacy.media_path, "clip.mp4");
        assert_eq!(legacy.revision, 0);
        fs::write(&path, br#"{"schema_version":999}"#).unwrap();
        assert_eq!(load(&path).unwrap_err().kind(), io::ErrorKind::InvalidData);
        fs::write(&path, b"broken").unwrap();
        assert!(load(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"broken");
    }
}
