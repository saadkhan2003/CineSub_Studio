use super::types::{load_logo_pixels_from_path, pick_dialog, save_dialog};
use super::{BgMessage, JobStatus, State};
use crate::settings::NamedLogoPreset;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, mpsc};
use vellum_core::edit::{
    LogoPlacementMode, LogoPosition, RenderExtraOptions,
    burn_subtitles_and_logo_with_render_options, default_burn_mp4_path,
};
use vellum_core::subtitle::{
    AssStyleConfig, BurnTrackMode, export_ass_style_template, import_ass_style_template,
};

impl State {
    pub fn open_assa_tab(&mut self, tab: super::AssaDesignTab) {
        if tab != self.assa_tab {
            self.assa_tab = tab;
            self.ass_color_target = None;
            self.font_picker.open = false;
        }
    }

    // ─── Universal Design Undo / Redo (ASSA Styles, Logo, Extra Layers & Masks) ──

    pub fn capture_design_snapshot(&self, label: &str) -> super::DesignSnapshot {
        super::DesignSnapshot {
            label: label.to_string(),
            ass_style: self.settings.ass_style.clone(),
            logo: self.settings.logo.clone(),
            extra_logos: self.settings.extra_logos.clone(),
            blur_masks: self.settings.blur_masks.clone(),
        }
    }

    pub fn push_design_undo(&mut self, label: &str) {
        let snap = self.capture_design_snapshot(label);
        self.push_design_undo_snapshot(snap);
    }

    pub fn push_design_undo_snapshot(&mut self, snap: super::DesignSnapshot) {
        self.design_undo_stack.push(snap);
        if self.design_undo_stack.len() > 80 {
            self.design_undo_stack.remove(0);
        }
        self.design_redo_stack.clear();
    }

    pub fn undo_design(&mut self) -> bool {
        let Some(prev) = self.design_undo_stack.pop() else {
            return false;
        };
        let lbl = prev.label.clone();
        let cur = self.capture_design_snapshot(&lbl);
        self.design_redo_stack.push(cur);
        self.settings.ass_style = prev.ass_style;
        self.settings.logo = prev.logo;
        self.settings.extra_logos = prev.extra_logos;
        self.settings.blur_masks = prev.blur_masks;
        self.sync_ass_inputs_from_settings();
        self.sync_logo_inputs_from_settings();
        if self
            .plate_logo_slot
            .is_some_and(|i| i >= self.settings.extra_logos.len())
        {
            self.select_plate_logo(None);
        }
        self.sync_plate_color();
        self.cache_all_extra_logo_pixels();
        self.ass_number_drafts.clear();
        self.settings_dirty = true;
        self.mark_project_unsaved();
        self.toast = Some(format!(
            "Reverted \"{lbl}\" ({} design step{} left)",
            self.design_undo_stack.len(),
            if self.design_undo_stack.len() == 1 {
                ""
            } else {
                "s"
            }
        ));
        true
    }

    pub fn redo_design(&mut self) -> bool {
        let Some(next) = self.design_redo_stack.pop() else {
            return false;
        };
        let lbl = next.label.clone();
        let cur = self.capture_design_snapshot(&lbl);
        self.design_undo_stack.push(cur);
        self.settings.ass_style = next.ass_style;
        self.settings.logo = next.logo;
        self.settings.extra_logos = next.extra_logos;
        self.settings.blur_masks = next.blur_masks;
        self.sync_ass_inputs_from_settings();
        self.sync_logo_inputs_from_settings();
        if self
            .plate_logo_slot
            .is_some_and(|i| i >= self.settings.extra_logos.len())
        {
            self.select_plate_logo(None);
        }
        self.sync_plate_color();
        self.cache_all_extra_logo_pixels();
        self.ass_number_drafts.clear();
        self.settings_dirty = true;
        self.mark_project_unsaved();
        self.toast = Some(format!(
            "Redid \"{lbl}\" ({} left)",
            self.design_redo_stack.len()
        ));
        true
    }

