use super::types::{
    RecoverySession, VideoProjectState, clear_recovery_for, next_project_revision,
    read_newer_draft, save_recovery_session, scan_recent_projects, toggle_html_wrap,
    video_draft_file_path, video_project_file_path,
};
use super::{ExportPreviewMode, JobStatus, State, StudioViewMode, load_logo_pixels_from_path};
use crate::settings::{AccentColor, AppSettings, ThemeMode};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use vellum_core::SystemInfo;
use vellum_core::edit::{LogoOverlayConfig, remove_formatting_tags};
use vellum_core::subtitle::{BurnTrackMode, TranscriptSegment};
use vellum_core::translate::{ProviderPreset, discover_provider_models};

impl State {
    // ─── Per-Video Project Isolation (Tier 2 Permanent Save vs Tier 3 Unsaved Draft) ─

    /// Marks the active workspace as edited so autosave can checkpoint a recovery draft.
    pub fn mark_project_unsaved(&mut self) {
        self.dirty = true;
    }

    pub fn has_unsaved_changes(&self) -> bool {
        self.has_unsaved_settings() || self.has_unsaved_project()
    }

    pub fn has_unsaved_settings(&self) -> bool {
        if !self.settings_dirty {
            return false;
        }
        if self.input_path.text.trim().is_empty() {
            return self.settings != self.saved_settings;
        }
        // With media open, these fields are compared against the project baseline.
        let mut baseline = self.saved_settings.clone();
        copy_project_settings(&self.settings, &mut baseline);
        self.settings != baseline
    }

    pub fn has_unsaved_project(&self) -> bool {
        let Some(saved) = &self.saved_project_snapshot else {
            // A recovered draft has no saved baseline.
            return self.dirty;
        };
        if self.episode_notes.text != saved.episode_notes {
            return true;
        }
        (self.dirty || self.settings_dirty)
            && (self.input_path.text.trim() != saved.media_path
                || self.series != saved.series
                || self.settings.target_lang != saved.target_lang
                || self.settings.logo != saved.logo
                || self.settings.extra_logos != saved.extra_logos
                || self.settings.blur_masks != saved.blur_masks
                || self.settings.ass_style != saved.ass_style
                || self.settings.burn_track_mode != saved.burn_track_mode
                || self.settings.burn_external_sub_path != saved.burn_external_sub_path
                || self.last_rendered_video.as_deref()
                    != saved.rendered_mp4.as_deref().map(Path::new)
                || self.segments != saved.segments)
    }

    fn project_snapshot(&self) -> VideoProjectState {
        VideoProjectState {
            schema_version: super::project_store::SCHEMA_VERSION,
            revision: self
                .saved_project_snapshot
                .as_ref()
                .map_or(0, |saved| saved.revision),
            media_path: self.input_path.text.trim().to_string(),
            project_name: self.project_name.clone(),
            series: self.series,
            target_lang: self.settings.target_lang,
            logo: self.settings.logo.clone(),
            extra_logos: self.settings.extra_logos.clone(),
            blur_masks: self.settings.blur_masks.clone(),
            ass_style: self.settings.ass_style.clone(),
            burn_track_mode: self.settings.burn_track_mode,
            burn_external_sub_path: self.settings.burn_external_sub_path.clone(),
            episode_notes: self.episode_notes.text.clone(),
            segments: self.segments.clone(),
            rendered_mp4: self
                .last_rendered_video
                .as_ref()
                .map(|p| p.to_string_lossy().into_owned()),
            qc_pass_pct: 0,
        }
    }

    fn build_active_project_snapshot(&self) -> Option<(PathBuf, VideoProjectState)> {
        let raw = self.input_path.text.trim();
        if raw.is_empty() {
            return None;
        }
        let media_path = Path::new(raw);
        if !media_path.exists() {
            return None;
        }
        Some((
            media_path.to_path_buf(),
            self.project_snapshot_for(media_path),
        ))
    }

    fn project_snapshot_for(&self, media: &Path) -> VideoProjectState {
        let qc = self.qc_report();
        let qc_pass_pct = if self.segments.is_empty() {
            0
        } else {
            let clean = self.segments.len().saturating_sub(qc.cue_issues.len());
            ((clean * 100) / self.segments.len().max(1)).min(100) as u8
        };
        let mut snapshot = self.project_snapshot();
        snapshot.media_path = media.to_string_lossy().into_owned();
        snapshot.qc_pass_pct = qc_pass_pct;
        if !self
            .last_rendered_video
            .as_ref()
            .is_some_and(|p| p.exists())
        {
            snapshot.rendered_mp4 = None;
        }
        snapshot
    }

    pub fn is_subtitle_project(&self) -> bool {
        super::types::is_subtitle_file(Path::new(self.input_path.text.trim()))
    }

    /// Starts a video-backed copy without resetting the active editors or undo history.
    pub(super) fn attach_video(&mut self, subtitle_source: &Path, video: &Path) {
        if !self.is_subtitle_project()
            || Path::new(self.input_path.text.trim()) != subtitle_source
            || self.pending_workspace_action.is_some()
            || self.is_running()
        {
            self.toast = Some("Open the subtitle project again before adding a video.".into());
            return;
        }
        if !video.is_file()
            || !super::types::is_project_source(video)
            || super::types::is_subtitle_file(video)
            || vellum_core::edit::is_audio_only_path(video)
        {
            self.toast = Some("Choose an available video file.".into());
            return;
        }

        match std::fs::symlink_metadata(video_draft_file_path(video)) {
            Ok(_) => {
                self.toast = Some("This video already has a recovery draft.".into());
                return;
            }
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                self.toast = Some(format!(
                    "Could not check the video's recovery draft: {error}"
                ));
                return;
            }
            Err(_) => {}
        }

        self.sync_selected_editor_to_cue();
        self.sync_text_settings();
        let mut snapshot = self.project_snapshot_for(video);
        snapshot.revision = next_project_revision(snapshot.revision);
        if let Err(error) =
            super::project_store::save_new(&video_project_file_path(video), &snapshot)
        {
            self.toast = Some(if error.kind() == std::io::ErrorKind::AlreadyExists {
                "This video already has a Vellum project.".into()
            } else {
                format!("Could not save the project with this video: {error}")
            });
            return;
        }

