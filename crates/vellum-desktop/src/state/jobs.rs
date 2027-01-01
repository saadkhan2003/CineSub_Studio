use super::types::{DialogKind, discover_installed_fonts, run_native_file_dialog};
use super::video_export::{VideoExportDestination, VideoExportKind};
use super::{BgMessage, JobStatus, NavPage, SetupIssue, State};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use vellum_core::downloads::{
    DownloadableId, detect_dependency_health, detect_ffmpeg_health,
    download_ffmpeg_suite_with_progress, download_managed_asset, pull_ollama_model_with_progress,
    target_path_for,
};
use vellum_core::glossary::SeriesPreset;
use vellum_core::subtitle::{BurnTrackMode, OutputFormat};
use vellum_core::translate::{ProviderPreset, translate_segments_cancellable};
use vellum_core::{PipelineRequest, ProgressEvent, SystemInfo, transcribe_for_project};

impl State {
    // ─── In-App Downloads & Live Dependency Verification ──────────────────────

    pub fn refresh_dependency_health(&mut self) {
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
        let ollama_m = if self.settings.provider == ProviderPreset::OllamaLocal {
            self.settings.api_model.as_str()
        } else {
            "qwen2.5:7b"
        };
        self.deps = detect_dependency_health(
            &self.project_root,
            &wm,
            &vm,
            &km,
            &self.settings.api_endpoint,
            ollama_m,
        );
        self.system_fonts = discover_installed_fonts();
        self.clear_resolved_setup_issue();
    }

    pub(super) fn clear_resolved_setup_issue(&mut self) {
        let resolved = match self.status {
            JobStatus::SetupRequired(SetupIssue::Whisper) => self.deps.active_whisper.installed,
            JobStatus::SetupRequired(SetupIssue::Ffmpeg) => self.deps.ffmpeg.installed,
            _ => false,
        };
        if resolved {
            self.status = JobStatus::Idle;
        }
    }

    pub(super) fn check_transcription_setup(&mut self) -> bool {
        self.refresh_model_health();
        self.deps.ffmpeg = detect_ffmpeg_health();
        self.clear_resolved_setup_issue();
        if let Some(issue) = self.transcription_setup_issue() {
            self.status = JobStatus::SetupRequired(issue);
            self.toast = None;
            self.full_auto_stage = None;
            self.dismissed_live_alerts.remove("models");
            return false;
        }
        true
    }

    pub fn transcription_setup_issue(&self) -> Option<SetupIssue> {
        if !self.deps.active_whisper.installed {
            Some(SetupIssue::Whisper)
        } else if !self.deps.ffmpeg.installed {
            Some(SetupIssue::Ffmpeg)
        } else {
            None
        }
    }

    pub fn download_cancel_requested(&self) -> bool {
        self.download_cancel
            .as_ref()
            .is_some_and(|flag| flag.load(Ordering::Relaxed))
    }

    pub fn cancel_download(&mut self) {
        if let Some(ref flag) = self.download_cancel
            && !flag.swap(true, Ordering::Relaxed)
        {
            self.toast = Some("Cancelling download…".to_string());
        }
    }

    pub fn start_ollama_daemon(&mut self) {
        if Command::new("ollama").arg("serve").spawn().is_ok() {
            std::thread::sleep(std::time::Duration::from_millis(450));
            self.refresh_dependency_health();
            self.toast = Some("Started local Ollama server.".to_string());
        } else {
            self.toast = Some(
                "Ollama is not installed on this system (install from ollama.com).".to_string(),
            );
        }
    }

    pub fn activate_whisper_model(&mut self, rel_path: &str) {
        self.settings.whisper_model_path = rel_path.to_string();
        self.whisper_model_input.replace_text(rel_path.to_string());
        self.settings_dirty = true;
        self.refresh_dependency_health();
        self.toast = Some(format!("Active Whisper model set to {rel_path}"));
    }

