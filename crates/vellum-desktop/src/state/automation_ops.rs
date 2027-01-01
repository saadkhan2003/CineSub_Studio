use super::{BgMessage, JobStatus, State};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use vellum_core::speaker::{
    diarize_speakers_for_segments, rename_speaker_in_segments, summarize_speakers,
};
use vellum_core::updater::{check_for_updates, download_update_asset};
use vellum_core::watch_folder::{default_watch_folder_path, move_to_processed};

impl State {
    // ─── Speaker Diarization (Named Characters & Color-Coded Speakers) ───────

    /// Runs local acoustic voice-embedding clustering across dialogue cues to auto-group
    /// distinct voices (`Speaker 1 (M)`, `Speaker 2 (F)`, `Speaker 3 (M)`, ...).
    pub fn start_speaker_diarization(&mut self) {
        if self.is_running() {
            self.toast = Some("Wait for the active job to finish first.".into());
            return;
        }
        let raw = self.input_path.text.trim().to_string();
        if raw.is_empty() || !Path::new(&raw).exists() {
            self.toast =
                Some("Load a video or audio file first to run Speaker Diarization.".into());
            return;
        }
        if self.segments.is_empty() {
            self.toast = Some("Transcribe or load subtitles first to cluster speakers.".into());
            return;
        }
        self.sync_selected_editor_to_cue();
        let media_path = PathBuf::from(raw);
        let segs = self.segments.clone();
        self.status = JobStatus::Running {
            stage: "Diarizing Speakers (Voice Embeddings)...".into(),
            progress: 0.25,
            detail: format!(
                "Extracting vocal formant embeddings across {} cues...",
                segs.len()
            ),
        };

        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let waker = Arc::clone(&self.waker);

        std::thread::spawn(move || {
            let notify = || {
                if let Ok(g) = waker.lock() {
                    if let Some(ref w) = *g {
                        w();
                    }
                }
            };
            let msg = match diarize_speakers_for_segments(&media_path, &segs, 8, 0.80) {
                Ok((updates, report)) => BgMessage::DiarizationDone { updates, report },
                Err(e) => BgMessage::DiarizationFailed(format!("{e:#}")),
            };
            let _ = tx.send(msg);
            notify();
        });
    }

    /// Renames all cues belonging to `old_label` to the text typed in `speaker_rename_inputs[old_label]`.
    pub fn apply_speaker_rename_input(&mut self, old_label: &str) {
        let typed = self
            .speaker_rename_inputs
            .get(old_label)
            .map(|e| e.text.trim().to_string())
            .unwrap_or_default();
        if typed.is_empty() {
            self.toast = Some("Enter a character name (or click a suggested cast chip).".into());
            return;
        }
        self.rename_speaker_with_name(old_label, &typed);
    }

    /// Renames every cue belonging to `old_label` into `new_name` (with full Undo support).
    pub fn rename_speaker_with_name(&mut self, old_label: &str, new_name: &str) {
        self.sync_selected_editor_to_cue();
        self.push_undo(&format!("Rename Speaker: {old_label} → {new_name}"));
        let n = rename_speaker_in_segments(&mut self.segments, old_label, new_name);
        if n > 0 {
            self.speaker_rename_inputs.remove(old_label);
            self.speaker_clusters_cache = summarize_speakers(&self.segments);
            self.dirty = true;
            self.reselect_after_mutation();
            self.mark_project_unsaved();
            self.toast = Some(format!(
                "Labeled {n} cue(s) as \"{new_name}\" (Ctrl+Z to undo)."
            ));
        } else {
            self.undo_stack.pop();
        }
    }

    pub fn toggle_color_code_speakers(&mut self) {
        self.push_design_undo("Toggle Speaker Colors");
        self.settings.ass_style.color_code_speakers = !self.settings.ass_style.color_code_speakers;
        self.settings_dirty = true;
        self.mark_project_unsaved();
        self.toast = Some(if self.settings.ass_style.color_code_speakers {
            "Speaker Color-Coding ON (distinct character colors in Studio & .ASS burn).".into()
        } else {
            "Speaker Color-Coding OFF (uniform subtitle color).".into()
        });
    }

