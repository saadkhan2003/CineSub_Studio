use crate::state::{
    AssCanvasTool, AssaBgMode, AssaDesignTab, CompareFilter, NavPage, SettingsTab, State,
    StudioViewMode,
};
use rune::{Key, KeyEvent, Tx};
use vellum_core::edit::{ExportPlatformPreset, LogoPlacementMode, LogoPosition};
use vellum_core::subtitle::{AssBorderStyle, BurnTrackMode, OutputFormat, ass_limits};
use vellum_core::translate::ProofreadScope;

pub(super) fn handle_dashboard_single_keys(s: &mut State, ev: &KeyEvent) -> bool {
    match &ev.key {
        Key::Enter => {
            s.open_page(NavPage::Studio);
            true
        }
        Key::Text(t) => match t.to_ascii_lowercase().as_str() {
            "a" => {
                s.start_full_auto_episode();
                true
            }
            "t" => {
                s.start_transcription();
                true
            }
            "b" => {
                s.open_page(NavPage::BatchQueue);
                true
            }
            _ => false,
        },
        _ => false,
    }
}

pub(super) fn handle_queue_single_keys(s: &mut State, ev: &KeyEvent) -> bool {
    if let Key::Text(ref t) = ev.key {
        match t.to_ascii_lowercase().as_str() {
            " " => {
                if s.queue_running {
                    s.toggle_queue_pause();
                } else {
                    s.start_batch_queue();
                }
                return true;
            }
            "a" => {
                s.start_file_picker(false, true);
                return true;
            }
            "c" => {
                s.enqueue_current_file();
                return true;
            }
            "s" if s.queue_running => {
                s.skip_current_queue_item();
                return true;
            }
            "r" if !s.queue_running => {
                s.retry_failed_queue_items();
                return true;
            }
            _ => {}
        }
    }
    false
}

pub(super) fn handle_edit_qc_single_keys(s: &mut State, ev: &KeyEvent) -> bool {
    match &ev.key {
        Key::Up => {
            s.select_adjacent(-1);
            true
        }
        Key::Down => {
            s.select_adjacent(1);
            true
        }
        Key::Text(t) => match t.to_ascii_lowercase().as_str() {
            "n" => {
                s.apply_fix_netflix_errors();
                true
            }
            "c" => {
                s.apply_fix_common_errors();
                true
            }
            "a" => {
                s.apply_consistency_autofix();
                true
            }
            "g" => {
                s.start_rescue_all_missing_gaps();
                true
            }
            "u" => {
                s.apply_fix_urdu_script();
                true
            }
            _ => false,
        },
        _ => false,
    }
}

pub(super) fn handle_compare_single_keys(s: &mut State, ev: &KeyEvent) -> bool {
    if let Key::Text(ref t) = ev.key {
        match t.to_ascii_lowercase().as_str() {
            "1" => {
                s.compare_filter = CompareFilter::All;
                return true;
            }
            "2" => {
                s.compare_filter = CompareFilter::DiffsOnly;
                return true;
            }
            "3" => {
                s.compare_filter = CompareFilter::TimingOnly;
                return true;
            }
            "o" => {
                s.start_compare_sub_picker();
                return true;
            }
            "u" => {
                s.load_compare_from_undo();
                return true;
            }
            "a" => {
                s.adopt_all_compare_diffs();
                return true;
            }
            _ => {}
        }
    }
    false
}

pub(super) fn handle_translator_single_keys(s: &mut State, ev: &KeyEvent) -> bool {
    if let Key::Text(ref t) = ev.key {
        match t.to_ascii_lowercase().as_str() {
            "f" => {
                s.start_ai_proofread(ProofreadScope::OriginalAndTranslate);
                return true;
            }
            "o" => {
                s.start_ai_proofread(ProofreadScope::Original);
                return true;
            }
            "m" => {
                s.start_translate_missing_only();
                return true;
            }
            "p" => {
                s.start_ai_proofread(ProofreadScope::Translation);
                return true;
            }
            "s" => {
                s.start_ai_entity_scout();
                s.open_page(NavPage::Glossaries);
                return true;
            }
            "v" => {
                s.start_voice_gender_detection(false);
                return true;
            }
            "t" => {
                s.tm_drawer_open = !s.tm_drawer_open;
                if s.tm_drawer_open {
                    s.refresh_tm_inspector();
                }
                return true;
            }
            _ => {}
        }
    }
    false
}

