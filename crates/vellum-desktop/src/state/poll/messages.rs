use super::super::{BgMessage, JobStatus, NavPage, NotifLevel, QueueItemStatus, State};
use vellum_core::edit::append_subtitle_file;
use vellum_core::subtitle::{BurnTrackMode, parse_any_subtitle};
use vellum_core::translate::ProofreadScope;
use vellum_core::{ProgressEvent, format_eta};

/// Handles a single background channel message and returns `true` when the active
/// job channel has completed and should be cleared.
pub(super) fn handle_bg_message(s: &mut State, msg: BgMessage) -> bool {
    let mut finished_channel = false;
    match msg {
        BgMessage::PickedMedia(paths) => {
            s.handle_dropped_files(&paths);
            finished_channel = true;
        }
        BgMessage::PickedVideoAttachment {
            subtitle_source,
            video,
        } => {
            if let Some(video) = video {
                s.attach_video(&subtitle_source, &video);
            }
            finished_channel = true;
        }
        BgMessage::PickedSavedProject(path) => {
            if let Some(path) = path {
                s.open_saved_project_for_source(path);
            }
            finished_channel = true;
        }
        BgMessage::PickedReplacementMedia { old, replacement } => {
            if let Some(replacement) = replacement {
                s.request_workspace_action(super::super::WorkspaceAction::Relink {
                    old,
                    replacement,
                });
            }
            finished_channel = true;
        }
        BgMessage::PickedSrt(Some(path)) => {
            s.request_workspace_action(super::super::WorkspaceAction::OpenSubtitles(path));
            finished_channel = true;
        }
        BgMessage::PickedSrt(None) => {
            finished_channel = true;
        }
        BgMessage::PickedAppendSub(Some(path)) => {
            s.push_undo("Append Subtitles");
            match append_subtitle_file(&mut s.segments, &path, true) {
                Ok(n) => {
                    s.dirty = true;
                    s.toast = Some(format!(
                        "Appended {n} cues from {}",
                        path.file_name().and_then(|x| x.to_str()).unwrap_or("file")
                    ));
                }
                Err(e) => {
                    s.undo_stack.pop();
                    s.toast = Some(format!("Append failed: {e}"));
                }
            }
            finished_channel = true;
        }
        BgMessage::PickedAppendSub(None) => {
            finished_channel = true;
        }
        BgMessage::PickedBurnSub(Some(path)) => {
            s.settings.burn_external_sub_path = path.to_string_lossy().into_owned();
            s.settings.burn_track_mode = BurnTrackMode::ExternalFile;
            s.settings_dirty = true;
            s.toast = Some(format!(
                "Selected burn subtitle: {}",
                path.file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("subtitle")
            ));
            finished_channel = true;
        }
        BgMessage::PickedBurnSub(None) => {
            finished_channel = true;
        }
        BgMessage::PickedCompareSub(Some(path)) => {
            match parse_any_subtitle(&path) {
                Ok(segs) => {
                    let n = segs.len();
                    let fname = path
                        .file_name()
                        .and_then(|f| f.to_str())
                        .unwrap_or("compare.srt")
                        .to_string();
                    s.compare_label = fname.clone();
                    s.compare_segments = segs;
                    s.toast = Some(format!("Loaded {n} cues from {fname} for Compare & Merge."));
                }
                Err(e) => {
                    s.toast = Some(format!("Could not parse compare subtitle: {e}"));
                }
            }
            finished_channel = true;
        }
        BgMessage::PickedCompareSub(None) => {
            finished_channel = true;
        }
        BgMessage::PickedLogo(Some(path)) => {
            s.load_logo_from_path(&path);
            finished_channel = true;
        }
        BgMessage::PickedLogo(None) => {
            finished_channel = true;
        }
        BgMessage::PickedExtraLogo(idx, Some(path)) => {
            s.finish_pick_extra_logo(idx, &path);
            finished_channel = true;
        }
        BgMessage::PickedExtraLogo(_, None) => {
            finished_channel = true;
        }
        BgMessage::PickedIntroClip(Some(path)) => {
            s.settings.intro_clip_path = path.to_string_lossy().into_owned();
            s.settings_dirty = true;
            s.toast = Some("Selected channel intro clip.".into());
            finished_channel = true;
        }
        BgMessage::PickedIntroClip(None) => {
            finished_channel = true;
        }
        BgMessage::PickedOutroClip(Some(path)) => {
            s.settings.outro_clip_path = path.to_string_lossy().into_owned();
            s.settings_dirty = true;
            s.toast = Some("Selected channel outro clip.".into());
            finished_channel = true;
        }
        BgMessage::PickedOutroClip(None) => {
            finished_channel = true;
        }
        BgMessage::PickedAssExport(Some(path)) => {
            s.finish_ass_template_export(&path);
            finished_channel = true;
        }
        BgMessage::PickedAssExport(None) => {
            finished_channel = true;
        }
        BgMessage::PickedAssImport(Some(path)) => {
            s.finish_ass_template_import(&path);
            finished_channel = true;
        }
        BgMessage::PickedAssImport(None) => {
            finished_channel = true;
        }
        BgMessage::PickedBibleExport(Some(path)) => {
            s.finish_bible_export(&path);
            finished_channel = true;
        }
        BgMessage::PickedBibleExport(None) => {
            finished_channel = true;
        }
        BgMessage::PickedBibleImport(Some(path)) => {
            s.finish_bible_import(&path);
            finished_channel = true;
        }
        BgMessage::PickedBibleImport(None) => {
            finished_channel = true;
        }
        BgMessage::PickedProfileExport(Some(path)) => {
            s.finish_profile_export(&path);
            finished_channel = true;
        }
        BgMessage::PickedProfileExport(None) => {
            finished_channel = true;
        }
        BgMessage::PickedProfileImport(Some(path)) => {
            s.finish_profile_import(&path);
            finished_channel = true;
        }
        BgMessage::PickedProfileImport(None) => {
            finished_channel = true;
        }
        BgMessage::EntityScoutDone(entities) => {
            s.scout_running = false;
            s.ai_running = false;
            s.ai_cancel = None;
            let n = entities.len();
            let review_n = entities.iter().filter(|e| e.needs_review).count();
            s.scouted_entities = entities;
            let msg = if review_n > 0 {
                format!(
                    "AI Entity Scout resolved {n} item(s) ({review_n} flagged 'Verify?') — review & approve in Glossaries!"
                )
            } else {
                format!(
                    "AI Entity Scout resolved {n} verified character/place/ASR item(s) — review & approve in Glossaries!"
                )
            };
            s.status = JobStatus::Done {
                summary: msg.clone(),
            };
            s.toast = Some(msg.clone());
            s.push_notification(
                "AI Entity Scout Complete",
                msg,
                NotifLevel::Info,
                NavPage::Glossaries,
            );
            finished_channel = true;
        }
        BgMessage::EntityScoutFailed(err) => {
            s.scout_running = false;
            s.ai_running = false;
            s.ai_cancel = None;
            s.status = JobStatus::Error(format!("AI Entity Scout failed: {err}"));
            s.toast = Some(format!("AI Entity Scout failed: {err}"));
            finished_channel = true;
        }
        BgMessage::CastFetchDone(ctx) => {
            s.cast_fetch_running = false;
            s.cast_fetch_cancel = None;
            let n_chars = ctx.character_names.len();
            let src = ctx.sources.join(" + ");
            s.synopsis_input.replace_text(ctx.formatted_hint);
            let _ = s.run_local_entity_scout();
            s.toast = Some(format!(
                "Loaded '{}' ({n_chars} official character names from {src}) ✓",
                ctx.title
            ));
            finished_channel = true;
        }
        BgMessage::CastFetchFailed(err) => {
            s.cast_fetch_running = false;
            s.cast_fetch_cancel = None;
            s.toast = Some(format!("Cast lookup failed: {err}"));
            finished_channel = true;
        }
        BgMessage::WaveformReady {
            path,
            peaks,
            duration_s,
            video_size,
        } => {
            if s.player_path.as_deref() == Some(path.as_path()) {
                s.waveform_peaks = peaks;
                s.video_size = video_size;
                if duration_s > s.player_duration_s {
                    s.player_duration_s = duration_s;
                }
                if !s.waveform_auto_zoomed && s.effective_duration_s() > 22.0 {
                    s.set_waveform_span_s(15.0);
                }
            }
        }
        BgMessage::ShotChangesReady { path, shots_ms } => {
            if s.player_path.as_deref() == Some(path.as_path()) {
                let count = shots_ms.len();
                s.shot_changes_ms = shots_ms;
                s.status = JobStatus::Done {
                    summary: format!("Detected {count} video shot changes on timeline"),
                };
                s.toast = Some(format!("Detected {count} shot cuts — click Snap to Shots!"));
            }
            finished_channel = true;
        }
        BgMessage::ShotChangesFailed(err) => {
            s.status = JobStatus::Error(format!("Shot detection failed: {err}"));
            finished_channel = true;
        }
        BgMessage::ExtractedSubs(segs) => {
            let count = segs.len();
            s.push_undo("Extract Embedded Subs");
            s.segments = segs;
            s.mark_project_unsaved();
            if let Some(first) = s.segments.first().map(|x| x.index) {
                s.select_cue(first);
            }
            s.toast = Some(format!("Extracted {count} embedded cues from video!"));
            finished_channel = true;
        }
        BgMessage::ExtractedSubsFailed(err) => {
            s.toast = Some(err);
            finished_channel = true;
        }
        BgMessage::BurnProgress(prog) => {
            let pct_i = (prog.percent * 100.0).round() as i32;
            let mb = prog.size_kb as f64 / 1024.0;
            let detail = if prog.total_s > 0.1 {
                format!(
                    "{:.1}s / {:.1}s · {} · {:.0} fps · {:.1} MB · ETA {}",
                    prog.out_time_s,
                    prog.total_s,
                    prog.speed,
                    prog.fps,
                    mb,
                    format_eta(prog.eta_s)
                )
            } else {
                format!(
                    "{:.1}s encoded · {} · {:.1} MB",
                    prog.out_time_s, prog.speed, mb
                )
            };
            s.status = JobStatus::Running {
                stage: format!("Rendering MP4 · {pct_i}%"),
                progress: prog.percent,
                detail,
            };
            s.burn_progress = Some(prog);
        }
        BgMessage::BurnDone(out) => {
            s.burn_running = false;
            s.burn_cancel = None;
            s.burn_progress = None;
            s.last_rendered_video = Some(out.clone());
            s.status = JobStatus::Done {
                summary: format!(
                    "Rendered {}",
                    out.file_name().and_then(|n| n.to_str()).unwrap_or("video")
                ),
            };
            if !s.saved_files.iter().any(|p| p == &out) {
                s.saved_files.push(out.clone());
            }
            s.toast = Some(format!("Saved {}", out.display()));
            let sidecars = vellum_core::edit::player_autoload_subtitles(&out);
            if let Some(first) = sidecars.first() {
                let name = first
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("a subtitle file");
                let extra = sidecars.len().saturating_sub(1);
                let more = if extra > 0 {
                    format!(" (+{extra} more)")
                } else {
                    String::new()
                };
                s.push_notification(
                    "Players may show a second subtitle",
                    format!(
                        "VLC and mpv load {name}{more} next to this video on top of the burned subtitles. Burned video is clean; rename the video, or move/delete that file."
                    ),
                    NotifLevel::Warning,
                    NavPage::ExportBurn,
                );
            }
            s.load_completed_video_preview(&out);
            s.mark_project_unsaved();
            s.refresh_recent_projects();
            let was_full_auto = s.full_auto_stage.take().is_some();
            let fname = out
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("video")
                .to_string();
            s.notify_desktop(
                if was_full_auto {
                    "Full Auto Episode Complete ✓"
                } else {
                    "Video Render Complete ✓"
                },
                &fname,
            );
            s.push_notification(
                if was_full_auto {
                    "Full Auto Complete ✓"
                } else {
                    "Video Render Complete ✓"
                },
                format!("Saved {fname}"),
                NotifLevel::Success,
                NavPage::ExportBurn,
            );
            if s.settings.post_render_open_folder {
                s.open_path_in_file_manager(&out);
            }
            finished_channel = true;
        }
        BgMessage::BurnFailed(err) => {
            s.burn_running = false;
            s.burn_cancel = None;
            s.burn_progress = None;
            s.full_auto_stage = None;
            if err.to_ascii_lowercase().contains("cancelled") {
                s.status = JobStatus::Idle;
                s.toast = Some("Video export cancelled.".into());
                return true;
            }
            s.status = JobStatus::Error(format!("Video export failed: {err}"));
            s.push_notification(
                "Video Export Failed",
                err,
                NotifLevel::Error,
                NavPage::ExportBurn,
            );
            finished_channel = true;
        }
        BgMessage::DownloadProgress(prog) => {
            let pct_i = (prog.percent * 100.0).round() as i32;
            let detail = if prog.total_bytes > 0 {
                format!(
                    "{:.1} / {:.1} MB · {:.1} MB/s · ETA {}",
                    prog.downloaded_bytes as f64 / (1024.0 * 1024.0),
                    prog.total_bytes as f64 / (1024.0 * 1024.0),
                    prog.speed_mbps,
                    format_eta(prog.eta_s)
                )
            } else if prog.downloaded_bytes > 0 {
                format!(
                    "{:.1} MB · {:.1} MB/s · {}",
                    prog.downloaded_bytes as f64 / (1024.0 * 1024.0),
                    prog.speed_mbps,
                    prog.status_text
                )
            } else {
                prog.status_text.clone()
            };
            s.status = JobStatus::Running {
                stage: format!("Downloading {} · {pct_i}%", prog.label),
                progress: prog.percent,
                detail,
            };
            s.download_current = Some(prog.id);
            s.download_progress = Some(prog);
        }
        BgMessage::DownloadDone { label } => {
            s.download_running = false;
            s.download_current = None;
            s.download_cancel = None;
            s.download_progress = None;
            s.refresh_dependency_health();
            s.status = JobStatus::Done {
                summary: format!("Installed & Working ✓ — {label}"),
            };
            s.toast = Some(format!("Ready & Working ✓ — {label}"));
            s.push_notification(
                "Download Installed ✓",
                label,
                NotifLevel::Success,
                NavPage::Downloads,
            );
            finished_channel = true;
        }
        BgMessage::DownloadFailed { id, detail } => {
            s.download_running = false;
            s.download_current = None;
            s.download_cancel = None;
            s.download_progress = None;
            s.refresh_dependency_health();
            s.toast = None;
            s.push_notification(
                "Download failed",
                format!("{}: {detail}", id.title()),
                NotifLevel::Error,
                NavPage::Downloads,
            );
            s.status = JobStatus::DownloadError { id, detail };
            finished_channel = true;
        }
        BgMessage::DownloadCancelled => {
            s.download_running = false;
            s.download_current = None;
            s.download_cancel = None;
            s.download_progress = None;
            s.refresh_dependency_health();
            s.status = JobStatus::Idle;
            s.toast = Some("Download canceled.".into());
            finished_channel = true;
        }
        BgMessage::AudioImportFinished(result) => {
            s.finish_local_audio_import(result);
            finished_channel = true;
        }
        BgMessage::AudioExportProgress {
            processed_s,
            duration_s,
        } => {
            s.status = JobStatus::Running {
                stage: "Exporting transcription audio".into(),
                progress: if duration_s > 0.0 {
                    (processed_s / duration_s).clamp(0.0, 0.99) as f32
                } else {
                    0.0
                },
                detail: format!("Isolating and leveling vocals · {processed_s:.0}s processed"),
            };
        }
        BgMessage::AudioExportFinished { source, result } => {
            s.finish_transcription_audio_export(source, result);
            finished_channel = true;
        }
        BgMessage::UrlDownloadProgress(prog) => {
            s.status = JobStatus::Running {
                stage: format!(
                    "Downloading URL · {:.0}%",
                    prog.percent.clamp(0.0, 1.0) * 100.0
                ),
                progress: prog.percent,
                detail: prog.detail,
            };
        }
        BgMessage::UrlDownloadDone(path) => {
            s.url_downloading = false;
            if s.url_cancel
                .take()
                .is_some_and(|flag| flag.load(std::sync::atomic::Ordering::Relaxed))
            {
                s.status = JobStatus::Idle;
                s.toast = Some("Import cancelled. The finished download is in Downloads.".into());
                return true;
            }
            s.url_input.replace_text(String::new());
            s.status = JobStatus::Done {
                summary: format!("Downloaded {}", path.display()),
            };
            s.request_workspace_action(super::super::WorkspaceAction::OpenDownload(path));
            finished_channel = true;
        }
        BgMessage::UrlDownloadFailed(err) => {
            s.url_downloading = false;
            s.url_cancel = None;
            if err.contains("cancelled") {
                s.status = JobStatus::Idle;
                s.toast = Some("Import cancelled.".into());
            } else {
                s.url_import_error = Some(err.clone());
                s.status = JobStatus::Error(err.clone());
                s.toast = Some(err);
            }
            finished_channel = true;
        }
        BgMessage::VoiceGenderDone { updates, report } => {
            let count = updates.len();
            if count > 0 {
                s.push_undo("Auto-Detect ♂/♀ Voices");
                for (idx, actor) in updates {
                    if let Some(seg) = s.segments.iter_mut().find(|x| x.index == idx) {
                        seg.actor = Some(actor.clone());
                        if s.selected_index == Some(idx) {
                            s.actor_editor.replace_text(actor);
                        }
                    }
                }
                s.dirty = true;
                s.mark_project_unsaved();
            }
            let male_info = if report.tagged_male > 0 {
                format!("{} ♂ ({:.0}Hz)", report.tagged_male, report.avg_male_hz)
            } else {
                "0 ♂".to_string()
            };
            let female_info = if report.tagged_female > 0 {
                format!("{} ♀ ({:.0}Hz)", report.tagged_female, report.avg_female_hz)
            } else {
                "0 ♀".to_string()
            };
            let summary = format!(
                "Voice Pitch DSP: {male_info} · {female_info} · {} ♪ skipped ({} ambiguous)",
                report.skipped_music, report.ambiguous
            );
            s.status = JobStatus::Done {
                summary: summary.clone(),
            };
            s.toast = Some(summary);
            finished_channel = true;
        }
        BgMessage::VoiceGenderFailed(err) => {
            s.status = JobStatus::Error(err.clone());
            s.toast = Some(err);
            finished_channel = true;
        }
        BgMessage::DiarizationDone { updates, report } => {
            let count = updates.len();
            if count > 0 {
                s.push_undo("Speaker Diarization (Voice Embeddings)");
                for (idx, actor) in updates {
                    if let Some(seg) = s.segments.iter_mut().find(|x| x.index == idx) {
                        seg.actor = Some(actor.clone());
                        if s.selected_index == Some(idx) {
                            s.actor_editor.replace_text(actor);
                        }
                    }
                }
                s.dirty = true;
                s.mark_project_unsaved();
            }
            let cl_n = report.clusters.len();
            s.speaker_clusters_cache = report.clusters;
            let msg = format!(
                "Diarized {cl_n} speaker voice(s) across {count} cues — assign character names below!"
            );
            s.status = JobStatus::Done {
                summary: msg.clone(),
            };
            s.toast = Some(msg);
            finished_channel = true;
        }
        BgMessage::DiarizationFailed(err) => {
            s.status = JobStatus::Error(err.clone());
            s.toast = Some(err);
            finished_channel = true;
        }
        BgMessage::PickedWatchFolder(opt) => {
            if let Some(dir) = opt {
                s.finish_pick_watch_folder(&dir);
            }
            finished_channel = true;
        }
        BgMessage::UpdateCheckDone(_)
        | BgMessage::UpdateDownloadProgress { .. }
        | BgMessage::UpdateDownloadDone(_) => {}
        BgMessage::RescueProgress {
            done,
            total,
            detail,
        } => {
            let frac = (done as f32 / total.max(1) as f32).clamp(0.05, 0.96);
            s.status = JobStatus::Running {
                stage: format!("Rescue Transcribing {done}/{total}..."),
                progress: frac,
                detail,
            };
        }
        BgMessage::RescueDone {
            rescued,
            regions_count,
        } => {
            s.ai_cancel = None;
            let rescued = vellum_core::subtitle::split_segments_by_max_words(
                rescued,
                s.settings.max_words_per_cue,
            );
            let first_start = rescued.first().map(|c| c.start_ms);
            if !rescued.is_empty() {
                s.push_undo("Rescue Transcribe Missing Audio");
            }
            let added = vellum_core::transcribe::merge_rescued_segments(&mut s.segments, rescued);
            if added > 0 {
                s.dirty = true;
                s.waveform_selection = None;
                if let Some(st) = first_start {
                    if let Some(found) = s
                        .segments
                        .iter()
                        .min_by_key(|c| (c.start_ms - st).abs())
                        .map(|c| c.index)
                    {
                        s.select_cue(found);
                    }
                }
                s.mark_project_unsaved();
                let summary = format!(
                    "Rescued +{added} missed subtitle(s) from {regions_count} audio gap(s) · press Quick Fix to translate · Ctrl+Z to undo"
                );
                s.status = JobStatus::Done {
                    summary: summary.clone(),
                };
                s.toast = Some(summary);
            } else {
                if !s.undo_stack.is_empty()
                    && s.undo_stack
                        .last()
                        .is_some_and(|u| u.label == "Rescue Transcribe Missing Audio")
                {
                    s.undo_stack.pop();
                }
                let summary = format!(
                    "No speech found in {regions_count} scanned gap(s) (likely background music/SFX only)."
                );
                s.status = JobStatus::Done {
                    summary: summary.clone(),
                };
                s.toast = Some(summary);
            }
            finished_channel = true;
        }
        BgMessage::RescueFailed(err) => {
            s.ai_cancel = None;
            s.status = JobStatus::Error(err.clone());
            s.toast = Some(format!("Rescue transcribe failed: {err}"));
            finished_channel = true;
        }
        BgMessage::QueueItemStart { id } => {
            if let Some(item) = s.queue.iter_mut().find(|q| q.id == id) {
                item.status = QueueItemStatus::Running {
                    progress: 0.02,
                    stage: "Starting...".to_string(),
                };
            }
        }
        BgMessage::QueueItemProgress {
            id,
            progress,
            stage,
        } => {
            if let Some(item) = s.queue.iter_mut().find(|q| q.id == id) {
                item.status = QueueItemStatus::Running { progress, stage };
            }
        }
        BgMessage::QueueItemDone {
            id,
            cues,
            music,
            saved,
        } => {
            let done_media_path = s.queue.iter().find(|q| q.id == id).map(|q| q.path.clone());
            for path in &saved {
                if !s.saved_files.iter().any(|existing| existing == path) {
                    s.saved_files.push(path.clone());
                }
            }
            if let Some(item) = s.queue.iter_mut().find(|q| q.id == id) {
                item.status = QueueItemStatus::Done {
                    cues,
                    music,
                    outputs: saved,
                };
            }
            if let Some(mp) = done_media_path {
                s.on_watch_queue_item_completed(&mp);
            }
        }
        BgMessage::QueueItemFailed { id, error } => {
            if let Some(item) = s.queue.iter_mut().find(|q| q.id == id) {
                item.status = QueueItemStatus::Failed(error);
            }
        }
        BgMessage::QueueFinished { completed, failed } => {
            s.queue_running = false;
            let summary_str =
                format!("Batch Queue complete · {completed} succeeded, {failed} failed");
            s.batch_summary_note = Some(summary_str.clone());
            s.status = JobStatus::Done {
                summary: summary_str,
            };
            s.toast = Some(format!(
                "Batch Queue finished ({completed} episode(s) processed)."
            ));
            s.notify_desktop(
                "Batch Queue Complete ✓",
                &format!("{completed} episode(s) succeeded, {failed} failed"),
            );
            s.push_notification(
                "Batch Queue Finished",
                format!("{completed} succeeded · {failed} failed"),
                if failed > 0 {
                    NotifLevel::Warning
                } else {
                    NotifLevel::Success
                },
                NavPage::BatchQueue,
            );
            finished_channel = true;
        }
        BgMessage::TranslateBatch { done, total, pairs } => {
            for (idx, tr) in pairs {
                if let Some(seg) = s.segments.iter_mut().find(|x| x.index == idx) {
                    if vellum_core::glossary::is_quran_or_religious_recitation(&seg.text)
                        || vellum_core::glossary::is_quran_or_religious_recitation(&tr)
                    {
                        seg.is_music = false;
                    }
                    seg.translation = Some(tr.clone());
                    if s.selected_index == Some(idx) {
                        s.translation_editor.replace_text(tr);
                    }
                }
            }
            let frac = done as f32 / total.max(1) as f32;
            s.status = JobStatus::Running {
                stage: format!(
                    "Translating into {}...",
                    s.settings.target_lang.display_name()
                ),
                progress: frac.clamp(0.05, 0.99),
                detail: format!("{done}/{total} cues translated (auto-saved)"),
            };
            s.mark_project_unsaved();
        }
        BgMessage::TranslateFinished { lang, count, saved } => {
            s.ai_running = false;
            s.ai_cancel = None;
            let msg = format!(
                "Translated {count} cues into {} (episode context + glossary + ♪ preserved)",
                lang.display_name()
            );
            s.last_ai_summary = Some(msg.clone());
            s.status = JobStatus::Done { summary: msg };
            if let Some(p) = saved {
                s.toast = Some(format!("Saved {}", p.display()));
                if !s.saved_files.iter().any(|x| x == &p) {
                    s.saved_files.push(p);
                }
            }
            if let Some(sel) = s.selected_index {
                s.select_cue(sel);
            }
            s.mark_project_unsaved();
            s.refresh_tm_inspector();
            s.notify_desktop(
                "AI Fix & Translate Finished",
                &s.last_ai_summary.clone().unwrap_or_default(),
            );
            s.push_notification(
                "AI Translation Complete ✓",
                s.last_ai_summary.clone().unwrap_or_default(),
                NotifLevel::Success,
                NavPage::Studio,
            );
            finished_channel = true;
        }
        BgMessage::TranslateFailed(err) => {
            s.ai_running = false;
            s.ai_cancel = None;
            s.status = JobStatus::Error(err);
            finished_channel = true;
        }
        BgMessage::ProofreadOriginalBatch {
            done,
            total,
            pairs,
            two_stage,
        } => {
            for (idx, fixed) in pairs {
                if let Some(seg) = s.segments.iter_mut().find(|x| x.index == idx) {
                    if seg.text != fixed {
                        seg.text = fixed.clone();
                        s.dirty = true;
                    }
                    if s.selected_index == Some(idx) {
                        s.cue_editor.replace_text(fixed);
                    }
                }
            }
            let raw_frac = done as f32 / total.max(1) as f32;
            let prog = if two_stage {
                (raw_frac * 0.48).clamp(0.05, 0.49)
            } else {
                raw_frac.clamp(0.05, 0.99)
            };
            s.status = JobStatus::Running {
                stage: if two_stage {
                    format!(
                        "Stage 1/2 · AI Fixing Original ({})...",
                        s.source_lang_code()
                    )
                } else {
                    format!("AI Proofreading Original ({})...", s.source_lang_code())
                },
                progress: prog,
                detail: format!("{done}/{total} cues checked across episode"),
            };
        }
        BgMessage::ProofreadCombinedBatch {
            done,
            total,
            triples,
        } => {
            for (idx, fixed, tr) in triples {
                if let Some(seg) = s.segments.iter_mut().find(|x| x.index == idx) {
                    if !fixed.is_empty() && seg.text != fixed {
                        seg.text = fixed.clone();
                        s.dirty = true;
                        if s.selected_index == Some(idx) {
                            s.cue_editor.replace_text(fixed);
                        }
                    }
                    if vellum_core::glossary::is_quran_or_religious_recitation(&seg.text)
                        || vellum_core::glossary::is_quran_or_religious_recitation(&tr)
                    {
                        seg.is_music = false;
                    }
                    if !tr.is_empty() {
                        seg.translation = Some(tr.clone());
                        if s.selected_index == Some(idx) {
                            s.translation_editor.replace_text(tr);
                        }
                    }
                }
            }
            let frac = done as f32 / total.max(1) as f32;
            s.status = JobStatus::Running {
                stage: format!(
                    "AI Fix Original + Translate → {}...",
                    s.settings.target_lang.short_label()
                ),
                progress: frac.clamp(0.08, 0.99),
                detail: format!("{done}/{total} cues fixed & translated (auto-saved)"),
            };
            // Crash-safe incremental batch persistence so zero work is lost if interrupted
            s.mark_project_unsaved();
        }
        BgMessage::AiStreamStatus(msg) => {
            if let JobStatus::Running {
                ref mut progress,
                ref mut detail,
                ..
            } = s.status
            {
                if *progress < 0.85 {
                    *progress = (*progress + 0.015).min(0.85);
                }
                *detail = msg;
            }
        }
        BgMessage::ProofreadFinished {
            scope,
            original_changed,
            translated_count,
            saved,
        } => {
            s.ai_running = false;
            s.ai_cancel = None;
            let total_cues = s.segments.len();
            let summary = match scope {
                ProofreadScope::Original => format!(
                    "AI Proofread complete · corrected {original_changed}/{total_cues} source cues across project (Undo ready)"
                ),
                ProofreadScope::Translation => format!(
                    "AI Polish complete · improved {translated_count}/{total_cues} {} cues across episode (Undo ready)",
                    s.settings.target_lang.short_label()
                ),
                ProofreadScope::OriginalAndTranslate => format!(
                    "Full AI Pipeline complete · corrected {original_changed} source cues & translated {translated_count} {} cues",
                    s.settings.target_lang.short_label()
                ),
            };
            s.last_ai_summary = Some(summary.clone());
            s.status = JobStatus::Done {
                summary: summary.clone(),
            };
            if let Some(first) = saved.last() {
                s.toast = Some(format!("Saved {}", first.display()));
            } else {
                s.toast = Some(summary);
            }
            for p in saved {
                if !s.saved_files.iter().any(|x| x == &p) {
                    s.saved_files.push(p);
                }
            }
            if let Some(sel) = s.selected_index {
                s.select_cue(sel);
            }
            s.mark_project_unsaved();
            s.refresh_tm_inspector();
            s.notify_desktop(
                "AI Fix & Translate Finished",
                &s.last_ai_summary.clone().unwrap_or_default(),
            );
            s.push_notification(
                "AI Translation Complete ✓",
                s.last_ai_summary.clone().unwrap_or_default(),
                NotifLevel::Success,
                NavPage::Studio,
            );
            finished_channel = true;
        }
        BgMessage::ProofreadFailed(err) => {
            s.ai_running = false;
            s.ai_cancel = None;
            s.status = JobStatus::Error(err);
            finished_channel = true;
        }
        BgMessage::SingleCueAiDone {
            index,
            translation,
            model,
            prompt_tokens,
            completion_tokens,
        } => {
            s.ai_running = false;
            s.ai_cancel = None;
            s.cue_ai_running = false;
            s.cue_ai_target_idx = None;
            if let Some(pos) = s.segments.iter().position(|seg| seg.index == index) {
                s.push_undo(&format!("AI Fix Cue #{index:02}"));
                s.segments[pos].translation = Some(translation.clone());
                if s.selected_index == Some(index) {
                    s.translation_editor.replace_text(translation);
                }
                s.dirty = true;
                s.mark_project_unsaved();
            }
            let tot_tok = prompt_tokens + completion_tokens;
            let summary = if tot_tok > 0 {
                format!("Fixed Cue #{index:02} with {model} (~{tot_tok} tok · Ctrl+Z to undo)")
            } else {
                format!("Fixed Cue #{index:02} with {model} (Ctrl+Z to undo)")
            };
            s.status = JobStatus::Done {
                summary: summary.clone(),
            };
            s.toast = Some(summary);
            s.cue_ai_open = false;
            finished_channel = true;
        }
        BgMessage::SingleCueAiFailed(err) => {
            s.ai_running = false;
            s.ai_cancel = None;
            s.cue_ai_running = false;
            s.cue_ai_target_idx = None;
            s.toast = Some(format!("Single-Cue AI Fix failed: {err}"));
            s.status = JobStatus::Error(err);
            finished_channel = true;
        }
        BgMessage::MultiLangProgress {
            lang_idx,
            total_langs,
            lang_label,
            detail,
        } => {
            let frac = (lang_idx.saturating_sub(1) as f32 + 0.5) / total_langs.max(1) as f32;
            s.status = JobStatus::Running {
                stage: format!("Multi-Language ({lang_idx}/{total_langs} · {lang_label})"),
                progress: frac.clamp(0.05, 0.96),
                detail,
            };
        }
        BgMessage::MultiLangDone {
            languages_done,
            exported_files,
            mkv_path,
        } => {
            s.ai_running = false;
            s.multilang_running = false;
            s.ai_cancel = None;
            let mut saved_count = 0usize;
            for path in exported_files.iter().chain(mkv_path.iter()) {
                if !s.saved_files.iter().any(|existing| existing == path) {
                    s.saved_files.push(path.clone());
                }
                saved_count += 1;
            }
            let folder = mkv_path
                .as_ref()
                .or_else(|| exported_files.first())
                .and_then(|path| path.parent())
                .map(|path| format!(" · folder {}", path.display()))
                .unwrap_or_default();
            let mkv_note = mkv_path
                .as_ref()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .map(|n| format!(" + MKV ({n})"))
                .unwrap_or_default();
            let summary = format!(
                "Multi-Language complete: {languages_done} languages · {saved_count} output file(s){mkv_note}{folder}"
            );
            s.last_ai_summary = Some(summary.clone());
            s.status = JobStatus::Done {
                summary: summary.clone(),
            };
            s.toast = Some(summary.clone());
            s.notify_desktop("Multi-Language Export Complete", &summary);
            finished_channel = true;
        }
        BgMessage::MultiLangFailed(err) => {
            s.ai_running = false;
            s.multilang_running = false;
            s.ai_cancel = None;
            s.toast = Some(format!("Multi-Language export failed: {err}"));
            s.status = JobStatus::Error(err);
            finished_channel = true;
        }
        BgMessage::TranscriptionCancelled => {
            s.transcription_cancel = None;
            s.live_cue_count = 0;
            s.full_auto_stage = None;
            s.status = JobStatus::Idle;
            s.toast =
                Some("Transcription cancelled. Existing cues are available in Studio.".into());
            finished_channel = true;
        }
        BgMessage::TranscriptionTranslationFailed(error) => {
            s.push_notification(
                "Automatic translation failed",
                error,
                NotifLevel::Error,
                NavPage::Studio,
            );
        }
        BgMessage::Pipeline(ev) => match ev {
            ProgressEvent::Stage(stage) => {
                let prev_p = match s.status {
                    JobStatus::Running { progress, .. } => progress,
                    _ => 0.03,
                };
                s.status = JobStatus::Running {
                    stage,
                    progress: prev_p,
                    detail: String::new(),
                };
            }
            ProgressEvent::VocalSeparation {
                done,
                total,
                elapsed_s,
                eta_s,
            } => {
                let frac = done as f32 / total.max(1) as f32;
                s.status = JobStatus::Running {
                    stage: "Stage 1/2 · Kim_Vocal_2 (Fast 6-Core)".to_string(),
                    progress: 0.05 + frac * 0.50,
                    detail: format!(
                        "Chunk {done}/{total} · {elapsed_s:.0}s · ETA {}",
                        format_eta(eta_s)
                    ),
                };
            }
            ProgressEvent::VadReady {
                chunks,
                speech_s,
                total_s,
            } => {
                s.status = JobStatus::Running {
                    stage: format!(
                        "Stage 2/2 · Transcribing {} on {}",
                        s.settings.source_lang.label(),
                        if s.settings.use_gpu { "GPU" } else { "CPU" }
                    ),
                    progress: if s.settings.vocal_mode
                        == vellum_core::VocalIsolationMode::FullVocals
                    {
                        0.57
                    } else {
                        0.08
                    },
                    detail: format!(
                        "Silero VAD found {chunks} vocal chunks ({speech_s:.0}s / {total_s:.0}s)"
                    ),
                };
            }
            ProgressEvent::Transcribing {
                done,
                total,
                elapsed_s,
                eta_s,
            } => {
                let frac = done as f32 / total.max(1) as f32;
                let base = if s.settings.vocal_mode == vellum_core::VocalIsolationMode::FullVocals {
                    0.57
                } else {
                    0.08
                };
                let cap = if s.settings.vocal_mode == vellum_core::VocalIsolationMode::SmartAuto {
                    0.88
                } else {
                    0.98
                };
                s.status = JobStatus::Running {
                    stage: format!(
                        "Stage 2/2 · Transcribing {} on {}",
                        s.settings.source_lang.label(),
                        if s.settings.use_gpu { "GPU" } else { "CPU" }
                    ),
                    progress: base + frac * (cap - base),
                    detail: format!(
                        "Chunk {done}/{total} · {} cues found · {elapsed_s:.0}s elapsed · ETA {}",
                        s.live_cue_count,
                        format_eta(eta_s)
                    ),
                };
            }
            ProgressEvent::LiveSegment(_) => {
                // Provisional cues stay out of Studio until the transcript is complete. Rendering
                // them as they arrive would rasterize the monitor while Whisper uses the GPU.
                s.live_cue_count += 1;
            }
            ProgressEvent::Finished(res) => {
                s.transcription_cancel = None;
                s.live_cue_count = 0;
                s.sync_selected_editor_to_cue();
                s.push_undo("Replace with transcription");
                s.segments = res.segments;
                s.saved_files.extend(res.saved_files.iter().cloned());
                s.last_rendered_video = None;
                s.exact_preview_pixels = None;
                s.rendered_player = None;
                s.rendered_player_time_s = 0.0;
                s.rendered_player_dur_s = 0.0;
                s.export_preview_mode = crate::state::ExportPreviewMode::LiveWysiwyg;
                if let Some(first_id) = s.segments.first().map(|cue| cue.index) {
                    s.select_cue(first_id);
                } else {
                    s.reselect_after_mutation();
                }
                s.refresh_source_editor();
                s.mark_project_unsaved();
                let speed = if res.total_s > 0.0 {
                    res.audio_duration_s / res.total_s
                } else {
                    0.0
                };
                s.status = JobStatus::Done {
                    summary: format!(
                        "{} cues ({} ♪) · {:.1}s in {:.1}s ({:.2}× · {}{})",
                        s.segments.len(),
                        res.music_segments,
                        res.audio_duration_s,
                        res.total_s,
                        speed,
                        if s.settings.use_gpu { "Vulkan" } else { "CPU" },
                        if res.vocal_sep_gpu { " + WebGPU" } else { "" }
                    ),
                };
                if let Some(first) = res.saved_files.first() {
                    s.toast = Some(format!("Saved audio stems to {}", first.display()));
                }
                s.notify_desktop(
                    "Transcription Complete",
                    &format!("{} cues transcribed", s.segments.len()),
                );
                s.push_notification(
                    "Transcription Complete ✓",
                    format!(
                        "{} cues transcribed ({} ♪)",
                        s.segments.len(),
                        res.music_segments
                    ),
                    NotifLevel::Success,
                    NavPage::Studio,
                );
                finished_channel = true;
            }
            ProgressEvent::Failed(err) => {
                s.transcription_cancel = None;
                s.live_cue_count = 0;
                s.full_auto_stage = None;
                s.refresh_model_health();
                if let Some(issue) = s.transcription_setup_issue() {
                    s.status = JobStatus::SetupRequired(issue);
                } else {
                    s.status = JobStatus::Error(format!("Transcription failed: {err}"));
                    s.push_notification(
                        "Transcription failed",
                        err,
                        NotifLevel::Error,
                        NavPage::Studio,
                    );
                }
                finished_channel = true;
            }
        },
    }
    finished_channel
}