    /// Returns quick-assign character name chips from Living Series Memory + active Series Bible.
    pub fn suggested_cast_names(&self) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for ent in &self.series_memory.entities {
            if matches!(ent.kind, vellum_core::series_memory::EntityKind::Person)
                && !names
                    .iter()
                    .any(|n| n.eq_ignore_ascii_case(&ent.canonical_tr))
            {
                names.push(ent.canonical_tr.clone());
            }
        }
        let bible = self
            .series
            .llm_context_bible(self.settings.target_lang.code());
        for line in bible.lines() {
            let t = line.trim();
            if !t.starts_with('-') {
                continue;
            }
            for seg in t.trim_start_matches('-').split('|') {
                if let Some((lhs, _)) = seg.split_once("=>") {
                    let first = lhs.split('/').next().unwrap_or(lhs).trim();
                    if first.chars().count() >= 4
                        && first.chars().next().is_some_and(|c| c.is_uppercase())
                        && !names.iter().any(|n| n.eq_ignore_ascii_case(first))
                    {
                        names.push(first.to_string());
                    }
                }
            }
        }
        names.truncate(10);
        names
    }

    // ─── Watch Folder Automation (`~/VellumInbox`) ──────────────────────────

    pub fn effective_watch_folder(&self) -> PathBuf {
        let raw = self.watch_folder_input.text.trim();
        if raw.is_empty() {
            default_watch_folder_path()
        } else {
            PathBuf::from(raw)
        }
    }

    pub fn toggle_watch_folder(&mut self) {
        let dir = self.effective_watch_folder();
        self.settings.watch_config.folder_path = self.watch_folder_input.text.trim().to_string();
        self.settings.watch_config.enabled = !self.settings.watch_config.enabled;
        if self.settings.watch_config.enabled {
            let _ = std::fs::create_dir_all(&dir);
            self.watch_scanner.reset();
            self.toast = Some(format!(
                "Watch Folder ON: monitoring {} for new episodes/movies.",
                dir.display()
            ));
        } else {
            self.toast = Some("Watch Folder paused.".into());
        }
        self.settings_dirty = true;
    }

    pub fn open_watch_folder(&mut self) {
        let dir = self.effective_watch_folder();
        let _ = std::fs::create_dir_all(&dir);
        self.open_path_in_file_manager(&dir);
    }

    pub fn pick_watch_folder(&mut self) {
        if self.rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let waker = Arc::clone(&self.waker);
        std::thread::spawn(move || {
            let picked = vellum_core::platform::pick_folder("Choose Watch Folder");
            let _ = tx.send(BgMessage::PickedWatchFolder(picked));
            if let Ok(g) = waker.lock() {
                if let Some(ref w) = *g {
                    w();
                }
            }
        });
    }

    pub(super) fn finish_pick_watch_folder(&mut self, dir: &Path) {
        let s = dir.to_string_lossy().into_owned();
        self.watch_folder_input.replace_text(s.clone());
        self.settings.watch_config.folder_path = s;
        self.watch_scanner.reset();
        self.settings_dirty = true;
        self.toast = Some(format!("Watch Folder set to {}", dir.display()));
    }

    /// Called every ~3 seconds from `poll()`: scans Watch Folder for stable new media files,
    /// enqueues them into Batch Queue, and auto-starts overnight processing when idle!
    pub(super) fn poll_watch_folder(&mut self, now: f64) -> bool {
        if !self.settings.watch_config.enabled {
            return false;
        }
        if now - self.last_watch_poll_now < 3.0 {
            return false;
        }
        self.last_watch_poll_now = now;
        let dir = self.effective_watch_folder();
        if !dir.is_dir() {
            return false;
        }
        let ready = self
            .watch_scanner
            .poll_ready_files(&dir, &self.watch_history);
        if ready.is_empty() {
            return false;
        }
        let n = ready.len();
        self.enqueue_paths(&ready);
        self.notify_desktop(
            "Watch Folder Detected Media",
            &format!(
                "Queued {n} new file(s) from {} for automatic processing.",
                dir.display()
            ),
        );
        if !self.is_running() {
            self.start_batch_queue();
        }
        true
    }

    pub(super) fn on_watch_queue_item_completed(&mut self, media_path: &Path) {
        if !self.settings.watch_config.enabled {
            return;
        }
        let watch_dir = self.effective_watch_folder();
        let in_watch_dir = match (
            std::fs::canonicalize(media_path),
            std::fs::canonicalize(&watch_dir),
        ) {
            (Ok(media), Ok(watch)) => media.starts_with(watch),
            _ => media_path.starts_with(&watch_dir),
        };
        if in_watch_dir {
            self.watch_history.mark_processed(media_path);
            let _ = self.watch_history.save();
            if self.settings.watch_config.move_processed {
                let _ = move_to_processed(media_path, &watch_dir);
            }
        }
    }

    // ─── Auto-Updater (GitHub Releases & Custom CDN Manifest) ────────────────

    pub fn start_check_for_updates(&mut self) {
        if self.update_checking || self.update_downloading {
            return;
        }
        self.update_auto_check_started = true;
        let manifest = self.update_manifest_input.text.trim().to_string();
        if self.settings.update_manifest_url != manifest {
            self.settings.update_manifest_url = manifest.clone();
            self.settings_dirty = true;
        }
        self.dismissed_live_alerts.remove("update");
        self.update_downloaded_path = None;
        self.update_download_pct = 0.0;
        let repo = self.settings.update_github_repo.clone();
        let cur_ver = env!("CARGO_PKG_VERSION").to_string();

        self.update_checking = true;
        self.update_status = Some(format!("Checking GitHub Releases ({repo})..."));
        let (tx, rx) = mpsc::channel();
        self.update_rx = Some(rx);
        let waker = Arc::clone(&self.waker);

        std::thread::spawn(move || {
            let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                check_for_updates(&repo, Some(&manifest), &cur_ver)
                    .map_err(|e| format!("{e:#}"))
            }))
            .unwrap_or_else(|_| {
                Err("Update check failed unexpectedly. Check your network connection and try again.".to_string())
            });
            let _ = tx.send(BgMessage::UpdateCheckDone(res));
            if let Ok(g) = waker.lock() {
                if let Some(ref w) = *g {
                    w();
                }
            }
        });
    }

    pub fn start_download_update(&mut self) {
        if self.update_downloading {
            return;
        }
        let Some(rel) = self.update_available.clone() else {
            self.toast = Some("No update available to download yet.".into());
            return;
        };
        self.update_downloading = true;
        self.update_download_pct = 0.02;
        self.update_downloaded_path = None;
        self.update_status = Some(format!("Downloading {}...", rel.asset_name));
        self.dismissed_live_alerts.remove("update");
        let cancel = Arc::new(AtomicBool::new(false));
        self.update_cancel = Some(Arc::clone(&cancel));
        let (tx, rx) = mpsc::channel();
        self.update_rx = Some(rx);
        let waker = Arc::clone(&self.waker);

        std::thread::spawn(move || {
            let notify = || {
                if let Ok(g) = waker.lock() {
                    if let Some(ref w) = *g {
                        w();
                    }
                }
            };
            let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                download_update_asset(&rel, Some(cancel.as_ref()), |pct, got, total| {
                    let _ = tx.send(BgMessage::UpdateDownloadProgress { pct, got, total });
                    notify();
                })
                .map_err(|e| format!("{e:#}"))
            }))
            .unwrap_or_else(|_| {
                Err("Update download failed unexpectedly. Check your network connection and try again.".to_string())
            });
            let _ = tx.send(BgMessage::UpdateDownloadDone(res));
            notify();
        });
    }

    pub fn cancel_update_download(&mut self) {
        if !self.update_downloading {
            return;
        }
        if let Some(flag) = &self.update_cancel {
            flag.store(true, Ordering::Relaxed);
            self.update_status = Some("Cancelling update download...".to_string());
        }
    }
}
