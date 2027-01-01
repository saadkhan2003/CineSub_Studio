use super::types::{DialogKind, run_native_file_dialog};
use super::{
    BgMessage, CompareFilter, ExportPreviewMode, State, StudioViewMode, load_logo_pixels_from_path,
};
use crate::settings::NamedAssPreset;
use rune::Player;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, mpsc};
use vellum_core::edit::{
    CompareReport, LogoOverlayConfig, LogoPlacementMode, MergeSubMode, compare_subtitles,
    merge_subtitles_by_timecode, preview_video_at_cue, render_exact_burn_preview_frame_with_logos,
};
use vellum_core::subtitle::{
    AssStyleConfig, BurnTrackMode, OutputFormat, TranscriptSegment, parse_source_text,
    render_source_text, segments_for_track, write_ass_for_track, write_outputs_with_wrap,
};

impl State {
    // ─── Flexible Pixel / Percent / Free-Drag Logo Watermark Helpers ───────────

    pub fn plate_logo(&self) -> &LogoOverlayConfig {
        self.plate_logo_slot
            .and_then(|index| self.settings.extra_logos.get(index))
            .unwrap_or(&self.settings.logo)
    }

    pub fn plate_logo_mut(&mut self) -> &mut LogoOverlayConfig {
        self.plate_logo_slot
            .and_then(|index| self.settings.extra_logos.get_mut(index))
            .unwrap_or(&mut self.settings.logo)
    }

    pub fn select_plate_logo(&mut self, slot: Option<usize>) {
        self.plate_logo_slot = slot;
        self.ass_number_drafts
            .retain(|key, _| !key.starts_with("lg-bk-"));
        self.number_prev_values
            .retain(|key, _| !key.starts_with("lg-bk-"));
        self.sync_plate_color();
    }

    pub fn sync_plate_color(&mut self) {
        if self
            .plate_logo_slot
            .is_some_and(|i| i >= self.settings.extra_logos.len())
        {
            self.plate_logo_slot = None;
        }
        let hex = self.plate_logo().backing_color_hex.clone();
        self.plate_color_input.replace_text(hex);
    }

    pub fn set_plate_color(&mut self, hex: &str) {
        let Some((r, g, b)) = LogoOverlayConfig::parse_backing_color(hex) else {
            self.toast = Some("Enter a six-digit hex color, such as #1E1E22.".into());
            return;
        };
        let color = format!("#{r:02X}{g:02X}{b:02X}");
        if self.plate_logo().backing_color_hex != color {
            self.push_design_undo("Plate Color");
            self.plate_logo_mut().backing_color_hex = color;
            self.settings_dirty = true;
            self.mark_project_unsaved();
        }
        self.sync_plate_color();
    }

    pub fn toggle_plate_attachment(&mut self) {
        let logo = self.plate_logo();
        let follow = !logo.backing_follow_logo;
        let aspect = self
            .extra_logo_pixels
            .get(logo.logo_path.trim())
            .map_or(self.logo_aspect, |(_, aspect, _)| *aspect);
        let frame = self.video_size;
        self.push_design_undo("Plate Attachment");
        self.plate_logo_mut()
            .set_backing_follow_logo(follow, frame, aspect);
        self.select_plate_logo(self.plate_logo_slot);
        self.settings_dirty = true;
        self.mark_project_unsaved();
    }

    pub fn sync_logo_inputs_from_settings(&mut self) {
        self.logo_x_input
            .replace_text(self.settings.logo.x_px.to_string());
        self.logo_y_input
            .replace_text(self.settings.logo.y_px.to_string());
        self.logo_w_input
            .replace_text(self.settings.logo.width_px.to_string());
        self.logo_h_input
            .replace_text(self.settings.logo.height_px.to_string());
        self.logo_start_input.replace_text(
            self.settings
                .logo
                .start_sec
                .map(|v| v.to_string())
                .unwrap_or_default(),
        );
        self.logo_end_input.replace_text(
            self.settings
                .logo
                .end_sec
                .map(|v| v.to_string())
                .unwrap_or_default(),
        );
    }

