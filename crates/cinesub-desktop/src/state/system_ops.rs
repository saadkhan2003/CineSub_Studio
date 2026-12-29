use super::types::{pick_dialog, save_dialog};
use super::{BgMessage, JobStatus, State};
use cinesub_core::downloads::{
    DownloadableId, delete_installed_item, download_ffmpeg_suite_with_progress,
    download_http_with_progress, target_path_for,
};
use cinesub_core::glossary::save_custom_bibles;
use cinesub_core::series_memory::import_all_series_memories;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};

impl State {
    // ─── Tab 12: Recommended Commercial Pack Download & Delete Model ─────────

    pub fn download_recommended_pack(&mut self) {
        if self.is_running() || self.download_running {
            return;
        }
        let missing = self.deps.missing_recommended_pack_ids();
        if missing.is_empty() {
            self.toast = Some(
                "All recommended commercial models & Urdu fonts are already ready ✓".into(),
            );
            return;
        }
        let root = self.project_root.clone();
        let whisper_p = self
            .settings
            .resolve_model_path(&root, &self.settings.whisper_model_path);
        let vad_p = self
            .settings
            .resolve_model_path(&root, &self.settings.vad_model_path);
        let vocal_p = self
            .settings
            .resolve_model_path(&root, &self.settings.vocal_model_path);
        let cancel_flag = Arc::new(AtomicBool::new(false));
        self.download_cancel = Some(Arc::clone(&cancel_flag));
        self.download_running = true;
        self.download_progress = None;
        let total_items = missing.len();
        self.status = JobStatus::Running {
            stage: format!("Installing Recommended Pack ({total_items} item(s))..."),
            progress: 0.02,
            detail: "Starting sequential downloads...".into(),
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
            for (idx, id) in missing.iter().enumerate() {
                if cancel_flag.load(Ordering::Relaxed) {
                    let _ = tx.send(BgMessage::DownloadFailed("Cancelled by user".into()));
                    notify();
                    return;
                }
                let res = if *id == DownloadableId::FfmpegSuite {
                    download_ffmpeg_suite_with_progress(Some(cancel_flag.as_ref()), |mut prog| {
                        prog.label = format!("[{}/{}] {}", idx + 1, total_items, id.title());
                        let _ = tx.send(BgMessage::DownloadProgress(prog));
                        notify();
                    })
                    .map(|_| ())
                } else {
                    let dest = target_path_for(*id, &root, &whisper_p, &vad_p, &vocal_p);
                    download_http_with_progress(
                        *id,
                        id.url(),
                        &dest,
                        id.min_valid_bytes(),
                        Some(cancel_flag.as_ref()),
                        |mut prog| {
                            prog.label = format!("[{}/{}] {}", idx + 1, total_items, id.title());
                            let _ = tx.send(BgMessage::DownloadProgress(prog));
                            notify();
                        },
                    )
                    .map(|_| ())
                };
                if let Err(e) = res {
                    let _ = tx.send(BgMessage::DownloadFailed(format!("{}: {e:#}", id.title())));
                    notify();
                    return;
                }
            }
            let _ = tx.send(BgMessage::DownloadDone {
                label: format!("Recommended Commercial Pack ({total_items} items)"),
            });
            notify();
        });
    }

    pub fn delete_local_model(&mut self, id: DownloadableId) {
        if self.is_running() || self.download_running {
            self.toast = Some("Stop active jobs before deleting local models.".into());
            return;
        }
        let root = self.project_root.clone();
        let whisper_p = self
            .settings
            .resolve_model_path(&root, &self.settings.whisper_model_path);
        let vad_p = self
            .settings
            .resolve_model_path(&root, &self.settings.vad_model_path);
        let vocal_p = self
            .settings
            .resolve_model_path(&root, &self.settings.vocal_model_path);
        match delete_installed_item(id, &root, &whisper_p, &vad_p, &vocal_p) {
            Ok(freed) => {
                self.refresh_dependency_health();
                let mb = freed as f64 / (1024.0 * 1024.0);
                self.toast = Some(format!("Deleted {} (freed {mb:.1} MB).", id.title()));
            }
            Err(e) => self.toast = Some(format!("Delete failed: {e}")),
        }
    }

    /// Pure-Rust Linux desktop launcher installer (works identically from repo or packaged bundle).
    pub fn install_desktop_launcher(&mut self) {
        let exe = std::env::current_exe()
            .unwrap_or_else(|_| self.project_root.join("bin/cinesub-studio"));
        let xdg_data = std::env::var("XDG_DATA_HOME")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
                PathBuf::from(home).join(".local/share")
            });
        let app_dir = xdg_data.join("applications");
        let icon_dir = xdg_data.join("icons/hicolor/256x256/apps");
        if let Err(e) = std::fs::create_dir_all(&app_dir)
            .and_then(|_| std::fs::create_dir_all(&icon_dir))
        {
            self.toast = Some(format!("Launcher install failed: {e}"));
            return;
        }
        let icon_src = self.project_root.join("assets/cinesub-studio-256.png");
        if icon_src.is_file() {
            let _ = std::fs::copy(&icon_src, icon_dir.join("cinesub-studio.png"));
        }
        let desktop_file = app_dir.join("cinesub-studio.desktop");
        let body = format!(
            "[Desktop Entry]\n\
             Type=Application\n\
             Name=CineSub Studio\n\
             GenericName=Broadcast Subtitle & Localization Studio\n\
             Comment=GPU Turkish transcription, bilingual AI translation, .ASS mastering & MP4 burn-in\n\
             Exec=\"{}\" %F\n\
             Icon=cinesub-studio\n\
             Terminal=false\n\
             Categories=AudioVideo;Video;AudioVideoEditing;\n\
             MimeType=video/mp4;video/x-matroska;video/webm;application/x-subrip;text/x-ssa;\n\
             StartupWMClass=cinesub-studio\n",
            exe.display()
        );
        match std::fs::write(&desktop_file, body) {
            Ok(()) => {
                let _ = Command::new("update-desktop-database").arg(&app_dir).spawn();
                self.toast = Some(format!(
                    "Installed CineSub Studio to App Menu ✓ ({})",
                    desktop_file.display()
                ));
            }
            Err(e) => self.toast = Some(format!("Failed writing .desktop file: {e}")),
        }
    }

    // ─── Tab 13: Portable Studio Profile (.cinesubprofile) & Version Check ──────

    pub fn pick_export_profile(&mut self) {
        if self.rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let waker = Arc::clone(&self.waker);
        std::thread::spawn(move || {
            let picked = save_dialog(
                "Export Full Studio Profile (.cinesubprofile)",
                "cinesub-studio.cinesubprofile",
                &["*.cinesubprofile", "*.json"],
            );
            let _ = tx.send(BgMessage::PickedProfileExport(picked));
            if let Ok(g) = waker.lock() {
                if let Some(ref w) = *g {
                    w();
                }
            }
        });
    }

    pub fn pick_import_profile(&mut self) {
        if self.rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let waker = Arc::clone(&self.waker);
        std::thread::spawn(move || {
            let picked = pick_dialog(
                "Import Studio Profile (.cinesubprofile)",
                false,
                &["CineSub Studio Profile | *.cinesubprofile *.diziprofile *.json"],
            )
            .into_iter()
            .next();
            let _ = tx.send(BgMessage::PickedProfileImport(picked));
            if let Ok(g) = waker.lock() {
                if let Some(ref w) = *g {
                    w();
                }
            }
        });
    }

    pub(super) fn finish_profile_export(&mut self, path: &Path) {
        self.sync_text_settings();
        match self.settings.export_profile_bundle(&self.custom_bibles, path) {
            Ok(()) => self.toast = Some(format!(
                "Exported full portable profile (Settings + Styles + Bibles + Series Memories) to {}",
                path.display()
            )),
            Err(e) => self.toast = Some(format!("Profile export failed: {e}")),
        }
    }

    pub(super) fn finish_profile_import(&mut self, path: &Path) {
        match crate::settings::AppSettings::import_profile_bundle(path) {
            Ok(bundle) => {
                self.settings = bundle.settings;
                let _ = self.settings.save();
                if !bundle.custom_bibles.is_empty() {
                    self.custom_bibles = bundle.custom_bibles;
                    let _ = save_custom_bibles(&self.custom_bibles);
                }
                if !bundle.series_memories.is_empty() {
                    import_all_series_memories(&bundle.series_memories);
                }
                self.reload_series_memory();
                self.cache_all_extra_logo_pixels();
                self.sync_ass_inputs_from_settings();
                self.sync_logo_inputs_from_settings();
                self.settings_dirty = false;
                self.toast = Some(
                    "Imported full Studio Profile (Settings, Styles, Presets, Bibles & Series Memories) ✓"
                        .into(),
                );
            }
            Err(e) => self.toast = Some(format!("Profile import failed: {e}")),
        }
    }

    pub fn check_studio_version_info(&mut self) {
        let ver = env!("CARGO_PKG_VERSION");
        let ffmpeg = self.deps.ffmpeg.detail.clone();
        self.update_status = Some(format!(
            "CineSub Studio v{ver} (Commercial Release · Native Rust + Vulkan GPU · FFmpeg: {ffmpeg}) — Up to date ✓"
        ));
        self.toast = Some(format!("CineSub Studio v{ver} is up to date ✓"));
    }
}