    pub fn reset_ass_style_defaults(&mut self) {
        self.push_design_undo("Reset .ASS Style");
        self.settings.ass_style = AssStyleConfig::default();
        self.sync_ass_inputs_from_settings();
        self.ass_number_drafts.clear();
        self.number_prev_values.clear();
        self.settings_dirty = true;
        self.mark_project_unsaved();
        self.toast = Some("Reset .ASS style to defaults (Ctrl+Z to undo).".into());
    }

    // ─── Tab 4: ASSA Commercial Presets & .ASS Template Import / Export ──────

    pub fn apply_builtin_ass_preset(&mut self, name: &str, style: AssStyleConfig) {
        self.push_design_undo(&format!("Preset: {name}"));
        self.settings.ass_style = style;
        self.sync_ass_inputs_from_settings();
        self.ass_number_drafts.clear();
        self.settings_dirty = true;
        self.mark_project_unsaved();
        self.toast = Some(format!(
            "Applied commercial .ASS preset: {name} (Ctrl+Z to undo)"
        ));
    }

    pub fn pick_export_ass_template(&mut self) {
        if self.rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let waker = Arc::clone(&self.waker);
        std::thread::spawn(move || {
            let picked = save_dialog("Export .ASS Style Template", "vellum-style.ass", &["*.ass"]);
            let _ = tx.send(BgMessage::PickedAssExport(picked));
            if let Ok(g) = waker.lock() {
                if let Some(ref w) = *g {
                    w();
                }
            }
        });
    }

    pub fn pick_import_ass_template(&mut self) {
        if self.rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let waker = Arc::clone(&self.waker);
        std::thread::spawn(move || {
            let picked = pick_dialog(
                "Import .ASS Style Template",
                false,
                &["ASS Subtitle / Style | *.ass *.ssa"],
            )
            .into_iter()
            .next();
            let _ = tx.send(BgMessage::PickedAssImport(picked));
            if let Ok(g) = waker.lock() {
                if let Some(ref w) = *g {
                    w();
                }
            }
        });
    }

    pub(super) fn finish_ass_template_export(&mut self, path: &Path) {
        self.sync_text_settings();
        match export_ass_style_template(&self.settings.ass_style, path) {
            Ok(()) => self.toast = Some(format!("Exported .ASS template to {}", path.display())),
            Err(e) => self.toast = Some(format!("Export failed: {e}")),
        }
    }

    pub(super) fn finish_ass_template_import(&mut self, path: &Path) {
        match import_ass_style_template(path) {
            Ok(style) => {
                self.settings.ass_style = style;
                self.sync_ass_inputs_from_settings();
                self.settings_dirty = true;
                self.mark_project_unsaved();
                self.toast = Some(format!("Imported .ASS style from {}", path.display()));
            }
            Err(e) => self.toast = Some(format!("Import failed: {e}")),
        }
    }

    // ─── Tab 5: Logo Presets, Extra Watermark Layers & Mask Keyframes ────────

    pub fn save_named_logo_preset(&mut self) {
        let name = self.logo_preset_name_input.text.trim().to_string();
        let name = if name.is_empty() {
            format!(
                "Channel Logo {}",
                self.settings.saved_logo_presets.len() + 1
            )
        } else {
            name
        };
        if let Some(existing) = self
            .settings
            .saved_logo_presets
            .iter_mut()
            .find(|p| p.name.eq_ignore_ascii_case(&name))
        {
            existing.logo = self.settings.logo.clone();
        } else {
            self.settings.saved_logo_presets.push(NamedLogoPreset {
                name: name.clone(),
                logo: self.settings.logo.clone(),
            });
        }
        self.logo_preset_name_input.replace_text(String::new());
        if let Err(error) = self.persist_settings() {
            self.toast = Some(error);
            return;
        }
        self.toast = Some(format!("Saved logo preset: {name}"));
    }

    pub fn apply_named_logo_preset(&mut self, idx: usize) {
        if let Some(preset) = self.settings.saved_logo_presets.get(idx).cloned() {
            self.settings.logo = preset.logo.clone();
            if !preset.logo.logo_path.trim().is_empty() {
                let p = PathBuf::from(preset.logo.logo_path.trim());
                if p.is_file() {
                    if let Some((px, asp, bounds)) = load_logo_pixels_from_path(&p, 512) {
                        self.logo_pixels = Some(px);
                        self.logo_aspect = asp;
                        self.settings.logo.logo_visible_bounds = bounds;
                    }
                }
            }
            self.sync_logo_inputs_from_settings();
            self.sync_plate_color();
            self.settings_dirty = true;
            self.mark_project_unsaved();
            self.toast = Some(format!("Applied logo preset: {}", preset.name));
        }
    }