    pub(crate) fn finish_logo_canvas_edit(&mut self, cancelled: bool) {
        let Some(super::OverlayCanvasDrag::Logo { original, .. }) = self.overlay_canvas_drag.take()
        else {
            return;
        };
        if cancelled {
            self.settings.logo = original;
            self.sync_logo_inputs_from_settings();
        } else if self.settings.logo != original {
            let mut before = self.capture_design_snapshot("Canvas Logo Edit");
            before.logo = original;
            self.push_design_undo_snapshot(before);
            self.settings_dirty = true;
            self.mark_project_unsaved();
        }
    }

    pub fn nudge_logo_xy(&mut self, dx: i32, dy: i32) {
        let (vw, vh) = self.video_size;
        match self.settings.logo.placement_mode {
            LogoPlacementMode::Anchor => {
                self.settings.logo.offset_x_px =
                    (self.settings.logo.offset_x_px + dx).clamp(-1920, 1920);
                self.settings.logo.offset_y_px =
                    (self.settings.logo.offset_y_px + dy).clamp(-1080, 1080);
            }
            LogoPlacementMode::Pixels => {
                self.settings.logo.x_px = (self.settings.logo.x_px + dx).clamp(-500, vw as i32);
                self.settings.logo.y_px = (self.settings.logo.y_px + dy).clamp(-500, vh as i32);
                self.sync_logo_inputs_from_settings();
            }
            LogoPlacementMode::Percent => {
                let dpx = (dx as f32 / vw.max(160) as f32) * 100.0;
                let dpy = (dy as f32 / vh.max(90) as f32) * 100.0;
                self.settings.logo.x_pct = (self.settings.logo.x_pct + dpx).clamp(0.0, 100.0);
                self.settings.logo.y_pct = (self.settings.logo.y_pct + dpy).clamp(0.0, 100.0);
            }
        }
        self.settings_dirty = true;
    }

    pub fn move_logo_to_video_px(&mut self, x_px: i32, y_px: i32) {
        let (vw, vh) = self.video_size;
        let (_, _, lw, lh) = self.settings.logo.resolve_rect(vw, vh, self.logo_aspect);
        let max_x = (vw as i32 - lw as i32).max(1);
        let max_y = (vh as i32 - lh as i32).max(1);
        self.settings.logo.placement_mode = LogoPlacementMode::Pixels;
        self.settings.logo.x_px = x_px.clamp(0, max_x);
        self.settings.logo.y_px = y_px.clamp(0, max_y);
        self.settings.logo.x_pct =
            (self.settings.logo.x_px as f32 / max_x as f32 * 100.0).clamp(0.0, 100.0);
        self.settings.logo.y_pct =
            (self.settings.logo.y_px as f32 / max_y as f32 * 100.0).clamp(0.0, 100.0);
        self.sync_logo_inputs_from_settings();
        self.settings_dirty = true;
    }

    pub(crate) fn set_overlay_time_at_playhead(&mut self, end: bool) {
        self.sync_text_settings();
        let time = (self.player_time_s.max(0.0) * 1000.0).round() / 1000.0;
        let (start, finish) = (self.settings.logo.start_sec, self.settings.logo.end_sec);
        if (end && time <= start.unwrap_or(0.0))
            || (!end && finish.is_some_and(|finish| time >= finish))
        {
            self.toast = Some("Choose a start before the end of the logo overlay.".to_string());
            return;
        }
        let value = format!("{time:.3}");
        if end {
            self.logo_end_input.replace_text(value);
        } else {
            self.logo_start_input.replace_text(value);
        }
        self.sync_text_settings();
        self.mark_project_unsaved();
        self.toast = Some(format!(
            "Logo {} set to {time:.3} s.",
            if end { "end" } else { "start" }
        ));
    }

    pub fn open_external_mpv(&mut self) {
        let raw = self.input_path.text.trim().to_string();
        if raw.is_empty() {
            self.toast = Some("Load a video or audio file first.".to_string());
            return;
        }
        self.sync_selected_editor_to_cue();
        let start_ms = self
            .selected_segment()
            .map(|s| s.start_ms)
            .unwrap_or((self.player_time_s * 1000.0).round() as i64);
        match preview_video_at_cue(
            Path::new(&raw),
            &self.segments,
            start_ms,
            self.settings.bilingual_export && self.has_translations(),
            self.settings.max_wrap_chars,
            &self.settings.ass_style,
        ) {
            Ok(msg) => self.toast = Some(msg),
            Err(e) => self.toast = Some(format!("Preview failed: {e}")),
        }
    }

