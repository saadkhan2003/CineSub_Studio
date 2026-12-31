use super::types::{
    VideoProjectState, clear_recovery_for, is_project_source, is_subtitle_file, read_newer_draft,
    read_project, run_native_file_dialog, video_draft_file_path, video_project_file_path,
};
use super::{BgMessage, State, types::DialogKind};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use vellum_core::edit::is_audio_only_path;

impl State {
    pub fn choose_replacement_media(&mut self, old: PathBuf) {
        if self.is_running() || self.rx.is_some() {
            return;
        }
        self.launcher_issue = None;
        let (sender, receiver) = mpsc::channel();
        self.rx = Some(receiver);
        let waker = Arc::clone(&self.waker);
        std::thread::spawn(move || {
            let replacement = run_native_file_dialog(DialogKind::ReplacementMedia)
                .into_iter()
                .next();
            let _ = sender.send(BgMessage::PickedReplacementMedia { old, replacement });
            if let Ok(guard) = waker.lock()
                && let Some(wake) = guard.as_ref()
            {
                wake();
            }
        });
    }

    pub(super) fn relink_project(&mut self, old: &Path, replacement: &Path) {
        match relink_snapshots(old, replacement) {
            Ok(cleanup_warning) => {
                self.refresh_recent_projects();
                self.open_saved_project_for_source(replacement.to_path_buf());
                if let Some(warning) = cleanup_warning {
                    self.toast = Some(warning);
                }
            }
            Err(error) => self.project_open_failed(error),
        }
    }
}

fn relink_snapshots(old: &Path, replacement: &Path) -> Result<Option<String>, String> {
    if old.is_file() {
        return Err(
            "The original source is available again. Open the project from the library.".into(),
        );
    }
    if !replacement.is_file()
        || !is_project_source(replacement)
        || is_subtitle_file(old) != is_subtitle_file(replacement)
        || is_audio_only_path(old) != is_audio_only_path(replacement)
    {
        return Err("Choose an available file of the same kind as the original source.".into());
    }
    let old_saved = video_project_file_path(old);
    let old_draft = video_draft_file_path(old);
    let new_saved = video_project_file_path(replacement);
    let new_draft = video_draft_file_path(replacement);
    if new_saved.exists() || new_draft.exists() {
        return Err("The selected file already belongs to a Vellum project.".into());
    }
    let saved = read_project(&old_saved);
    let draft = read_newer_draft(old);
    if (old_saved.exists() && saved.is_none())
        || (old_draft.exists() && read_project(&old_draft).is_none())
    {
        return Err(
            "A project snapshot could not be read. The original files are still available.".into(),
        );
    }
    if saved.is_none() && draft.is_none() {
        return Err("This project no longer has a saved version or recovery draft.".into());
    }
    let mut created = Vec::new();
    for (snapshot, destination) in [(saved, &new_saved), (draft, &new_draft)] {
        if let Some(mut snapshot) = snapshot {
            snapshot.media_path = replacement.to_string_lossy().into_owned();
            if let Err(error) = write_new_snapshot(destination, &snapshot) {
                for path in created {
                    let _ = std::fs::remove_file(path);
                }
                return Err(format!("Could not relink the project: {error}"));
            }
            created.push(destination);
        }
    }
    for path in [&old_draft, &old_saved] {
        if let Err(error) = std::fs::remove_file(path)
            && error.kind() != io::ErrorKind::NotFound
        {
            return Ok(Some(format!(
                "Project relinked. Could not remove the old entry: {error}"
            )));
        }
    }
    clear_recovery_for(old);
    Ok(None)
}

fn write_new_snapshot(path: &Path, snapshot: &VideoProjectState) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("No project folder"))?;
    std::fs::create_dir_all(parent)?;
    let mut stage = tempfile::NamedTempFile::new_in(parent)?;
    stage.write_all(&serde_json::to_vec(snapshot)?)?;
    stage.as_file().sync_all()?;
    stage
        .into_temp_path()
        .persist_noclobber(path)
        .map_err(|error| error.error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::types::{
        read_newer_draft, read_project, video_draft_file_path, video_project_file_path,
    };
    use crate::state::{NavPage, State};

    fn write_snapshot(path: &Path, snapshot: &VideoProjectState) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, serde_json::to_vec(snapshot).unwrap()).unwrap();
    }

    #[test]
    fn relinking_moves_saved_project_and_newer_draft_then_opens_it() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("Moved Away.srt");
        let replacement = dir.path().join("Restored.srt");
        std::fs::write(&replacement, "1\n00:00:00,000 --> 00:00:01,000\nCue\n").unwrap();
        assert!(!old.exists());

        let old_saved = video_project_file_path(&old);
        let old_draft = video_draft_file_path(&old);
        let saved = VideoProjectState {
            media_path: old.to_string_lossy().into_owned(),
            revision: 1,
            project_name: "Moved project".into(),
            ..VideoProjectState::default()
        };
        let newer = VideoProjectState {
            media_path: old.to_string_lossy().into_owned(),
            revision: 2,
            project_name: "Moved project".into(),
            episode_notes: "Newer notes".into(),
            ..VideoProjectState::default()
        };
        write_snapshot(&old_saved, &saved);
        write_snapshot(&old_draft, &newer);
        let mut state = State::new_launcher();
        state.relink_project(&old, &replacement);

        assert_eq!(state.page, NavPage::Studio);
        assert_eq!(state.launcher_page(), None);
        assert_eq!(state.project_name, "Moved project");
        assert_eq!(
            state
                .recovery_prompt
                .as_ref()
                .map(|prompt| prompt.media_path.as_path()),
            Some(replacement.as_path())
        );
        assert!(!old_saved.exists());
        assert!(!old_draft.exists());
        let new_saved = read_project(&video_project_file_path(&replacement)).unwrap();
        assert_eq!(new_saved.media_path, replacement.to_string_lossy());
        assert_eq!(new_saved.project_name, "Moved project");
        assert_eq!(
            read_newer_draft(&replacement)
                .expect("newer draft moved")
                .episode_notes,
            "Newer notes"
        );
        std::fs::remove_file(video_project_file_path(&replacement)).unwrap();
        std::fs::remove_file(video_draft_file_path(&replacement)).unwrap();
    }

    #[test]
    fn relinking_rejects_mismatched_or_already_owned_sources() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("Gone.mp4");
        let wrong_kind = dir.path().join("Wrong.srt");
        std::fs::write(&wrong_kind, "1\n00:00:00,000 --> 00:00:01,000\nCue\n").unwrap();
        let old_saved = video_project_file_path(&old);
        write_snapshot(
            &old_saved,
            &VideoProjectState {
                media_path: old.to_string_lossy().into_owned(),
                revision: 1,
                ..VideoProjectState::default()
            },
        );

        let mismatch = relink_snapshots(&old, &wrong_kind).unwrap_err();
        assert!(mismatch.contains("same kind"));
        assert!(old_saved.exists());

        let owned = dir.path().join("Owned.mp4");
        std::fs::write(&owned, []).unwrap();
        let owned_saved = video_project_file_path(&owned);
        write_snapshot(
            &owned_saved,
            &VideoProjectState {
                media_path: owned.to_string_lossy().into_owned(),
                revision: 1,
                ..VideoProjectState::default()
            },
        );
        let conflict = relink_snapshots(&old, &owned).unwrap_err();
        assert!(conflict.contains("already belongs"));
        assert!(old_saved.exists());
        assert!(owned_saved.exists());
        std::fs::remove_file(old_saved).unwrap();
        std::fs::remove_file(owned_saved).unwrap();
    }
}
