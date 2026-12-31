use super::{JobStatus, NavPage, State};
use std::path::{Path, PathBuf};

#[derive(Debug, PartialEq, Eq)]
pub enum WorkspaceAction {
    Page(NavPage),
    OpenMedia(PathBuf),
    OpenSubtitles(PathBuf),
    OpenLogo(PathBuf),
    QueueFiles(Vec<PathBuf>),
    OpenDownload(PathBuf),
    RecoverDraft(PathBuf),
    Transcribe { full_auto: bool },
    Close,
}

impl WorkspaceAction {
    fn replaces_content(&self) -> bool {
        !matches!(self, Self::Page(_) | Self::QueueFiles(_) | Self::Close)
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
            Self::OpenLogo(path) => format!("opening the logo {}", filename(path)),
            Self::QueueFiles(_) => "opening Batch Queue".into(),
            Self::RecoverDraft(path) => format!("recovering the draft for {}", filename(path)),
            Self::Transcribe { .. } => "starting transcription".into(),
            Self::Close => "closing Vellum".into(),
        }
    }
}

impl State {
    pub fn open_page(&mut self, target: NavPage) {
        if self.page != target {
            self.request_workspace_action(WorkspaceAction::Page(target));
        }
    }

    /// Returns true when the host can close the window immediately.
    pub fn request_workspace_action(&mut self, action: WorkspaceAction) -> bool {
        if self.pending_workspace_action.is_some() {
            return false;
        }
        if action.replaces_content() && self.is_running() {
            self.toast = Some("Wait for the current job before replacing the workspace.".into());
            return false;
        }
        self.sync_selected_editor_to_cue();
        self.sync_text_settings();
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
        match action {
            WorkspaceAction::Page(page) => self.navigate_to_page(page),
            WorkspaceAction::OpenMedia(path) => {
                if self.open_media_workspace(&path, false) {
                    self.navigate_to_page(NavPage::Studio);
                }
            }
            WorkspaceAction::OpenSubtitles(path) => {
                if self.load_existing_srt(&path) {
                    self.navigate_to_page(NavPage::Studio);
                }
            }
            WorkspaceAction::OpenLogo(path) => {
                self.load_logo_from_path(&path);
                self.assa_tab = super::AssaDesignTab::LogoWatermark;
                self.navigate_to_page(NavPage::AssaDesigner);
            }
            WorkspaceAction::QueueFiles(paths) => {
                self.enqueue_paths(&paths);
                self.navigate_to_page(NavPage::BatchQueue);
            }
            WorkspaceAction::OpenDownload(path) => {
                if self.open_media_workspace(&path, false) {
                    if self.synopsis_input.text.trim().is_empty() {
                        if let Some(desc) =
                            vellum_core::entity_grounding::extract_media_metadata_hint(&path)
                        {
                            self.synopsis_input.replace_text(desc);
                        }
                    }
                    self.navigate_to_page(NavPage::Studio);
                    let name = path
                        .file_name()
                        .unwrap_or(path.as_os_str())
                        .to_string_lossy();
                    let summary = format!("Downloaded & opened {name}");
                    self.status = JobStatus::Done {
                        summary: summary.clone(),
                    };
                    self.toast = Some(summary);
                }
            }
            WorkspaceAction::RecoverDraft(path) => {
                if self.open_media_workspace(&path, true) {
                    self.recovery_prompt = None;
                    self.navigate_to_page(NavPage::Studio);
                }
            }
            WorkspaceAction::Transcribe { full_auto } => {
                self.run_transcription(full_auto);
            }
            WorkspaceAction::Close => return true,
        }
        false
    }

    fn navigate_to_page(&mut self, target: NavPage) {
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