    pub fn load_logo_from_path(&mut self, path: &Path) {
        match load_logo_pixels_from_path(path, 256) {
            Some((px, aspect, bounds)) => {
                self.logo_pixels = Some(px);
                self.logo_aspect = aspect;
                self.settings.logo.logo_path = path.to_string_lossy().into_owned();
                self.settings.logo.logo_visible_bounds = bounds;
                if !self.settings.logo.backing_enabled
                    && self.settings.logo.backing_auto_fit.is_none()
                {
                    self.settings.logo.backing_auto_fit = Some(true);
                }
                self.settings.logo.enabled = true;
                self.settings_dirty = true;
                self.mark_project_unsaved();
                self.toast = Some(format!(
                    "Loaded logo {} (saved for this video only)",
                    path.file_name().and_then(|n| n.to_str()).unwrap_or("image")
                ));
            }
            None => {
                self.toast = Some(format!("Could not decode logo image: {}", path.display()));
            }
        }
    }

    pub fn clear_logo(&mut self) {
        self.logo_pixels = None;
        self.settings.logo.logo_path.clear();
        self.settings.logo.logo_visible_bounds = [0.0, 0.0, 1.0, 1.0];
        self.settings.logo.enabled = false;
        self.settings_dirty = true;
        self.mark_project_unsaved();
        self.toast = Some("Removed logo overlay for this video.".to_string());
    }

    /// Resets only the Logo Watermark overlay layout (never wipes global settings/API keys).
    pub fn reset_overlay_layout(&mut self) {
        self.push_design_undo("Reset Logo Layout");
        let keep_path = self.settings.logo.logo_path.clone();
        let keep_enabled = self.settings.logo.enabled;
        let keep_bounds = self.settings.logo.logo_visible_bounds;
        self.settings.logo = vellum_core::edit::LogoOverlayConfig {
            enabled: keep_enabled,
            logo_path: keep_path,
            logo_visible_bounds: keep_bounds,
            ..vellum_core::edit::LogoOverlayConfig::default()
        };
        self.sync_logo_inputs_from_settings();
        self.sync_plate_color();
        self.ass_number_drafts.clear();
        self.settings_dirty = true;
        self.mark_project_unsaved();
        self.toast = Some(
            "Reset logo position, size, opacity & timing to defaults (Ctrl+Z to undo).".to_string(),
        );
    }

    pub fn start_logo_picker(&mut self) {
        if self.is_running() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let waker = Arc::clone(&self.waker);
        std::thread::spawn(move || {
            let picked = run_native_file_dialog(DialogKind::LogoImage)
                .into_iter()
                .next();
            let _ = tx.send(BgMessage::PickedLogo(picked));
            if let Ok(g) = waker.lock() {
                if let Some(ref w) = *g {
                    w();
                }
            }
        });
    }

    // ─── ASSA Style Presets & External Burn Subtitle Picker ───────────────────

    /// Returns the active `.ASS` style with the live Font / #HEX text-input buffers overlaid on
    /// top of `settings.ass_style`. Used by every live preview so typing in a style field is
    /// reflected on the very same frame, without waiting for `sync_text_settings()` / a save.
    pub fn live_ass_style(&self) -> AssStyleConfig {
        let mut style = self.settings.ass_style.clone();
        let font = self.ass_font_input.text.trim();
        if !font.is_empty() {
            style.font_name = font.to_string();
        }
        style.custom_hex = self.ass_custom_hex_input.text.trim().to_string();
        let ol = self.ass_outline_hex_input.text.trim();
        if !ol.is_empty() {
            style.outline_color_hex = ol.to_string();
        }
        let bg = self.ass_back_hex_input.text.trim();
        if !bg.is_empty() {
            style.back_color_hex = bg.to_string();
        }
        let sh = self.ass_shadow_hex_input.text.trim();
        if !sh.is_empty() {
            style.shadow_color_hex = sh.to_string();
        }
        style.box_border_color_hex = self.ass_box_border_hex_input.text.trim().to_string();
        let tr = self.ass_translation_hex_input.text.trim();
        if !tr.is_empty() {
            style.translation_color_hex = tr.to_string();
        }
        let mu = self.ass_music_hex_input.text.trim();
        if !mu.is_empty() {
            style.music_color_hex = mu.to_string();
        }
        let kar = self.ass_karaoke_hex_input.text.trim();
        if !kar.is_empty() {
            style.karaoke_secondary_hex = kar.to_string();
        }
        style.clamp_numbers();
        style
    }