    pub fn start_download_item(&mut self, id: DownloadableId) {
        if self.is_running() || self.download_running || self.rx.is_some() {
            return;
        }
        self.start_download_batch(vec![id]);
    }

    pub fn start_download_all_missing(&mut self) {
        if self.is_running() || self.download_running {
            return;
        }
        self.refresh_model_health();
        let list = self.deps.missing_recommended_pack_ids();
        if list.is_empty() {
            if let Some(issue) = self.transcription_setup_issue() {
                self.status = JobStatus::SetupRequired(issue);
                self.toast = None;
            } else {
                self.toast = Some("Core models and tools are installed.".into());
            }
            return;
        }
        self.start_download_batch(list);
    }

    pub(super) fn start_download_batch(&mut self, ids: Vec<DownloadableId>) {
        let root = self.project_root.clone();
        let wm = self
            .settings
            .resolve_model_path(&root, &self.settings.whisper_model_path);
        let vm = self
            .settings
            .resolve_model_path(&root, &self.settings.vad_model_path);
        let km = self
            .settings
            .resolve_model_path(&root, &self.settings.vocal_model_path);
        let endpoint = self.settings.api_endpoint.clone();
        let ollama_model = if self.settings.api_model.trim().is_empty()
            || !self.settings.api_endpoint.contains("11434")
        {
            "qwen2.5:7b".to_string()
        } else {
            self.settings.api_model.clone()
        };

        let cancel = Arc::new(AtomicBool::new(false));
        self.download_cancel = Some(Arc::clone(&cancel));
        self.download_running = true;
        self.download_current = ids.first().copied();
        self.download_progress = None;
        self.toast = None;
        let first_title = ids.first().map(|i| i.title()).unwrap_or("Component");
        self.status = JobStatus::Running {
            stage: format!("Downloading {first_title}..."),
            progress: 0.02,
            detail: "Connecting...".to_string(),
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

            let mut completed_labels = Vec::new();
            for id in ids {
                if cancel.load(Ordering::Relaxed) {
                    let _ = tx.send(BgMessage::DownloadCancelled);
                    notify();
                    return;
                }
                let res: Result<(), String> = if id == DownloadableId::OllamaModel {
                    pull_ollama_model_with_progress(
                        &endpoint,
                        &ollama_model,
                        Some(cancel.as_ref()),
                        |prog| {
                            let _ = tx.send(BgMessage::DownloadProgress(prog));
                            notify();
                        },
                    )
                    .map(|_| ())
                    .map_err(|e| format!("{e:#}"))
                } else if id == DownloadableId::FfmpegSuite {
                    download_ffmpeg_suite_with_progress(Some(cancel.as_ref()), |prog| {
                        let _ = tx.send(BgMessage::DownloadProgress(prog));
                        notify();
                    })
                    .map(|_| ())
                    .map_err(|e| format!("{e:#}"))
                } else if id == DownloadableId::YtDlp {
                    vellum_core::ytdl::download_latest_ytdlp_with_progress(
                        Some(cancel.as_ref()),
                        |prog| {
                            let _ = tx.send(BgMessage::DownloadProgress(prog));
                            notify();
                        },
                    )
                    .map(|_| ())
                    .map_err(|e| format!("{e:#}"))
                } else {
                    let dest = target_path_for(id, &root, &wm, &vm, &km);
                    download_managed_asset(id, &dest, Some(cancel.as_ref()), |prog| {
                        let _ = tx.send(BgMessage::DownloadProgress(prog));
                        notify();
                    })
                    .map(|_| ())
                    .map_err(|e| format!("{e:#}"))
                };

                match res {
                    Ok(()) => completed_labels.push(id.title().to_string()),
                    Err(detail) => {
                        let msg = if cancel.load(Ordering::Relaxed) {
                            BgMessage::DownloadCancelled
                        } else {
                            BgMessage::DownloadFailed { id, detail }
                        };
                        let _ = tx.send(msg);
                        notify();
                        return;
                    }
                }
            }

            let label = completed_labels.join(", ");
            let _ = tx.send(BgMessage::DownloadDone { label });
            notify();
        });
    }

    pub fn open_file_externally(&mut self, path: &Path) {
        if !path.exists() {
            self.toast = Some(format!("File not found: {}", path.display()));
            return;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let is_video = matches!(ext.as_str(), "mp4" | "mkv" | "webm" | "mov" | "avi");
        if is_video && Command::new("mpv").arg(path).spawn().is_ok() {
            self.toast = Some(format!(
                "Playing {} in mpv",
                path.file_name().and_then(|n| n.to_str()).unwrap_or("video")
            ));
            return;
        }
        let _ = vellum_core::platform::open_path(path);
        self.toast = Some(format!(
            "Opened {}",
            path.file_name().and_then(|n| n.to_str()).unwrap_or("file")
        ));
    }

    /// Downloads a video or audio clip from YouTube / TRT1 / direct URL via `yt-dlp`
    /// with a compatible JavaScript runtime and an optional YouTube browser session.
    pub fn start_url_download(&mut self) {
        if self.is_running() || self.url_downloading || self.rx.is_some() {
            self.toast = Some("Wait for the current task to finish first.".to_string());
            return;
        }
        let url = self.url_input.text.trim().to_string();
        if url.is_empty() || !(url.starts_with("http://") || url.starts_with("https://")) {
            self.url_import_error =
                Some("Paste a valid YouTube or media URL (https://...) first.".to_string());
            return;
        }
        self.url_import_error = None;
        let out_dir = vellum_core::platform::home_dir().join("Downloads");
        let quality = self.url_quality;
        let cookie_browser = self.url_cookie_browser;

        let cancel = Arc::new(AtomicBool::new(false));
        self.url_cancel = Some(Arc::clone(&cancel));
        self.url_downloading = true;
        self.toast = Some(format!("Downloading {} via yt-dlp...", quality.label()));
        self.status = JobStatus::Running {
            stage: format!("Downloading URL ({})...", quality.label()),
            progress: 0.02,
            detail: "Solving JS challenge & fetching media stream...".to_string(),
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
            let tx_p = tx.clone();
            let res = vellum_core::ytdl::download_media_from_url_with_cookie_browser(
                &url,
                &out_dir,
                quality,
                cookie_browser,
                Some(cancel.as_ref()),
                |prog| {
                    let _ = tx_p.send(BgMessage::UrlDownloadProgress(prog));
                    notify();
                },
            );
            match res {
                Ok(path) => {
                    let _ = tx.send(BgMessage::UrlDownloadDone(path));
                }
                Err(e) => {
                    let _ = tx.send(BgMessage::UrlDownloadFailed(format!("{e:#}")));
                }
            }
            notify();
        });
    }

    pub fn cancel_url_download(&mut self) {
        if let Some(ref flag) = self.url_cancel {
            flag.store(true, Ordering::Relaxed);
            self.toast = Some("Cancelling import…".to_string());
        }
    }

    pub fn start_burn_mp4(&mut self) {
        self.choose_video_export_destination(VideoExportKind::Mp4);
    }

    pub(super) fn render_burn_mp4(&mut self, destination: VideoExportDestination) {
        let raw = self.input_path.text.trim().to_string();
        let track = self.settings.burn_track_mode;
        self.sync_selected_editor_to_cue();
        self.sync_text_settings();

        let media_path = PathBuf::from(raw);
        let segs = self.segments.clone();
        let ext_sub = if self.settings.burn_external_sub_path.trim().is_empty() {
            None
        } else {
            Some(PathBuf::from(self.settings.burn_external_sub_path.trim()))
        };
        let apply_ext_style = self.settings.burn_apply_style_to_external;
        let wrap = self.settings.max_wrap_chars;
        let style = self.settings.ass_style.clone();
        let logo = self.settings.logo.clone();
        let logo_aspect = self.logo_aspect;
        let encoder = self.settings.video_encoder;
        let quality = self.settings.render_quality;
        let extra = self.current_render_extra_options(None);
        let threads = self.settings.threads;

        let cancel_flag = Arc::new(AtomicBool::new(false));
        self.burn_cancel = Some(Arc::clone(&cancel_flag));
        self.burn_running = true;
        self.burn_progress = None;
        self.toast = None;
        self.status = JobStatus::Running {
            stage: if logo.enabled && !logo.logo_path.trim().is_empty() {
                format!("Rendering MP4 ({} + Logo)...", track.short_label())
            } else {
                format!("Rendering MP4 ({} subtitles)...", track.short_label())
            },
            progress: 0.02,
            detail: format!(
                "Starting {} ({}) encoder...",
                encoder.label(),
                quality.label()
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
            let output_path = destination.path.clone();
            let result = destination.write(|temporary_path| {
                vellum_core::edit::burn_subtitles_and_logo_with_render_options(
                    &media_path,
                    temporary_path,
                    &segs,
                    track,
                    ext_sub.as_deref(),
                    apply_ext_style,
                    wrap,
                    &style,
                    &logo,
                    logo_aspect,
                    &[],
                    encoder,
                    quality,
                    &extra,
                    threads,
                    Some(cancel_flag.as_ref()),
                    |mut prog| {
                        prog.output_path = output_path.clone();
                        let _ = tx.send(BgMessage::BurnProgress(prog));
                        notify();
                    },
                )
                .map_err(|err| format!("{err:#}"))?;
                if cancel_flag.load(Ordering::Relaxed) {
                    return Err("Render cancelled by user".into());
                }
                Ok(())
            });
            let msg = match result {
                Ok(out) => BgMessage::BurnDone(out),
                Err(err) => BgMessage::BurnFailed(err),
            };
            let _ = tx.send(msg);
            notify();
        });
    }

    pub fn reindex(&mut self) {
        for (i, seg) in self.segments.iter_mut().enumerate() {
            seg.index = i + 1;
        }
    }

    pub fn start_file_picker(&mut self, pick_srt: bool, multi: bool) {
        self.start_project_file_dialog(if pick_srt {
            DialogKind::Subtitle
        } else if multi {
            DialogKind::MediaMulti
        } else {
            DialogKind::MediaSingle
        });
    }

    pub fn start_folder_picker(&mut self) {
        if self.is_running() || self.rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let waker = Arc::clone(&self.waker);
        std::thread::spawn(move || {
            let paths: Vec<PathBuf> =
                vellum_core::platform::pick_folder("Choose a folder of episodes or subtitles")
                    .into_iter()
                    .collect();
            let _ = tx.send(BgMessage::PickedMedia(paths));
            if let Ok(g) = waker.lock() {
                if let Some(ref w) = *g {
                    w();
                }
            }
        });
    }

    pub fn start_attach_video_picker(&mut self) {
        if self.is_subtitle_project() {
            self.start_project_file_dialog(DialogKind::AttachVideo);
        }
    }

    pub fn browse_saved_project(&mut self) {
        self.start_project_file_dialog(DialogKind::SavedProject);
    }

    fn start_project_file_dialog(&mut self, kind: DialogKind) {
        if self.is_running() || self.rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let waker = Arc::clone(&self.waker);
        let subtitle_source = PathBuf::from(self.input_path.text.trim());

        std::thread::spawn(move || {
            let paths = run_native_file_dialog(kind);
            let msg = match kind {
                DialogKind::AttachVideo => BgMessage::PickedVideoAttachment {
                    subtitle_source,
                    video: paths.into_iter().next(),
                },
                DialogKind::Subtitle => BgMessage::PickedSrt(paths.into_iter().next()),
                DialogKind::SavedProject => BgMessage::PickedSavedProject(paths.into_iter().next()),
                _ => BgMessage::PickedMedia(paths),
            };
            let _ = tx.send(msg);
            if let Ok(g) = waker.lock() {
                if let Some(ref w) = *g {
                    w();
                }
            }
        });
    }

    pub(super) fn build_pipeline_request(
        &self,
        input: PathBuf,
        series: SeriesPreset,
    ) -> PipelineRequest {
        let start_sec = self.start_sec_input.text.trim().parse::<f64>().ok();
        let duration_sec = self.duration_sec_input.text.trim().parse::<f64>().ok();
        let extra_prompt = {
            let cleaned: Vec<&str> = self
                .custom_glossary
                .text
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .collect();
            if cleaned.is_empty() {
                None
            } else {
                Some(cleaned.join(", "))
            }
        };

        let s = &self.settings;
        PipelineRequest {
            input,
            output_base: None,
            format: s.output_format,
            source_lang: s.source_lang,
            series,
            glossary_file: None,
            extra_prompt,
            whisper_model: s.resolve_model_path(&self.project_root, &s.whisper_model_path),
            vad_model: s.resolve_model_path(&self.project_root, &s.vad_model_path),
            vocal_model: s.resolve_model_path(&self.project_root, &s.vocal_model_path),
            vocal_mode: s.vocal_mode,
            separate_vocals: s.vocal_mode == vellum_core::VocalIsolationMode::FullVocals,
            vocal_use_gpu: s.vocal_use_gpu,
            save_stems: s.save_stems,
            use_vad: s.use_vad,
            vad_threshold: s.vad_threshold,
            vad_min_speech_ms: s.vad_min_speech_ms,
            vad_min_silence_ms: s.vad_min_silence_ms,
            vad_speech_pad_ms: s.vad_speech_pad_ms,
            beam_size: s.beam_size,
            no_speech_thold: s.no_speech_thold,
            no_context: s.no_context,
            threads: s.threads,
            use_gpu: s.use_gpu,
            gpu_device: s.gpu_device,
            gpu_yield_ms: s.gpu_yield_ms,
            dialogue_filter: s.dialogue_filter
                || s.vocal_mode != vellum_core::VocalIsolationMode::FullVocals,
            start_sec,
            duration_sec,
            enable_dtw: s.enable_dtw,
            music_config: s.music_config,
            max_wrap_chars: s.max_wrap_chars,
            max_words_per_cue: s.max_words_per_cue,
            quiet_logs: s.quiet_logs,
            music_debug: false,
        }
    }

    pub fn start_transcription(&mut self) {
        self.request_workspace_action(super::WorkspaceAction::Transcribe { full_auto: false });
    }

    pub(super) fn run_transcription(&mut self, full_auto: bool) {
        if self.is_running() || self.rx.is_some() {
            return;
        }
        self.sync_text_settings();
        let raw_path = self.input_path.text.trim();
        if raw_path.is_empty() {
            self.status = JobStatus::Error(
                "Drop an episode video/audio file onto the window or click Open Video first."
                    .to_string(),
            );
            return;
        }
        let input = PathBuf::from(raw_path);
        if !input.is_file() {
            self.status = JobStatus::Error(format!("File not found: {}", input.display()));
            return;
        }
        if !self.check_transcription_setup() {
            return;
        }

        let mut req = self.build_pipeline_request(input, self.series);
        let auto_tr = self.settings.auto_translate_after;
        let tr_cfg = self.build_translate_config(self.series);
        if full_auto {
            self.full_auto_stage = Some(1);
        }
        self.page = NavPage::Studio;
        self.live_cue_count = 0;
        let cancel = Arc::new(AtomicBool::new(false));
        self.transcription_cancel = Some(Arc::clone(&cancel));
        self.toast = None;
        self.status = JobStatus::Running {
            stage: "Preparing audio pipeline...".to_string(),
            progress: 0.02,
            detail: "Initializing FFmpeg & local native models".to_string(),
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

            let result = (|| -> Result<_, String> {
                let stems = if req.save_stems
                    && req.vocal_mode == vellum_core::VocalIsolationMode::FullVocals
                {
                    let parent = vellum_core::platform::data_dir().join("audio-stems");
                    let directory = super::export_folder::create_dir_in(&parent, "audio", "stems")
                        .map_err(|error| format!("Cannot open the audio stems folder: {error}"))?;
                    let name = req.input.file_name().unwrap_or("audio".as_ref());
                    req.output_base = Some(directory.path().join(name));
                    Some(directory)
                } else {
                    None
                };
                let mut result = transcribe_for_project(&req, &cancel, |event| {
                    if !cancel.load(Ordering::Relaxed) {
                        let _ = tx.send(BgMessage::Pipeline(event));
                        notify();
                    }
                })
                .map_err(|error| format!("{error:#}"))?;

                if result.segments.is_empty() {
                    return Err("Whisper did not find any subtitle cues.".into());
                }
                if auto_tr && !cancel.load(Ordering::Relaxed) {
                    let _ = tx.send(BgMessage::Pipeline(ProgressEvent::Stage(format!(
                        "Auto-translating into {}...",
                        tr_cfg.target.display_name()
                    ))));
                    notify();
                    match translate_segments_cancellable(
                        &result.segments,
                        &tr_cfg,
                        Some(&cancel),
                        |_, _, _| {},
                    ) {
                        Ok(pairs) => {
                            for (id, translation) in pairs {
                                if let Some(cue) =
                                    result.segments.iter_mut().find(|cue| cue.index == id)
                                {
                                    if vellum_core::glossary::is_quran_or_religious_recitation(
                                        &translation,
                                    ) {
                                        cue.is_music = false;
                                    }
                                    cue.translation = Some(translation);
                                }
                            }
                        }
                        Err(error) if !cancel.load(Ordering::Relaxed) => {
                            let _ = tx.send(BgMessage::TranscriptionTranslationFailed(format!(
                                "{error:#}"
                            )));
                        }
                        Err(_) => {}
                    }
                }
                if cancel.load(Ordering::Relaxed) {
                    return Err("Transcription cancelled".into());
                }
                if let (Some(directory), Some(base)) = (stems, req.output_base.as_ref()) {
                    result.saved_files.extend(
                        [
                            base.with_extension("vocals.wav"),
                            base.with_extension("music.wav"),
                        ]
                        .into_iter()
                        .filter(|path| path.is_file()),
                    );
                    if !result.saved_files.is_empty() {
                        let _ = directory.keep();
                    }
                }
                Ok(result)
            })();

            let message = match result {
                Ok(result) => BgMessage::Pipeline(ProgressEvent::Finished(result)),
                Err(_) if cancel.load(Ordering::Relaxed) => BgMessage::TranscriptionCancelled,
                Err(error) => BgMessage::Pipeline(ProgressEvent::Failed(error)),
            };
            let _ = tx.send(message);
            notify();
        });
    }

    pub fn cancel_transcription(&mut self) {
        if let Some(cancel) = &self.transcription_cancel {
            cancel.store(true, Ordering::Relaxed);
            self.toast = Some("Stopping after the current processing step…".into());
        }
    }

    pub fn export_current(&mut self, format: OutputFormat) {
        self.export_for_track(format, BurnTrackMode::OriginalOnly);
    }

    pub fn export_translated_srt(&mut self) {
        let track = if self.settings.bilingual_export {
            BurnTrackMode::Bilingual
        } else {
            BurnTrackMode::TranslatedOnly
        };
        self.export_for_track(OutputFormat::Srt, track);
    }

    pub fn open_output_folder(&mut self) {
        let dir = self
            .saved_files
            .last()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .or_else(|| {
                let raw = self.input_path.text.trim();
                if raw.is_empty() {
                    None
                } else {
                    Path::new(raw).parent().map(Path::to_path_buf)
                }
            })
            .unwrap_or_else(|| self.project_root.clone());

        let _ = vellum_core::platform::open_path(&dir);
        self.toast = Some(format!("Opened {}", dir.display()));
    }
}
