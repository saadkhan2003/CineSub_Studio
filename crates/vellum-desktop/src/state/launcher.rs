use super::{NavPage, State, WorkspaceAction};

pub const LAUNCHER_SIZE: (f32, f32) = (760.0, 500.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LauncherPage {
    Projects,
    NewProject,
    ImportLink,
    Setup,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectFilter {
    All,
    Saved,
    Recovery,
}

impl State {
    pub fn new_launcher() -> Self {
        let mut state = Self::new();
        state.launcher = Some(LauncherPage::Projects);
        state.onboarding_open = false;
        state
    }

    pub fn launcher_page(&self) -> Option<LauncherPage> {
        // Explicit desktop preview scenes can navigate directly to an editor page.
        match self.page {
            NavPage::Dashboard => self.launcher,
            NavPage::Studio if self.local_media_choice.is_some() => self.launcher,
            _ => None,
        }
    }

    pub fn show_launcher_page(&mut self, page: LauncherPage) {
        if self.is_running() || self.rx.is_some() || self.launcher_save_error.is_some() {
            return;
        }
        self.launcher_issue = None;
        if page != LauncherPage::ImportLink {
            self.launcher_project_name.replace_text("");
        }
        self.launcher = Some(page);
        self.page = NavPage::Dashboard;
    }

    pub fn open_library_project(&mut self, path: std::path::PathBuf, recover: bool) {
        self.request_workspace_action(if recover {
            WorkspaceAction::RecoverDraft(path)
        } else {
            WorkspaceAction::OpenMedia(path)
        });
    }

    pub(super) fn open_saved_project_for_source(&mut self, path: std::path::PathBuf) {
        use super::types::{read_newer_draft, video_project_file_path};

        let saved = video_project_file_path(&path);
        match super::project_store::load(&saved) {
            Ok(Some(_)) => self.open_library_project(path, false),
            _ if read_newer_draft(&path).is_some() => self.open_library_project(path, true),
            Ok(None) => self.project_open_failed(
                "No Vellum project matches this file. Choose New Project to use it.".into(),
            ),
            Err(error) => self.project_open_failed(format!(
                "Could not read project {}: {error}",
                saved.display()
            )),
        }
    }

    pub(super) fn project_open_failed(&mut self, message: String) {
        self.launcher_issue = Some(message.clone());
        self.toast = Some(message);
    }

    pub fn retry_launcher_save(&mut self) {
        if self.launcher_save_error.is_none() {
            return;
        }
        match self.save_project_permanently() {
            Ok(true) => self.show_ready_project(),
            Ok(false) => {
                self.launcher_save_error = Some("The project source is unavailable.".into())
            }
            Err(error) => self.launcher_save_error = Some(error),
        }
    }

    pub fn cancel_launcher_save(&mut self) {
        if self.launcher_save_error.take().is_some() {
            self.reset_workspace(std::path::Path::new(""));
            self.show_launcher_page(LauncherPage::Projects);
        }
    }

    pub(super) fn show_ready_project(&mut self) {
        self.launcher_issue = None;
        self.launcher_save_error = None;
        self.expand_studio_window |= self.launcher.take().is_some();
        self.page = NavPage::Studio;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::types::{VideoProjectState, video_draft_file_path, video_project_file_path};
    use crate::state::{BgMessage, poll};
    use rune::{App, AppSpec, Env, Runtime};
    use std::sync::{Arc, atomic::AtomicBool, mpsc};

    fn launcher_runtime() -> Runtime<State> {
        let spec = AppSpec::new(
            "Vellum",
            LAUNCHER_SIZE,
            State::new_launcher,
            crate::ui::view,
        );
        let mut rt = App::new(AppSpec {
            poll: Some(poll),
            ..spec
        })
        .headless_runtime(LAUNCHER_SIZE, Env::new(true, 1.0));
        rt.frame(0.0);
        rt
    }

    fn write_subtitles(path: &std::path::Path) {
        std::fs::write(path, "1\n00:00:00,000 --> 00:00:01,000\nTest cue\n").unwrap();
    }

    #[test]
    fn saved_project_and_newer_draft_open_directly_from_library() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Episode.srt");
        write_subtitles(&path);
        let saved = video_project_file_path(&path);
        let draft = video_draft_file_path(&path);
        std::fs::create_dir_all(saved.parent().unwrap()).unwrap();
        std::fs::create_dir_all(draft.parent().unwrap()).unwrap();
        let mut snapshot = VideoProjectState {
            media_path: path.to_string_lossy().into_owned(),
            revision: 1,
            ..VideoProjectState::default()
        };
        std::fs::write(&saved, serde_json::to_vec(&snapshot).unwrap()).unwrap();
        snapshot.revision = 2;
        snapshot.episode_notes = "Recovered notes".into();
        std::fs::write(&draft, serde_json::to_vec(&snapshot).unwrap()).unwrap();

        for (button, notes) in [("open", ""), ("recover", "Recovered notes")] {
            let mut rt = launcher_runtime();
            assert_eq!(rt.viewport(), LAUNCHER_SIZE);
            assert_eq!(rt.state.launcher_page(), Some(LauncherPage::Projects));
            rt.state.recent_search.replace_text("Episode.srt");
            rt.frame(0.05);
            let index = rt
                .state
                .recent_projects
                .iter()
                .filter(|project| project.filename.to_lowercase().contains("episode.srt"))
                .position(|project| project.media_path == path)
                .unwrap();
            rt.click(&format!("dash-proj-{button}-{index}"));
            rt.frame(0.10);
            assert_eq!(rt.state.launcher_page(), None);
            assert_eq!(rt.state.page, NavPage::Studio);
            assert_eq!(rt.state.episode_notes.text, notes);
            assert!(rt.take_toggle_maximized());
            assert!(rt.core_mut().host.window_frame.take().is_none());
        }

        std::fs::remove_file(saved).unwrap();
        std::fs::remove_file(draft).unwrap();
    }

    #[test]
    fn new_project_name_is_saved_and_browse_reopens_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("New launcher project.srt");
        write_subtitles(&path);

        let mut rt = launcher_runtime();
        rt.click("launcher-new");
        rt.frame(0.05);
        assert_eq!(rt.state.launcher_page(), Some(LauncherPage::NewProject));
        assert_eq!(rt.viewport(), LAUNCHER_SIZE);
        rt.update(|state, _| {
            state.launcher_project_name.replace_text("Caption Review");
            state.handle_dropped_files(std::slice::from_ref(&path));
        });
        rt.frame(0.10);
        assert_eq!(rt.state.project_name, "Caption Review");
        assert_eq!(rt.state.launcher_page(), None);

        let mut reopened = launcher_runtime();
        reopened.state.open_saved_project_for_source(path.clone());
        assert_eq!(reopened.state.project_name, "Caption Review");
        assert_eq!(reopened.state.launcher_page(), None);
        assert!(reopened.state.recent_projects.iter().any(|project| {
            project.media_path == path && project.project_name == "Caption Review"
        }));
        std::fs::remove_file(video_project_file_path(&path)).unwrap();
    }

    #[test]
    fn local_folder_opens_video_and_subtitles_after_confirmation() {
        let dir = tempfile::tempdir().unwrap();
        let videos = dir.path().join("Vídeos");
        let subtitles = dir.path().join("ذیلی عنوانات");
        std::fs::create_dir(&videos).unwrap();
        std::fs::create_dir(&subtitles).unwrap();
        let video = videos.join("Local fixture.mp4");
        let subtitle = subtitles.join("Local fixture.SRT");
        std::fs::write(&video, []).unwrap();
        write_subtitles(&subtitle);
        let original = std::fs::read(&subtitle).unwrap();

        let mut rt = launcher_runtime();
        rt.state.handle_dropped_files(&[dir.path().to_path_buf()]);
        rt.frame(0.05);
        assert_eq!(rt.viewport(), LAUNCHER_SIZE);
        assert_eq!(
            rt.state.local_media_choice.as_deref(),
            Some(video.as_path())
        );
        assert!(rt.state.input_path.text.is_empty());
        assert!(!rt.take_toggle_maximized());

        rt.click("studio-media-back");
        rt.frame(0.10);
        assert_eq!(rt.viewport(), LAUNCHER_SIZE);
        assert_eq!(rt.state.page, NavPage::Dashboard);

        rt.state.handle_dropped_files(&[dir.path().to_path_buf()]);
        rt.frame(0.15);
        rt.click("studio-media-original");
        rt.frame(0.20);
        assert!(rt.take_toggle_maximized());
        assert!(rt.core_mut().host.window_frame.take().is_none());
        assert_eq!(rt.state.launcher_page(), None);
        assert_eq!(rt.state.input_path.text, video.to_string_lossy());
        assert_eq!(rt.state.segments[0].text, "Test cue");
        rt.state.cue_editor.replace_text("Edited in Studio");
        assert!(rt.state.try_save_all_changes("studio"));
        assert_eq!(std::fs::read(&subtitle).unwrap(), original);

        let mut reopened = launcher_runtime();
        reopened
            .state
            .handle_dropped_files(&[dir.path().to_path_buf()]);
        assert!(reopened.state.local_media_choice.is_none());
        assert_eq!(reopened.state.segments[0].text, "Edited in Studio");
        std::fs::remove_file(video_project_file_path(&video)).unwrap();
    }

    #[test]
    fn retry_first_save_opens_studio_and_cancel_returns_to_projects() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Retry project.srt");
        write_subtitles(&path);

        let mut rt = launcher_runtime();
        assert!(rt.state.open_media_workspace(&path, false));
        rt.state.project_name = "Retry project".into();
        rt.state.launcher_save_error = Some("Disk full".into());
        rt.state.page = NavPage::Dashboard;
        rt.frame(0.05);
        assert_eq!(rt.state.launcher_page(), Some(LauncherPage::Projects));
        rt.click("launcher-save-retry");
        rt.frame(0.10);
        assert_eq!(rt.state.launcher_save_error, None);
        assert_eq!(rt.state.page, NavPage::Studio);
        assert_eq!(rt.state.launcher_page(), None);
        assert!(rt.state.project_saved_permanently);
        std::fs::remove_file(video_project_file_path(&path)).unwrap();

        let second = dir.path().join("Cancel project.srt");
        write_subtitles(&second);
        let mut rt = launcher_runtime();
        assert!(rt.state.open_media_workspace(&second, false));
        rt.state.launcher_save_error = Some("Disk full".into());
        rt.state.page = NavPage::Dashboard;
        rt.frame(0.05);
        rt.click("launcher-save-back");
        rt.frame(0.10);
        assert_eq!(rt.state.launcher_save_error, None);
        assert_eq!(rt.state.page, NavPage::Dashboard);
        assert_eq!(rt.state.launcher_page(), Some(LauncherPage::Projects));
        assert!(rt.state.input_path.text.is_empty());
    }

    #[test]
    fn failed_or_cancelled_imports_stay_in_launcher() {
        let dir = tempfile::tempdir().unwrap();
        let mut rt = launcher_runtime();
        rt.state
            .request_workspace_action(WorkspaceAction::OpenMedia(dir.path().join("missing.mp4")));
        rt.frame(0.05);
        assert!(
            rt.state
                .launcher_issue
                .as_deref()
                .unwrap()
                .contains("unavailable")
        );
        assert_eq!(rt.viewport(), LAUNCHER_SIZE);
        rt.click("launcher-link");
        rt.frame(0.10);
        assert_eq!(rt.state.launcher_page(), Some(LauncherPage::ImportLink));

        let file = dir.path().join("Downloaded.srt");
        write_subtitles(&file);
        let (sender, receiver) = mpsc::channel();
        rt.state.rx = Some(receiver);
        rt.state.url_downloading = true;
        rt.state.url_cancel = Some(Arc::new(AtomicBool::new(true)));
        sender
            .send(BgMessage::UrlDownloadDone(file.clone()))
            .unwrap();
        rt.frame(0.15);
        assert_eq!(rt.viewport(), LAUNCHER_SIZE);
        assert_eq!(rt.state.launcher_page(), Some(LauncherPage::ImportLink));
        assert!(rt.state.input_path.text.is_empty());
        assert!(!rt.take_toggle_maximized());

        let (sender, receiver) = mpsc::channel();
        rt.state.rx = Some(receiver);
        rt.state.url_downloading = true;
        sender
            .send(BgMessage::UrlDownloadDone(file.clone()))
            .unwrap();
        rt.frame(0.20);
        assert!(rt.take_toggle_maximized());
        assert!(rt.core_mut().host.window_frame.take().is_none());
        assert_eq!(rt.state.launcher_page(), None);
        assert_eq!(rt.state.input_path.text, file.to_string_lossy());
        std::fs::remove_file(video_project_file_path(&file)).unwrap();
    }
}
