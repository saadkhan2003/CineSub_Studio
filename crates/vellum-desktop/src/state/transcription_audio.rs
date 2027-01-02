use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};

use super::{BgMessage, JobStatus, NavPage, NotifLevel, State};

impl State {
    pub fn start_transcription_audio_export(&mut self) {
        if self.is_running() || self.rx.is_some() {
            return;
        }
        let input = PathBuf::from(self.input_path.text.trim());
        if !input.is_file() || super::types::is_subtitle_file(&input) {
            self.toast = Some("Open a video or audio file before exporting.".into());
            return;
        }
        let vocal_model = self
            .settings
            .resolve_model_path(&self.project_root, &self.settings.vocal_model_path);
        if !vocal_model.is_file() {
            self.status = JobStatus::Error(
                "Install Kim Vocal 2 in Downloads & Setup to export isolated audio.".into(),
            );
            return;
        }

        let cancel = Arc::new(AtomicBool::new(false));
        let initial_prompt = self.whisper_initial_prompt_text();
        let (tx, rx) = mpsc::channel();
        let waker = Arc::clone(&self.waker);
        self.audio_export_cancel = Some(Arc::clone(&cancel));
        self.rx = Some(rx);
        self.status = JobStatus::Running {
            stage: "Exporting transcription audio".into(),
            progress: 0.0,
            detail: "Preparing vocal isolation and loudness leveling".into(),
        };

        std::thread::spawn(move || {
            let send = |message| {
                let _ = tx.send(message);
                if let Ok(waker) = waker.lock()
                    && let Some(wake) = waker.as_ref()
                {
                    wake();
                }
            };
            let result = export_audio(
                &input,
                &vocal_model,
                initial_prompt.as_deref(),
                &cancel,
                |processed_s, duration_s| {
                    send(BgMessage::AudioExportProgress {
                        processed_s,
                        duration_s,
                    });
                },
            );
            send(BgMessage::AudioExportFinished {
                source: input,
                result,
            });
        });
    }

    pub fn cancel_transcription_audio_export(&mut self) {
        if let Some(cancel) = &self.audio_export_cancel {
            cancel.store(true, Ordering::Relaxed);
            self.toast = Some("Stopping the audio export after the current chunk…".into());
        }
    }

    pub fn transcription_audio_output(&self) -> Option<&Path> {
        let (source, output) = self.last_transcription_audio.as_ref()?;
        (source == Path::new(self.input_path.text.trim()) && output.is_file())
            .then_some(output.as_path())
    }

    pub fn open_transcription_audio_folder(&mut self) {
        if let Some(output) = self.transcription_audio_output().map(Path::to_path_buf) {
            self.open_path_in_file_manager(&output);
        }
    }

    pub(super) fn finish_transcription_audio_export(
        &mut self,
        source: PathBuf,
        result: Result<Option<PathBuf>, String>,
    ) {
        self.audio_export_cancel = None;
        match result {
            Ok(Some(output)) => {
                self.status = JobStatus::Done {
                    summary: "Transcription audio ready".into(),
                };
                let detail = format!("Saved {}", output.display());
                self.push_notification(
                    "Transcription audio ready",
                    &detail,
                    NotifLevel::Success,
                    NavPage::Studio,
                );
                self.toast = Some(detail);
                self.last_transcription_audio = Some((source, output));
            }
            Ok(None) => {
                self.status = JobStatus::Idle;
                self.toast = Some("Transcription audio export cancelled.".into());
            }
            Err(error) => {
                self.status = JobStatus::Error(format!("Audio export failed: {error}"));
            }
        }
    }
}

fn export_audio(
    input: &Path,
    vocal_model: &Path,
    initial_prompt: Option<&str>,
    cancel: &AtomicBool,
    mut progress: impl FnMut(f64, f64),
) -> Result<Option<PathBuf>, String> {
    let directory =
        super::export_folder::create_dir(input, "transcription-audio").map_err(|error| {
            format!("Could not create the export folder beside the source: {error}")
        })?;
    let base = super::export_folder::base_in(directory.path(), input);
    let output = base.with_extension("transcription.flac");
    let duration = vellum_core::edit::probe_media_duration_s(input);
    let result =
        vellum_core::audio::export_transcription_audio(input, &output, vocal_model, cancel, |s| {
            progress(s, duration);
        });
    if cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }
    result.map_err(|error| format!("{error:#}"))?;
    if let Some(prompt) = initial_prompt.filter(|text| !text.trim().is_empty()) {
        let prompt_path = base.with_extension("whisper-prompt.txt");
        let _ = std::fs::write(&prompt_path, format!("{}\n", prompt.trim()));
    }
    let _ = directory.keep();
    Ok(Some(output))
}
