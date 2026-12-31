use super::types::{pick_dialog, save_dialog};
use super::{BgMessage, JobStatus, State};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, mpsc};
use vellum_core::downloads::{DownloadableId, delete_installed_item};
use vellum_core::glossary::save_custom_bibles;
use vellum_core::series_memory::import_all_series_memories;

impl State {
    // ─── Tab 12: Recommended Commercial Pack Download & Delete Model ─────────

    pub fn download_recommended_pack(&mut self) {
        if self.is_running() || self.download_running {
            return;
        }
        self.refresh_model_health();
        let missing = self.deps.missing_recommended_pack_ids();
        if !missing.is_empty() {
            self.start_download_batch(missing);
        } else if let Some(issue) = self.transcription_setup_issue() {
            self.status = JobStatus::SetupRequired(issue);
            self.toast = None;
        } else {
            self.toast = Some("Recommended models and fonts are installed.".into());
        }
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
        let exe = std::env::current_exe().unwrap_or_else(|_| self.project_root.join("bin/vellum"));
        let xdg_data = std::env::var("XDG_DATA_HOME")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
                PathBuf::from(home).join(".local/share")
            });
        let app_dir = xdg_data.join("applications");
        let icons_root = xdg_data.join("icons/hicolor");
        if let Err(e) = std::fs::create_dir_all(&app_dir) {
            self.toast = Some(format!("Launcher install failed: {e}"));
            return;
        }
        for (size_dir, asset) in [
            ("16x16", "vellum-16.png"),
            ("32x32", "vellum-32.png"),
            ("48x48", "vellum-48.png"),
            ("64x64", "vellum-64.png"),
            ("128x128", "vellum-128.png"),
            ("256x256", "vellum-256.png"),
            ("512x512", "vellum-512.png"),
        ] {
            let dir = icons_root.join(size_dir).join("apps");
            if std::fs::create_dir_all(&dir).is_ok() {
                let src = self.project_root.join("assets").join(asset);
                if src.is_file() {
                    let _ = std::fs::copy(src, dir.join("vellum.png"));
                }
            }
        }
        let scalable_dir = icons_root.join("scalable/apps");
        if std::fs::create_dir_all(&scalable_dir).is_ok() {
            let svg = self.project_root.join("assets/vellum.svg");
            if svg.is_file() {
                let _ = std::fs::copy(svg, scalable_dir.join("vellum.svg"));
            }
        }
        let desktop_file = app_dir.join("vellum.desktop");
        let body = format!(
            "[Desktop Entry]\n\
             Type=Application\n\
             Name=Vellum\n\
             GenericName=Enterprise Subtitle & Localization Suite\n\
             Comment=Universal GPU transcription (99 languages), AI localization, .ASS mastering & MP4 burn-in\n\
             Exec=\"{}\" %F\n\
             Icon=vellum\n\
             Terminal=false\n\
             Categories=AudioVideo;Video;AudioVideoEditing;\n\
             MimeType=video/mp4;video/x-matroska;video/webm;application/x-subrip;text/x-ssa;\n\
             StartupWMClass=vellum\n",
            exe.display()
        );
        match std::fs::write(&desktop_file, body) {
            Ok(()) => {
                let _ = Command::new("update-desktop-database")
                    .arg(&app_dir)
                    .spawn();
                let _ = Command::new("gtk-update-icon-cache")
                    .args(["-f", "-t"])
                    .arg(&icons_root)
                    .spawn();
                self.toast = Some(format!(
                    "Installed Vellum to App Menu ✓ ({})",
                    desktop_file.display()
                ));
            }
            Err(e) => self.toast = Some(format!("Failed writing .desktop file: {e}")),
        }
    }

    // ─── Portable Studio Profile (.vellumprofile) & Version Check ───────────────

    pub fn pick_export_profile(&mut self) {
        if self.rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let waker = Arc::clone(&self.waker);
        std::thread::spawn(move || {
            let picked = save_dialog(
                "Export Full Studio Profile (.vellumprofile)",
                "vellum.vellumprofile",
                &["*.vellumprofile", "*.json"],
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
                "Import Studio Profile (.vellumprofile)",
                false,
                &["Vellum Profile | *.vellumprofile *.cinesubprofile *.diziprofile *.json"],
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
        match self
            .settings
            .export_profile_bundle(&self.custom_bibles, path)
        {
            Ok(()) => {
                self.toast = Some(format!(
                    "Exported full portable profile (Settings + Styles + Bibles + Series Memories) to {}",
                    path.display()
                ))
            }
            Err(e) => self.toast = Some(format!("Profile export failed: {e}")),
        }
    }

    pub(super) fn finish_profile_import(&mut self, path: &Path) {
        match crate::settings::AppSettings::import_profile_bundle(path) {
            Ok(bundle) => {
                self.settings = bundle.settings;
                self.settings_dirty = true;
                if let Err(error) = self.persist_settings() {
                    self.toast = Some(error);
                    return;
                }
                if !bundle.custom_bibles.is_empty() {
                    self.custom_bibles = bundle.custom_bibles;
                    let _ = save_custom_bibles(&self.custom_bibles);
                }
                if !bundle.series_memories.is_empty() {
                    import_all_series_memories(&bundle.series_memories);
                }
                self.reload_series_memory();
                self.cache_all_extra_logo_pixels();
                self.sync_settings_editors();
                self.toast = Some(
                    "Imported full Studio Profile (Settings, Styles, Presets, Bibles & Series Memories) ✓"
                        .into(),
                );
            }
            Err(e) => self.toast = Some(format!("Profile import failed: {e}")),
        }
    }
}