    pub fn sync_ass_inputs_from_settings(&mut self) {
        self.ass_font_input
            .replace_text(self.settings.ass_style.font_name.clone());
        self.ass_custom_hex_input
            .replace_text(self.settings.ass_style.custom_hex.clone());
        self.ass_outline_hex_input
            .replace_text(self.settings.ass_style.outline_color_hex.clone());
        self.ass_back_hex_input
            .replace_text(self.settings.ass_style.back_color_hex.clone());
        self.ass_shadow_hex_input
            .replace_text(self.settings.ass_style.shadow_color_hex.clone());
        self.ass_box_border_hex_input
            .replace_text(self.settings.ass_style.box_border_color_hex.clone());
        self.ass_translation_hex_input
            .replace_text(self.settings.ass_style.translation_color_hex.clone());
        self.ass_music_hex_input
            .replace_text(self.settings.ass_style.music_color_hex.clone());
        self.ass_karaoke_hex_input
            .replace_text(self.settings.ass_style.karaoke_secondary_hex.clone());
    }

    pub fn set_ass_font(&mut self, font: &str) {
        self.settings.ass_style.font_name = font.to_string();
        self.ass_font_input.replace_text(font.to_string());
        self.settings_dirty = true;
    }

    pub fn save_custom_ass_preset(&mut self) {
        self.sync_text_settings();
        let name = self.ass_preset_name_input.text.trim().to_string();
        let final_name = if name.is_empty() {
            format!("My Style {}", self.settings.saved_ass_presets.len() + 1)
        } else {
            name
        };
        if let Some(existing) = self
            .settings
            .saved_ass_presets
            .iter_mut()
            .find(|p| p.name.eq_ignore_ascii_case(&final_name))
        {
            existing.style = self.settings.ass_style.clone();
        } else {
            self.settings.saved_ass_presets.push(NamedAssPreset {
                name: final_name.clone(),
                style: self.settings.ass_style.clone(),
            });
        }
        self.ass_preset_name_input.replace_text("");
        if let Err(error) = self.persist_settings() {
            self.toast = Some(error);
            return;
        }
        self.toast = Some(format!("Saved custom .ASS style \"{final_name}\"."));
    }

    pub fn apply_custom_ass_preset(&mut self, idx: usize) {
        if let Some(p) = self.settings.saved_ass_presets.get(idx).cloned() {
            self.settings.ass_style = p.style;
            self.sync_ass_inputs_from_settings();
            self.settings_dirty = true;
            self.toast = Some(format!("Loaded custom .ASS style \"{}\".", p.name));
        }
    }

    pub fn delete_custom_ass_preset(&mut self, idx: usize) {
        if idx < self.settings.saved_ass_presets.len() {
            let removed = self.settings.saved_ass_presets.remove(idx);
            if let Err(error) = self.persist_settings() {
                self.toast = Some(error);
                return;
            }
            self.toast = Some(format!("Deleted custom style \"{}\".", removed.name));
        }
    }

    pub fn start_burn_sub_picker(&mut self) {
        if self.is_running() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let waker = Arc::clone(&self.waker);
        std::thread::spawn(move || {
            let picked = run_native_file_dialog(DialogKind::Subtitle)
                .into_iter()
                .next();
            let _ = tx.send(BgMessage::PickedBurnSub(picked));
            if let Ok(g) = waker.lock() {
                if let Some(ref w) = *g {
                    w();
                }
            }
        });
    }

    pub fn clear_burn_external_sub(&mut self) {
        self.settings.burn_external_sub_path.clear();
        self.settings_dirty = true;
        self.toast = Some("Cleared external burn subtitle file.".to_string());
    }

    // ─── Subtitle Edit Feature #2: Live Raw Source View (.SRT / .ASS / .VTT) ───

    pub fn switch_studio_view_mode(&mut self, mode: StudioViewMode) {
        self.sync_selected_editor_to_cue();
        self.studio_view_mode = mode;
        if mode == StudioViewMode::Source {
            self.refresh_source_editor();
        }
    }