pub(super) fn handle_glossaries_single_keys(s: &mut State, ev: &KeyEvent) -> bool {
    if let Key::Text(ref t) = ev.key {
        match t.to_ascii_lowercase().as_str() {
            "s" => {
                s.run_local_entity_scout();
                return true;
            }
            "a" => {
                s.start_ai_entity_scout();
                return true;
            }
            "f" => {
                s.apply_learned_asr_fixes_now();
                return true;
            }
            "n" => {
                s.create_custom_bible(false);
                return true;
            }
            _ => {}
        }
    }
    false
}

pub(super) fn handle_downloads_single_keys(s: &mut State, ev: &KeyEvent) -> bool {
    if let Key::Text(ref t) = ev.key {
        match t.to_ascii_lowercase().as_str() {
            "r" => {
                s.refresh_dependency_health();
                s.toast = Some("Re-verified all models, fonts & tools ✓".into());
                return true;
            }
            "d" => {
                s.start_download_all_missing();
                return true;
            }
            "i" => {
                s.install_desktop_launcher();
                return true;
            }
            _ => {}
        }
    }
    false
}

pub(super) fn handle_settings_single_keys(s: &mut State, ev: &KeyEvent) -> bool {
    if let Key::Text(ref t) = ev.key {
        match t.to_ascii_lowercase().as_str() {
            "1" => {
                s.settings_tab = SettingsTab::Appearance;
                return true;
            }
            "2" => {
                s.settings_tab = SettingsTab::Engine;
                return true;
            }
            "3" => {
                s.settings_tab = SettingsTab::AudioVad;
                return true;
            }
            "4" => {
                s.settings_tab = SettingsTab::WhisperMusic;
                return true;
            }
            "5" => {
                s.settings_tab = SettingsTab::Translation;
                return true;
            }
            "6" => {
                s.settings_tab = SettingsTab::Paths;
                return true;
            }
            "e" => {
                s.pick_export_profile();
                return true;
            }
            "i" => {
                s.pick_import_profile();
                return true;
            }
            _ => {}
        }
    }
    false
}