    pub fn delete_named_logo_preset(&mut self, idx: usize) {
        if idx < self.settings.saved_logo_presets.len() {
            let removed = self.settings.saved_logo_presets.remove(idx);
            if let Err(error) = self.persist_settings() {
                self.toast = Some(error);
                return;
            }
            self.toast = Some(format!("Deleted logo preset: {}", removed.name));
        }
    }

    pub fn cache_extra_logo_pixels(&mut self, path: &str) {
        let trimmed = path.trim();
        if trimmed.is_empty() || self.extra_logo_pixels.contains_key(trimmed) {
            return;
        }
        let p = Path::new(trimmed);
        if p.is_file() {
            if let Some((px, asp, bounds)) = load_logo_pixels_from_path(p, 512) {
                self.extra_logo_pixels
                    .insert(trimmed.to_string(), (px, asp, bounds));
            }
        }
    }

    pub fn cache_all_extra_logo_pixels(&mut self) {
        let paths: Vec<String> = self
            .settings
            .extra_logos
            .iter()
            .map(|l| l.logo_path.clone())
            .collect();
        for p in paths {
            self.cache_extra_logo_pixels(&p);
        }
        let primary_path = self.settings.logo.logo_path.trim().to_string();
        let primary_bounds = self.settings.logo.logo_visible_bounds;
        for ex in &mut self.settings.extra_logos {
            let path = ex.logo_path.trim().to_string();
            if let Some((_, _, bounds)) = self.extra_logo_pixels.get(&path) {
                ex.logo_visible_bounds = *bounds;
            } else if !path.is_empty() && path == primary_path {
                ex.logo_visible_bounds = primary_bounds;
            }
        }
    }

    pub fn add_extra_logo_slot(&mut self) {
        let mut extra = self.settings.logo.clone();
        extra.enabled = true;
        extra.placement_mode = LogoPlacementMode::Anchor;
        extra.position = match self.settings.extra_logos.len() % 4 {
            0 => LogoPosition::BottomLeft,
            1 => LogoPosition::TopLeft,
            2 => LogoPosition::BottomRight,
            _ => LogoPosition::TopCenter,
        };
        extra.scale_pct = 8;
        extra.opacity_pct = 82;
        self.cache_extra_logo_pixels(&extra.logo_path);
        self.settings.extra_logos.push(extra);
        self.select_plate_logo(Some(self.settings.extra_logos.len() - 1));
        self.settings_dirty = true;
        self.mark_project_unsaved();
        self.toast = Some(format!(
            "Added watermark layer L{} — click Img or Pos to customize!",
            self.settings.extra_logos.len() + 1
        ));
    }

    pub fn pick_extra_logo_image(&mut self, idx: usize) {
        if self.rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let waker = Arc::clone(&self.waker);
        std::thread::spawn(move || {
            let picked = pick_dialog(
                "Choose Secondary Watermark Image",
                false,
                &["Images | *.png *.webp *.jpg *.jpeg *.svg"],
            )
            .into_iter()
            .next();
            let _ = tx.send(BgMessage::PickedExtraLogo(idx, picked));
            if let Ok(g) = waker.lock() {
                if let Some(ref w) = *g {
                    w();
                }
            }
        });
    }

    pub(super) fn finish_pick_extra_logo(&mut self, idx: usize, path: &Path) {
        let raw = path.to_string_lossy().into_owned();
        self.cache_extra_logo_pixels(&raw);
        let bounds = self
            .extra_logo_pixels
            .get(&raw)
            .map(|(_, _, bounds)| *bounds);
        if let Some(lg) = self.settings.extra_logos.get_mut(idx) {
            lg.logo_path = raw;
            if let Some(bounds) = bounds {
                lg.logo_visible_bounds = bounds;
            }
            lg.enabled = true;
            self.settings_dirty = true;
            self.mark_project_unsaved();
            self.toast = Some(format!("Updated watermark layer L{} image.", idx + 2));
        }
    }

