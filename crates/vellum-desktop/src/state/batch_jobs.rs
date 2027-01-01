use super::{BgMessage, JobStatus, QueueItem, QueueItemStatus, State};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use vellum_core::edit::{burn_subtitles_and_logo_with_render_options, default_burn_mp4_path};
use vellum_core::subtitle::{BurnTrackMode, parse_any_subtitle, write_translated_srt_with_wrap};
use vellum_core::translate::{TranslateConfig, proofread_and_translate_segments};
use vellum_core::{PipelineRequest, ProgressEvent, run_pipeline};

impl State {
    pub fn enqueue_paths(&mut self, paths: &[PathBuf]) {
        let expanded = super::source_scan::expand_media_paths(paths);
        if expanded.is_empty() {
            if !paths.is_empty() {
                self.toast =
                    Some("No supported media files found in the selected files or folders.".into());
            }
            return;
        }
        let mut added = 0usize;
        for p in expanded {
            if self.queue.iter().any(|q| q.path == p) {
                continue;
            }
            let id = self.next_queue_id;
            self.next_queue_id += 1;
            self.queue.push(QueueItem {
                id,
                path: p,
                series: self.series,
                status: QueueItemStatus::Pending,
            });
            added += 1;
        }
        if added > 0 {
            self.toast = Some(format!("Added {added} episode(s) to Batch Queue."));
        } else {
            self.toast = Some("Those media files are already in the Batch Queue.".into());
        }
    }

    pub fn enqueue_current_file(&mut self) {
        let raw = self.input_path.text.trim();
        if raw.is_empty() {
            self.toast = Some("Load a media file first to add to the Batch Queue.".to_string());
            return;
        }
        let p = PathBuf::from(raw);
        if !p.exists() {
            self.toast = Some(format!("File not found: {}", p.display()));
            return;
        }
        self.enqueue_paths(&[p]);
    }

    pub fn remove_queue_item(&mut self, id: u64) {
        if self.queue_running {
            return;
        }
        self.queue.retain(|q| q.id != id);
    }

    pub fn clear_finished_queue(&mut self) {
        self.queue
            .retain(|q| !matches!(q.status, QueueItemStatus::Done { .. }));
    }

    pub fn handle_dropped_files(&mut self, paths: &[PathBuf]) {
        self.drop_hover = false;
        if paths.is_empty() {
            return;
        }
        if self.page == super::NavPage::BatchQueue {
            self.enqueue_paths(paths);
            return;
        }
        use super::WorkspaceAction;
        if self.launcher_page().is_none()
            && let [first] = paths
            && first.is_file()
        {
            let ext = first
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "svg") {
                self.request_workspace_action(WorkspaceAction::OpenLogo(first.clone()));
                return;
            }
        }

        let from_folder = paths.iter().any(|path| path.is_dir());
        let expanded = super::source_scan::expand_source_paths(paths);
        if expanded.is_empty() {
            let message = if from_folder {
                "No supported media or subtitle files found in the selected folder(s)."
            } else {
                "No supported media or subtitle files found."
            };
            if self.launcher_page().is_some() {
                self.project_open_failed(message.into());
            } else {
                self.toast = Some(message.into());
            }
            return;
        }

        let mut media = Vec::new();
        let mut subtitles = Vec::new();
        for path in expanded {
            if super::types::is_subtitle_file(&path) {
                subtitles.push(path);
            } else {
                media.push(path);
            }
        }

