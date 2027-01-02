mod messages;

use super::{BgMessage, ExportPreviewMode, State};
use rune::{Pixels, Tx};

pub fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    let mut changed = false;

    if !s.urdu_font_configured {
        static NOTO_NASKH_REGULAR: &[u8] =
            include_bytes!("../../../../../assets/fonts/NotoNaskhArabic-Regular.ttf");
        static NOTO_NASKH_BOLD: &[u8] =
            include_bytes!("../../../../../assets/fonts/NotoNaskhArabic-Bold.ttf");
        tx.add_static_font(NOTO_NASKH_REGULAR);
        tx.add_static_font(NOTO_NASKH_BOLD);
        tx.set_script_fallback(b"Arab", Some("Noto Naskh Arabic"));
        s.urdu_font_configured = true;
    }

    // Register user-installed Urdu Nastaleeq fonts (e.g. Jameel Noori Nastaleeq) loaded off the UI thread
    let mut fonts_done = false;
    if let Some(ref frx) = s.font_rx {
        while let Ok(blobs) = frx.try_recv() {
            for bytes in blobs {
                tx.add_font(bytes);
            }
            changed = true;
            fonts_done = true;
        }
    }
    if fonts_done {
        s.font_rx = None;
    }

    // Propagate live cue / style text edits as a repaint request so the WYSIWYG preview and
    // Design Studio reflect every keystroke on the same frame (Rune only commits when changed).
    if s.sync_selected_editor_to_cue() {
        changed = true;
    }
    if s.sync_text_settings() {
        changed = true;
    }

    if s.poll_font_additions(tx) {
        changed = true;
    }
    let preview_mode = s.settings.subtitle_preview_mode;
    if s.subtitle_preview.poll(preview_mode) {
        changed = true;
    }

    // Sync embedded video/audio player playhead, natural resolution & cue-looping
    if let Some(ref p) = s.player {
        if let Some((nw, nh)) = p.natural_size() {
            if nw >= 160 && nh >= 90 && s.video_size != (nw, nh) {
                s.video_size = (nw, nh);
                changed = true;
            }
        }
        let t = p.time();
        if (t - s.player_time_s).abs() > 0.015 {
            s.player_time_s = t;
            changed = true;
        }
        if let Some(d) = p.duration() {
            if d > 0.1 && (d - s.player_duration_s).abs() > 0.1 {
                s.player_duration_s = d;
                changed = true;
            }
        }
        if p.is_playing() {
            changed = true;
            if let Some(stop_s) = s.waveform_play_stop_s {
                if t >= stop_s {
                    p.pause();
                    s.waveform_play_stop_s = None;
                }
            }
            if s.loop_selected_cue {
                if let Some(seg) = s.selected_segment() {
                    let end_s = seg.end_ms as f64 / 1000.0;
                    if t >= end_s {
                        let start_s = seg.start_ms as f64 / 1000.0;
                        p.seek(start_s);
                        s.player_time_s = start_s;
                    }
                }
            }
            s.follow_playhead_in_waveform();
        }
    }

    // Sync completed rendered video preview player (on Export & Burn page)
    if let Some(ref rp) = s.rendered_player {
        let rt = rp.time();
        if (rt - s.rendered_player_time_s).abs() > 0.02 {
            s.rendered_player_time_s = rt;
            changed = true;
        }
        if let Some(rd) = rp.duration() {
            if rd > 0.1 && (rd - s.rendered_player_dur_s).abs() > 0.1 {
                s.rendered_player_dur_s = rd;
                changed = true;
            }
        }
    }

    if s.poll_watch_folder(now) {
        changed = true;
    }

    // Automatically check GitHub Releases shortly after launch so update alerts
    // appear in the Notifications Center without a manual click.
    if !s.update_auto_check_started && now >= 2.0 && !s.update_checking && !s.update_downloading {
        s.update_auto_check_started = true;
        s.start_check_for_updates();
        changed = true;
    }

    // Drain background GitHub Releases / CDN Auto-Updater channel
    let mut update_done = false;
    let mut open_update_path: Option<std::path::PathBuf> = None;
    if let Some(ref urx) = s.update_rx {
        while let Ok(msg) = urx.try_recv() {
            changed = true;
            match msg {
                BgMessage::UpdateCheckDone(res) => {
                    s.update_checking = false;
                    update_done = true;
                    match res {
                        Ok(vellum_core::updater::UpdateCheckResult::UpToDate {
                            current,
                            latest_tag,
                        }) => {
                            s.update_available = None;
                            let note = if let Some(tag) = latest_tag {
                                format!("Vellum v{current} is up to date (latest: {tag}) ✓")
                            } else {
                                format!(
                                    "Vellum v{current} · connected to {} (no newer release tag published yet) ✓",
                                    s.settings.update_github_repo
                                )
                            };
                            s.update_status = Some(note.clone());
                            s.toast = Some(note);
                        }
                        Ok(vellum_core::updater::UpdateCheckResult::UpdateAvailable {
                            current,
                            latest,
                        }) => {
                            let note = format!(
                                "Update available: v{} (current v{}) · {}",
                                latest.version, current, latest.asset_name
                            );
                            s.update_status = Some(note.clone());
                            s.toast = Some(note.clone());
                            s.dismissed_live_alerts.remove("update");
                            s.update_available = Some(latest);
                        }
                        Err(e) => {
                            s.update_status = Some(format!("Update check failed: {e}"));
                            s.toast = Some(format!("Update check failed: {e}"));
                        }
                    }
                }
                BgMessage::UpdateDownloadProgress { pct, got, total } => {
                    s.update_download_pct = pct;
                    let mb = got as f64 / (1024.0 * 1024.0);
                    let tot_mb = total as f64 / (1024.0 * 1024.0);
                    s.update_status = Some(if total > 0 {
                        format!(
                            "Downloading update: {mb:.1} / {tot_mb:.1} MB ({:.0}%)",
                            pct * 100.0
                        )
                    } else {
                        format!("Downloading update: {mb:.1} MB...")
                    });
                }
                BgMessage::UpdateDownloadDone(res) => {
                    s.update_downloading = false;
                    update_done = true;
                    match res {
                        Ok(path) => {
                            let msg = format!("Downloaded update installer to {}", path.display());
                            s.update_status = Some(msg.clone());
                            s.toast = Some(msg.clone());
                            s.update_downloaded_path = Some(path.clone());
                            open_update_path = Some(path);
                        }
                        Err(e) if e.to_ascii_lowercase().contains("cancel") => {
                            let msg = "Update download cancelled.".to_string();
                            s.update_status = Some(msg.clone());
                            s.toast = Some(msg);
                            s.update_download_pct = 0.0;
                        }
                        Err(e) => {
                            s.update_status = Some(format!("Update download failed: {e}"));
                            s.toast = Some(format!("Update download failed: {e}"));
                        }
                    }
                }
                _ => {}
            }
        }
    }
    if update_done {
        s.update_rx = None;
        s.update_cancel = None;
    }
    if let Some(p) = open_update_path {
        s.open_path_in_file_manager(&p);
    }

    // Drain background 1:1 FFmpeg exact preview frame channel
    let mut exact_done = false;
    if let Some(ref erx) = s.exact_preview_rx {
        while let Ok(res) = erx.try_recv() {
            s.exact_preview_loading = false;
            match res {
                Ok((rgba, w, h, ts)) => {
                    s.exact_preview_pixels = Some(Pixels::from_rgba(w, h, rgba));
                    s.exact_preview_aspect = (w as f32 / h.max(1) as f32).clamp(0.4, 3.5);
                    s.exact_preview_ts_s = ts;
                    s.export_preview_mode = ExportPreviewMode::ExactFfmpegFrame;
                    s.toast = Some(format!("Rendered 1:1 FFmpeg preview frame at {:.2}s", ts));
                }
                Err(err) => {
                    s.toast = Some(format!("FFmpeg frame preview failed: {err}"));
                }
            }
            changed = true;
            exact_done = true;
        }
    }
    if exact_done {
        s.exact_preview_rx = None;
    }

    // Drain background LLM model discovery channel (all providers)
    let mut model_done = false;
    if let Some(ref mrx) = s.model_rx {
        while let Ok((resp_provider, res)) = mrx.try_recv() {
            if resp_provider != s.settings.provider {
                model_done = true;
                continue;
            }
            s.models_loading = false;
            match res {
                Ok(list) => {
                    let n = list.len();
                    s.discovered_models = list;
                    s.model_discovery_error = None;
                    s.toast = Some(format!(
                        "Loaded {n} models from {}",
                        s.settings.provider.label()
                    ));
                }
                Err(err) => {
                    s.model_discovery_error = Some(err.clone());
                    s.toast = Some(format!("Model discovery failed: {err}"));
                }
            }
            changed = true;
            model_done = true;
        }
    }
    if model_done {
        s.model_rx = None;
    }

    // Drain dedicated Official Cast Fetch channel (never stomps or blocks other jobs!)
    let mut cast_done = false;
    let mut cast_rescout = false;
    if let Some(ref crx) = s.cast_fetch_rx {
        loop {
            match crx.try_recv() {
                Ok(BgMessage::CastFetchDone(ctx)) => {
                    s.cast_fetch_running = false;
                    s.cast_fetch_cancel = None;
                    let n_chars = ctx.character_names.len();
                    let src = ctx.sources.join(" + ");
                    s.synopsis_input.replace_text(ctx.formatted_hint);
                    cast_rescout = true;
                    s.toast = Some(format!(
                        "Loaded '{}' ({n_chars} official character names from {src}) ✓",
                        ctx.title
                    ));
                    changed = true;
                    cast_done = true;
                }
                Ok(BgMessage::CastFetchFailed(err)) => {
                    s.cast_fetch_running = false;
                    s.cast_fetch_cancel = None;
                    s.toast = Some(format!("Cast lookup failed: {err}"));
                    changed = true;
                    cast_done = true;
                }
                Ok(_) => {}
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    s.cast_fetch_running = false;
                    s.cast_fetch_cancel = None;
                    changed = true;
                    cast_done = true;
                    break;
                }
            }
        }
    }
    if cast_done {
        s.cast_fetch_rx = None;
    }
    if cast_rescout {
        let _ = s.run_local_entity_scout();
    }

    // Drain dedicated background Dashboard thumbnail extractor channel
    let mut thumbs_done = false;
    if let Some(ref trx) = s.thumb_rx {
        loop {
            match trx.try_recv() {
                Ok((media_path, rgba, w, h)) => {
                    s.recent_thumbs
                        .insert(media_path, Pixels::from_rgba(w, h, rgba));
                    changed = true;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    thumbs_done = true;
                    break;
                }
            }
        }
    }
    if thumbs_done {
        s.thumb_rx = None;
    }

    // Drain background waveform extraction channel
    let mut wf_done = false;
    let mut should_auto_zoom_wf = false;
    if let Some(ref wrx) = s.waveform_rx {
        while let Ok(msg) = wrx.try_recv() {
            if let BgMessage::WaveformReady {
                path,
                peaks,
                duration_s,
                video_size,
            } = msg
            {
                if s.player_path.as_deref() == Some(path.as_path()) {
                    s.waveform_peaks = peaks;
                    s.video_size = video_size;
                    if duration_s > s.player_duration_s {
                        s.player_duration_s = duration_s;
                    }
                    if !s.waveform_auto_zoomed {
                        should_auto_zoom_wf = true;
                    }
                    changed = true;
                }
                wf_done = true;
            }
        }
    }
    if wf_done {
        s.waveform_rx = None;
    }
    if should_auto_zoom_wf && s.effective_duration_s() > 22.0 {
        s.set_waveform_span_s(15.0);
    }

    changed |= poll_background_job(s);

    if std::mem::take(&mut s.expand_studio_window) {
        if !tx.window_maximized() {
            // The window manager fits Studio to the current display's work area.
            tx.toggle_maximized();
        }
        changed = true;
    }

    let checkpoint_changed = s.launcher_save_error.is_none() && s.checkpoint_workspace(now);
    s.poll_video_export_picker() || checkpoint_changed || changed
}

