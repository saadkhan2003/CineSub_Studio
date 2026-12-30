use super::{BgMessage, ExportPreviewMode, JobStatus, NavPage, QueueItemStatus, State};
use cinesub_core::ProgressEvent;
use cinesub_core::edit::append_subtitle_file;
use cinesub_core::subtitle::{BurnTrackMode, parse_any_subtitle};
use cinesub_core::translate::ProofreadScope;
use rune::{Pixels, Tx};

pub fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    let mut changed = false;
    let mut finished_channel = false;

    // Silent 30-second disposable crash-recovery draft checkpoint (Tier 3 Cache — auto-expires;
    // permanent projects are ONLY saved when the user explicitly clicks Save).
    if s.dirty && !s.segments.is_empty() && !s.input_path.text.trim().is_empty() {
        if s.last_autosave_now <= 0.0 {
            s.last_autosave_now = now;
        } else if now - s.last_autosave_now >= 30.0 {
            s.save_crash_draft();
            s.last_autosave_now = now;
            s.last_autosave_label = Some("Unsaved draft".to_string());
            changed = true;
        }
    }

    if !s.urdu_font_configured {
        static NOTO_NASKH_REGULAR: &[u8] =
            include_bytes!("../../../../assets/fonts/NotoNaskhArabic-Regular.ttf");
        static NOTO_NASKH_BOLD: &[u8] =
            include_bytes!("../../../../assets/fonts/NotoNaskhArabic-Bold.ttf");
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
                        Ok(cinesub_core::updater::UpdateCheckResult::UpToDate {
                            current,
                            latest_tag,
                        }) => {
                            s.update_available = None;
                            let note = if let Some(tag) = latest_tag {
                                format!("CineSub Studio v{current} is up to date (latest: {tag}) ✓")
                            } else {
                                format!(
                                    "CineSub Studio v{current} · connected to {} (no newer release tag published yet) ✓",
                                    s.settings.update_github_repo
                                )
                            };
                            s.update_status = Some(note.clone());
                            s.toast = Some(note);
                        }
                        Ok(cinesub_core::updater::UpdateCheckResult::UpdateAvailable {
                            current,
                            latest,
                        }) => {
                            let note = format!(
                                "Update available: v{} (current v{}) · {}",
                                latest.version, current, latest.asset_name
                            );
                            s.update_status = Some(note.clone());
                            s.toast = Some(note);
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
                        format!("Downloading update: {mb:.1} / {tot_mb:.1} MB ({:.0}%)", pct * 100.0)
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
                            s.toast = Some(msg);
                            open_update_path = Some(path);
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
                    s.toast = Some(format!(
                        "Rendered 1:1 FFmpeg preview frame at {:.2}s",
                        ts
                    ));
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

    let mut pending = Vec::new();
    if let Some(ref rx) = s.rx {
        while let Ok(msg) = rx.try_recv() {
            pending.push(msg);
        }
    }

    for msg in pending {
        changed = true;
        match msg {
            BgMessage::PickedMedia(paths) => {
                if paths.len() == 1 {
                    let p = &paths[0];
                    if s.page == NavPage::BatchQueue {
                        s.enqueue_paths(&paths);
                    } else {
                        s.open_media_workspace(p);
                    }
                } else if paths.len() > 1 {
                    s.enqueue_paths(&paths);
                    s.page = NavPage::BatchQueue;
                }
                finished_channel = true;
            }
            BgMessage::PickedSrt(Some(path)) => {
                s.load_existing_srt(&path);
                s.page = NavPage::Studio;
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
                    path.file_name().and_then(|n| n.to_str()).unwrap_or("subtitle")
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
                s.status = JobStatus::Done { summary: msg.clone() };
                s.toast = Some(msg);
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
                s.dirty = false;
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
                        "{:.1}s / {:.1}s · {} · {:.0} fps · {:.1} MB · ETA {:.0}s",
                        prog.out_time_s, prog.total_s, prog.speed, prog.fps, mb, prog.eta_s
                    )
                } else {
                    format!("{:.1}s encoded · {} · {:.1} MB", prog.out_time_s, prog.speed, mb)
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
                if s.settings.post_render_open_folder {
                    s.open_path_in_file_manager(&out);
                }
                finished_channel = true;
            }
            BgMessage::BurnFailed(err) => {
                s.burn_running = false;
                s.burn_cancel = None;
                s.burn_progress = None;
                s.status = JobStatus::Error(format!("Video export failed: {err}"));
                finished_channel = true;
            }
            BgMessage::DownloadProgress(prog) => {
                let pct_i = (prog.percent * 100.0).round() as i32;
                let detail = if prog.total_bytes > 0 {
                    format!(
                        "{:.1} / {:.1} MB · {:.1} MB/s · ETA {:.0}s",
                        prog.downloaded_bytes as f64 / (1024.0 * 1024.0),
                        prog.total_bytes as f64 / (1024.0 * 1024.0),
                        prog.speed_mbps,
                        prog.eta_s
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
                s.download_progress = Some(prog);
            }
            BgMessage::DownloadDone { label } => {
                s.download_running = false;
                s.download_cancel = None;
                s.download_progress = None;
                s.refresh_dependency_health();
                s.status = JobStatus::Done {
                    summary: format!("Installed & Working ✓ — {label}"),
                };
                s.toast = Some(format!("Ready & Working ✓ — {label}"));
                finished_channel = true;
            }
            BgMessage::DownloadFailed(err) => {
                s.download_running = false;
                s.download_cancel = None;
                s.download_progress = None;
                s.refresh_dependency_health();
                s.status = JobStatus::Error(format!("Download failed: {err}"));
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
                s.url_cancel = None;
                s.url_input.replace_text(String::new());
                s.open_media_workspace(&path);
                if s.synopsis_input.text.trim().is_empty() {
                    if let Some(desc) = cinesub_core::entity_grounding::extract_media_metadata_hint(&path) {
                        s.synopsis_input.replace_text(desc);
                    }
                }
                s.page = NavPage::Studio;
                let fname = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("video")
                    .to_string();
                let msg = format!("Downloaded & opened {fname}");
                s.status = JobStatus::Done {
                    summary: msg.clone(),
                };
                s.toast = Some(msg);
                finished_channel = true;
            }
            BgMessage::UrlDownloadFailed(err) => {
                s.url_downloading = false;
                s.url_cancel = None;
                s.status = JobStatus::Error(err.clone());
                s.toast = Some(err);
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
                let rescued = cinesub_core::subtitle::split_segments_by_max_words(
                    rescued,
                    s.settings.max_words_per_cue,
                );
                let first_start = rescued.first().map(|c| c.start_ms);
                if !rescued.is_empty() {
                    s.push_undo("Rescue Transcribe Missing Audio");
                }
                let added = cinesub_core::transcribe::merge_rescued_segments(&mut s.segments, rescued);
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
            BgMessage::QueueItemStart { id, path } => {
                s.input_path
                    .replace_text(path.to_string_lossy().into_owned());
                s.segments.clear();
                s.selected_index = None;
                s.cue_editor.replace_text("");
                s.translation_editor.replace_text("");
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
                segments,
                music,
                saved,
            } => {
                let cues = segments.len();
                s.segments = segments;
                s.saved_files = saved;
                if let Some(first) = s.segments.first().map(|x| x.index) {
                    s.select_cue(first);
                }
                let done_media_path = s
                    .queue
                    .iter()
                    .find(|q| q.id == id)
                    .map(|q| q.path.clone());
                if let Some(item) = s.queue.iter_mut().find(|q| q.id == id) {
                    item.status = QueueItemStatus::Done { cues, music };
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
                let summary_str = format!(
                    "Batch Queue complete · {completed} succeeded, {failed} failed"
                );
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
                finished_channel = true;
            }
            BgMessage::TranslateBatch { done, total, pairs } => {
                for (idx, tr) in pairs {
                    if let Some(seg) = s.segments.iter_mut().find(|x| x.index == idx) {
                        if cinesub_core::glossary::is_quran_or_religious_recitation(&seg.text)
                            || cinesub_core::glossary::is_quran_or_religious_recitation(&tr)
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
                s.notify_desktop("AI Fix & Translate Finished", &s.last_ai_summary.clone().unwrap_or_default());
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
                        format!("Stage 1/2 · AI Fixing Original ({})...", s.source_lang_code())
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
                        if cinesub_core::glossary::is_quran_or_religious_recitation(&seg.text)
                            || cinesub_core::glossary::is_quran_or_religious_recitation(&tr)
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
                s.notify_desktop("AI Fix & Translate Finished", &s.last_ai_summary.clone().unwrap_or_default());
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
                    format!(
                        "Fixed Cue #{index:02} with {model} (~{tot_tok} tok · Ctrl+Z to undo)"
                    )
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
                let mkv_note = mkv_path
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .and_then(|n| n.to_str())
                    .map(|n| format!(" + MKV ({n})"))
                    .unwrap_or_default();
                let summary = format!(
                    "Multi-Language complete: {languages_done} languages · {} subtitle files{mkv_note}",
                    exported_files.len()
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
                            "Chunk {done}/{total} · {elapsed_s:.0}s · ETA {eta_s:.0}s"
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
                            == cinesub_core::VocalIsolationMode::FullVocals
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
                    let base = if s.settings.vocal_mode
                        == cinesub_core::VocalIsolationMode::FullVocals
                    {
                        0.57
                    } else {
                        0.08
                    };
                    let cap = if s.settings.vocal_mode
                        == cinesub_core::VocalIsolationMode::SmartAuto
                    {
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
                            "Chunk {done}/{total} · {elapsed_s:.0}s elapsed · ETA {eta_s:.0}s"
                        ),
                    };
                }
                ProgressEvent::LiveSegment(mut seg) => {
                    seg.index = s.segments.len() + 1;
                    let first_line = s.segments.is_empty();
                    s.segments.push(seg);
                    if first_line {
                        s.select_cue(1);
                    }
                }
                ProgressEvent::Finished(res) => {
                    s.segments = res.segments;
                    s.saved_files = res.saved_files;
                    s.dirty = false;
                    if let Some(first_id) = s.segments.first().map(|x| x.index) {
                        s.select_cue(first_id);
                    }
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
                    if let Some(first) = s.saved_files.first() {
                        s.toast = Some(format!("Auto-saved {}", first.display()));
                    }
                    s.notify_desktop("Transcription Complete", &format!("{} cues transcribed", s.segments.len()));
                    finished_channel = true;
                }
                ProgressEvent::Failed(err) => {
                    s.status = JobStatus::Error(err);
                    finished_channel = true;
                }
            },
        }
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

    s.poll_video_export_picker() || changed
}