pub(super) fn handle_studio_single_keys(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let shift = ev.mods.shift;
    match &ev.key {
        Key::Up => {
            s.select_adjacent(-1);
            true
        }
        Key::Down => {
            s.select_adjacent(1);
            true
        }
        Key::Home => {
            if let Some(first) = s.segments.first().map(|c| c.index) {
                s.select_cue(first);
            }
            true
        }
        Key::End => {
            if let Some(last) = s.segments.last().map(|c| c.index) {
                s.select_cue(last);
            }
            true
        }
        Key::Left => {
            if shift {
                s.seek_player_delta_s(-1.0);
            } else {
                s.step_player_frames(-1);
            }
            true
        }
        Key::Right => {
            if shift {
                s.seek_player_delta_s(1.0);
            } else {
                s.step_player_frames(1);
            }
            true
        }
        Key::Insert => {
            s.insert_cue_from_selection_or_playhead();
            true
        }
        Key::Delete => {
            s.delete_selected_cue();
            true
        }
        Key::Text(t) => match t.to_ascii_lowercase().as_str() {
            " " | "k" => {
                s.toggle_play();
                true
            }
            "j" => {
                s.seek_player_delta_s(if shift { -1.0 } else { -5.0 });
                true
            }
            "l" => {
                s.seek_player_delta_s(if shift { 1.0 } else { 5.0 });
                true
            }
            "[" | "]" => {
                s.cycle_playback_rate();
                true
            }
            "u" => {
                s.toggle_mute();
                true
            }
            "p" => {
                s.play_waveform_selection_or_cue();
                true
            }
            "r" => {
                s.loop_selected_cue = !s.loop_selected_cue;
                true
            }
            "i" => {
                s.set_selected_in_from_playhead();
                true
            }
            "o" => {
                s.set_selected_out_from_playhead();
                true
            }
            "n" => {
                if shift {
                    s.insert_cue(false);
                } else {
                    s.insert_cue_from_selection_or_playhead();
                }
                true
            }
            "s" => {
                s.split_selected_cue_at_playhead();
                true
            }
            "g" => {
                s.merge_selected_with_next();
                true
            }
            "d" => {
                s.duplicate_selected_cue();
                true
            }
            "t" => {
                if shift {
                    s.start_rescue_transcribe_selection();
                } else if let Some(idx) = s.selected_index {
                    s.toggle_music_for(idx);
                }
                true
            }
            "m" => {
                s.open_external_mpv();
                true
            }
            "v" => {
                let next = if s.studio_view_mode == StudioViewMode::List {
                    StudioViewMode::Source
                } else {
                    StudioViewMode::List
                };
                s.switch_studio_view_mode(next);
                true
            }
            "b" => {
                s.settings.burn_track_mode = match s.settings.burn_track_mode {
                    BurnTrackMode::OriginalOnly => BurnTrackMode::TranslatedOnly,
                    BurnTrackMode::TranslatedOnly => BurnTrackMode::Bilingual,
                    _ => BurnTrackMode::OriginalOnly,
                };
                s.ass_preview_bilingual = s.settings.burn_track_mode == BurnTrackMode::Bilingual;
                s.settings_dirty = true;
                s.mark_project_unsaved();
                true
            }
            "/" => {
                tx.focus_when_shown("studio-search", true);
                true
            }
            // Waveform Pro Zoom & Navigation
            "+" | "=" => {
                s.zoom_waveform(1.5, 0.5);
                true
            }
            "-" => {
                s.zoom_waveform(1.0 / 1.5, 0.5);
                true
            }
            "1" => {
                s.set_waveform_span_s(5.0);
                true
            }
            "2" => {
                s.set_waveform_span_s(15.0);
                true
            }
            "3" => {
                s.set_waveform_span_s(30.0);
                true
            }
            "0" => {
                s.reset_waveform_zoom();
                true
            }
            "c" => {
                let t_cur = s.player_time_s;
                s.center_waveform_on(t_cur);
                true
            }
            "f" => {
                s.waveform_follow_playhead = !s.waveform_follow_playhead;
                if s.waveform_follow_playhead {
                    let t_cur = s.player_time_s;
                    s.center_waveform_on(t_cur);
                }
                true
            }
            "x" => {
                s.waveform_snap_shots = !s.waveform_snap_shots;
                s.toast = Some(if s.waveform_snap_shots {
                    "Magnetic Shot-Cut Snap ON (180ms)".to_string()
                } else {
                    "Magnetic Shot-Cut Snap OFF".to_string()
                });
                true
            }
            "h" => {
                s.cycle_waveform_vzoom();
                true
            }
            "a" => {
                if shift {
                    s.clear_multi_selection();
                } else if let Some(idx) = s.selected_index {
                    s.toggle_cue_in_bulk_set(idx);
                }
                true
            }
            "e" => {
                s.studio_find_open = !s.studio_find_open;
                if s.studio_find_open {
                    tx.focus_when_shown("st-inline-find", true);
                }
                true
            }
            "q" => {
                s.jump_next_qc_or_find(-1);
                true
            }
            "w" => {
                s.jump_next_qc_or_find(1);
                true
            }
            "z" => {
                let t_cur = s.player_time_s;
                s.set_waveform_span_s(15.0);
                s.center_waveform_on(t_cur);
                true
            }
            _ => false,
        },
        _ => false,
    }
}

