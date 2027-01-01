use super::types::{
    delete_video_project_file, load_pixels_from_path, promote_draft_to_saved_project,
    video_thumb_file_path,
};
use super::{JobStatus, QueueItemStatus, State};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, mpsc};
use vellum_core::edit::{decode_image_rgba, extract_video_thumbnail};
use vellum_core::glossary::SeriesPreset;
use vellum_core::translate::ProofreadScope;

impl State {
    // ─── Desktop Notifications & File Manager ────────────────────────────────

    pub fn notify_desktop(&self, title: &str, body: &str) {
        if !self.settings.notify_on_complete {
            return;
        }
        vellum_core::platform::notify(title, body);
    }

    pub fn open_path_in_file_manager(&mut self, path: &Path) {
        let target = if path.is_file() {
            path.parent().unwrap_or(path)
        } else {
            path
        };
        if !vellum_core::platform::open_path(target) {
            self.toast = Some(format!("Path: {}", target.display()));
        }
    }

    // ─── Tab 1: Dashboard Thumbnails, Project CRUD & 5-Stage Full Auto ───────

    pub fn delete_recent_project(&mut self, media_path: &Path) {
        delete_video_project_file(media_path);
        self.recent_thumbs.remove(media_path);
        self.refresh_recent_projects();
        self.refresh_storage_report();
        self.toast = Some("Removed project from Recent Projects (video file untouched).".into());
    }

    pub fn pin_recent_project(&mut self, media_path: &Path) {
        if Path::new(self.input_path.text.trim()) == media_path {
            self.save_all_changes("project");
            return;
        }
        match promote_draft_to_saved_project(media_path) {
            Ok(()) => {
                if self
                    .recovery_prompt
                    .as_ref()
                    .is_some_and(|draft| draft.media_path == media_path)
                {
                    self.recovery_prompt = None;
                }
                self.refresh_recent_projects();
                self.refresh_storage_report();
                self.toast =
                    Some("Saved project permanently (protected from auto-cleanup).".into());
            }
            Err(error) => self.toast = Some(error),
        }
    }

    /// Background-extracts crisp 16:9 PNG thumbnails for recent video projects missing a cached thumb,
    /// using a dedicated `thumb_rx` channel so it never conflicts with `waveform_rx` or `rx`.
    pub fn ensure_recent_thumbnails(&mut self, paths: &[PathBuf]) {
        let mut to_extract = Vec::new();
        for mp in paths {
            if self.recent_thumbs.contains_key(mp) || !mp.is_file() {
                continue;
            }
            let thumb_path = video_thumb_file_path(mp);
            if thumb_path.is_file() {
                if let Some((px, _)) = load_pixels_from_path(&thumb_path, 160) {
                    self.recent_thumbs.insert(mp.clone(), px);
                }
                continue;
            }
            to_extract.push((mp.clone(), thumb_path));
        }
        if to_extract.is_empty() || self.thumb_rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.thumb_rx = Some(rx);
        let waker = Arc::clone(&self.waker);
        std::thread::spawn(move || {
            for (mp, tp) in to_extract.into_iter().take(6) {
                if extract_video_thumbnail(&mp, &tp, 8.0, 160).is_ok() {
                    if let Ok((w, h, rgba)) = decode_image_rgba(&tp, 160) {
                        let _ = tx.send((mp, rgba, w, h));
                        if let Ok(g) = waker.lock() {
                            if let Some(ref w) = *g {
                                w();
                            }
                        }
                    }
                }
            }
        });
    }

    /// 1-Click 5-Stage "Full Auto Episode" Pipeline:
    /// 1. Transcribe → 2. Missing Speech Gap Rescue (if any gaps) → 3. AI Fix & Translate
    /// → 4. Fix Netflix QC → 5. Burn MP4 with active Platform/Logo/Mosaic/ASSA settings!
    pub fn start_full_auto_episode(&mut self) {
        if self.is_running() {
            self.toast = Some("Wait for the active job to finish first.".into());
            return;
        }
        let raw = self.input_path.text.trim().to_string();
        if raw.is_empty() || !Path::new(&raw).is_file() {
            self.toast = Some("Select a video file first for 1-Click Full Auto Episode.".into());
            return;
        }
        self.request_workspace_action(super::WorkspaceAction::Transcribe { full_auto: true });
    }

    pub fn cancel_full_auto_episode(&mut self) {
        self.full_auto_stage = None;
        self.cancel_ai_job();
        self.cancel_burn_mp4();
        self.toast = Some("Cancelled Full Auto Episode pipeline.".into());
    }