    pub fn refresh_source_editor(&mut self) {
        self.sync_selected_editor_to_cue();
        self.sync_text_settings();
        let raw = render_source_text(
            &self.segments,
            self.source_format,
            self.source_track,
            self.settings.max_wrap_chars,
            &self.settings.ass_style,
        );
        self.source_editor.replace_text(raw);
        self.source_error = None;
    }

    pub fn apply_source_editor(&mut self) {
        let raw = self.source_editor.text.clone();
        match parse_source_text(&raw, self.source_format) {
            Ok(mut parsed) => {
                self.push_undo(&format!("Apply {} Source View", self.source_format.label()));
                if self.source_track == BurnTrackMode::TranslatedOnly {
                    // Apply edited source back into translations (matching by index/timecode)
                    let mut updated = 0usize;
                    for (i, seg) in self.segments.iter_mut().enumerate() {
                        if let Some(p) = parsed.get(i) {
                            seg.translation = Some(p.text.clone());
                            seg.start_ms = p.start_ms;
                            seg.end_ms = p.end_ms;
                            updated += 1;
                        }
                    }
                    self.toast = Some(format!(
                        "Applied {} source edits to {updated} translated cues.",
                        self.source_format.label()
                    ));
                } else {
                    // Preserve existing translations when cue count matches
                    if parsed.len() == self.segments.len() {
                        for (new_s, old_s) in parsed.iter_mut().zip(self.segments.iter()) {
                            if new_s.translation.is_none() {
                                new_s.translation = old_s.translation.clone();
                            }
                            if new_s.actor.is_none() {
                                new_s.actor = old_s.actor.clone();
                            }
                        }
                    }
                    let count = parsed.len();
                    self.segments = parsed;
                    self.toast = Some(format!(
                        "Applied {} Source View ({count} cues synced to List View).",
                        self.source_format.label()
                    ));
                }
                self.dirty = true;
                self.source_error = None;
                self.reselect_after_mutation();
            }
            Err(e) => {
                self.source_error = Some(format!("{e}"));
                self.toast = Some(format!("Source parse error: {e}"));
            }
        }
    }

    // ─── Subtitle Edit Feature #3: Side-by-Side Compare & Merge by Timecode ───

    pub fn start_compare_sub_picker(&mut self) {
        if self.is_running() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let waker = Arc::clone(&self.waker);
        std::thread::spawn(move || {
            let picked = run_native_file_dialog(DialogKind::Subtitle)
                .into_iter()
                .next();
            let _ = tx.send(BgMessage::PickedCompareSub(picked));
            if let Ok(g) = waker.lock() {
                if let Some(ref w) = *g {
                    w();
                }
            }
        });
    }

    pub fn load_compare_from_undo(&mut self) {
        let Some(last) = self.undo_stack.last().cloned() else {
            self.toast = Some(
                "No Undo snapshot yet — run an edit or AI Fix first, or open a file to compare."
                    .to_string(),
            );
            return;
        };
        self.compare_label = format!("Snapshot before \"{}\"", last.label);
        self.compare_segments = last.segments;
        self.compare_filter = CompareFilter::DiffsOnly;
        self.toast = Some(format!(
            "Comparing current cues against snapshot before \"{}\".",
            last.label
        ));
    }

    pub fn compare_report(&self) -> CompareReport {
        compare_subtitles(&self.segments, &self.compare_segments)
    }

    pub fn adopt_compare_cue(&mut self, left_idx: Option<usize>, right_seg: TranscriptSegment) {
        self.push_undo("Adopt Compared Cue");
        if let Some(idx) = left_idx {
            if let Some(seg) = self.segments.iter_mut().find(|s| s.index == idx) {
                seg.text = right_seg.text;
                seg.start_ms = right_seg.start_ms;
                seg.end_ms = right_seg.end_ms;
                seg.is_music = right_seg.is_music;
                self.dirty = true;
                self.reselect_after_mutation();
                self.toast = Some(format!("Updated cue #{idx:02} from Compare file."));
                return;
            }
        }
        self.segments.push(right_seg);
        self.segments.sort_by_key(|s| (s.start_ms, s.end_ms));
        vellum_core::edit::reindex_segments(&mut self.segments);
        self.dirty = true;
        self.reselect_after_mutation();
        self.toast = Some("Inserted cue from Compare file.".to_string());
    }