fn handle_logo_watermark_keys(s: &mut State, ev: &KeyEvent) -> bool {
    let step = if ev.mods.shift { 2 } else { 10 };
    match &ev.key {
        Key::Left => {
            s.nudge_logo_xy(-step, 0);
            true
        }
        Key::Right => {
            s.nudge_logo_xy(step, 0);
            true
        }
        Key::Up => {
            s.nudge_logo_xy(0, -step);
            true
        }
        Key::Down => {
            s.nudge_logo_xy(0, step);
            true
        }
        Key::Text(t) => match t.to_ascii_lowercase().as_str() {
            " " => {
                s.toggle_play();
                true
            }
            "l" => {
                s.add_extra_logo_slot();
                true
            }
            "r" => {
                s.reset_overlay_layout();
                true
            }
            "1" => {
                s.settings.logo.placement_mode = LogoPlacementMode::Anchor;
                s.settings.logo.position = LogoPosition::TopLeft;
                s.sync_logo_inputs_from_settings();
                s.settings_dirty = true;
                true
            }
            "2" => {
                s.settings.logo.placement_mode = LogoPlacementMode::Anchor;
                s.settings.logo.position = LogoPosition::TopRight;
                s.sync_logo_inputs_from_settings();
                s.settings_dirty = true;
                true
            }
            "3" => {
                s.settings.logo.placement_mode = LogoPlacementMode::Anchor;
                s.settings.logo.position = LogoPosition::BottomLeft;
                s.sync_logo_inputs_from_settings();
                s.settings_dirty = true;
                true
            }
            "4" => {
                s.settings.logo.placement_mode = LogoPlacementMode::Anchor;
                s.settings.logo.position = LogoPosition::BottomRight;
                s.sync_logo_inputs_from_settings();
                s.settings_dirty = true;
                true
            }
            _ => false,
        },
        _ => false,
    }
}

pub(super) fn handle_assa_single_keys(s: &mut State, ev: &KeyEvent) -> bool {
    if ev.key == Key::Tab {
        s.assa_tab = match s.assa_tab {
            AssaDesignTab::SubtitleStyle => AssaDesignTab::LogoWatermark,
            AssaDesignTab::LogoWatermark => AssaDesignTab::SubtitleStyle,
        };
        return true;
    }
    if s.assa_tab == AssaDesignTab::LogoWatermark {
        return handle_logo_watermark_keys(s, ev);
    }
    match &ev.key {
        Key::Left => {
            s.step_export_preview_cue(-1);
            return true;
        }
        Key::Right => {
            s.step_export_preview_cue(1);
            return true;
        }
        Key::Text(t) => match t.to_ascii_lowercase().as_str() {
            " " => {
                s.toggle_play();
                return true;
            }
            "a" => {
                s.ass_canvas_tool = Some(AssCanvasTool::Arrange);
                return true;
            }
            "x" => {
                s.ass_canvas_tool = Some(AssCanvasTool::BoxPadding);
                return true;
            }
            "s" => {
                s.ass_canvas_tool = Some(AssCanvasTool::Shadow);
                return true;
            }
            "d" => {
                let all = AssaBgMode::ALL;
                let cur = all.iter().position(|&b| b == s.assa_bg_mode).unwrap_or(0);
                s.assa_bg_mode = all[(cur + 1) % all.len()];
                return true;
            }
            "r" => {
                if s.settings.ass_style.position_offset() != (0, 0) {
                    s.push_design_undo("Reset Position");
                    s.settings.ass_style.set_position_offset(0, 0);
                    s.settings_dirty = true;
                    s.mark_project_unsaved();
                    s.toast = Some("Reset subtitle position to 0,0 (Ctrl+Z to undo).".into());
                }
                return true;
            }
            "+" | "=" => {
                s.push_design_undo("Font Size +2");
                let hi = *ass_limits::FONT_SIZE.end();
                s.settings.ass_style.font_size = (s.settings.ass_style.font_size + 2).min(hi);
                s.settings_dirty = true;
                s.mark_project_unsaved();
                return true;
            }
            "-" => {
                s.push_design_undo("Font Size −2");
                let lo = *ass_limits::FONT_SIZE.start();
                s.settings.ass_style.font_size =
                    s.settings.ass_style.font_size.saturating_sub(2).max(lo);
                s.settings_dirty = true;
                s.mark_project_unsaved();
                return true;
            }
            "m" => {
                s.ass_preview_music = !s.ass_preview_music;
                return true;
            }
            "b" => {
                s.ass_preview_bilingual = !s.ass_preview_bilingual;
                return true;
            }
            "1" => {
                s.push_design_undo("Border: Outline");
                s.settings.ass_style.border_style = AssBorderStyle::OutlineAndShadow;
                s.settings_dirty = true;
                return true;
            }
            "2" => {
                s.push_design_undo("Border: Opaque Box");
                s.settings.ass_style.border_style = AssBorderStyle::OpaqueBox;
                s.settings_dirty = true;
                return true;
            }
            "3" => {
                s.push_design_undo("Border: Unified Box");
                s.settings.ass_style.border_style = AssBorderStyle::UnifiedBox;
                s.settings_dirty = true;
                return true;
            }
            _ => {}
        },
        _ => {}
    }
    false
}