fn poll_background_job(s: &mut State) -> bool {
    let mut changed = false;
    let mut finished_channel = false;
    let mut pending = Vec::new();
    let mut disconnected = false;
    if let Some(ref rx) = s.rx {
        loop {
            match rx.try_recv() {
                Ok(msg) => pending.push(msg),
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    disconnected = true;
                    break;
                }
            }
        }
    }

    for msg in pending {
        changed = true;
        if messages::handle_bg_message(s, msg) {
            finished_channel = true;
        }
    }

    if disconnected
        && !finished_channel
        && s.download_running
        && let Some(id) = s.download_current
    {
        let message = if s.download_cancel_requested() {
            BgMessage::DownloadCancelled
        } else {
            BgMessage::DownloadFailed {
                id,
                detail: "The download stopped before it finished. Try again in Downloads & Setup."
                    .into(),
            }
        };
        finished_channel = messages::handle_bg_message(s, message);
        changed = true;
    }

    if disconnected && !finished_channel {
        handle_worker_exit(s);
        finished_channel = true;
        changed = true;
    }

    if finished_channel {
        s.rx = None;
        // Chain 5-Stage Full Auto Episode pipeline across stages when active!
        if s.full_auto_stage == Some(1) {
            s.advance_full_auto_after_transcribe();
        } else if s.full_auto_stage == Some(2) {
            s.advance_full_auto_after_rescue();
        } else if s.full_auto_stage == Some(3) && !s.ai_running {
            s.advance_full_auto_after_ai();
        }
    }

    changed
}