    pub fn apply_merge_subtitles(&mut self, mode: MergeSubMode) {
        if self.compare_segments.is_empty() {
            self.toast = Some("Load a second subtitle file to compare/merge first.".to_string());
            return;
        }
        self.sync_selected_editor_to_cue();
        let label = match mode {
            MergeSubMode::AttachAsTranslation => "Merge as Translation",
            MergeSubMode::CombineChronological => "Combine Subtitles",
            MergeSubMode::ReplaceTextKeepTiming => "Replace Text (Keep Timing)",
        };
        self.push_undo(label);
        let (merged, count) =
            merge_subtitles_by_timecode(&self.segments, &self.compare_segments, mode);
        self.segments = merged;
        self.dirty = true;
        self.reselect_after_mutation();
        self.toast = Some(format!("{label}: matched/applied {count} cue(s)."));
    }

    pub fn export_for_track(&mut self, fmt: OutputFormat, track: BurnTrackMode) {
        self.sync_selected_editor_to_cue();
        self.sync_text_settings();
        let result = (|| -> Result<_, String> {
            let external;
            let (segments, track) = if track == BurnTrackMode::ExternalFile {
                let path = Path::new(self.settings.burn_external_sub_path.trim());
                external = vellum_core::subtitle::parse_any_subtitle(path)
                    .map_err(|error| format!("Cannot read external subtitles: {error:#}"))?;
                (external.as_slice(), BurnTrackMode::OriginalOnly)
            } else {
                (self.segments.as_slice(), track)
            };
            let projected = segments_for_track(segments, track);
            if !projected.iter().any(|cue| !cue.text.trim().is_empty()) {
                return Err("The selected track has no subtitle text to export.".into());
            }

            let raw_source = self.input_path.text.trim();
            let source = (!raw_source.is_empty()).then(|| Path::new(raw_source));
            let stem = source
                .and_then(|path| path.file_stem())
                .and_then(|stem| stem.to_str())
                .unwrap_or("subtitles");
            let label = match track {
                BurnTrackMode::TranslatedOnly => {
                    format!("{stem}-{}", self.settings.target_lang.code())
                }
                BurnTrackMode::Bilingual => format!("{stem}-bilingual"),
                _ => stem.to_string(),
            };
            let directory = super::export_folder::create_for_source(source, stem, "export")
                .map_err(|error| format!("Cannot create an export folder: {error}"))?;
            let base = directory.path().join(label);
            let wrap = self.settings.max_wrap_chars;
            let files = if fmt == OutputFormat::Ass {
                let path = base.with_extension("ass");
                write_ass_for_track(segments, &path, track, wrap, &self.settings.ass_style)
                    .map_err(|error| format!("{error:#}"))?;
                vec![path]
            } else {
                write_outputs_with_wrap(&projected, &base, fmt, wrap)
                    .map_err(|error| format!("{error:#}"))?
            };
            let _ = directory.keep();
            Ok(files)
        })();
        match result {
            Ok(files) => {
                if let Some(first) = files.first() {
                    let folder = first
                        .parent()
                        .map(|path| format!(" (folder {})", path.display()))
                        .unwrap_or_default();
                    self.toast = Some(format!("Exported {} file(s){folder}", files.len()));
                }
                for file in files {
                    if !self.saved_files.iter().any(|existing| existing == &file) {
                        self.saved_files.push(file);
                    }
                }
            }
            Err(error) => self.toast = Some(format!("Subtitle export failed: {error}")),
        }
    }

    pub fn export_styled_ass(&mut self, bilingual: bool) {
        let track = if bilingual {
            BurnTrackMode::Bilingual
        } else {
            self.settings.burn_track_mode
        };
        self.export_for_track(OutputFormat::Ass, track);
    }

    pub fn cancel_burn_mp4(&mut self) {
        if let Some(ref flag) = self.burn_cancel {
            flag.store(true, Ordering::Relaxed);
            self.toast = Some("Cancelling MP4 render...".to_string());
        }
    }