pub(super) fn handle_export_single_keys(s: &mut State, ev: &KeyEvent) -> bool {
    match &ev.key {
        Key::Left => {
            s.step_export_preview_cue(-1);
            true
        }
        Key::Right => {
            s.step_export_preview_cue(1);
            true
        }
        Key::Text(t) => match t.as_str() {
            " " => {
                s.toggle_play();
                true
            }
            "1" => {
                s.settings.burn_track_mode = BurnTrackMode::OriginalOnly;
                s.settings_dirty = true;
                true
            }
            "2" => {
                s.settings.burn_track_mode = BurnTrackMode::TranslatedOnly;
                s.settings_dirty = true;
                true
            }
            "3" => {
                s.settings.burn_track_mode = BurnTrackMode::Bilingual;
                s.settings_dirty = true;
                true
            }
            "4" => {
                s.settings.burn_track_mode = BurnTrackMode::ExternalFile;
                s.settings_dirty = true;
                true
            }
            "e" | "E" => {
                s.export_current(OutputFormat::All);
                true
            }
            "t" | "T" => {
                s.render_10s_test_clip();
                true
            }
            "k" | "K" => {
                s.start_remux_mkv();
                true
            }
            "p" | "P" => {
                let all = ExportPlatformPreset::ALL;
                let cur = all
                    .iter()
                    .position(|&p| p == s.settings.export_platform)
                    .unwrap_or(0);
                s.settings.export_platform = all[(cur + 1) % all.len()];
                s.settings_dirty = true;
                s.toast = Some(format!(
                    "Platform preset: {}",
                    s.settings.export_platform.label()
                ));
                true
            }
            _ => false,
        },
        _ => false,
    }
}

pub(super) fn handle_sync_single_keys(s: &mut State, ev: &KeyEvent) -> bool {
    let shift = ev.mods.shift;
    match &ev.key {
        Key::Up => {
            s.select_adjacent(-1);
            true
        }
        Key::Down => {
            s.select_adjacent(1);
            true
        }
        Key::Left => {
            s.seek_player_delta_s(if shift { -1.0 } else { -0.1 });
            true
        }
        Key::Right => {
            s.seek_player_delta_s(if shift { 1.0 } else { 0.1 });
            true
        }
        Key::Text(t) => match t.to_ascii_lowercase().as_str() {
            " " => {
                s.toggle_play();
                true
            }
            "i" => {
                s.set_selected_in_from_playhead();
                true
            }
            "o" => {
                s.set_selected_out_from_playhead();
                true
            }
            "a" => {
                s.sync_selected_to_playhead(false);
                true
            }
            "1" => {
                s.set_sync_point(1);
                true
            }
            "2" => {
                s.set_sync_point(2);
                true
            }
            "s" => {
                s.run_auto_sync_to_audio();
                true
            }
            "[" => {
                s.jump_shot_cut(-1);
                true
            }
            "]" => {
                s.jump_shot_cut(1);
                true
            }
            "d" => {
                s.start_detect_shot_changes();
                true
            }
            "n" => {
                s.apply_snap_to_shots();
                true
            }
            _ => false,
        },
        _ => false,
    }
}
