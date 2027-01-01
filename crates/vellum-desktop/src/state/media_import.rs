use super::types::{is_subtitle_file, read_newer_draft, read_project, video_project_file_path};
use super::{BgMessage, JobStatus, NavPage, State};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use vellum_core::edit::is_audio_only_path;

impl State {
    pub(super) fn select_local_media(&mut self, path: PathBuf, subtitle: Option<PathBuf>) {
        if !path.is_file() {
            self.project_open_failed(format!("File is unavailable: {}", path.display()));
            return;
        }
        if is_audio_only_path(&path)
            || is_subtitle_file(&path)
            || read_project(&video_project_file_path(&path)).is_some()
            || read_newer_draft(&path).is_some()
        {
            self.enter_imported_project_with_subtitle(&path, false, subtitle.as_deref());
        } else {
            if let Some(player) = &self.player {
                player.pause();
            }
            self.local_media_error = None;
            self.local_media_choice = Some(path);
            self.local_media_subtitle = subtitle;
            self.page = NavPage::Studio;
        }
    }

    pub(super) fn enter_imported_project(&mut self, path: &Path, from_url: bool) -> bool {
        self.enter_imported_project_with_subtitle(path, from_url, None)
    }

    fn enter_imported_project_with_subtitle(
        &mut self,
        path: &Path,
        from_url: bool,
        subtitle: Option<&Path>,
    ) -> bool {
        let project_name = if matches!(
            self.launcher,
            Some(super::LauncherPage::NewProject | super::LauncherPage::ImportLink)
        ) {
            self.launcher_project_name
                .text
                .trim()
                .chars()
                .take(120)
                .collect()
        } else {
            String::new()
        };
        let new_project = read_project(&video_project_file_path(path)).is_none()
            && read_newer_draft(path).is_none();
        if !self.open_media_workspace_with_subtitle(path, false, subtitle) {
            self.local_media_error = self.toast.clone();
            return false;
        }
        self.local_media_choice = None;
        self.local_media_subtitle = None;
        self.local_media_error = None;
        if new_project {
            self.project_name = project_name;
            if from_url
                && self.synopsis_input.text.trim().is_empty()
                && let Some(hint) = vellum_core::entity_grounding::extract_media_metadata_hint(path)
            {
                self.synopsis_input.replace_text(hint);
            }
            if let Err(error) = self.save_project_permanently() {
                self.saved_project_snapshot = None;
                self.mark_project_unsaved();
                if self.launcher.is_some() {
                    self.launcher_save_error = Some(error);
                    self.page = NavPage::Dashboard;
                    return false;
                }
                self.toast = Some(format!(
                    "Opened the file, but could not create the project: {error}"
                ));
            }
        }
        self.show_ready_project();
        true
    }

    pub fn use_original_media(&mut self) {
        if !self.extracting_local_audio
            && let Some(path) = self.local_media_choice.clone()
        {
            let subtitle = self.local_media_subtitle.clone();
            self.enter_imported_project_with_subtitle(&path, false, subtitle.as_deref());
        }
    }

    pub fn cancel_local_media_choice(&mut self) {
        if !self.extracting_local_audio {
            self.launcher_issue = None;
            self.local_media_choice = None;
            self.local_media_subtitle = None;
            self.local_media_error = None;
            self.page = NavPage::Dashboard;
        }
    }

    pub fn extract_local_audio(&mut self) {
        if self.is_running() || self.rx.is_some() {
            return;
        }
        let Some(source) = self.local_media_choice.clone() else {
            return;
        };
        self.local_media_error = None;
        self.extracting_local_audio = true;
        self.status = JobStatus::Running {
            stage: "Extracting audio".into(),
            progress: 0.0,
            detail: "Creating a separate lossless audio file".into(),
        };
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let waker = Arc::clone(&self.waker);
        std::thread::spawn(move || {
            let result = vellum_core::audio::extract_project_audio(
                &source,
                &vellum_core::platform::data_dir().join("project-audio"),
            )
            .map_err(|error| format!("{error:#}"));
            let _ = tx.send(BgMessage::AudioImportFinished(result));
            if let Ok(guard) = waker.lock()
                && let Some(wake) = guard.as_ref()
            {
                wake();
            }
        });
    }