    pub fn toggle_extra_logo_enabled(&mut self, idx: usize) {
        if let Some(lg) = self.settings.extra_logos.get_mut(idx) {
            lg.enabled = !lg.enabled;
            self.settings_dirty = true;
            self.mark_project_unsaved();
        }
    }

    pub fn cycle_extra_logo_position(&mut self, idx: usize) {
        if let Some(lg) = self.settings.extra_logos.get_mut(idx) {
            lg.placement_mode = LogoPlacementMode::Anchor;
            let corners = [
                LogoPosition::TopLeft,
                LogoPosition::TopRight,
                LogoPosition::BottomLeft,
                LogoPosition::BottomRight,
                LogoPosition::BottomCenter,
                LogoPosition::TopCenter,
            ];
            let cur = corners.iter().position(|&c| c == lg.position).unwrap_or(0);
            lg.position = corners[(cur + 1) % corners.len()];
            self.settings_dirty = true;
            self.mark_project_unsaved();
        }
    }

    pub fn adjust_extra_logo_scale(&mut self, idx: usize, delta: i32) {
        if let Some(lg) = self.settings.extra_logos.get_mut(idx) {
            lg.size_mode = vellum_core::edit::LogoSizeMode::PercentWidth;
            lg.scale_pct = (lg.scale_pct as i32 + delta).clamp(3, 40) as u32;
            self.settings_dirty = true;
            self.mark_project_unsaved();
        }
    }

    pub fn remove_extra_logo_slot(&mut self, idx: usize) {
        if idx < self.settings.extra_logos.len() {
            self.settings.extra_logos.remove(idx);
            self.select_plate_logo(None);
            self.settings_dirty = true;
            self.mark_project_unsaved();
        }
    }

    // ─── Tab 6: 10-Second Test Clip Render, Platform Tags & Intro/Outro ──────

    pub fn suggested_platform_burn_path(&self, media: &Path, track: BurnTrackMode) -> PathBuf {
        let base = default_burn_mp4_path(media, track);
        let tag = self.settings.export_platform.file_tag();
        if tag.is_empty() {
            return base;
        }
        let stem = base
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("output");
        base.with_file_name(format!("{stem}{tag}.mp4"))
    }

    pub fn pick_intro_clip(&mut self) {
        if self.rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let waker = Arc::clone(&self.waker);
        std::thread::spawn(move || {
            let picked = pick_dialog(
                "Choose Channel Intro Clip",
                false,
                &["Video Files | *.mp4 *.mkv *.mov *.webm"],
            )
            .into_iter()
            .next();
            let _ = tx.send(BgMessage::PickedIntroClip(picked));
            if let Ok(g) = waker.lock() {
                if let Some(ref w) = *g {
                    w();
                }
            }
        });
    }

    pub fn pick_outro_clip(&mut self) {
        if self.rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let waker = Arc::clone(&self.waker);
        std::thread::spawn(move || {
            let picked = pick_dialog(
                "Choose Channel Outro Clip",
                false,
                &["Video Files | *.mp4 *.mkv *.mov *.webm"],
            )
            .into_iter()
            .next();
            let _ = tx.send(BgMessage::PickedOutroClip(picked));
            if let Ok(g) = waker.lock() {
                if let Some(ref w) = *g {
                    w();
                }
            }
        });
    }

    pub fn render_10s_test_clip(&mut self) {
        if self.is_running() || self.rx.is_some() {
            self.toast = Some("Finish the active job before rendering a test clip.".into());
            return;
        }
        let media = PathBuf::from(self.input_path.text.trim());
        if !media.is_file() {
            self.toast = Some("Load a video file first.".into());
            return;
        }
        let dur = self.effective_duration_s().max(1.0);
        let start_s = (self.player_time_s - 2.0).clamp(0.0, (dur - 1.0).max(0.0));
        let end_s = (start_s + 10.0).min(dur);
        let prev_dir = vellum_core::storage::previews_dir();
        let _ = std::fs::create_dir_all(&prev_dir);
        let out_mp4 = prev_dir.join(format!(
            "vellum_test10s_{}.mp4",
            media.file_stem().and_then(|s| s.to_str()).unwrap_or("clip")
        ));
        self.render_burn_mp4_direct(out_mp4, Some((start_s, end_s)), None);
    }