    /// Renders a single pixel-exact FFmpeg `libass` + Logo preview frame at the current playhead
    /// (or active cue midpoint if playhead has no subtitle) in ~0.35s so the user can inspect the
    /// exact final burned look before running a full MP4 render.
    pub fn render_exact_preview_now(&mut self) {
        self.sync_selected_editor_to_cue();
        self.sync_text_settings();
        let raw = self.input_path.text.trim().to_string();
        if raw.is_empty() {
            self.toast = Some("Open a video or audio file first to preview.".to_string());
            return;
        }
        let media = PathBuf::from(&raw);
        if !media.exists() {
            self.toast = Some(format!("File not found: {}", media.display()));
            return;
        }
        let ts_s = if self.active_cue_at_playhead().is_some() {
            self.player_time_s
        } else if let Some(seg) = self
            .selected_index
            .and_then(|i| self.segments.iter().find(|s| s.index == i))
            .or_else(|| self.segments.first())
        {
            ((seg.start_ms + seg.end_ms) as f64) / 2000.0
        } else {
            self.player_time_s.max(1.0)
        };

        let segs = self.segments.clone();
        let track = self.settings.burn_track_mode;
        let ext_sub = if track == BurnTrackMode::ExternalFile
            && !self.settings.burn_external_sub_path.trim().is_empty()
        {
            Some(PathBuf::from(self.settings.burn_external_sub_path.trim()))
        } else {
            None
        };
        let apply_ext = self.settings.burn_apply_style_to_external;
        let wrap = self.settings.max_wrap_chars;
        let style = self.settings.ass_style.clone();
        let logo = self.settings.logo.clone();
        let logo_aspect = self.logo_aspect;
        let extra_logos = self.current_render_extra_options(None).extra_logos;

        self.exact_preview_loading = true;
        self.export_preview_mode = ExportPreviewMode::ExactFfmpegFrame;
        let (tx, rx) = mpsc::channel();
        self.exact_preview_rx = Some(rx);
        let waker = Arc::clone(&self.waker);

        std::thread::spawn(move || {
            let res = render_exact_burn_preview_frame_with_logos(
                &media,
                ts_s,
                &segs,
                track,
                ext_sub.as_deref(),
                apply_ext,
                wrap,
                &style,
                &logo,
                logo_aspect,
                &[],
                &extra_logos,
            )
            .map(|(rgba, w, h)| (rgba, w, h, ts_s))
            .map_err(|e| format!("{e:#}"));
            let _ = tx.send(res);
            if let Ok(g) = waker.lock() {
                if let Some(ref w) = *g {
                    w();
                }
            }
        });
    }

    /// Loads an actual completed burned MP4/MKV into the embedded preview player on Export & Burn.
    pub fn load_completed_video_preview(&mut self, path: &Path) {
        if !path.exists() {
            self.toast = Some(format!("Rendered file not found: {}", path.display()));
            return;
        }
        if let Some(ref p) = self.player {
            p.pause();
        }
        let pl = Player::file(path);
        let dur = pl.duration().unwrap_or(self.effective_duration_s());
        self.rendered_player_dur_s = dur;
        self.rendered_player_time_s = 0.0;
        self.rendered_player = Some(pl);
        self.last_rendered_video = Some(path.to_path_buf());
        self.export_preview_mode = ExportPreviewMode::CompletedVideo;
        self.toast = Some(format!(
            "Loaded completed video preview: {}",
            path.file_name().and_then(|n| n.to_str()).unwrap_or("video")
        ));
    }

    pub fn toggle_rendered_play_pause(&mut self) {
        if let Some(ref pl) = self.rendered_player {
            if pl.is_playing() {
                pl.pause();
            } else {
                if let Some(ref main_p) = self.player {
                    main_p.pause();
                }
                pl.play();
            }
        }
    }

    pub fn seek_rendered_s(&mut self, target_s: f64) {
        let dur = self.rendered_player_dur_s.max(0.1);
        let t = target_s.clamp(0.0, dur);
        self.rendered_player_time_s = t;
        if let Some(ref pl) = self.rendered_player {
            pl.seek(t);
        }
    }

    pub fn seek_rendered_delta_s(&mut self, delta_s: f64) {
        let next = self.rendered_player_time_s + delta_s;
        self.seek_rendered_s(next);
    }

    pub fn step_rendered_frames(&mut self, frames: i32) {
        if let Some(ref pl) = self.rendered_player {
            if pl.is_playing() {
                pl.pause();
            }
            pl.step(frames);
            self.rendered_player_time_s = pl.time();
        } else {
            self.seek_rendered_delta_s(frames as f64 * 0.04);
        }
    }