/// A closed worker channel is terminal even when the worker exits before sending a result.
fn handle_worker_exit(s: &mut State) {
    use crate::state::{JobStatus, NavPage, NotifLevel, QueueItemStatus};

    let error = "The background task stopped unexpectedly. Try the action again.";
    if s.url_downloading {
        messages::handle_bg_message(s, BgMessage::UrlDownloadFailed(error.into()));
    } else if s.burn_running {
        messages::handle_bg_message(s, BgMessage::BurnFailed(error.into()));
    } else if s.audio_export_cancel.is_some() {
        s.finish_transcription_audio_export(
            std::path::PathBuf::from(s.input_path.text.trim()),
            Err(error.into()),
        );
    } else if s.transcription_cancel.is_some() {
        messages::handle_bg_message(
            s,
            BgMessage::Pipeline(vellum_core::ProgressEvent::Failed(error.into())),
        );
    } else {
        for job in &mut s.queue {
            if matches!(job.status, QueueItemStatus::Running { .. }) {
                job.status = QueueItemStatus::Failed(error.into());
            }
        }
        if s.extracting_local_audio {
            s.local_media_error = Some(error.into());
        }
        s.toast = Some(error.into());
        s.status = JobStatus::Error(error.into());
        s.push_notification(
            "Background task stopped",
            error,
            NotifLevel::Error,
            NavPage::Studio,
        );
    }
    s.full_auto_stage = None;
    s.queue_running = false;
    s.ai_running = false;
    s.ai_cancel = None;
    s.multilang_running = false;
    s.cue_ai_running = false;
    s.models_loading = false;
    s.extracting_local_audio = false;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::JobStatus;
    use std::sync::{Arc, atomic::AtomicBool, mpsc};
    use vellum_core::downloads::DownloadableId;

    #[test]
    fn disconnected_video_worker_releases_job_without_replacing_workspace() {
        let mut state = State::new();
        state.input_path.replace_text("original.mp4");
        state.burn_running = true;
        state.burn_cancel = Some(Arc::new(AtomicBool::new(false)));
        let (tx, rx) = mpsc::channel();
        state.rx = Some(rx);
        drop(tx);

        assert!(poll_background_job(&mut state));
        assert!(state.rx.is_none());
        assert!(!state.burn_running);
        assert!(state.burn_cancel.is_none());
        assert_eq!(state.input_path.text, "original.mp4");
        assert!(matches!(state.status, JobStatus::Error(_)));
    }

    #[test]
    fn video_attachment_saves_live_project_edits_and_preserves_undo() {
        use super::super::types::{read_project, video_project_file_path};

        let directory = tempfile::tempdir().unwrap();
        let subtitle = directory.path().join("Episode 01.srt");
        let video = directory.path().join("Episode 01.mp4");
        let original = "1\n00:00:00,000 --> 00:00:01,000\nOriginal cue\n";
        std::fs::write(&subtitle, original).unwrap();
        std::fs::write(&video, []).unwrap();
        let original_project = video_project_file_path(&subtitle);
        let video_project = video_project_file_path(&video);

        let mut state = State::new();
        assert!(state.open_media_workspace(&subtitle, false));
        state.project_name = "Episode review".into();
        assert!(state.save_project_permanently().unwrap());
        let saved_subtitle = std::fs::read(&original_project).unwrap();
        state.push_undo("Edit cue");
        state.segments[0].start_ms = 250;
        state.segments[0].end_ms = 1550;
        state.cue_editor.replace_text("Edited cue");
        state.translation_editor.replace_text("Translated cue");
        state.actor_editor.replace_text("Narrator");
        state.episode_notes.replace_text("Episode notes");
        state.settings.ass_style.color_code_speakers = true;
        let (tx, rx) = mpsc::channel();
        state.rx = Some(rx);
        tx.send(BgMessage::PickedVideoAttachment {
            subtitle_source: subtitle.clone(),
            video: Some(video.clone()),
        })
        .unwrap();

        assert!(poll_background_job(&mut state));
        assert!(state.rx.is_none());
        assert_eq!(state.player_path.as_deref(), Some(video.as_path()));
        assert_eq!(state.selected_index, Some(1));
        assert!(!state.has_unsaved_project());
        assert_eq!(std::fs::read_to_string(&subtitle).unwrap(), original);
        assert_eq!(std::fs::read(&original_project).unwrap(), saved_subtitle);
        let saved_video = read_project(&video_project).unwrap();
        assert_eq!(saved_video.project_name, "Episode review");
        assert_eq!(saved_video.episode_notes, "Episode notes");
        assert!(saved_video.ass_style.color_code_speakers);
        let cue = &saved_video.segments[0];
        assert_eq!(cue.text, "Edited cue");
        assert_eq!(cue.translation.as_deref(), Some("Translated cue"));
        assert_eq!(cue.actor.as_deref(), Some("Narrator"));
        assert_eq!((cue.start_ms, cue.end_ms), (250, 1550));

        state.undo();
        assert_eq!(state.segments[0].text, "Original cue");
        let mut reopened = State::new();
        assert!(reopened.open_media_workspace(&video, false));
        assert_eq!(reopened.segments, saved_video.segments);
        std::fs::remove_file(video_project).unwrap();
        std::fs::remove_file(original_project).unwrap();
    }

    #[test]
    fn multilang_done_records_outputs_and_reports_folder() {
        let directory = tempfile::tempdir().unwrap();
        let srt = directory.path().join("episode.es.srt");
        let ass = directory.path().join("episode.es.ass");
        let mkv = directory.path().join("episode_multilang.mkv");
        for path in [&srt, &ass, &mkv] {
            std::fs::write(path, []).unwrap();
        }
        let mut state = State::new();
        state.settings.notify_on_complete = false;
        let finished = messages::handle_bg_message(
            &mut state,
            BgMessage::MultiLangDone {
                languages_done: 2,
                exported_files: vec![srt.clone(), ass.clone()],
                mkv_path: Some(mkv.clone()),
            },
        );
        assert!(finished);
        assert!(!state.ai_running);
        assert!(!state.multilang_running);
        assert_eq!(state.saved_files.len(), 3);
        assert!(state.saved_files.contains(&srt));
        assert!(state.saved_files.contains(&ass));
        assert!(state.saved_files.contains(&mkv));
        let summary = state.last_ai_summary.as_deref().unwrap_or_default();
        assert!(
            summary.contains(&directory.path().display().to_string()),
            "{summary}"
        );
        assert!(
            state
                .toast
                .as_deref()
                .is_some_and(|toast| toast.contains("3 output file(s)"))
        );
    }

    #[test]
    fn disconnected_download_releases_job_and_reports_failure() {
        let mut state = State::new();
        let (tx, rx) = mpsc::channel();
        state.rx = Some(rx);
        state.download_running = true;
        state.download_current = Some(DownloadableId::YtDlp);
        state.download_cancel = Some(Arc::new(AtomicBool::new(false)));
        state.status = JobStatus::Running {
            stage: "Downloading yt-dlp".into(),
            progress: 0.34,
            detail: String::new(),
        };
        assert!(!poll_background_job(&mut state));
        assert!(state.download_running);

        drop(tx);
        assert!(poll_background_job(&mut state));
        assert!(!state.download_running);
        assert!(state.rx.is_none());
        assert!(state.download_cancel.is_none());
        assert!(matches!(
            state.status,
            JobStatus::DownloadError {
                id: DownloadableId::YtDlp,
                ..
            }
        ));
    }
}