    pub(super) fn current_render_extra_options(
        &self,
        clip_range_s: Option<(f64, f64)>,
    ) -> RenderExtraOptions {
        let extra_logos = self
            .settings
            .extra_logos
            .iter()
            .filter(|l| l.enabled && !l.logo_path.trim().is_empty())
            .map(|l| {
                let (asp, bounds) = self
                    .extra_logo_pixels
                    .get(l.logo_path.trim())
                    .map(|(_, a, b)| (*a, Some(*b)))
                    .unwrap_or((self.logo_aspect, None));
                let mut logo = l.clone();
                if let Some(bounds) = bounds {
                    logo.logo_visible_bounds = bounds;
                }
                (logo, asp)
            })
            .collect();
        let social_karaoke = if self.settings.export_platform
            == vellum_core::edit::ExportPlatformPreset::Vertical9x16
            && self.settings.use_social_karaoke_on_9x16
        {
            Some((
                self.settings.social_caption_style,
                self.settings.target_lang,
            ))
        } else {
            None
        };
        RenderExtraOptions {
            platform: self.settings.export_platform,
            normalize_loudness: self.settings.normalize_loudness,
            clip_range_s,
            extra_logos,
            intro_clip_path: (!self.settings.intro_clip_path.trim().is_empty())
                .then(|| PathBuf::from(self.settings.intro_clip_path.trim())),
            outro_clip_path: (!self.settings.outro_clip_path.trim().is_empty())
                .then(|| PathBuf::from(self.settings.outro_clip_path.trim())),
            social_karaoke,
        }
    }