    pub(super) fn finish_local_audio_import(&mut self, result: Result<PathBuf, String>) {
        self.extracting_local_audio = false;
        self.status = JobStatus::Idle;
        match result {
            Ok(path) => {
                let subtitle = self.local_media_subtitle.clone();
                self.enter_imported_project_with_subtitle(&path, false, subtitle.as_deref());
            }
            Err(error) => self.local_media_error = Some(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::WorkspaceAction;
    use rune::{Env, Runtime};

    #[test]
    fn new_local_video_requires_media_choice_before_studio() {
        let dir = tempfile::tempdir().unwrap();
        let video = dir.path().join("Episode 01.mp4");
        std::fs::write(&video, []).unwrap();
        let mut state = State::new();
        state.onboarding_open = false;
        state.walkthrough_active = false;

        assert_eq!(state.page, NavPage::Dashboard);
        state.open_page(NavPage::Studio);
        assert_eq!(state.page, NavPage::Dashboard);

        state.request_workspace_action(WorkspaceAction::OpenMedia(video.clone()));
        assert_eq!(state.page, NavPage::Studio);
        assert_eq!(state.local_media_choice.as_deref(), Some(video.as_path()));
        assert!(state.input_path.text.is_empty());

        let mut rt = Runtime::new(state, crate::ui::view, (1280.0, 800.0), Env::new(true, 1.0));
        rt.frame(0.0);
        rt.click("studio-media-back");
        assert_eq!(rt.state.page, NavPage::Dashboard);
        assert!(rt.state.local_media_choice.is_none());
        assert!(rt.state.input_path.text.is_empty());
        assert!(video.is_file());
    }

    #[test]
    fn extracted_audio_project_keeps_the_subtitles_selected_for_the_video() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("Episode 01.mp4");
        let subtitle = dir.path().join("Episode 01.srt");
        let extracted_dir = dir.path().join("project-audio");
        std::fs::create_dir(&extracted_dir).unwrap();
        let extracted = extracted_dir.join("Episode 01.flac");
        std::fs::write(&source, []).unwrap();
        std::fs::write(&extracted, []).unwrap();
        std::fs::write(&subtitle, "1\n00:00:00,000 --> 00:00:01,000\nEpisode cue\n").unwrap();

        let mut state = State::new();
        state.handle_dropped_files(&[source, subtitle.clone()]);
        assert!(state.local_media_choice.is_some());
        state.finish_local_audio_import(Ok(extracted.clone()));

        assert_eq!(state.input_path.text, extracted.to_string_lossy());
        assert_eq!(state.segments[0].text, "Episode cue");
        assert_eq!(state.saved_files, vec![subtitle]);
        std::fs::remove_file(video_project_file_path(&extracted)).unwrap();
    }

    #[test]
    fn an_existing_audio_project_reopens_without_media_choice() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Episode.flac");
        std::fs::write(&path, []).unwrap();
        let project_path = video_project_file_path(&path);
        let mut state = State::new();
        state.request_workspace_action(WorkspaceAction::OpenMedia(path.clone()));
        assert_eq!(state.page, NavPage::Studio);
        assert!(state.local_media_choice.is_none());
        let snapshot = read_project(&project_path).unwrap();
        assert_eq!(snapshot.media_path, path.to_string_lossy());
        assert!(!state.has_unsaved_project());

        state.open_page(NavPage::Dashboard);
        state.request_workspace_action(WorkspaceAction::OpenMedia(path));
        assert_eq!(state.page, NavPage::Studio);
        assert_eq!(
            read_project(&project_path).unwrap().revision,
            snapshot.revision
        );
        std::fs::remove_file(project_path).unwrap();
    }
}