        if media.len() == 1 {
            let path = media.remove(0);
            let action = if from_folder || !subtitles.is_empty() {
                let subtitle = super::source_scan::matching_subtitle(&path, &subtitles).cloned();
                WorkspaceAction::OpenScannedMedia {
                    media: path,
                    subtitle,
                }
            } else {
                WorkspaceAction::OpenMedia(path)
            };
            self.request_workspace_action(action);
            return;
        }
        if media.len() > 1 {
            self.request_workspace_action(WorkspaceAction::QueueFiles(media));
            return;
        }
        let active = Path::new(self.input_path.text.trim());
        let subtitle = if from_folder
            && subtitles.len() > 1
            && self.launcher_page().is_none()
            && active.is_file()
            && !super::types::is_subtitle_file(active)
        {
            let matched = super::source_scan::matching_subtitle(active, &subtitles);
            if matched.is_none() {
                self.toast = Some(
                    "No single match for the current media. Open the subtitle file you want."
                        .into(),
                );
            }
            matched
        } else {
            subtitles.first()
        };
        if let Some(path) = subtitle {
            self.request_workspace_action(WorkspaceAction::OpenSubtitles(path.clone()));
        }
    }

    pub(super) fn load_existing_srt(&mut self, path: &Path) -> bool {
        if self.input_path.text.trim().is_empty()
            || super::types::is_subtitle_file(Path::new(self.input_path.text.trim()))
        {
            return self.open_media_workspace(path, false);
        }
        match parse_any_subtitle(path) {
            Ok(segs) => {
                let count = segs.len();
                let music = segs.iter().filter(|s| s.is_music).count();
                self.push_undo("Open Subtitles");
                self.segments = segs;
                self.mark_project_unsaved();
                self.saved_files = vec![path.to_path_buf()];
                self.status = JobStatus::Done {
                    summary: format!(
                        "Opened {} ({count} cues · {music} ♪ music)",
                        path.file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("subtitles")
                    ),
                };
                if let Some(first) = self.segments.first().map(|s| s.index) {
                    self.select_cue(first);
                } else {
                    self.selected_index = None;
                    self.cue_editor.replace_text("");
                    self.translation_editor.replace_text("");
                    self.actor_editor.replace_text("");
                }
                self.toast = Some(format!(
                    "Loaded {count} subtitle cues (.srt/.vtt/.ass) for editing."
                ));
                true
            }
            Err(e) => {
                self.status = JobStatus::Error(format!("Could not open subtitles: {e}"));
                false
            }
        }
    }

    pub fn start_batch_queue(&mut self) {
        if self.is_running() {
            return;
        }
        self.sync_text_settings();
        if self.queue.iter().any(|q| {
            matches!(
                q.status,
                QueueItemStatus::Pending | QueueItemStatus::Failed(_)
            )
        }) && !self.check_transcription_setup()
        {
            return;
        }
        let pending_jobs: Vec<(u64, PipelineRequest, TranslateConfig)> = self
            .queue
            .iter()
            .filter(|q| {
                matches!(
                    q.status,
                    QueueItemStatus::Pending | QueueItemStatus::Failed(_)
                )
            })
            .map(|q| {
                (
                    q.id,
                    self.build_pipeline_request(q.path.clone(), q.series),
                    self.build_translate_config(q.series),
                )
            })
            .collect();

        if pending_jobs.is_empty() {
            self.toast = Some(
                "Queue has no pending episodes. Drop videos or click + Add Episodes.".to_string(),
            );
            return;
        }

        let batch_auto_split = self.settings.batch_auto_split;
        let max_words_cue = self.settings.max_words_per_cue;
        let auto_tr = self.settings.batch_ai_translate || self.settings.auto_translate_after;
        let batch_burn = self.settings.batch_burn_mp4;
        let watch_auto_scout = self.settings.watch_config.auto_entity_scout;
        let watch_auto_qc = self.settings.watch_config.auto_qc_fix;
        let bilingual = self.settings.bilingual_export;
        let wrap = self.settings.max_wrap_chars;
        let style = self.settings.ass_style.clone();
        let logo = self.settings.logo.clone();
        let logo_aspect = self.logo_aspect;
        let encoder = self.settings.video_encoder;
        let quality = self.settings.render_quality;
        let extra_render = self.current_render_extra_options(None);
        let threads = self.settings.threads;
        let burn_track = if auto_tr {
            if bilingual {
                BurnTrackMode::Bilingual
            } else {
                BurnTrackMode::TranslatedOnly
            }
        } else {
            self.settings.burn_track_mode
        };

        let mut chain_steps = vec!["Transcribe"];
        if batch_auto_split && max_words_cue >= 4 {
            chain_steps.push("Auto-Split");
        }
        if auto_tr {
            chain_steps.push("AI Fix+Translate");
        }
        if batch_burn {
            chain_steps.push("Burn MP4");
        }
        let chain_desc = chain_steps.join(" → ");

        self.queue_running = true;
        self.queue_paused
            .store(false, std::sync::atomic::Ordering::Relaxed);
        self.queue_skip_current
            .store(false, std::sync::atomic::Ordering::Relaxed);
        self.queue_cancel
            .store(false, std::sync::atomic::Ordering::Relaxed);
        let queue_paused = Arc::clone(&self.queue_paused);
        let queue_skip = Arc::clone(&self.queue_skip_current);
        let queue_cancel = Arc::clone(&self.queue_cancel);
        self.status = JobStatus::Running {
            stage: format!("Batch Queue · 0/{} episodes", pending_jobs.len()),
            progress: 0.02,
            detail: format!("Overnight Pipeline: {chain_desc}"),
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

            let mut completed = 0usize;
            let mut failed = 0usize;

            for (id, mut req, tr_cfg) in pending_jobs {
                if queue_cancel.load(std::sync::atomic::Ordering::Relaxed) {
                    break;
                }
                while queue_paused.load(std::sync::atomic::Ordering::Relaxed)
                    && !queue_cancel.load(std::sync::atomic::Ordering::Relaxed)
                {
                    std::thread::sleep(std::time::Duration::from_millis(250));
                }
                if queue_cancel.load(std::sync::atomic::Ordering::Relaxed) {
                    break;
                }
                if queue_skip.swap(false, std::sync::atomic::Ordering::Relaxed) {
                    failed += 1;
                    let _ = tx.send(BgMessage::QueueItemFailed {
                        id,
                        error: "Skipped by user".to_string(),
                    });
                    notify();
                    continue;
                }
                if !batch_auto_split {
                    req.max_words_per_cue = 0;
                } else if max_words_cue >= 4 {
                    req.max_words_per_cue = max_words_cue;
                }

                let _ = tx.send(BgMessage::QueueItemStart { id });
                notify();

                let output_dir = match super::export_folder::create_dir(&req.input, "batch") {
                    Ok(directory) => directory,
                    Err(error) => {
                        failed += 1;
                        let _ = tx.send(BgMessage::QueueItemFailed {
                            id,
                            error: format!("Cannot create an output folder: {error}"),
                        });
                        notify();
                        continue;
                    }
                };
                let output_base = super::export_folder::base_in(output_dir.path(), &req.input);
                req.output_base = Some(output_base.clone());
                let separate = req.vocal_mode == vellum_core::VocalIsolationMode::FullVocals;
                let res = run_pipeline(&req, |ev| {
                    match &ev {
                        ProgressEvent::VocalSeparation { done, total, .. } => {
                            let p = 0.05 + (*done as f32 / (*total).max(1) as f32) * 0.35;
                            let _ = tx.send(BgMessage::QueueItemProgress {
                                id,
                                progress: p,
                                stage: format!("Vocals {done}/{total}"),
                            });
                        }
                        ProgressEvent::Transcribing { done, total, .. } => {
                            let base = if separate { 0.42 } else { 0.08 };
                            let cap = if auto_tr || batch_burn { 0.72 } else { 0.96 };
                            let p = base + (*done as f32 / (*total).max(1) as f32) * (cap - base);
                            let _ = tx.send(BgMessage::QueueItemProgress {
                                id,
                                progress: p,
                                stage: format!("Whisper {done}/{total}"),
                            });
                        }
                        _ => {}
                    }
                    notify();
                });

                match res {
                    Ok(mut done) => {
                        // Overnight Auto-Scout: discover new characters/places & save to Living Series Memory
                        if watch_auto_scout && !done.segments.is_empty() {
                            let mut mem = vellum_core::series_memory::SeriesMemory::load_for_series(
                                tr_cfg.series.cli_slug(),
                            );
                            mem.apply_asr_alias_fixes(&mut done.segments);
                            let lines: Vec<&str> =
                                done.segments.iter().map(|s| s.text.as_str()).collect();
                            let bible = tr_cfg.series.llm_context_bible(tr_cfg.target.code());
                            let cands = vellum_core::series_memory::scout_episode_candidates(
                                &lines,
                                "",
                                tr_cfg.series,
                                &bible,
                                &tr_cfg.custom_glossary,
                                &mem,
                            );
                            if !cands.is_empty() && auto_tr {
                                let _ = tx.send(BgMessage::QueueItemProgress {
                                    id,
                                    progress: 0.73,
                                    stage: format!("Scout {} new name(s)", cands.len()),
                                });
                                notify();
                                if let Ok(learned) =
                                    vellum_core::translate::resolve_entities_with_ai(
                                        &cands,
                                        &tr_cfg,
                                        "",
                                        Some(queue_cancel.as_ref()),
                                        |_| {},
                                    )
                                {
                                    for ent in learned {
                                        mem.upsert_entity(ent);
                                    }
                                    let _ = mem.save();
                                    mem.apply_asr_alias_fixes(&mut done.segments);
                                }
                            }
                        }

                        if auto_tr && !done.segments.is_empty() {
                            let _ = tx.send(BgMessage::QueueItemProgress {
                                id,
                                progress: 0.76,
                                stage: format!("AI Fix+Translate ({})", tr_cfg.target.code()),
                            });
                            notify();
                            let tx_ai = tx.clone();
                            let ai_res = proofread_and_translate_segments(
                                &done.segments,
                                &tr_cfg,
                                None,
                                |done_c, tot_c, _triples| {
                                    let p = 0.76
                                        + (done_c as f32 / tot_c.max(1) as f32)
                                            * if batch_burn { 0.12 } else { 0.20 };
                                    let _ = tx_ai.send(BgMessage::QueueItemProgress {
                                        id,
                                        progress: p,
                                        stage: format!(
                                            "AI {done_c}/{tot_c} ({})",
                                            tr_cfg.target.code()
                                        ),
                                    });
                                    notify();
                                },
                                |_| {},
                            );
                            if let Ok(triples) = ai_res {
                                for (idx, fixed_orig, tr) in triples {
                                    if let Some(s) =
                                        done.segments.iter_mut().find(|x| x.index == idx)
                                    {
                                        if !fixed_orig.trim().is_empty() {
                                            s.text = fixed_orig;
                                        }
                                        s.translation = Some(tr);
                                    }
                                }
                                if watch_auto_qc {
                                    let _ =
                                        vellum_core::edit::fix_netflix_errors(&mut done.segments);
                                }
                                if let Ok(p) = write_translated_srt_with_wrap(
                                    &done.segments,
                                    &output_base,
                                    tr_cfg.target.code(),
                                    bilingual,
                                    wrap,
                                ) {
                                    done.saved_files.push(p);
                                }
                            }
                        }

                        if batch_burn && !done.segments.is_empty() {
                            let _ = tx.send(BgMessage::QueueItemProgress {
                                id,
                                progress: 0.89,
                                stage: format!("Burn MP4 ({})", encoder.label()),
                            });
                            notify();
                            let tx_b = tx.clone();
                            let out_mp4 = {
                                let base = default_burn_mp4_path(&output_base, burn_track);
                                let tag = extra_render.platform.file_tag();
                                if tag.is_empty() {
                                    base
                                } else {
                                    let stem = base
                                        .file_stem()
                                        .and_then(|s| s.to_str())
                                        .unwrap_or("episode");
                                    base.with_file_name(format!("{stem}{tag}.mp4"))
                                }
                            };
                            match burn_subtitles_and_logo_with_render_options(
                                &req.input,
                                &out_mp4,
                                &done.segments,
                                burn_track,
                                None,
                                true,
                                wrap,
                                &style,
                                &logo,
                                logo_aspect,
                                &[],
                                encoder,
                                quality,
                                &extra_render,
                                threads,
                                Some(queue_cancel.as_ref()),
                                |bp| {
                                    let p = 0.89 + bp.percent.clamp(0.0, 1.0) * 0.10;
                                    let _ = tx_b.send(BgMessage::QueueItemProgress {
                                        id,
                                        progress: p,
                                        stage: format!(
                                            "Burn {:.0}% ({})",
                                            bp.percent * 100.0,
                                            encoder.label()
                                        ),
                                    });
                                    notify();
                                },
                            ) {
                                Ok(mp4) => done.saved_files.push(mp4),
                                Err(error) => {
                                    failed += 1;
                                    let _ = tx.send(BgMessage::QueueItemFailed {
                                        id,
                                        error: format!("Video export failed: {error:#}"),
                                    });
                                    notify();
                                    continue;
                                }
                            }
                        }

                        let _ = output_dir.keep();
                        completed += 1;
                        let _ = tx.send(BgMessage::QueueItemDone {
                            id,
                            cues: done.segments.len(),
                            music: done.music_segments,
                            saved: done.saved_files,
                        });
                    }
                    Err(e) => {
                        failed += 1;
                        let _ = tx.send(BgMessage::QueueItemFailed {
                            id,
                            error: format!("{e:#}"),
                        });
                    }
                }
                notify();
            }

            let _ = tx.send(BgMessage::QueueFinished { completed, failed });
            notify();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::NavPage;

    #[test]
    fn enqueue_expands_folders_and_skips_sidecars_and_output_folders() {
        let directory = tempfile::tempdir().unwrap();
        let season = directory.path().join("Show").join("Season 1");
        std::fs::create_dir_all(&season).unwrap();
        let episode_one = season.join("Episode 01.mp4");
        let episode_two = season.join("Episode 02.mkv");
        let sidecar = season.join("Episode 01.srt");
        let output = season.join("Episode 01-batch-AbCdEf");
        std::fs::create_dir_all(&output).unwrap();
        let rendered = output.join("Episode 01.mp4");
        for path in [&episode_one, &episode_two, &sidecar, &rendered] {
            std::fs::write(path, []).unwrap();
        }

        let mut state = State::new();
        state.enqueue_paths(std::slice::from_ref(&directory.path().to_path_buf()));
        assert_eq!(state.queue.len(), 2);
        assert!(state.queue.iter().all(|item| item.path != sidecar));
        assert!(state.queue.iter().all(|item| item.path != rendered));
        assert!(state.queue.iter().any(|item| item.path == episode_one));
        assert!(state.queue.iter().any(|item| item.path == episode_two));

        state.enqueue_paths(std::slice::from_ref(&sidecar));
        assert_eq!(state.queue.len(), 2);
        assert!(
            state
                .toast
                .as_deref()
                .is_some_and(|toast| toast.contains("No supported media"))
        );
    }

    #[test]
    fn dropped_folder_opens_single_episode_and_queues_multiple_episodes() {
        let directory = tempfile::tempdir().unwrap();
        let single = directory.path().join("single");
        std::fs::create_dir_all(&single).unwrap();
        let media = single.join("Episode 01.mp4");
        let sidecar = single.join("Episode 01.srt");
        std::fs::write(&media, []).unwrap();
        std::fs::write(&sidecar, "existing sidecar").unwrap();

        let mut state = State::new();
        state.handle_dropped_files(std::slice::from_ref(&single));
        assert_eq!(state.page, NavPage::Studio);
        assert_eq!(state.local_media_choice.as_deref(), Some(media.as_path()));
        assert!(state.queue.is_empty());
        assert_eq!(
            std::fs::read_to_string(&sidecar).unwrap(),
            "existing sidecar"
        );

        let multiple = directory.path().join("multiple");
        std::fs::create_dir_all(&multiple).unwrap();
        for name in ["Episode 01.mp4", "Episode 02.mp4"] {
            std::fs::write(multiple.join(name), []).unwrap();
        }
        let mut state = State::new();
        state.handle_dropped_files(&[multiple]);
        assert_eq!(state.page, NavPage::BatchQueue);
        assert_eq!(state.queue.len(), 2);

        state.handle_dropped_files(&[single]);
        assert_eq!(state.page, NavPage::BatchQueue);
        assert_eq!(state.queue.len(), 3);
        assert!(state.local_media_choice.is_none());
    }
}