    pub(super) fn advance_full_auto_after_transcribe(&mut self) {
        if self.full_auto_stage != Some(1) {
            return;
        }
        if self.segments.is_empty() {
            self.full_auto_stage = None;
            return;
        }
        // Stage 2: Scan for uncovered missing speech gaps; rescue if found, else skip directly to Stage 3 AI!
        let gaps = self.missing_speech_gaps();
        if !gaps.is_empty() && !self.waveform_peaks.is_empty() {
            self.full_auto_stage = Some(2);
            self.toast = Some(format!(
                "Full Auto [2/5]: Rescuing {} missed speech gap(s)...",
                gaps.len()
            ));
            self.start_rescue_all_missing_gaps();
        } else {
            self.full_auto_stage = Some(3);
            self.toast = Some("Full Auto [3/5]: Running AI Fix Original + Translate...".into());
            self.start_ai_proofread(ProofreadScope::OriginalAndTranslate);
        }
    }

    pub(super) fn advance_full_auto_after_rescue(&mut self) {
        if self.full_auto_stage != Some(2) {
            return;
        }
        self.full_auto_stage = Some(3);
        self.toast = Some("Full Auto [3/5]: Running AI Fix Original + Translate...".into());
        self.start_ai_proofread(ProofreadScope::OriginalAndTranslate);
    }

    pub(super) fn advance_full_auto_after_ai(&mut self) {
        if self.full_auto_stage != Some(3) {
            return;
        }
        self.full_auto_stage = Some(4);
        self.apply_fix_netflix_errors();
        let fixed_asr = self.series_memory.apply_asr_alias_fixes(&mut self.segments);
        if fixed_asr > 0 {
            self.dirty = true;
        }
        self.mark_project_unsaved();
        let media = PathBuf::from(self.input_path.text.trim());
        if media.is_file() {
            match super::export_folder::create_dir(&media, "auto") {
                Ok(directory) => {
                    let base = super::export_folder::base_in(directory.path(), &media);
                    let out_mp4 =
                        self.suggested_platform_burn_path(&base, self.settings.burn_track_mode);
                    self.full_auto_stage = Some(5);
                    self.toast = Some(format!(
                        "Full Auto [5/5]: Rendering final MP4 into {}...",
                        directory.path().display()
                    ));
                    self.render_burn_mp4_direct(out_mp4, None, Some(directory));
                }
                Err(error) => {
                    self.full_auto_stage = None;
                    self.status = JobStatus::Error(format!(
                        "Cannot create the Full Auto output folder: {error}"
                    ));
                }
            }
        } else {
            self.full_auto_stage = None;
        }
    }

    // ─── Tab 3: Batch Queue Live Controls ────────────────────────────────────

    pub fn toggle_queue_pause(&mut self) {
        let prev = self.queue_paused.load(Ordering::Relaxed);
        self.queue_paused.store(!prev, Ordering::Relaxed);
        self.toast = Some(if !prev {
            "Batch Queue paused (will pause cleanly after current step).".into()
        } else {
            "Batch Queue resumed.".into()
        });
    }

    pub fn cancel_batch_queue(&mut self) {
        self.queue_paused.store(false, Ordering::Relaxed);
        self.queue_cancel.store(true, Ordering::Relaxed);
        self.queue_skip_current.store(true, Ordering::Relaxed);
        if let Some(ref c) = self.ai_cancel {
            c.store(true, Ordering::Relaxed);
        }
        self.queue_running = false;
        self.rx = None;
        for q in &mut self.queue {
            if matches!(q.status, QueueItemStatus::Running { .. }) {
                q.status = QueueItemStatus::Failed("Cancelled by user".into());
            }
        }
        self.status = JobStatus::Idle;
        self.toast = Some("Cancelled Batch Queue.".into());
    }

    pub fn skip_current_queue_item(&mut self) {
        self.queue_skip_current.store(true, Ordering::Relaxed);
        self.toast = Some("Skipping current episode after active stage...".into());
    }

    pub fn retry_failed_queue_items(&mut self) {
        let mut cnt = 0usize;
        for q in &mut self.queue {
            if matches!(q.status, QueueItemStatus::Failed(_)) {
                q.status = QueueItemStatus::Pending;
                cnt += 1;
            }
        }
        self.toast = Some(if cnt > 0 {
            format!("Reset {cnt} failed episode(s) to Pending.")
        } else {
            "No failed episodes to retry.".into()
        });
    }

    pub fn move_queue_item(&mut self, id: u64, delta: isize) {
        if let Some(pos) = self.queue.iter().position(|q| q.id == id) {
            let target = (pos as isize + delta)
                .clamp(0, self.queue.len().saturating_sub(1) as isize)
                as usize;
            if target != pos {
                let item = self.queue.remove(pos);
                self.queue.insert(target, item);
            }
        }
    }

    pub fn cycle_queue_item_series(&mut self, id: u64) {
        if let Some(item) = self.queue.iter_mut().find(|q| q.id == id) {
            let all = SeriesPreset::ALL;
            let cur = all.iter().position(|&s| s == item.series).unwrap_or(0);
            item.series = all[(cur + 1) % all.len()];
        }
    }
}
