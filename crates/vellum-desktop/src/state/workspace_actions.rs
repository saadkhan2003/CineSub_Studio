use super::{JobStatus, NavPage, State};
use std::path::{Path, PathBuf};

#[derive(Debug, PartialEq, Eq)]
pub enum WorkspaceAction {
    Page(NavPage),
    OpenMedia(PathBuf),
    OpenScannedMedia {
        media: PathBuf,
        subtitle: Option<PathBuf>,
    },
    OpenSubtitles(PathBuf),
    OpenLogo(PathBuf),
    QueueFiles(Vec<PathBuf>),
    OpenDownload(PathBuf),
    RecoverDraft(PathBuf),
    Relink {
        old: PathBuf,
        replacement: PathBuf,
    },
    Transcribe {
        full_auto: bool,
    },
    Close,
}

impl WorkspaceAction {
    fn replaces_content(&self) -> bool {
        !matches!(
            self,
            Self::Page(_) | Self::QueueFiles(_) | Self::Close | Self::Transcribe { .. }
        )
    }

    pub fn description(&self) -> String {
        fn filename(path: &Path) -> String {
            path.file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy()
                .into_owned()
        }
        match self {
            Self::Page(page) => format!("opening {}", page.title()),
            Self::OpenMedia(path) | Self::OpenSubtitles(path) | Self::OpenDownload(path) => {
                format!("opening {}", filename(path))
            }
            Self::OpenScannedMedia { media, .. } => format!("opening {}", filename(media)),
            Self::OpenLogo(path) => format!("opening the logo {}", filename(path)),
            Self::QueueFiles(_) => "opening Batch Queue".into(),
            Self::RecoverDraft(path) => format!("recovering the draft for {}", filename(path)),
            Self::Relink { old, .. } => format!("relinking {}", filename(old)),
            Self::Transcribe { .. } => "starting transcription".into(),
            Self::Close => "closing Vellum".into(),
        }
    }
}

impl State {
    pub fn open_page(&mut self, target: NavPage) {
        if self.extracting_local_audio && self.page != target {
            self.toast = Some("Wait for audio extraction to finish.".into());
            return;
        }
        if self.page != target {
            let target = if target == NavPage::Studio
                && self.input_path.text.trim().is_empty()
                && self.local_media_choice.is_none()
            {
                NavPage::Dashboard
            } else {
                target
            };
            if self.page != target {
                self.request_workspace_action(WorkspaceAction::Page(target));
            }
        }
    }

    /// Returns true when the host can close the window immediately.
    pub fn request_workspace_action(&mut self, action: WorkspaceAction) -> bool {
        if self.launcher_save_error.is_some() && action != WorkspaceAction::Close {
            return false;
        }
        if self.pending_workspace_action.is_some() {
            return false;
        }
        if action == WorkspaceAction::Close && self.is_running() {
            self.project_open_failed(
                "Finish or cancel the current task before closing Vellum.".into(),
            );
            return false;
        }
        if action.replaces_content() && self.is_running() {
            self.project_open_failed(
                "Wait for the current job before replacing the workspace.".into(),
            );
            return false;
        }
        self.sync_selected_editor_to_cue();
        self.sync_text_settings();
        if matches!(action, WorkspaceAction::Transcribe { .. }) {
            return self.run_workspace_action(action);
        }
        if self.has_unsaved_changes() {
            self.sidebar_notifs_open = false;
            self.close_dropdown();
            self.workspace_action_error = None;
            self.pending_workspace_action = Some(action);
            return false;
        }
        self.run_workspace_action(action)
    }

    pub fn resolve_workspace_action(&mut self, save: bool) -> bool {
        let Some(action) = &self.pending_workspace_action else {
            return false;
        };
        if action.replaces_content() && self.is_running() {
            self.workspace_action_error =
                Some("Wait for the current job before replacing the workspace.".into());
            return false;
        }
        if save {
            if !self.try_save_all_changes("workspace") {
                self.workspace_action_error = self.toast.clone();
                return false;
            }
        } else if let Err(error) = self.discard_unsaved_changes() {
            self.workspace_action_error = Some(error);
            return false;
        }
        self.workspace_action_error = None;
        let action = self
            .pending_workspace_action
            .take()
            .expect("action checked above");
        self.run_workspace_action(action)
    }

    pub fn cancel_workspace_action(&mut self) {
        self.pending_workspace_action = None;
        self.workspace_action_error = None;
    }

    fn run_workspace_action(&mut self, action: WorkspaceAction) -> bool {
        if action.replaces_content() {
            self.launcher_issue = None;
            self.local_media_choice = None;
            self.local_media_subtitle = None;
            self.local_media_error = None;
        }
        match action {
            WorkspaceAction::Page(page) => self.navigate_to_page(page),
            WorkspaceAction::OpenMedia(path) => {
                let subtitle = (!super::types::is_subtitle_file(&path))
                    .then(|| super::source_scan::adjacent_subtitle(&path))
                    .flatten();
                self.select_local_media(path, subtitle);
            }
            WorkspaceAction::OpenScannedMedia { media, subtitle } => {
                self.select_local_media(media, subtitle);
            }
            WorkspaceAction::OpenSubtitles(path) => {
                if self.launcher_page().is_some() {
                    self.enter_imported_project(&path, false);
                } else if self.load_existing_srt(&path) {
                    self.show_ready_project();
                }
            }
            WorkspaceAction::OpenLogo(path) => {
                self.load_logo_from_path(&path);
                self.open_assa_tab(super::AssaDesignTab::LogoWatermark);
                self.navigate_to_page(NavPage::AssaDesigner);
            }
            WorkspaceAction::QueueFiles(paths) => {
                self.enqueue_paths(&paths);
                self.navigate_to_page(NavPage::BatchQueue);
                self.expand_studio_window |= self.launcher.take().is_some();
            }
            WorkspaceAction::OpenDownload(path) => {
                if self.enter_imported_project(&path, true) {
                    let name = path
                        .file_name()
                        .unwrap_or(path.as_os_str())
                        .to_string_lossy();
                    self.status = JobStatus::Done {
                        summary: format!("Downloaded and opened {name}"),
                    };
                }
            }
            WorkspaceAction::RecoverDraft(path) => {
                if self.open_media_workspace(&path, true) {
                    self.recovery_prompt = None;
                    self.show_ready_project();
                }
            }
            WorkspaceAction::Relink { old, replacement } => self.relink_project(&old, &replacement),
            WorkspaceAction::Transcribe { full_auto } => {
                self.run_transcription(full_auto);
            }
            WorkspaceAction::Close => return true,
        }
        false
    }

    fn navigate_to_page(&mut self, target: NavPage) {
        if target == NavPage::Dashboard
            && let Some(player) = &self.player
        {
            player.pause();
        }
        self.page = target;
        if target == NavPage::Translator
            && self.discovered_models.is_empty()
            && !self.models_loading
            && self.can_auto_discover_models()
        {
            self.fetch_provider_models();
        }
    }
}