    pub fn step_export_preview_cue(&mut self, delta: isize) {
        if self.segments.is_empty() {
            return;
        }
        let cur_idx = self
            .active_cue_at_playhead()
            .map(|c| c.index)
            .or(self.selected_index)
            .unwrap_or(self.segments[0].index);
        let pos = self
            .segments
            .iter()
            .position(|c| c.index == cur_idx)
            .unwrap_or(0);
        let next_pos = (pos as isize + delta).clamp(0, (self.segments.len() - 1) as isize) as usize;
        let seg = self.segments[next_pos].clone();
        let mid_ms = (seg.start_ms + seg.end_ms) / 2;
        self.selected_index = Some(seg.index);
        self.seek_player_ms(mid_ms);
        if self.export_preview_mode == ExportPreviewMode::CompletedVideo {
            self.seek_rendered_s(mid_ms as f64 / 1000.0);
        } else if self.export_preview_mode == ExportPreviewMode::ExactFfmpegFrame {
            self.render_exact_preview_now();
        }
    }
}

#[cfg(test)]
mod backing_tests {
    use super::*;

    #[test]
    fn backing_plate_adjustments_survive_undo_and_redo() {
        let mut state = State::new();
        state.settings.logo.enabled = true;
        state.settings.logo.backing_enabled = true;
        state.settings.logo.backing_color_hex = "#B91C1C".to_string();
        state.settings.logo.backing_auto_fit = Some(false);
        state.settings.logo.backing_padding_pct = 12.0;
        state.settings.logo.backing_width_pct = 33.0;
        state.settings.logo.backing_height_pct = 21.0;
        state.settings.logo.backing_offset_x_pct = -4.5;
        state.settings.logo.backing_offset_y_pct = 6.0;
        state.settings.logo.backing_opacity_pct = 73;
        state.settings.logo.backing_radius_pct = 18.0;
        state.settings.logo.logo_visible_bounds = [0.1, 0.2, 0.5, 0.4];

        state.push_design_undo("Edit Backing Plate");
        state.settings.logo.backing_enabled = false;
        state.settings.logo.backing_radius_pct = 0.0;
        state.settings.logo.backing_opacity_pct = 100;

        assert!(state.undo_design());
        assert!(state.settings.logo.backing_enabled);
        assert_eq!(state.settings.logo.backing_color_hex, "#B91C1C");
        assert_eq!(state.settings.logo.backing_auto_fit, Some(false));
        assert_eq!(state.settings.logo.backing_padding_pct, 12.0);
        assert_eq!(state.settings.logo.backing_width_pct, 33.0);
        assert_eq!(state.settings.logo.backing_height_pct, 21.0);
        assert_eq!(state.settings.logo.backing_offset_x_pct, -4.5);
        assert_eq!(state.settings.logo.backing_offset_y_pct, 6.0);
        assert_eq!(state.settings.logo.backing_opacity_pct, 73);
        assert_eq!(state.settings.logo.backing_radius_pct, 18.0);
        assert_eq!(
            state.settings.logo.logo_visible_bounds,
            [0.1, 0.2, 0.5, 0.4]
        );

        assert!(state.redo_design());
        assert!(!state.settings.logo.backing_enabled);
        assert_eq!(state.settings.logo.backing_radius_pct, 0.0);
        assert_eq!(state.settings.logo.backing_opacity_pct, 100);
    }
    #[test]
    fn secondary_plate_color_and_attachment_are_undoable() {
        let mut state = State::new();
        state.settings.extra_logos.push(LogoOverlayConfig {
            backing_enabled: true,
            ..LogoOverlayConfig::default()
        });
        state.select_plate_logo(Some(0));
        let original = state.plate_logo().clone();

        state.set_plate_color("0077ff");
        assert_eq!(state.plate_logo().backing_color_hex, "#0077FF");
        assert_eq!(state.settings.logo, LogoOverlayConfig::default());
        state.toggle_plate_attachment();
        assert!(!state.plate_logo().backing_follow_logo);

        assert!(state.undo_design());
        assert!(state.plate_logo().backing_follow_logo);
        assert!(state.undo_design());
        assert_eq!(state.plate_logo(), &original);
        assert!(state.redo_design());
        assert_eq!(state.plate_color_input.text, "#0077FF");
        assert!(state.redo_design());
        assert!(!state.plate_logo().backing_follow_logo);
    }
}