    pub(super) fn render_burn_mp4_direct(
        &mut self,
        output_path: PathBuf,
        clip_range_s: Option<(f64, f64)>,
        managed_output_dir: Option<tempfile::TempDir>,
    ) {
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
        let extra = self.current_render_extra_options(clip_range_s);
        let threads = self.settings.threads;

        let cancel_flag = Arc::new(AtomicBool::new(false));
        self.burn_cancel = Some(Arc::clone(&cancel_flag));
        self.burn_running = true;
        self.burn_progress = None;
        self.toast = None;
        self.status = JobStatus::Running {
            stage: if clip_range_s.is_some() {
                "Rendering 10s Test Clip...".into()
            } else {
                format!(
                    "Rendering MP4 ({} · {})...",
                    track.short_label(),
                    extra.platform.label()
                )
            },
            progress: 0.02,
            detail: format!("Starting {} ({})...", encoder.label(), quality.label()),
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
            let result = burn_subtitles_and_logo_with_render_options(
                &media_path,
                &output_path,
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
            );
            match result {
                Ok(out) => {
                    if let Some(directory) = managed_output_dir {
                        let _ = directory.keep();
                    }
                    let _ = tx.send(BgMessage::BurnDone(out));
                }
                Err(e) => {
                    drop(managed_output_dir);
                    let _ = tx.send(BgMessage::BurnFailed(format!("{e:#}")));
                }
            }
            notify();
        });
    }

    /// Returns true if the last rendered video is an ephemeral 10s preview clip inside Tier 3 cache.
    pub fn has_ephemeral_test_clip(&self) -> bool {
        let previews_dir = vellum_core::storage::previews_dir();
        self.last_rendered_video
            .as_ref()
            .is_some_and(|p| p.is_file() && p.starts_with(&previews_dir))
    }

    /// Permanently saves the ephemeral 10s test clip to a user-chosen path via native Save dialog.
    pub fn save_last_test_clip_as(&mut self) {
        let Some(src) = self.last_rendered_video.clone().filter(|p| p.is_file()) else {
            self.toast = Some("Render a 10s Test Clip first.".into());
            return;
        };
        let default_name = src
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("test_clip_10s.mp4");
        let picked = save_dialog(
            "Save 10s Preview Clip Permanently",
            default_name,
            &["*.mp4"],
        );
        if let Some(dest) = picked {
            match std::fs::copy(&src, &dest) {
                Ok(_) => {
                    self.last_rendered_video = Some(dest.clone());
                    self.toast = Some(format!("Saved clip permanently → {}", dest.display()));
                }
                Err(e) => {
                    self.toast = Some(format!("Failed saving clip: {e}"));
                }
            }
        }
    }

    /// Losslessly muxes Original (+ Translated if present) soft-subtitle `mov_text` tracks into MP4.
    pub fn start_remux_mp4(&mut self) {
        self.choose_video_export_destination(super::video_export::VideoExportKind::SoftMp4);
    }

    pub(super) fn render_remux_mp4(
        &mut self,
        destination: super::video_export::VideoExportDestination,
    ) {
        self.sync_selected_editor_to_cue();
        let media = PathBuf::from(self.input_path.text.trim());
        let segments = self.segments.clone();
        let track = self.settings.burn_track_mode;
        let external = PathBuf::from(self.settings.burn_external_sub_path.trim());
        let wrap = self.settings.max_wrap_chars;
        let lang = self.settings.target_lang.code();
        let cancel = Arc::new(AtomicBool::new(false));
        self.burn_running = true;
        self.burn_cancel = Some(Arc::clone(&cancel));
        self.burn_progress = None;
        self.status = JobStatus::Running {
            stage: format!("Muxing Soft-Sub MP4 ({})", track.short_label()),
            progress: 0.4,
            detail: "Copying video and audio with a selectable subtitle track".into(),
        };
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let waker = Arc::clone(&self.waker);

        std::thread::spawn(move || {
            let result = destination.write(|work| {
                let subtitles = if track == BurnTrackMode::ExternalFile {
                    vellum_core::subtitle::parse_any_subtitle(&external)
                        .map_err(|error| format!("Cannot read {}: {error:#}", external.display()))?
                } else {
                    vellum_core::subtitle::segments_for_track(&segments, track)
                };
                let lang = (track == BurnTrackMode::TranslatedOnly).then_some(lang);
                vellum_core::edit::remux_soft_subtitles_mp4(
                    &media, work, &subtitles, wrap, lang, &cancel,
                )
                .map_err(|error| format!("{error:#}"))
            });
            let _ = tx.send(match result {
                Ok(path) => BgMessage::BurnDone(path),
                Err(error) => BgMessage::BurnFailed(error),
            });
            if let Ok(wake) = waker.lock()
                && let Some(wake) = wake.as_ref()
            {
                wake();
            }
        });
    }

    fn review_export_meta(&self) -> vellum_core::edit::ReviewExportMeta {
        let fname = self.active_filename();
        let title = Path::new(&fname)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Subtitle Project")
            .to_string();
        vellum_core::edit::ReviewExportMeta {
            title,
            media_filename: fname,
            duration_s: self.effective_duration_s(),
            source_lang_label: self.settings.source_lang.label().to_string(),
            target_lang: self.settings.target_lang,
            series_label: self
                .active_custom_bible
                .clone()
                .unwrap_or_else(|| self.series.display_name().to_string()),
            app_version: env!("CARGO_PKG_VERSION").to_string(),
        }
    }

    /// Exports a standalone, interactive HTML5 Client Proof Sheet (searchable, print-to-PDF,
    /// editable reviewer notes with CSV download).
    pub fn export_review_html(&mut self) {
        if self.segments.is_empty() {
            self.toast = Some("No subtitles loaded to export a Review Sheet.".into());
            return;
        }
        self.sync_selected_editor_to_cue();
        let stem = Path::new(&self.active_filename())
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("subtitles")
            .to_string();
        let default_name = format!("{stem}_review.html");
        let Some(dest) = save_dialog(
            "Export Interactive Client Review Sheet (.HTML)",
            &default_name,
            &["*.html"],
        ) else {
            return;
        };
        let meta = self.review_export_meta();
        let has_tr = self.segments.iter().any(|c| {
            c.translation
                .as_deref()
                .is_some_and(|t| !t.trim().is_empty())
        });
        let qc = vellum_core::edit::analyze_qc_for_lang(
            &self.segments,
            self.settings.target_lang,
            has_tr,
        );
        let html = vellum_core::edit::build_review_html(&self.segments, &meta, &qc);
        match vellum_core::platform::atomic_write(&dest, html.as_bytes()) {
            Ok(()) => {
                if !self.saved_files.iter().any(|p| p == &dest) {
                    self.saved_files.push(dest.clone());
                }
                self.toast = Some(format!(
                    "Exported Interactive Review Sheet → {}",
                    dest.display()
                ));
                self.push_notification(
                    "Review Proof Sheet Exported",
                    format!("{}", dest.display()),
                    super::NotifLevel::Success,
                    super::NavPage::ExportBurn,
                );
            }
            Err(e) => {
                self.toast = Some(format!("Failed exporting Review Sheet: {e}"));
            }
        }
    }

    /// Exports an Excel-ready UTF-8 BOM Studio Review `.CSV` with CPS, speakers, and QC flags.
    pub fn export_review_csv(&mut self) {
        if self.segments.is_empty() {
            self.toast = Some("No subtitles loaded to export Review CSV.".into());
            return;
        }
        self.sync_selected_editor_to_cue();
        let stem = Path::new(&self.active_filename())
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("subtitles")
            .to_string();
        let default_name = format!("{stem}_review.csv");
        let Some(dest) = save_dialog(
            "Export Client Review Spreadsheet (.CSV)",
            &default_name,
            &["*.csv"],
        ) else {
            return;
        };
        let meta = self.review_export_meta();
        let has_tr = self.segments.iter().any(|c| {
            c.translation
                .as_deref()
                .is_some_and(|t| !t.trim().is_empty())
        });
        let qc = vellum_core::edit::analyze_qc_for_lang(
            &self.segments,
            self.settings.target_lang,
            has_tr,
        );
        let csv = vellum_core::edit::build_review_csv(&self.segments, &meta, &qc);
        match vellum_core::platform::atomic_write(&dest, csv.as_bytes()) {
            Ok(()) => {
                if !self.saved_files.iter().any(|p| p == &dest) {
                    self.saved_files.push(dest.clone());
                }
                self.toast = Some(format!("Exported Client Review CSV → {}", dest.display()));
                self.push_notification(
                    "Review CSV Exported",
                    format!("{}", dest.display()),
                    super::NotifLevel::Success,
                    super::NavPage::ExportBurn,
                );
            }
            Err(e) => {
                self.toast = Some(format!("Failed exporting Review CSV: {e}"));
            }
        }
    }

    /// Exports a frame-accurate 9:16 vertical kinetic karaoke `.ASS` script using Whisper word timestamps.
    pub fn export_vertical_karaoke_ass(&mut self, use_translation: bool) {
        if self.segments.is_empty() {
            self.toast = Some("No subtitles loaded to export Karaoke .ASS.".into());
            return;
        }
        self.sync_selected_editor_to_cue();
        let stem = Path::new(&self.active_filename())
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("subtitles")
            .to_string();
        let default_name = format!("{stem}_karaoke_9x16.ass");
        let Some(dest) = save_dialog(
            "Export 9:16 Kinetic Karaoke (.ASS)",
            &default_name,
            &["*.ass"],
        ) else {
            return;
        };
        let ass = vellum_core::subtitle::build_vertical_karaoke_ass(
            &self.segments,
            use_translation,
            self.settings.social_caption_style,
            self.settings.target_lang,
        );
        match vellum_core::platform::atomic_write(&dest, ass.as_bytes()) {
            Ok(()) => {
                if !self.saved_files.iter().any(|p| p == &dest) {
                    self.saved_files.push(dest.clone());
                }
                let aligned = self.segments.iter().filter(|c| !c.words.is_empty()).count();
                self.toast = Some(format!(
                    "Exported 9:16 {} Karaoke .ASS ({aligned}/{} word-aligned) → {}",
                    self.settings.social_caption_style.label(),
                    self.segments.len(),
                    dest.display()
                ));
                self.push_notification(
                    "9:16 Karaoke .ASS Exported",
                    format!(
                        "{aligned}/{} cues word-aligned → {}",
                        self.segments.len(),
                        dest.display()
                    ),
                    super::NotifLevel::Success,
                    super::NavPage::ExportBurn,
                );
            }
            Err(e) => {
                self.toast = Some(format!("Failed exporting Karaoke .ASS: {e}"));
            }
        }
    }
}