        clear_recovery_for(subtitle_source);
        self.input_path.replace_text(snapshot.media_path.clone());
        self.saved_project_snapshot = Some(snapshot);
        self.project_saved_permanently = true;
        self.active_draft_revision = None;
        self.last_autosave_now = 0.0;
        self.last_autosave_label = None;
        self.recovery_prompt = None;
        self.dirty = false;
        self.load_media_player(video);
        if let Some(cue) = self.selected_segment() {
            self.seek_player_ms(cue.start_ms);
        }
        self.refresh_recent_projects();
        self.ensure_recent_thumbnails(&[video.to_path_buf()]);
        self.show_ready_project();
        self.toast = Some(format!(
            "Added video and saved {} cues with it.",
            self.segments.len()
        ));
    }

    pub(super) fn record_project_baseline(&mut self) {
        self.saved_project_snapshot = Some(self.project_snapshot());
        self.dirty = false;
    }

    /// Updates the disposable draft only while the active workspace differs from its baseline.
    pub(super) fn checkpoint_workspace(&mut self, now: f64) -> bool {
        let media = PathBuf::from(self.input_path.text.trim());
        if media.as_os_str().is_empty() {
            return false;
        }
        if !self.has_unsaved_project() {
            self.last_autosave_now = 0.0;
            if self.active_draft_revision.is_some() {
                match self.remove_workspace_draft(&media) {
                    Ok(()) => self.last_autosave_label = None,
                    Err(error) => {
                        self.toast = Some(error);
                        // Avoid retrying a failed removal on every frame.
                        self.active_draft_revision = None;
                    }
                }
                return true;
            }
            return false;
        }
        if self.last_autosave_now <= 0.0 {
            self.last_autosave_now = now;
        } else if now - self.last_autosave_now >= 30.0 {
            self.last_autosave_now = now;
            match self.save_crash_draft() {
                Ok(()) => self.last_autosave_label = Some("Unsaved draft".into()),
                Err(error) => self.toast = Some(error),
            }
            return true;
        }
        false
    }

    fn save_crash_draft(&mut self) -> Result<(), String> {
        let (media_path, mut snapshot) = self
            .build_active_project_snapshot()
            .ok_or("Could not save a recovery draft because its media file is unavailable.")?;
        self.ensure_draft_can_be_replaced(&media_path)?;
        snapshot.revision = next_project_revision(
            snapshot
                .revision
                .max(self.active_draft_revision.unwrap_or(0)),
        );
        let draft_path = video_draft_file_path(&media_path);
        write_project(&draft_path, &snapshot)
            .map_err(|error| format!("Could not save recovery draft: {error}"))?;
        self.active_draft_revision = Some(snapshot.revision);
        self.recovery_prompt = None;
        save_recovery_session(&recovery_summary(media_path, &snapshot));
        Ok(())
    }

    fn remove_workspace_draft(&mut self, media: &Path) -> Result<(), String> {
        let draft_path = video_draft_file_path(media);
        match std::fs::remove_file(&draft_path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("Could not remove recovery draft: {error}")),
        }
        clear_recovery_for(media);
        if self
            .recovery_prompt
            .as_ref()
            .is_some_and(|session| session.media_path == media)
        {
            self.recovery_prompt = None;
        }
        self.active_draft_revision = None;
        self.last_autosave_now = 0.0;
        Ok(())
    }

    fn ensure_draft_can_be_replaced(&mut self, media: &Path) -> Result<(), String> {
        if let Some(draft) = read_newer_draft(media) {
            if Some(draft.revision) != self.active_draft_revision {
                self.recovery_prompt = Some(recovery_summary(media.to_path_buf(), &draft));
                return Err(
                    "A newer recovery draft exists. Restore or discard it from Projects first."
                        .into(),
                );
            }
        }
        Ok(())
    }

    pub(super) fn save_project_permanently(&mut self) -> Result<bool, String> {
        if self.input_path.text.trim().is_empty() {
            if !self.segments.is_empty() || !self.episode_notes.text.is_empty() {
                return Err("Open a media or subtitle file before saving a project.".into());
            }
            return Ok(false);
        }
        if self.project_saved_permanently && !self.has_unsaved_project() {
            return Ok(true);
        }
        let (media_path, mut snapshot) = self.build_active_project_snapshot().ok_or(
            "The active media file is unavailable. Reconnect it before saving the project.",
        )?;
        self.ensure_draft_can_be_replaced(&media_path)?;
        let path = video_project_file_path(&media_path);
        let disk_revision = super::project_store::load(&path)
            .map_err(|error| {
                format!(
                    "Cannot replace unreadable project {}: {error}",
                    path.display()
                )
            })?
            .map_or(0, |project| project.revision);
        if self.project_saved_permanently
            && disk_revision
                != self
                    .saved_project_snapshot
                    .as_ref()
                    .map_or(0, |saved| saved.revision)
        {
            return Err(
                "The saved project changed on disk. Reopen it before replacing that version."
                    .into(),
            );
        }
        snapshot.revision = next_project_revision(
            snapshot
                .revision
                .max(disk_revision)
                .max(self.active_draft_revision.unwrap_or(0)),
        );
        write_project(&path, &snapshot)
            .map_err(|error| format!("Could not save project to {}: {error}", path.display()))?;
        self.project_saved_permanently = true;
        self.saved_project_snapshot = Some(snapshot);
        self.dirty = false;
        // A draft left behind by a cleanup error is older than the saved revision.
        if let Err(error) = self.remove_workspace_draft(&media_path) {
            self.active_draft_revision = None;
            self.toast = Some(error);
        }
        self.refresh_recent_projects();
        Ok(true)
    }

    pub fn save_all_changes(&mut self, page_context: &str) {
        self.try_save_all_changes(page_context);
    }

    /// True only after both requested writes have succeeded.
    pub(super) fn try_save_all_changes(&mut self, page_context: &str) -> bool {
        self.sync_selected_editor_to_cue();
        self.sync_text_settings();
        self.settings.clamp();
        self.sync_settings_editors();
        vellum_core::subtitle::set_active_max_words_per_line(self.settings.max_words_per_line);

        let saved_project = match self.save_project_permanently() {
            Ok(saved) => saved,
            Err(error) => {
                self.toast = Some(error);
                return false;
            }
        };
        if (self.has_unsaved_settings() || (!saved_project && self.has_unsaved_project()))
            && let Err(error) = self.persist_settings()
        {
            self.toast = Some(if saved_project {
                format!("Project saved, but settings could not be saved: {error}")
            } else {
                error
            });
            return false;
        }
        if !saved_project {
            self.record_project_baseline();
        }
        self.last_autosave_label = Some("Saved".into());
        self.refresh_storage_report();
        self.toast = Some(if saved_project {
            format!("Saved {page_context} & pinned project permanently.")
        } else {
            format!("Saved {page_context}.")
        });
        true
    }

    pub(super) fn persist_settings(&mut self) -> Result<(), String> {
        // Some per-project inputs use the settings edit flag. Preserve their dirty
        // state when saving settings alone, such as when saving a named preset.
        let project_changed = self.has_unsaved_project();
        let mut global = self.settings.clone();
        global.logo = LogoOverlayConfig::default();
        global.blur_masks.clear();
        if let Err(error) = global.save() {
            self.settings_dirty = true;
            return Err(error);
        }
        self.saved_settings = self.settings.clone();
        self.settings_dirty = false;
        self.dirty = project_changed;
        Ok(())
    }

    /// Restores the settings currently on record as saved.
    pub fn discard_unsaved_settings(&mut self) {
        let mut saved = self.saved_settings.clone();
        self.dirty = self.has_unsaved_project();
        if self.input_path.text.trim().is_empty() {
            self.series = saved.default_series;
        } else {
            copy_project_settings(&self.settings, &mut saved);
        }
        self.settings = saved;
        self.sync_settings_editors();
        self.refresh_sys_info();
        self.settings_dirty = false;
        self.toast = Some("Discarded unsaved settings changes.".to_string());
    }

    pub(super) fn sync_settings_editors(&mut self) {
        self.api_endpoint
            .replace_text(self.settings.api_endpoint.clone());
        self.api_model.replace_text(self.settings.api_model.clone());
        self.api_key.replace_text(self.settings.api_key.clone());
        self.whisper_model_input
            .replace_text(self.settings.whisper_model_path.clone());
        self.vad_model_input
            .replace_text(self.settings.vad_model_path.clone());
        self.vocal_model_input
            .replace_text(self.settings.vocal_model_path.clone());
        self.watch_folder_input
            .replace_text(self.settings.watch_config.folder_path.clone());
        self.update_manifest_input
            .replace_text(self.settings.update_manifest_url.clone());
        self.sync_ass_inputs_from_settings();
        self.sync_logo_inputs_from_settings();
        self.sync_plate_color();
    }

    /// Restores the project and settings values used by the navigation guard.
    pub(super) fn discard_unsaved_changes(&mut self) -> Result<(), String> {
        let project_changed = self.has_unsaved_project();
        if project_changed && self.active_draft_revision.is_some() {
            let media = PathBuf::from(self.input_path.text.trim());
            self.remove_workspace_draft(&media)?;
        }
        if self.has_unsaved_settings() {
            self.discard_unsaved_settings();
        }
        if project_changed {
            if let Some(saved) = self.saved_project_snapshot.clone() {
                self.restore_project_content(saved);
                self.clear_workspace_history();
                self.dirty = false;
            }
        }
        self.toast = Some("Discarded unsaved changes.".to_string());
        Ok(())
    }

    pub(super) fn clear_workspace_history(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.design_undo_stack.clear();
        self.design_redo_stack.clear();
        self.selected_indices.clear();
        self.ass_number_drafts.clear();
        self.number_prev_values.clear();
    }

    pub fn refresh_storage_report(&mut self) {
        self.storage_report =
            vellum_core::storage::inspect_storage_usage(Some(&self.project_root.join("models")));
    }

    pub fn clean_temp_storage(&mut self) {
        let res = vellum_core::storage::clean_temp_and_caches();
        self.recent_thumbs.clear();
        self.refresh_storage_report();
        self.toast = Some(if res.removed_files > 0 {
            format!(
                "Cleaned {} temp/cache files ({} freed).",
                res.removed_files,
                vellum_core::storage::format_bytes(res.freed_bytes)
            )
        } else {
            "Temp & cache folders are already clean.".to_string()
        });
    }

    pub fn clear_unsaved_drafts_now(&mut self) {
        let res = vellum_core::storage::clear_unsaved_drafts();
        self.refresh_recent_projects();
        self.refresh_storage_report();
        self.toast = Some(if res.removed_files > 0 {
            format!(
                "Cleared {} unsaved draft(s) ({} freed). Saved projects untouched.",
                res.removed_files,
                vellum_core::storage::format_bytes(res.freed_bytes)
            )
        } else {
            "No unsaved drafts to clear.".to_string()
        });
    }

    pub fn run_retention_cleanup_now(&mut self) {
        let res = vellum_core::storage::run_retention_cleanup(&self.settings.cleanup_policy());
        self.refresh_recent_projects();
        self.refresh_storage_report();
        self.toast = Some(if res.removed_files > 0 {
            format!(
                "Auto-cleanup removed {} expired item(s) ({} freed).",
                res.removed_files,
                vellum_core::storage::format_bytes(res.freed_bytes)
            )
        } else {
            format!(
                "Everything is within your {} retention window.",
                self.settings.retention_days.label()
            )
        });
    }

    pub fn restore_recovery_session(&mut self) {
        if let Some(session) = &self.recovery_prompt {
            self.request_workspace_action(super::WorkspaceAction::RecoverDraft(
                session.media_path.clone(),
            ));
        }
    }

    pub fn recovery_conflicts_with_workspace(&self) -> bool {
        self.active_draft_revision.is_none()
            && self
                .recovery_prompt
                .as_ref()
                .is_some_and(|session| session.media_path == Path::new(self.input_path.text.trim()))
    }

    pub fn discard_recovery_draft(&mut self) {
        let Some(session) = &self.recovery_prompt else {
            return;
        };
        let media = session.media_path.clone();
        // A dashboard draft for a different file must not change the active
        // workspace's checkpoint state.
        let draft = video_draft_file_path(&media);
        match std::fs::remove_file(draft) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                self.toast = Some(format!("Could not discard recovery draft: {error}"));
                return;
            }
        }
        clear_recovery_for(&media);
        self.recovery_prompt = None;
        self.refresh_recent_projects();
        self.toast = Some("Discarded recovery draft.".into());
    }

    pub fn refresh_recent_projects(&mut self) {
        self.recent_projects = scan_recent_projects();
    }

    /// Toggles Subtitle Edit inline formatting tags (`<i>`, `<b>`, `<u>`, `{\an8}` top-align, or strip tags)
    /// on the currently selected cue's text.
    pub fn apply_inline_cue_tag(&mut self, action: &str) {
        let Some(sel) = self.selected_index else {
            return;
        };
        self.sync_selected_editor_to_cue();
        self.push_undo(&format!("Inline Tag ({action})"));
        if let Some(seg) = self.segments.iter_mut().find(|s| s.index == sel) {
            let cur = seg.text.trim().to_string();
            let updated = match action {
                "i" => toggle_html_wrap(&cur, "i"),
                "b" => toggle_html_wrap(&cur, "b"),
                "u" => toggle_html_wrap(&cur, "u"),
                "top" => {
                    if let Some(rest) = cur.strip_prefix("{\\an8}") {
                        rest.trim_start().to_string()
                    } else {
                        format!("{{\\an8}}{cur}")
                    }
                }
                "clear" => {
                    let mut tmp = vec![seg.clone()];
                    let _ = remove_formatting_tags(&mut tmp);
                    tmp[0].text.clone()
                }
                _ => cur,
            };
            seg.text = updated.clone();
            self.cue_editor.replace_text(updated);
            self.dirty = true;
        }
    }

    /// Opens a media file in its own per-video project workspace.
    pub(super) fn open_media_workspace(&mut self, path: &Path, recover: bool) -> bool {
        self.open_media_workspace_with_subtitle(path, recover, None)
    }

    pub(super) fn open_media_workspace_with_subtitle(
        &mut self,
        path: &Path,
        recover: bool,
        subtitle: Option<&Path>,
    ) -> bool {
        if !path.is_file() {
            self.project_open_failed(format!("Media file is unavailable: {}", path.display()));
            return false;
        }
        let draft = if recover {
            let Some(draft) = read_newer_draft(path) else {
                self.recovery_prompt = None;
                clear_recovery_for(path);
                self.project_open_failed("There is no newer draft to recover.".into());
                return false;
            };
            Some(draft)
        } else {
            None
        };
        let newer_draft = if recover {
            None
        } else {
            read_newer_draft(path)
        };
        let saved_path = video_project_file_path(path);
        let saved = match super::project_store::load(&saved_path) {
            Ok(saved) => saved,
            Err(_) if recover => None,
            Err(error) => {
                self.project_open_failed(format!(
                    "Could not read project {}: {error}",
                    saved_path.display()
                ));
                return false;
            }
        };
        let subtitle_only = super::types::is_subtitle_file(path);
        let mut sidecar_issue = None;
        let source_subtitle = if saved.is_some() || draft.is_some() {
            None
        } else if subtitle_only {
            Some(path)
        } else if newer_draft.is_none() {
            subtitle
        } else {
            None
        };
        let source_cues = match source_subtitle.map(vellum_core::subtitle::parse_any_subtitle) {
            Some(Ok(cues)) if subtitle_only || !cues.is_empty() => Some(cues),
            Some(Err(error)) if subtitle_only => {
                self.project_open_failed(format!("Could not open subtitles: {error}"));
                return false;
            }
            Some(_) => {
                let label = source_subtitle
                    .and_then(Path::file_name)
                    .unwrap_or_default()
                    .to_string_lossy();
                sidecar_issue = Some(format!(
                    "Could not load cues from {label}. Open a subtitle file to retry."
                ));
                None
            }
            None => None,
        };
        let imported = source_cues.as_ref().and(source_subtitle);
        self.reset_workspace(path);
        let has_saved_project = saved.is_some();
        if let Some(mut project) = saved {
            self.restore_project_content(project.clone());
            // Measured logo metadata may be absent or stale in older project files.
            project.logo.logo_visible_bounds = self.settings.logo.logo_visible_bounds;
            project.extra_logos.clone_from(&self.settings.extra_logos);
            self.saved_project_snapshot = Some(project);
            self.project_saved_permanently = true;
        } else {
            if let (Some(cues), Some(subtitle)) = (source_cues, imported) {
                self.segments = cues;
                self.saved_files.push(subtitle.to_path_buf());
                if let Some(first) = self.segments.first().map(|cue| cue.index) {
                    self.select_cue_no_seek(first);
                }
            }
            self.sync_logo_inputs_from_settings();
            self.sync_plate_color();
            self.cache_all_extra_logo_pixels();
            self.reload_series_memory();
            self.sync_ass_inputs_from_settings();
            self.record_project_baseline();
        }
        if let Some(draft) = draft {
            self.active_draft_revision = Some(draft.revision);
            self.restore_project_content(draft);
            self.dirty = true;
        }
        self.refresh_recent_projects();
        if !subtitle_only {
            self.load_media_player(path);
        }
        let all_recent: Vec<PathBuf> = self
            .recent_projects
            .iter()
            .take(24)
            .map(|r| r.media_path.clone())
            .chain(std::iter::once(path.to_path_buf()))
            .collect();
        if !subtitle_only {
            self.ensure_recent_thumbnails(&all_recent);
        }

        let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or("media");
        self.toast = Some(if recover {
            format!(
                "Recovered draft for {fname} ({} cues). Save to keep it.",
                self.segments.len()
            )
        } else if has_saved_project {
            format!(
                "Restored saved project for {fname} ({} cues)",
                self.segments.len()
            )
        } else if let Some(issue) = sidecar_issue {
            issue
        } else if let Some(subtitle) = imported.filter(|_| !subtitle_only) {
            format!(
                "Opened {fname} with {} ({} cues).",
                subtitle.file_name().unwrap_or_default().to_string_lossy(),
                self.segments.len()
            )
        } else {
            format!("Opened fresh workspace for {fname}")
        });
        if let Some(draft) = newer_draft {
            self.recovery_prompt = Some(recovery_summary(path.to_path_buf(), &draft));
            self.toast = Some(format!(
                "A newer draft for {fname} is available in Projects."
            ));
        }
        true
    }

    pub(super) fn reset_workspace(&mut self, path: &Path) {
        self.project_name.clear();
        self.active_draft_revision = None;
        self.last_autosave_now = 0.0;
        self.last_autosave_label = None;
        self.input_path
            .replace_text(path.to_string_lossy().into_owned());
        self.segments.clear();
        self.selected_index = None;
        self.cue_editor.replace_text("");
        self.translation_editor.replace_text("");
        self.actor_editor.replace_text("");
        self.source_editor.replace_text("");
        self.source_error = None;
        self.studio_view_mode = StudioViewMode::List;
        self.clear_workspace_history();
        self.compare_segments.clear();
        self.compare_label.clear();
        self.saved_files.clear();
        self.last_rendered_video = None;
        self.exact_preview_pixels = None;
        self.rendered_player = None;
        self.rendered_player_time_s = 0.0;
        self.rendered_player_dur_s = 0.0;
        self.export_preview_mode = ExportPreviewMode::LiveWysiwyg;
        self.last_rendered_video = None;
        self.dirty = false;
        self.saved_project_snapshot = None;
        self.project_saved_permanently = false;
        self.status = JobStatus::Idle;
        self.logo_pixels = None;
        self.logo_aspect = 1.0;
        self.settings.logo = LogoOverlayConfig::default();
        self.settings.extra_logos.clear();
        self.select_plate_logo(None);
        self.settings.blur_masks.clear();
        self.settings.ass_style = AppSettings::default_subtitle_style(self.settings.target_lang);
        self.settings.burn_track_mode = BurnTrackMode::OriginalOnly;
        self.settings.burn_external_sub_path.clear();
        self.episode_notes.replace_text("");

        self.player = None;
        self.player_path = None;
        self.player_time_s = 0.0;
        self.player_duration_s = 0.0;
        self.waveform_peaks.clear();
        self.shot_changes_ms.clear();
    }

    fn restore_project_content(&mut self, proj: VideoProjectState) {
        self.project_name = proj.project_name;
        self.series = proj.series;
        self.settings.target_lang = proj.target_lang;
        self.settings.logo = proj.logo;
        self.settings.extra_logos = proj.extra_logos;
        self.settings.blur_masks = proj.blur_masks;
        self.settings.ass_style = proj.ass_style;
        self.settings.burn_track_mode = proj.burn_track_mode;
        self.settings.burn_external_sub_path = proj.burn_external_sub_path;
        self.episode_notes.replace_text(proj.episode_notes);
        self.segments = proj.segments;
        self.last_rendered_video = proj.rendered_mp4.map(PathBuf::from);
        self.logo_pixels = None;
        self.logo_aspect = 1.0;
        if let Some((px, aspect, bounds)) =
            load_logo_pixels_from_path(Path::new(&self.settings.logo.logo_path), 256)
        {
            self.logo_pixels = Some(px);
            self.logo_aspect = aspect;
            self.settings.logo.logo_visible_bounds = bounds;
        }
        if let Some(first) = self.segments.first().map(|s| s.index) {
            self.select_cue(first);
        } else {
            self.selected_index = None;
            self.cue_editor.replace_text("");
            self.translation_editor.replace_text("");
            self.actor_editor.replace_text("");
        }
        self.sync_logo_inputs_from_settings();
        self.sync_plate_color();
        self.sync_ass_inputs_from_settings();
        self.cache_all_extra_logo_pixels();
        self.reload_series_memory();
    }

    // ─── Dynamic Zoom & Theme Helpers ──────────────────────────────────────────

    pub fn zoom_percent(&self) -> i32 {
        (self.settings.text_scale * 100.0).round() as i32
    }

    pub fn adjust_zoom(&mut self, delta_steps: i32) {
        let next = ((self.settings.text_scale * 20.0).round() as i32 + delta_steps) as f32 / 20.0;
        let clamped = next.clamp(0.80, 1.50);
        if (clamped - self.settings.text_scale).abs() > 0.001 {
            self.settings.text_scale = clamped;
            self.settings_dirty = true;
            self.toast = Some(format!("UI & text scale set to {}%", self.zoom_percent()));
        }
    }

    pub fn set_zoom(&mut self, scale: f32) {
        self.settings.text_scale = scale.clamp(0.80, 1.50);
        self.settings_dirty = false;
        self.settings_dirty = true;
        self.toast = Some(format!("UI & text scale set to {}%", self.zoom_percent()));
    }

    pub fn set_theme(&mut self, theme: ThemeMode) {
        self.settings.theme = theme;
        self.settings_dirty = true;
    }

    pub fn toggle_theme(&mut self) {
        self.settings.theme = self.settings.theme.toggle_light_dark();
        self.settings_dirty = true;
    }

    pub fn set_accent(&mut self, accent: AccentColor) {
        self.settings.accent = accent;
        self.settings_dirty = true;
    }

    /// Copies live text-field buffers into `settings`. Returns `true` when any setting changed
    /// so the Rune `poll()` can request a repaint/commit for immediate live preview updates.
    pub fn sync_text_settings(&mut self) -> bool {
        let mut changed = false;
        let watch_folder = self.watch_folder_input.text.trim();
        if self.settings.watch_config.folder_path != watch_folder {
            self.settings.watch_config.folder_path = watch_folder.to_string();
            self.settings_dirty = true;
            changed = true;
        }
        let manifest = self.update_manifest_input.text.trim();
        if self.settings.update_manifest_url != manifest {
            self.settings.update_manifest_url = manifest.to_string();
            self.settings_dirty = true;
            changed = true;
        }
        let ep = self.api_endpoint.text.trim().to_string();
        if self.settings.api_endpoint != ep {
            self.settings.api_endpoint = ep;
            self.settings_dirty = true;
            changed = true;
        }
        let md = self.api_model.text.trim().to_string();
        if self.settings.api_model != md {
            self.settings.api_model = md;
            self.settings_dirty = true;
            changed = true;
        }
        let key = self.api_key.text.trim().to_string();
        if self.settings.api_key != key {
            self.settings.api_key = key;
            self.settings_dirty = true;
            changed = true;
        }
        let wm = self.whisper_model_input.text.trim().to_string();
        let vm = self.vad_model_input.text.trim().to_string();
        let km = self.vocal_model_input.text.trim().to_string();
        let ass_font = self.ass_font_input.text.trim().to_string();
        if !ass_font.is_empty() && self.settings.ass_style.font_name != ass_font {
            self.settings.ass_style.font_name = ass_font;
            self.settings_dirty = true;
            changed = true;
        }
        let ass_hex = self.ass_custom_hex_input.text.trim().to_string();
        if self.settings.ass_style.custom_hex != ass_hex {
            self.settings.ass_style.custom_hex = ass_hex;
            self.settings_dirty = true;
            changed = true;
        }
        let ass_ol_hex = self.ass_outline_hex_input.text.trim().to_string();
        if !ass_ol_hex.is_empty() && self.settings.ass_style.outline_color_hex != ass_ol_hex {
            self.settings.ass_style.outline_color_hex = ass_ol_hex;
            self.settings_dirty = true;
            changed = true;
        }
        let ass_bg_hex = self.ass_back_hex_input.text.trim().to_string();
        if !ass_bg_hex.is_empty() && self.settings.ass_style.back_color_hex != ass_bg_hex {
            self.settings.ass_style.back_color_hex = ass_bg_hex;
            self.settings_dirty = true;
            changed = true;
        }
        let ass_sh_hex = self.ass_shadow_hex_input.text.trim().to_string();
        if !ass_sh_hex.is_empty() && self.settings.ass_style.shadow_color_hex != ass_sh_hex {
            self.settings.ass_style.shadow_color_hex = ass_sh_hex;
            self.settings_dirty = true;
            changed = true;
        }
        let ass_bb_hex = self.ass_box_border_hex_input.text.trim().to_string();
        if self.settings.ass_style.box_border_color_hex != ass_bb_hex {
            self.settings.ass_style.box_border_color_hex = ass_bb_hex;
            self.settings_dirty = true;
            changed = true;
        }
        let ass_tr_hex = self.ass_translation_hex_input.text.trim().to_string();
        if !ass_tr_hex.is_empty() && self.settings.ass_style.translation_color_hex != ass_tr_hex {
            self.settings.ass_style.translation_color_hex = ass_tr_hex;
            self.settings_dirty = true;
            changed = true;
        }
        let ass_mu_hex = self.ass_music_hex_input.text.trim().to_string();
        if !ass_mu_hex.is_empty() && self.settings.ass_style.music_color_hex != ass_mu_hex {
            self.settings.ass_style.music_color_hex = ass_mu_hex;
            self.settings_dirty = true;
            changed = true;
        }
        let ass_kar_hex = self.ass_karaoke_hex_input.text.trim().to_string();
        if !ass_kar_hex.is_empty() && self.settings.ass_style.karaoke_secondary_hex != ass_kar_hex {
            self.settings.ass_style.karaoke_secondary_hex = ass_kar_hex;
            self.settings_dirty = true;
            changed = true;
        }
        if let Ok(x) = self.logo_x_input.text.trim().parse::<i32>() {
            if self.settings.logo.x_px != x {
                self.settings.logo.x_px = x.clamp(-1920, 3840);
                self.settings_dirty = true;
                changed = true;
            }
        }
        if let Ok(y) = self.logo_y_input.text.trim().parse::<i32>() {
            if self.settings.logo.y_px != y {
                self.settings.logo.y_px = y.clamp(-1080, 2160);
                self.settings_dirty = true;
                changed = true;
            }
        }
        if let Ok(w) = self.logo_w_input.text.trim().parse::<u32>() {
            let wc = w.clamp(16, 3840);
            if self.settings.logo.width_px != wc {
                self.settings.logo.width_px = wc;
                self.settings_dirty = true;
                changed = true;
            }
        }
        if let Ok(h) = self.logo_h_input.text.trim().parse::<u32>() {
            let hc = h.clamp(16, 2160);
            if self.settings.logo.height_px != hc {
                self.settings.logo.height_px = hc;
                self.settings_dirty = true;
                changed = true;
            }
        }
        let st_opt = self
            .logo_start_input
            .text
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| *v >= 0.0);
        if self.settings.logo.start_sec != st_opt {
            self.settings.logo.start_sec = st_opt;
            self.settings_dirty = true;
            changed = true;
        }
        let en_opt = self
            .logo_end_input
            .text
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| *v > 0.0);
        if self.settings.logo.end_sec != en_opt {
            self.settings.logo.end_sec = en_opt;
            self.settings_dirty = true;
            changed = true;
        }
        let paths_changed = self.settings.whisper_model_path != wm
            || self.settings.vad_model_path != vm
            || self.settings.vocal_model_path != km;
        if paths_changed {
            self.settings.whisper_model_path = wm;
            self.settings.vad_model_path = vm;
            self.settings.vocal_model_path = km;
            self.settings_dirty = true;
            changed = true;
            self.refresh_model_health();
        }
        changed
    }

    pub fn set_selected_speaker_tag(&mut self, tag: &str) {
        let Some(idx) = self.selected_index else {
            return;
        };
        if idx >= self.segments.len() {
            return;
        }
        let cleaned = tag.trim().to_string();
        let next_val = if cleaned.is_empty() {
            None
        } else {
            Some(cleaned.clone())
        };
        if self.segments[idx].actor == next_val {
            // Clicking an active preset clears it
            self.segments[idx].actor = None;
            self.actor_editor.replace_text(String::new());
            self.toast = Some(format!("Cleared speaker tag on Cue #{:02}.", idx + 1));
        } else {
            self.segments[idx].actor = next_val;
            self.actor_editor.replace_text(cleaned.clone());
            self.toast = Some(format!(
                "Cue #{:02} speaker → {cleaned} (AI gender & tone active)",
                idx + 1
            ));
        }
        self.dirty = true;
        self.mark_project_unsaved();
    }

    pub fn set_selected_speaker_gender(&mut self, gender: char) {
        let Some(idx) = self.selected_index else {
            return;
        };
        if idx >= self.segments.len() {
            return;
        }
        let cur = self.actor_editor.text.trim().to_string();
        let base = cur.trim_end_matches("(M)").trim_end_matches("(F)").trim();
        let suffix = if gender == 'F' { "(F)" } else { "(M)" };
        let updated = if base.is_empty() {
            if gender == 'F' {
                "Speaker (F)".to_string()
            } else {
                "Speaker (M)".to_string()
            }
        } else {
            format!("{base} {suffix}")
        };
        self.segments[idx].actor = Some(updated.clone());
        self.actor_editor.replace_text(updated.clone());
        self.dirty = true;
        self.mark_project_unsaved();
        self.toast = Some(format!(
            "Cue #{:02} gender tag → {updated} (enforces gendered verbs & pronouns across languages)",
            idx + 1
        ));
    }

    pub fn set_max_words_per_line(&mut self, n: usize) {
        self.settings.max_words_per_line = n.clamp(3, 20);
        vellum_core::subtitle::set_active_max_words_per_line(self.settings.max_words_per_line);
        self.settings_dirty = true;
    }

    pub fn set_max_words_per_cue(&mut self, n: usize) {
        self.settings.max_words_per_cue = if n == 0 { 0 } else { n.clamp(4, 30) };
        self.settings_dirty = true;
    }

    pub fn set_max_wrap_chars(&mut self, n: usize) {
        self.settings.max_wrap_chars = n.clamp(24, 84);
        self.settings_dirty = true;
    }

    pub fn apply_word_limit_preset(
        &mut self,
        words_per_line: usize,
        words_per_cue: usize,
        chars_per_line: usize,
        label: &str,
    ) {
        self.settings.max_words_per_line = words_per_line.clamp(3, 20);
        self.settings.max_words_per_cue = if words_per_cue == 0 {
            0
        } else {
            words_per_cue.clamp(4, 30)
        };
        self.settings.max_wrap_chars = chars_per_line.clamp(24, 84);
        vellum_core::subtitle::set_active_max_words_per_line(self.settings.max_words_per_line);
        self.settings_dirty = true;
        self.toast = Some(format!(
            "Subtitle line/sentence limit → {label} ({} w/line · {} w/sentence · {} CPL)",
            self.settings.max_words_per_line,
            self.settings.max_words_per_cue,
            self.settings.max_wrap_chars
        ));
    }

    pub fn refresh_sys_info(&mut self) {
        let wm = self
            .settings
            .resolve_model_path(&self.project_root, &self.settings.whisper_model_path);
        let vm = self
            .settings
            .resolve_model_path(&self.project_root, &self.settings.vad_model_path);
        let km = self
            .settings
            .resolve_model_path(&self.project_root, &self.settings.vocal_model_path);
        self.sys_info = SystemInfo::detect(&wm, &vm, &km);
        self.deps.refresh_models(&self.project_root, &wm, &vm, &km);
        self.clear_resolved_setup_issue();
    }

    pub(super) fn refresh_model_health(&mut self) {
        let settings = &self.settings;
        let root = &self.project_root;
        self.deps.refresh_models(
            root,
            &settings.resolve_model_path(root, &settings.whisper_model_path),
            &settings.resolve_model_path(root, &settings.vad_model_path),
            &settings.resolve_model_path(root, &settings.vocal_model_path),
        );
        self.sys_info.whisper_model_ready = self.deps.active_whisper.installed;
        self.sys_info.vad_model_ready = self.deps.silero_vad.installed;
        self.sys_info.vocal_model_ready = self.deps.kim_vocal.installed;
        self.clear_resolved_setup_issue();
    }

    pub fn save_settings(&mut self) {
        self.save_all_changes("settings");
    }

    pub fn reset_settings(&mut self) {
        self.settings = AppSettings::default();
        vellum_core::subtitle::set_active_max_words_per_line(self.settings.max_words_per_line);
        self.series = self.settings.default_series;
        self.sync_settings_editors();
        self.logo_pixels = None;
        self.logo_aspect = 1.0;
        self.refresh_sys_info();
        self.settings_dirty = true;
        if let Err(error) = self.persist_settings() {
            self.toast = Some(error);
            return;
        }
        self.toast = Some("Restored all A-to-Z settings to calibrated defaults.".to_string());
    }

    pub fn is_running(&self) -> bool {
        matches!(self.status, JobStatus::Running { .. })
            || self.queue_running
            || self.video_export_picker.is_some()
            || self.burn_running
            || self.download_running
            || self.url_downloading
            || self.cue_ai_running
    }

    pub fn models_ready(&self) -> bool {
        self.sys_info.whisper_model_ready
            && (!self.settings.use_vad || self.sys_info.vad_model_ready)
            && (self.settings.vocal_mode != vellum_core::VocalIsolationMode::FullVocals
                || self.sys_info.vocal_model_ready)
    }

    pub fn ready_model_count(&self) -> usize {
        usize::from(self.sys_info.whisper_model_ready)
            + usize::from(self.sys_info.vad_model_ready)
            + usize::from(self.sys_info.vocal_model_ready)
    }

    pub fn has_translations(&self) -> bool {
        self.segments.iter().any(|s| {
            s.translation
                .as_deref()
                .is_some_and(|t| !t.trim().is_empty())
        })
    }

    pub fn can_auto_discover_models(&self) -> bool {
        let p = self.settings.provider;
        p.protocol_kind().is_some()
            || matches!(p, ProviderPreset::OpenRouter | ProviderPreset::OllamaLocal)
            || !self.api_key.text.trim().is_empty()
    }

    pub fn set_provider(&mut self, p: ProviderPreset) {
        self.settings.provider = p;
        self.settings.api_endpoint = p.default_endpoint().to_string();
        self.settings.api_model = p.default_model().to_string();
        self.api_endpoint.replace_text(p.default_endpoint());
        self.api_model.replace_text(p.default_model());
        self.discovered_models.clear();
        self.model_search.replace_text("");
        self.model_discovery_error = None;
        self.models_loading = false;
        self.model_rx = None;
        let env_key = match p {
            ProviderPreset::Gemini => std::env::var("GEMINI_API_KEY").ok(),
            ProviderPreset::OpenAI => std::env::var("OPENAI_API_KEY").ok(),
            ProviderPreset::Groq => std::env::var("GROQ_API_KEY").ok(),
            ProviderPreset::OpenRouter => std::env::var("OPENROUTER_API_KEY").ok(),
            _ => None,
        };
        if let Some(k) = env_key {
            self.settings.api_key = k.clone();
            self.api_key.replace_text(k);
        }
        self.settings_dirty = true;
        if self.can_auto_discover_models() {
            self.fetch_provider_models();
        }
    }

    pub fn select_discovered_model(&mut self, model_id: &str) {
        self.settings.api_model = model_id.to_string();
        self.api_model.replace_text(model_id);
        self.settings_dirty = true;
        self.toast = Some(format!("Selected model: {model_id}"));
    }

    pub fn fetch_provider_models(&mut self) {
        let provider = self.settings.provider;
        let ep = self.api_endpoint.text.trim().to_string();
        let key = self.api_key.text.trim().to_string();
        self.models_loading = true;
        self.model_discovery_error = None;
        let (tx, rx) = mpsc::channel();
        self.model_rx = Some(rx);
        let waker = Arc::clone(&self.waker);
        std::thread::spawn(move || {
            let res = discover_provider_models(provider, &ep, &key).map_err(|e| format!("{e:#}"));
            let _ = tx.send((provider, res));
            if let Ok(g) = waker.lock() {
                if let Some(ref w) = *g {
                    w();
                }
            }
        });
    }

    pub fn active_filename(&self) -> String {
        let raw = self.input_path.text.trim();
        if raw.is_empty() {
            return "No media loaded".to_string();
        }
        Path::new(raw)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(raw)
            .to_string()
    }

    pub fn select_cue(&mut self, index: usize) {
        self.select_cue_inner(index, self.settings.sync_cue_on_click);
    }

    /// Selects a cue without moving the video playhead (used on Sync & Timing so users can scrub freely).
    pub fn select_cue_no_seek(&mut self, index: usize) {
        self.select_cue_inner(index, false);
    }

    fn select_cue_inner(&mut self, index: usize, seek_video: bool) {
        if let Some(seg) = self.segments.iter().find(|s| s.index == index).cloned() {
            self.selected_index = Some(index);
            self.cue_editor.replace_text(seg.text.clone());
            self.translation_editor
                .replace_text(seg.translation.clone().unwrap_or_default());
            self.actor_editor
                .replace_text(seg.actor.clone().unwrap_or_default());
            if seek_video {
                self.seek_player_ms(seg.start_ms);
            }
            if self.waveform_zoom > 1.05 {
                let (vs, ve) = self.waveform_window();
                let cue_s = seg.start_ms as f64 / 1000.0;
                if cue_s < vs || cue_s > ve {
                    self.center_waveform_on(cue_s);
                }
            }
        }
    }

    /// Syncs the cue editor text fields into the selected cue. Returns `true` when text or the
    /// translation changed so callers (Rune `poll()`) can request an immediate repaint.
    pub fn sync_selected_editor_to_cue(&mut self) -> bool {
        let mut changed = false;
        if let Some(sel) = self.selected_index {
            if let Some(seg) = self.segments.iter_mut().find(|s| s.index == sel) {
                let saved_cue = self
                    .saved_project_snapshot
                    .as_ref()
                    .and_then(|project| project.segments.iter().find(|cue| cue.index == sel));
                let updated = if saved_cue.is_some_and(|cue| cue.text == self.cue_editor.text) {
                    self.cue_editor.text.clone()
                } else {
                    self.cue_editor.text.replace('\n', " ")
                };
                if seg.text != self.cue_editor.text && seg.text != updated {
                    seg.text = updated;
                    self.dirty = true;
                    changed = true;
                }
                let tr_raw = self.translation_editor.text.replace('\n', " ");
                let tr_opt = if let Some(cue) = saved_cue.filter(|cue| {
                    cue.translation.as_deref().unwrap_or_default() == self.translation_editor.text
                }) {
                    cue.translation.clone()
                } else if tr_raw.trim().is_empty() {
                    None
                } else {
                    Some(tr_raw)
                };
                if seg.translation.as_deref().unwrap_or_default() != self.translation_editor.text
                    && seg.translation != tr_opt
                {
                    seg.translation = tr_opt;
                    self.dirty = true;
                    changed = true;
                }
                let act_raw = self.actor_editor.text.trim().to_string();
                let act_opt = if act_raw.is_empty() {
                    None
                } else {
                    Some(act_raw)
                };
                if seg.actor.as_deref().unwrap_or_default() != self.actor_editor.text
                    && seg.actor != act_opt
                {
                    seg.actor = act_opt;
                    self.dirty = true;
                    changed = true;
                }
            }
        }
        changed
    }

    pub fn selected_segment(&self) -> Option<&TranscriptSegment> {
        let sel = self.selected_index?;
        self.segments.iter().find(|s| s.index == sel)
    }

    pub fn select_adjacent(&mut self, delta: isize) {
        if self.segments.is_empty() {
            return;
        }
        let pos = self
            .selected_index
            .and_then(|sel| self.segments.iter().position(|s| s.index == sel))
            .unwrap_or(0);
        let next = (pos as isize + delta).clamp(0, (self.segments.len() - 1) as isize) as usize;
        let next_idx = self.segments[next].index;
        self.select_cue(next_idx);
    }

    pub fn toggle_music_for(&mut self, index: usize) {
        self.push_undo("Toggle ♪ Music");
        if let Some(seg) = self.segments.iter_mut().find(|s| s.index == index) {
            seg.is_music = !seg.is_music;
            self.dirty = true;
        }
    }

    pub fn nudge_selected_time(&mut self, is_start: bool, delta_ms: i64) {
        let Some(sel) = self.selected_index else {
            return;
        };
        self.push_undo("Nudge Timecode");
        if let Some(seg) = self.segments.iter_mut().find(|s| s.index == sel) {
            if is_start {
                seg.start_ms = (seg.start_ms + delta_ms).clamp(0, seg.end_ms - 200);
            } else {
                seg.end_ms = (seg.end_ms + delta_ms).max(seg.start_ms + 200);
            }
            self.dirty = true;
        }
    }

    pub fn split_selected_cue(&mut self) {
        let Some(sel) = self.selected_index else {
            return;
        };
        let Some(pos) = self.segments.iter().position(|s| s.index == sel) else {
            return;
        };
        let orig = self.segments[pos].clone();
        let words: Vec<&str> = orig.text.split_whitespace().collect();
        if words.len() < 2 {
            self.toast = Some("Cue needs at least 2 words to split.".to_string());
            return;
        }
        self.push_undo(&format!("Split Cue #{sel:02}"));
        let raw_mid_ms = orig.start_ms + ((orig.end_ms - orig.start_ms) / 2).max(200);
        let (mid_ms, snapped) = self.snap_split_ms_to_silence(
            raw_mid_ms,
            orig.start_ms + 200,
            (orig.end_ms - 200).max(orig.start_ms + 200),
        );
        let mid_w = if orig.words.len() == words.len() {
            orig.words
                .iter()
                .position(|w| (w.start_ms + w.end_ms) / 2 >= mid_ms)
                .unwrap_or(words.len() / 2)
                .clamp(1, words.len() - 1)
        } else {
            words.len() / 2
        };
        let (w1, w2) = if orig.words.len() == words.len() {
            (orig.words[..mid_w].to_vec(), orig.words[mid_w..].to_vec())
        } else {
            (Vec::new(), Vec::new())
        };
        let (t1, t2) = vellum_core::subtitle::clean_split_pair(
            &words[..mid_w].join(" "),
            &words[mid_w..].join(" "),
        );
        let first = TranscriptSegment {
            index: orig.index,
            start_ms: orig.start_ms,
            end_ms: mid_ms,
            text: t1,
            translation: orig.translation.clone(),
            actor: orig.actor.clone(),
            is_music: orig.is_music,
            no_speech_prob: orig.no_speech_prob,
            words: w1,
        };
        let second = TranscriptSegment {
            index: orig.index + 1,
            start_ms: mid_ms,
            end_ms: orig.end_ms.max(mid_ms + 200),
            text: t2,
            translation: None,
            actor: orig.actor.clone(),
            is_music: orig.is_music,
            no_speech_prob: orig.no_speech_prob,
            words: w2,
        };
        self.segments[pos] = first;
        self.segments.insert(pos + 1, second);
        self.reindex();
        let new_sel = self.segments[pos].index;
        self.select_cue(new_sel);
        self.dirty = true;
        self.toast = Some(format!(
            "Split cue into #{new_sel:02} and #{:02}{}.",
            new_sel + 1,
            if snapped { " (snapped to silence)" } else { "" }
        ));
    }

    pub fn delete_selected_cue(&mut self) {
        let Some(sel) = self.selected_index else {
            return;
        };
        let Some(pos) = self.segments.iter().position(|s| s.index == sel) else {
            return;
        };
        self.push_undo(&format!("Delete Cue #{sel:02}"));
        self.segments.remove(pos);
        self.reindex();
        self.dirty = true;
        if self.segments.is_empty() {
            self.selected_index = None;
            self.cue_editor.replace_text("");
            self.translation_editor.replace_text("");
            self.actor_editor.replace_text("");
        } else {
            let next_pos = pos.min(self.segments.len() - 1);
            let next_id = self.segments[next_pos].index;
            self.select_cue(next_id);
        }
        self.toast = Some("Removed cue from timeline.".to_string());
    }
}

