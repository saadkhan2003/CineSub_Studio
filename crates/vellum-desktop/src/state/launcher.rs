use super::{NavPage, State, WorkspaceAction};

pub const LAUNCHER_SIZE: (f32, f32) = (760.0, 500.0);
pub const STUDIO_SIZE: (f32, f32) = (1380.0, 840.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LauncherPage {
    Projects,
    ImportLink,
    Setup,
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
        if self.is_running() || self.rx.is_some() {
            return;
        }
        self.launcher_issue = None;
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

    pub(super) fn project_open_failed(&mut self, message: String) {
        self.launcher_issue = Some(message.clone());
        self.toast = Some(message);
    }

    pub(super) fn show_ready_project(&mut self) {
        self.launcher_issue = None;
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
            assert_eq!(
                rt.core_mut()
                    .host
                    .window_frame
                    .take()
                    .and_then(|frame| frame.size),
                Some(STUDIO_SIZE)
            );
        }

        std::fs::remove_file(saved).unwrap();
        std::fs::remove_file(draft).unwrap();
    }

    #[test]
    fn local_video_selection_stays_compact_until_confirmed() {
        let dir = tempfile::tempdir().unwrap();
        let video = dir.path().join("Local fixture.mp4");
        std::fs::write(&video, []).unwrap();

        let mut rt = launcher_runtime();
        rt.state.handle_dropped_files(std::slice::from_ref(&video));
        rt.frame(0.05);
        assert_eq!(rt.viewport(), LAUNCHER_SIZE);
        assert_eq!(
            rt.state.local_media_choice.as_deref(),
            Some(video.as_path())
        );
        assert!(rt.state.input_path.text.is_empty());

        rt.click("studio-media-back");
        rt.frame(0.10);
        assert_eq!(rt.viewport(), LAUNCHER_SIZE);
        assert_eq!(rt.state.page, NavPage::Dashboard);

        rt.state.handle_dropped_files(std::slice::from_ref(&video));
        rt.frame(0.15);
        rt.click("studio-media-original");
        rt.frame(0.20);
        assert_eq!(
            rt.core_mut()
                .host
                .window_frame
                .take()
                .and_then(|frame| frame.size),
            Some(STUDIO_SIZE)
        );
        assert_eq!(rt.state.launcher_page(), None);
        assert_eq!(rt.state.input_path.text, video.to_string_lossy());
        std::fs::remove_file(video_project_file_path(&video)).unwrap();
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

        let (sender, receiver) = mpsc::channel();
        rt.state.rx = Some(receiver);
        rt.state.url_downloading = true;
        sender
            .send(BgMessage::UrlDownloadDone(file.clone()))
            .unwrap();
        rt.frame(0.20);
        assert_eq!(
            rt.core_mut()
                .host
                .window_frame
                .take()
                .and_then(|frame| frame.size),
            Some(STUDIO_SIZE)
        );
        assert_eq!(rt.state.launcher_page(), None);
        assert_eq!(rt.state.input_path.text, file.to_string_lossy());
        std::fs::remove_file(video_project_file_path(&file)).unwrap();
    }
}