fn recovery_summary(media_path: PathBuf, snapshot: &VideoProjectState) -> RecoverySession {
    let filename = media_path
        .file_name()
        .unwrap_or(media_path.as_os_str())
        .to_string_lossy()
        .into_owned();
    RecoverySession {
        media_path,
        filename,
        cues: snapshot.segments.len(),
        translated: snapshot
            .segments
            .iter()
            .filter(|cue| {
                cue.translation
                    .as_deref()
                    .is_some_and(|text| !text.trim().is_empty())
            })
            .count(),
    }
}

use super::project_store::save as write_project;

/// Copies the settings whose active values belong to the opened media project.
fn copy_project_settings(source: &AppSettings, target: &mut AppSettings) {
    target.target_lang = source.target_lang;
    target.logo.clone_from(&source.logo);
    target.extra_logos.clone_from(&source.extra_logos);
    target.blur_masks.clone_from(&source.blur_masks);
    target.ass_style.clone_from(&source.ass_style);
    target.burn_track_mode = source.burn_track_mode;
    target
        .burn_external_sub_path
        .clone_from(&source.burn_external_sub_path);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{NavPage, types::read_project};
    use rune::{Env, Runtime};

    #[test]
    fn project_round_trips_primary_and_secondary_plate_settings() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("project.json");
        let mut state = State::new();
        state.settings.logo = LogoOverlayConfig {
            backing_enabled: true,
            backing_auto_fit: Some(false),
            backing_width_pct: 140.0,
            backing_height_pct: 125.0,
            backing_offset_x_pct: 2.5,
            backing_offset_y_pct: -1.5,
            backing_padding_pct: 15.0,
            backing_radius_pct: 20.0,
            ..LogoOverlayConfig::default()
        };
        let mut extra = state.settings.logo.clone();
        extra.backing_follow_logo = false;
        extra.backing_offset_x_pct = 20.0;
        extra.backing_opacity_pct = 70;
        extra.backing_rotation_deg = 9.0;
        state.settings.extra_logos = vec![extra];
        let before = state.project_snapshot();

        write_project(&path, &before).unwrap();
        let mut reopened = State::new();
        reopened.restore_project_content(read_project(&path).unwrap());
        assert_eq!(reopened.settings.logo, before.logo);
        assert_eq!(reopened.settings.extra_logos, before.extra_logos);
    }

    #[test]
    fn sidebar_prompts_only_while_project_or_settings_differ() {
        let mut state = State::new();
        state.page = NavPage::Studio;
        state.onboarding_open = false;
        state.walkthrough_active = false;
        state.settings.show_sidebar = true;
        state.saved_settings = state.settings.clone();
        state.input_path.replace_text("example.srt");
        state.segments.push(TranscriptSegment {
            index: 1,
            start_ms: 0,
            end_ms: 1500,
            text: "Original cue".into(),
            translation: None,
            actor: None,
            is_music: false,
            no_speech_prob: 0.0,
            words: Vec::new(),
        });
        state.select_cue_no_seek(1);
        state.record_project_baseline();

        let mut rt = Runtime::new(state, crate::ui::view, (1440.0, 900.0), Env::new(true, 1.0));
        rt.frame(0.0);

        rt.state.push_undo("Edit cue");
        rt.state.cue_editor.replace_text("Edited cue");
        rt.click("nav-edit-qc");
        rt.frame(0.016);
        assert_eq!(rt.state.page, NavPage::Studio);
        assert_eq!(
            rt.state.pending_workspace_action,
            Some(super::super::WorkspaceAction::Page(NavPage::EditQc))
        );
        rt.click("page-nav-stay");
        assert_eq!(rt.state.pending_workspace_action, None);

        rt.state.undo();
        assert!(!rt.state.has_unsaved_changes());
        rt.state.redo();
        assert!(rt.state.has_unsaved_changes());
        rt.state.cue_editor.replace_text("Original cue");
        rt.frame(0.016);
        rt.click("nav-edit-qc");
        assert_eq!(rt.state.page, NavPage::EditQc);
        assert_eq!(rt.state.pending_workspace_action, None);

        rt.frame(0.016);
        rt.click("nav-settings");
        assert_eq!(rt.state.page, NavPage::Settings);
        let original_theme = rt.state.settings.theme;
        rt.state.toggle_theme();
        rt.frame(0.016);
        rt.click("nav-queue");
        rt.frame(0.016);
        assert_eq!(
            rt.state.pending_workspace_action,
            Some(super::super::WorkspaceAction::Page(NavPage::BatchQueue))
        );
        rt.click("page-nav-stay");
        rt.state.mark_project_unsaved();
        rt.state.episode_notes.replace_text("Unsaved note");
        rt.state.set_theme(original_theme);
        assert!(!rt.state.has_unsaved_settings());
        assert!(rt.state.has_unsaved_project());

        rt.state.episode_notes.replace_text("");
        rt.frame(0.016);
        rt.click("nav-queue");
        assert_eq!(rt.state.page, NavPage::BatchQueue);
        assert_eq!(rt.state.pending_workspace_action, None);

        let original_path = rt.state.watch_folder_input.text.clone();
        rt.state.watch_folder_input.replace_text("/example/inbox");
        rt.state.sync_text_settings();
        assert!(rt.state.has_unsaved_settings());
        rt.state.watch_folder_input.replace_text(original_path);
        rt.state.sync_text_settings();
        assert!(!rt.state.has_unsaved_changes());
    }
    #[test]
    fn switching_files_checks_stay_save_and_discard() {
        use super::super::WorkspaceAction;

        let directory = tempfile::tempdir().unwrap();
        let first = directory.path().join("first.srt");
        let second = directory.path().join("second.srt");
        std::fs::write(&first, "1\n00:00:00,000 --> 00:00:02,000\nFirst cue\n").unwrap();
        std::fs::write(&second, "1\n00:00:00,000 --> 00:00:02,000\nSecond cue\n").unwrap();
        let saved_path = video_project_file_path(&first);
        struct RemoveTestProject(PathBuf);
        impl Drop for RemoveTestProject {
            fn drop(&mut self) {
                let _ = std::fs::remove_file(&self.0);
            }
        }
        let _cleanup = RemoveTestProject(saved_path.clone());
        let mut state = State::new();
        state.request_workspace_action(WorkspaceAction::OpenSubtitles(first.clone()));
        state.cue_editor.replace_text("Keep this edit");
        state.handle_dropped_files(std::slice::from_ref(&second));
        assert_eq!(
            state.pending_workspace_action,
            Some(WorkspaceAction::OpenSubtitles(second.clone()))
        );
        state.cancel_workspace_action();
        assert_eq!(state.segments[0].text, "Keep this edit");
        assert!(state.has_unsaved_changes());

        state.handle_dropped_files(std::slice::from_ref(&second));
        state.resolve_workspace_action(true);
        assert!(
            state.pending_workspace_action.is_none(),
            "{:?}",
            state.toast
        );
        assert_eq!(state.segments[0].text, "Second cue");
        assert_eq!(
            read_project(&saved_path).unwrap().segments[0].text,
            "Keep this edit"
        );

        state.cue_editor.replace_text("Discard this edit");
        state.request_workspace_action(WorkspaceAction::OpenSubtitles(first));
        state.resolve_workspace_action(false);
        assert_eq!(state.segments[0].text, "Keep this edit");
        assert!(!state.has_unsaved_changes());
        assert!(state.request_workspace_action(WorkspaceAction::Close));
    }

    #[test]
    fn video_attachment_protects_an_existing_project_and_recovery_draft() {
        let directory = tempfile::tempdir().unwrap();
        let subtitle = directory.path().join("source.srt");
        let video = directory.path().join("video.mp4");
        std::fs::write(&subtitle, "1\n00:00:00,000 --> 00:00:02,000\nCue\n").unwrap();
        std::fs::write(&video, []).unwrap();

        let mut state = State::new();
        assert!(state.open_media_workspace(&subtitle, false));
        state.cue_editor.replace_text("Keep this edit");
        for (destination, reason) in [
            (
                video_project_file_path(&video),
                "already has a Vellum project",
            ),
            (
                video_draft_file_path(&video),
                "already has a recovery draft",
            ),
        ] {
            std::fs::create_dir_all(destination.parent().unwrap()).unwrap();
            std::fs::write(&destination, b"existing snapshot").unwrap();
            state.attach_video(&subtitle, &video);
            assert!(state.toast.as_deref().unwrap().contains(reason));
            assert_eq!(state.input_path.text, subtitle.to_string_lossy());
            assert_eq!(state.cue_editor.text, "Keep this edit");
            assert!(state.player.is_none());
            assert_eq!(std::fs::read(&destination).unwrap(), b"existing snapshot");
            std::fs::remove_file(destination).unwrap();
        }
    }

    #[test]
    fn failed_save_keeps_the_original_workspace_and_close_pending() {
        use super::super::WorkspaceAction;

        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("removed.srt");
        std::fs::write(&path, "1\n00:00:00,000 --> 00:00:02,000\nOriginal\n").unwrap();
        let mut state = State::new();
        state.request_workspace_action(WorkspaceAction::OpenSubtitles(path.clone()));
        state.cue_editor.replace_text("Unsaved edit");
        std::fs::remove_file(path).unwrap();
        assert!(!state.request_workspace_action(WorkspaceAction::Close));
        assert!(!state.resolve_workspace_action(true));
        assert_eq!(state.pending_workspace_action, Some(WorkspaceAction::Close));
        assert!(
            state
                .workspace_action_error
                .as_deref()
                .unwrap()
                .contains("unavailable")
        );
        assert_eq!(state.segments[0].text, "Unsaved edit");
        assert!(state.resolve_workspace_action(false));
        assert!(!state.has_unsaved_changes());
    }
}
