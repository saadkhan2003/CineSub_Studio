use crate::settings::StudioLayout;
use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::{
    AssCanvasTool, AssaBgMode, CompareFilter, NavPage, OverlayStudioTab, SegmentFilter,
    SettingsTab, State, StudioViewMode,
};
use cinesub_core::edit::{ExportPlatformPreset, LogoPlacementMode, LogoPosition};
use cinesub_core::subtitle::{AssBorderStyle, BurnTrackMode, OutputFormat, ass_limits};
use cinesub_core::translate::ProofreadScope;
use rune::{Cursor, El, Key, KeyEvent, ScrollSpec, Tx, col, el, row, spacer, text, text_input};

/// Actions that users can interactively rebind in Settings → Paths & Shortcuts.
pub const REBINDABLE_ACTIONS: &[(&str, &str, &str)] = &[
    ("save", "Save Active Subtitles / Settings", "Ctrl+S"),
    ("transcribe", "Start Transcription", "F5"),
    ("full_auto", "1-Click Full Auto Episode (5 Stages)", "Ctrl+Shift+A"),
    ("ai_fix_translate", "AI Fix + Translate All Cues", "Ctrl+Shift+X"),
    ("scout_entities", "AI Scout New Names & Places", "Ctrl+Shift+E"),
    ("single_cue_ai", "AI Fix Single Cue", "Ctrl+Shift+F"),
    ("inline_replace", "Toggle Inline Find & Replace", "Ctrl+H"),
    ("auto_sync", "Auto-Sync Subtitles to Video Audio", "Ctrl+Alt+S"),
    ("rescue_gaps", "Rescue All Missing Speech Gaps", "Ctrl+Alt+G"),
    ("layout_picker", "Open 3×3 Layout Picker", "Ctrl+L"),
    ("quick_split", "Split Cue at Playhead", "S"),
    ("quick_merge", "Merge Cue with Next", "G"),
    ("toggle_theme", "Toggle Dark / Light Theme", "Ctrl+T"),
    ("test_10s_clip", "Render 10s Test Clip Preview", "Ctrl+Shift+T"),
    ("burn_mp4", "Render Burn-In MP4", "Ctrl+Shift+B"),
];

// Button keys, full hover labels, and their primary keyboard shortcuts.
const WAVEFORM_ACTIONS: &[(&str, &str, &str)] = &[
    ("st-undo", "Undo edit", "Ctrl+Z"),
    ("st-redo", "Redo edit", "Ctrl+Y"),
    ("tl-play-sel", "Play waveform selection or selected cue", "P"),
    ("tl-add-cue", "Add cue from selection or playhead", "N"),
    ("tl-rescue-sel", "Transcribe selection (missing speech rescue)", "Shift+T"),
    ("tr-set-in", "Set cue start to playhead", "I"),
    ("tr-set-out", "Set cue end to playhead", "O"),
    ("tr-loop", "Loop selected cue", "R"),
    ("wf-zm-out", "Zoom waveform out", "−"),
    ("wf-sp-5", "Show 5 seconds", "1"),
    ("wf-sp-15", "Show 15 seconds", "2"),
    ("wf-sp-30", "Show 30 seconds", "3"),
    ("wf-zm-fit", "Fit entire waveform", "0"),
    ("wf-zm-in", "Zoom waveform in", "+"),
    ("wf-vzoom-btn", "Cycle waveform vertical gain", "H"),
    ("wf-center-btn", "Center waveform on playhead", "C"),
    ("wf-follow-btn", "Toggle follow playhead", "F"),
    ("wf-snap-btn", "Toggle snap to shot cuts", "X"),
    ("wf-clr-sel", "Clear waveform selection", "Esc"),
    ("st-toggle-player", "Show or hide the video monitor", "Ctrl+Shift+M"),
];

pub(crate) fn studio_button_shortcut(id: &str) -> Option<(&'static str, &'static str, &'static str)> {
    if let Some(&(_, title, shortcut)) = WAVEFORM_ACTIONS.iter().find(|action| action.0 == id) {
        return Some((title, shortcut, ""));
    }
    Some(match id {
        "hdr-toggle-sb" => ("Show or hide sidebar", "Ctrl+B", ""),
        "hdr-open-vid" | "empty-open-media" => ("Open video or audio", "Ctrl+O", ""),
        "hdr-open-srt" | "empty-open-srt" => ("Import subtitles", "Ctrl+Shift+O", ""),
        "hdr-save-tr" => ("Save active subtitles", "Ctrl+S", "save"),
        "hdr-save-lang" => ("Save translated subtitles", "Ctrl+Shift+S", ""),
        "hdr-primary-run" | "empty-transcribe" => ("Start transcription", "F5", "transcribe"),
        "hdr-studio-layouts" => ("Open Studio layout picker", "Ctrl+L", "layout_picker"),
        "hdr-toggle-panel" => ("Show or hide cue inspector", "Ctrl+Shift+I", ""),
        "mon-flip-layout" => ("Cycle Studio layout", "Ctrl+Shift+L", ""),
        "mon-mpv" => ("Open media in mpv at playhead", "M", ""),
        "tr-play" => ("Play or pause media", "Space", ""),
        "tr-b5" => ("Seek backward five seconds", "J", ""),
        "tr-f5" => ("Seek forward five seconds", "L", ""),
        "tr-bf" => ("Step backward one frame", "←", ""),
        "tr-ff" => ("Step forward one frame", "→", ""),
        "tr-rate" => ("Cycle playback speed", "[ / ]", ""),
        "tr-mute" => ("Mute or unmute", "U", ""),
        "flt-all" => ("Show all cues", "F2", ""),
        "flt-dlg" => ("Show voice cues", "F3", ""),
        "flt-mus" => ("Show music cues", "F4", ""),
        "flt-qc" => ("Show cues with QC issues", "F6", ""),
        "cue-track-switch" | "mon-track-pills" => ("Cycle original, translated and bilingual tracks", "B", ""),
        "studio-search" => ("Focus cue search", "Ctrl+F", ""),
        "studio-find-toggle" => ("Toggle inline Find & Replace bar", "Ctrl+H", "inline_replace"),
        "st-inline-prev" => ("Previous Find match", "Q", ""),
        "st-inline-next" => ("Next Find match", "W", ""),
        "blk-ai-fix" => ("AI Fix selected cues", "Ctrl+Shift+F", ""),
        "studio-vm-list" | "studio-vm-src" => ("Toggle List and Source views", "V", ""),
        "es-prev" | "insp-prev" => ("Select previous cue", "↑", ""),
        "es-next" | "insp-next" => ("Select next cue", "↓", ""),
        "es-type" => ("Toggle cue between voice and music", "T", ""),
        "es-add-a" | "insp-ins-a" => ("Insert cue after selected cue", "Alt+N", ""),
        "insp-ins-b" => ("Insert cue before selected cue", "Shift+N", ""),
        "es-split" | "insp-split" => ("Split cue at playhead", "S", "quick_split"),
        "es-merge" | "insp-merge" => ("Merge cue with next", "G", "quick_merge"),
        "es-del" | "insp-del" => ("Delete selected cue", "Del", ""),
        "insp-dup" => ("Duplicate selected cue", "D", ""),
        "nudge-st-m1" => ("Move cue start back 100 ms", "Alt+←", ""),
        "nudge-st-p1" => ("Move cue start forward 100 ms", "Alt+→", ""),
        "nudge-en-m1" => ("Move cue end back 100 ms", "Alt+Shift+←", ""),
        "nudge-en-p1" => ("Move cue end forward 100 ms", "Alt+Shift+→", ""),
        "es-fmt-i" | "insp-tag-i" => ("Toggle inline italic", "Ctrl+I", ""),
        "insp-tag-u" => ("Toggle inline underline", "Ctrl+U", ""),
        "es-ai-fix-cue" | "insp-ai-fix-cue" => ("Open AI Fix for selected cue", "Ctrl+Shift+F", "single_cue_ai"),
        "es-ai-quick" | "insp-ai-quick" => ("Quick Fix selected cue", "Ctrl+Alt+F", ""),
        "es-go-tr" | "insp-go-tr" => ("Open AI Fix and Translate", "Alt+T", ""),
        "st-zm-out" => ("Reduce Studio UI zoom", "Ctrl+−", ""),
        "st-zm-in" => ("Increase Studio UI zoom", "Ctrl++", ""),
        "st-zm-rst" => ("Reset Studio UI zoom", "Ctrl+0", ""),
        "st-theme" => ("Toggle light or dark appearance", "Ctrl+T", "toggle_theme"),
        "st-shortcuts" => ("Open Keyboard Shortcuts · hold Ctrl to reveal hints in Studio", "F1", ""),
        _ => return None,
    })
}

pub fn format_key_chord(ev: &KeyEvent) -> Option<String> {
    let key_name = match &ev.key {
        Key::Function(n) => format!("F{n}"),
        Key::Enter => "Enter".to_string(),
        Key::Backspace => "Backspace".to_string(),
        Key::Delete => "Del".to_string(),
        Key::Tab => "Tab".to_string(),
        Key::Text(t) => {
            if t == " " {
                "Space".to_string()
            } else {
                let trimmed = t.trim();
                if trimmed.is_empty() || trimmed.chars().count() != 1 {
                    return None;
                }
                trimmed.to_ascii_uppercase()
            }
        }
        _ => return None,
    };
    let mut parts: Vec<&str> = Vec::new();
    if ev.mods.ctrl || ev.mods.cmd {
        parts.push("Ctrl");
    }
    if ev.mods.alt {
        parts.push("Alt");
    }
    if ev.mods.shift {
        parts.push("Shift");
    }
    if parts.is_empty() {
        Some(key_name)
    } else {
        Some(format!("{}+{key_name}", parts.join("+")))
    }
}

fn dispatch_rebindable_action(s: &mut State, action_id: &str) -> bool {
    match action_id {
        "save" => {
            if !s.segments.is_empty() {
                s.export_current(s.settings.output_format);
            } else {
                s.save_settings();
            }
            true
        }
        "transcribe" => {
            s.start_transcription();
            true
        }
        "full_auto" => {
            s.start_full_auto_episode();
            true
        }
        "ai_fix_translate" => {
            s.start_ai_proofread(ProofreadScope::OriginalAndTranslate);
            true
        }
        "scout_entities" => {
            s.start_ai_entity_scout();
            s.open_page(NavPage::Glossaries);
            true
        }
        "single_cue_ai" => {
            s.open_single_cue_ai_modal();
            true
        }
        "inline_replace" => {
            if s.page != NavPage::Studio {
                s.open_page(NavPage::Studio);
            }
            s.studio_find_open = !s.studio_find_open;
            true
        }
        "auto_sync" => {
            s.run_auto_sync_to_audio();
            true
        }
        "rescue_gaps" => {
            s.start_rescue_all_missing_gaps();
            true
        }
        "layout_picker" => {
            if s.page != NavPage::Studio {
                s.open_page(NavPage::Studio);
            }
            s.layout_picker_open = !s.layout_picker_open;
            true
        }
        "quick_split" => {
            s.split_selected_cue_at_playhead();
            true
        }
        "quick_merge" => {
            s.merge_selected_with_next();
            true
        }
        "toggle_theme" => {
            s.toggle_theme();
            true
        }
        "test_10s_clip" => {
            s.render_10s_test_clip();
            true
        }
        "burn_mp4" => {
            s.start_burn_mp4();
            true
        }
        _ => false,
    }
}

/// Global & page-aware keyboard shortcut dispatcher attached via `.key_layer(...)` on the root shell.
///
/// Rune routes keys inside a focused `text_input` to the text editor FIRST, so normal typing
/// (letters, Space, Backspace, Arrows, digits) is never stolen while typing Turkish/Urdu text.
/// Unclaimed chords (`Ctrl+S`, `Ctrl+Z`, `Alt+1..9`, `F1..F12`, `Escape`) bubble up here
/// automatically, and when no text input is focused, single-key studio shortcuts work everywhere!
pub fn handle_global_key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let ctrl_or_cmd = ev.mods.ctrl || ev.mods.cmd;
    let alt = ev.mods.alt;
    let shift = ev.mods.shift;

    // ── 0. Escape & Modals ───────────────────────────────────────────────────
    if ev.key == Key::Escape {
        if s.shortcut_capturing_action.is_some() {
            s.shortcut_capturing_action = None;
            s.toast = Some("Shortcut capture cancelled.".to_string());
            return true;
        }
        if s.open_dropdown.is_some() {
            s.close_dropdown();
            return true;
        }
        if s.onboarding_open {
            s.complete_onboarding();
            return true;
        }
        if s.walkthrough_active {
            s.finish_walkthrough_tour();
            return true;
        }
        if s.shortcuts_modal_open {
            s.shortcuts_modal_open = false;
            return true;
        }
        if s.cue_ai_open {
            if !s.cue_ai_running {
                s.cue_ai_open = false;
            }
            return true;
        }
        if s.layout_picker_open {
            s.layout_picker_open = false;
            return true;
        }
        if s.waveform_selection.is_some() {
            s.waveform_selection = None;
            return true;
        }
        tx.blur();
        return true;
    }

    // Interactive shortcut rebinding capture mode (Settings → Storage & Shortcuts)
    if let Some(action_id) = s.shortcut_capturing_action.clone() {
        if let Some(chord) = format_key_chord(ev) {
            s.settings
                .custom_shortcuts
                .insert(action_id.clone(), chord.clone());
            s.shortcut_capturing_action = None;
            s.settings_dirty = true;
            let _ = s.settings.save();
            s.toast = Some(format!("Shortcut rebound: {action_id} → {chord}"));
            return true;
        }
        return false;
    }

    // Dispatch any user-customized shortcut overrides FIRST
    if !s.settings.custom_shortcuts.is_empty()
        && !s.shortcuts_modal_open
        && !s.cue_ai_open
        && !s.layout_picker_open
    {
        if let Some(chord) = format_key_chord(ev) {
            let matched = s
                .settings
                .custom_shortcuts
                .iter()
                .find(|(_, bound)| bound.eq_ignore_ascii_case(&chord))
                .map(|(act, _)| act.clone());
            if let Some(act) = matched {
                if dispatch_rebindable_action(s, &act) {
                    return true;
                }
            }
        }
    }

    // F1 or Ctrl+/ toggles Keyboard Shortcuts Cheat Sheet
    if ev.key == Key::Function(1) || ev.is_command('/') {
        s.shortcuts_modal_open = !s.shortcuts_modal_open;
        if s.open_dropdown.is_some() {
            s.close_dropdown();
            return true;
        }
        if s.onboarding_open {
            s.complete_onboarding();
            return true;
        }
        if s.walkthrough_active {
            s.finish_walkthrough_tour();
            return true;
        }
        if s.shortcuts_modal_open {
            s.layout_picker_open = false;
        }
        return true;
    }

    // While Layout Picker modal is open, 1..9 switches layout immediately!
    if s.layout_picker_open {
        if let Key::Text(ref t) = ev.key {
            if let Some(ch) = t.chars().next() {
                if ('1'..='9').contains(&ch) {
                    let idx = (ch as usize) - ('1' as usize);
                    if let Some(&lay) = StudioLayout::ALL.get(idx) {
                        s.apply_studio_layout(lay);
                        return true;
                    }
                }
            }
        }
        return false;
    }

    // If Single-Cue AI Fix modal is open, Ctrl+Enter submits immediately; other typing stays in inputs!
    if s.cue_ai_open {
        if ctrl_or_cmd && ev.key == Key::Enter {
            s.start_single_cue_ai_fix(None);
            return true;
        }
        return false;
    }

    // If shortcuts modal is open, let its search input handle typing; '?' closes it when unfocused
    if s.shortcuts_modal_open {
        if let Key::Text(ref t) = ev.key {
            if t == "?" {
                s.shortcuts_modal_open = false;
                return true;
            }
        }
        return false;
    }

    // ── 1. Global Ctrl / Cmd Chords (Work on EVERY page!) ────────────────────
    if let Key::Command(c) = ev.key {
        match (c, shift, alt) {
            // File & Project
            ('o', false, false) => {
                s.start_file_picker(false, false);
                return true;
            }
            ('o', true, false) => {
                s.start_file_picker(true, false);
                return true;
            }
            ('s', false, false) => {
                match s.page {
                    NavPage::Settings | NavPage::AssaDesigner | NavPage::LogoStudio => {
                        s.save_settings();
                    }
                    _ => {
                        if !s.segments.is_empty() {
                            s.export_current(s.settings.output_format);
                        } else {
                            s.save_settings();
                        }
                    }
                }
                return true;
            }
            ('s', true, false) => {
                s.export_translated_srt();
                return true;
            }
            // Smart Page-Aware Undo / Redo (Design Undo on ASSA/Logo, Subtitle Undo elsewhere!)
            ('z', false, false) => {
                if matches!(s.page, NavPage::AssaDesigner | NavPage::LogoStudio) {
                    if !s.undo_design() {
                        s.undo();
                    }
                } else {
                    s.undo();
                }
                return true;
            }
            ('z', true, false) | ('y', false, false) => {
                if matches!(s.page, NavPage::AssaDesigner | NavPage::LogoStudio) {
                    if !s.redo_design() {
                        s.redo();
                    }
                } else {
                    s.redo();
                }
                return true;
            }
            // Commercial Power Chords (Global!)
            ('a', false, false) if s.page == NavPage::Studio => {
                s.toggle_select_all_cues();
                return true;
            }
            ('a', true, false) => {
                s.start_full_auto_episode();
                return true;
            }
            ('b', true, false) => {
                s.start_burn_mp4();
                return true;
            }
            ('e', true, false) => {
                s.start_ai_entity_scout();
                s.open_page(NavPage::Glossaries);
                return true;
            }
            ('t', true, false) => {
                s.render_10s_test_clip();
                return true;
            }
            ('x', true, false) => {
                s.start_ai_proofread(ProofreadScope::OriginalAndTranslate);
                return true;
            }
            ('s', false, true) => {
                s.run_auto_sync_to_audio();
                return true;
            }
            ('g', false, true) => {
                s.start_rescue_all_missing_gaps();
                return true;
            }
            // Workspace Panes & Appearance
            ('b', false, false) => {
                s.settings.show_sidebar = !s.settings.show_sidebar;
                let _ = s.settings.save();
                return true;
            }
            ('i', true, false) => {
                s.settings.show_right_panel = !s.settings.show_right_panel;
                let _ = s.settings.save();
                return true;
            }
            ('m', true, false) => {
                s.settings.show_player = !s.settings.show_player;
                let _ = s.settings.save();
                return true;
            }
            ('w', true, false) => {
                s.settings.show_waveform = !s.settings.show_waveform;
                let _ = s.settings.save();
                return true;
            }
            ('l', false, false) => {
                if s.page == NavPage::Studio {
                    s.layout_picker_open = !s.layout_picker_open;
                } else {
                    s.open_page(NavPage::Studio);
                    s.layout_picker_open = true;
                }
                return true;
            }
            ('l', true, false) => {
                let next = s.settings.studio_layout.next();
                s.apply_studio_layout(next);
                return true;
            }
            ('t', false, false) => {
                s.toggle_theme();
                return true;
            }
            (',', false, false) => {
                s.open_page(NavPage::Settings);
                return true;
            }
            ('=', _, false) | ('+', _, false) => {
                s.adjust_zoom(1);
                return true;
            }
            ('-', _, false) => {
                s.adjust_zoom(-1);
                return true;
            }
            ('0', false, false) => {
                s.set_zoom(1.0);
                return true;
            }
            ('f', false, false) => {
                if s.page != NavPage::Studio {
                    s.open_page(NavPage::Studio);
                }
                tx.focus_when_shown("studio-search", true);
                return true;
            }
            ('h', false, false) => {
                if s.page != NavPage::Studio {
                    s.open_page(NavPage::Studio);
                }
                s.studio_find_open = !s.studio_find_open;
                if s.studio_find_open {
                    tx.focus_when_shown("st-inline-find", true);
                }
                return true;
            }
            ('f', true, false) => {
                s.open_single_cue_ai_modal();
                return true;
            }
            ('f', false, true) if s.page == NavPage::Studio => {
                s.start_single_cue_ai_fix(None);
                return true;
            }
            // Inline Subtitle Formatting & Cue / Mask Duplicate
            ('i', false, false) if s.page == NavPage::Studio => {
                s.apply_inline_cue_tag("i");
                return true;
            }
            ('u', false, false) if s.page == NavPage::Studio => {
                s.apply_inline_cue_tag("u");
                return true;
            }
            ('d', false, false) => {
                if s.page == NavPage::LogoStudio && s.overlay_tab == OverlayStudioTab::BlurMasks {
                    s.duplicate_selected_blur_mask();
                } else if s.page == NavPage::Studio {
                    s.duplicate_selected_cue();
                }
                return true;
            }
            // Ctrl+Alt+1..9: Switch Studio Layout directly
            (d, false, true) if ('1'..='9').contains(&d) => {
                let idx = (d as usize) - ('1' as usize);
                if let Some(&lay) = StudioLayout::ALL.get(idx) {
                    s.open_page(NavPage::Studio);
                    s.apply_studio_layout(lay);
                    return true;
                }
            }
            _ => {}
        }
    }

    // Ctrl+Enter = Primary Execute action of the active page!
    if ctrl_or_cmd && ev.key == Key::Enter {
        match s.page {
            NavPage::ExportBurn => s.start_burn_mp4(),
            NavPage::Translator => s.start_translation(),
            NavPage::BatchQueue => s.start_batch_queue(),
            NavPage::Settings | NavPage::AssaDesigner | NavPage::LogoStudio => s.save_settings(),
            NavPage::Studio => s.play_waveform_selection_or_cue(),
            NavPage::SyncTiming => s.apply_two_point_sync(),
            NavPage::EditQc => s.apply_fix_netflix_errors(),
            _ => {}
        }
        return true;
    }

    // ── 2. Alt Navigation Across ALL 13 Tabs + Fine Cue Editing ──────────────
    if alt && !ctrl_or_cmd {
        match &ev.key {
            Key::Text(t) => {
                let target = match t.to_ascii_lowercase().as_str() {
                    "1" => Some(NavPage::Dashboard),
                    "2" => Some(NavPage::Studio),
                    "3" => Some(NavPage::BatchQueue),
                    "4" => Some(NavPage::AssaDesigner),
                    "5" => Some(NavPage::LogoStudio),
                    "6" => Some(NavPage::ExportBurn),
                    "7" => Some(NavPage::SyncTiming),
                    "8" => Some(NavPage::EditQc),
                    "9" => Some(NavPage::CompareMerge),
                    "n" if s.page == NavPage::Studio && !shift => {
                        s.insert_cue(true);
                        return true;
                    }
                    "t" => Some(NavPage::Translator),
                    "g" => Some(NavPage::Glossaries),
                    "d" => Some(NavPage::Downloads),
                    _ => None,
                };
                if let Some(pg) = target {
                    s.open_page(pg);
                    return true;
                }
            }
            Key::Up => {
                s.select_adjacent(-1);
                return true;
            }
            Key::Down => {
                s.select_adjacent(1);
                return true;
            }
            Key::Left => {
                s.nudge_selected_time(!shift, -100);
                return true;
            }
            Key::Right => {
                s.nudge_selected_time(!shift, 100);
                return true;
            }
            _ => {}
        }
    }

    // ── 3. Function Keys (F2..F12) — Always Safe Even Inside Text Inputs! ────
    if let Key::Function(n) = ev.key {
        match n {
            2 => {
                s.filter = SegmentFilter::All;
                return true;
            }
            3 => {
                s.filter = SegmentFilter::Dialogue;
                return true;
            }
            4 => {
                s.filter = SegmentFilter::Music;
                return true;
            }
            5 => {
                if s.page == NavPage::Downloads {
                    s.refresh_dependency_health();
                } else {
                    s.start_transcription();
                }
                return true;
            }
            6 => {
                s.filter = SegmentFilter::Issues;
                return true;
            }
            7 => {
                s.apply_consistency_autofix();
                return true;
            }
            8 => {
                s.apply_fix_netflix_errors();
                return true;
            }
            9 => {
                s.render_exact_preview_now();
                return true;
            }
            10 => {
                s.start_detect_shot_changes();
                return true;
            }
            11 => {
                s.set_selected_in_from_playhead();
                return true;
            }
            12 => {
                s.set_selected_out_from_playhead();
                return true;
            }
            _ => {}
        }
    }

    // Do not run bare single-key shortcuts if Ctrl/Cmd/Alt is held
    if ctrl_or_cmd || alt {
        return false;
    }

    // ── 4. Bare '?' Opens Keyboard Shortcuts Cheat Sheet Anywhere ────────────
    if let Key::Text(ref t) = ev.key {
        if t == "?" {
            s.shortcuts_modal_open = true;
            return true;
        }
    }

    // ── 5. Page-Specific Single-Key Fast Shortcuts (ALL 13 Tabs!) ────────────
    match s.page {
        NavPage::Dashboard => handle_dashboard_single_keys(s, ev),
        NavPage::Studio => handle_studio_single_keys(s, ev, tx),
        NavPage::BatchQueue => handle_queue_single_keys(s, ev),
        NavPage::LogoStudio => handle_logo_blur_single_keys(s, ev),
        NavPage::AssaDesigner => handle_assa_single_keys(s, ev),
        NavPage::ExportBurn => handle_export_single_keys(s, ev),
        NavPage::SyncTiming => handle_sync_single_keys(s, ev),
        NavPage::EditQc => handle_edit_qc_single_keys(s, ev),
        NavPage::CompareMerge => handle_compare_single_keys(s, ev),
        NavPage::Translator => handle_translator_single_keys(s, ev),
        NavPage::Glossaries => handle_glossaries_single_keys(s, ev),
        NavPage::Downloads => handle_downloads_single_keys(s, ev),
        NavPage::Settings => handle_settings_single_keys(s, ev),
    }
}

fn handle_dashboard_single_keys(s: &mut State, ev: &KeyEvent) -> bool {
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

fn handle_queue_single_keys(s: &mut State, ev: &KeyEvent) -> bool {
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

fn handle_edit_qc_single_keys(s: &mut State, ev: &KeyEvent) -> bool {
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

fn handle_compare_single_keys(s: &mut State, ev: &KeyEvent) -> bool {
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

fn handle_translator_single_keys(s: &mut State, ev: &KeyEvent) -> bool {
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

fn handle_glossaries_single_keys(s: &mut State, ev: &KeyEvent) -> bool {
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

fn handle_downloads_single_keys(s: &mut State, ev: &KeyEvent) -> bool {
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

fn handle_settings_single_keys(s: &mut State, ev: &KeyEvent) -> bool {
    if let Key::Text(ref t) = ev.key {
        match t.to_ascii_lowercase().as_str() {
            "1" => { s.settings_tab = SettingsTab::Appearance; return true; }
            "2" => { s.settings_tab = SettingsTab::Engine; return true; }
            "3" => { s.settings_tab = SettingsTab::AudioVad; return true; }
            "4" => { s.settings_tab = SettingsTab::WhisperMusic; return true; }
            "5" => { s.settings_tab = SettingsTab::Translation; return true; }
            "6" => { s.settings_tab = SettingsTab::Paths; return true; }
            "e" => { s.pick_export_profile(); return true; }
            "i" => { s.pick_import_profile(); return true; }
            _ => {}
        }
    }
    false
}

fn handle_studio_single_keys(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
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
                s.save_active_video_project();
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

fn handle_logo_blur_single_keys(s: &mut State, ev: &KeyEvent) -> bool {
    let step = if ev.mods.shift { 2 } else { 10 };
    let is_blur = s.overlay_tab == OverlayStudioTab::BlurMasks;
    match &ev.key {
        Key::Tab => {
            s.overlay_tab = if is_blur {
                OverlayStudioTab::Logo
            } else {
                OverlayStudioTab::BlurMasks
            };
            true
        }
        Key::Left => {
            if is_blur {
                s.nudge_selected_blur_xy(-step, 0);
            } else {
                s.nudge_logo_xy(-step, 0);
            }
            true
        }
        Key::Right => {
            if is_blur {
                s.nudge_selected_blur_xy(step, 0);
            } else {
                s.nudge_logo_xy(step, 0);
            }
            true
        }
        Key::Up => {
            if is_blur {
                s.nudge_selected_blur_xy(0, -step);
            } else {
                s.nudge_logo_xy(0, -step);
            }
            true
        }
        Key::Down => {
            if is_blur {
                s.nudge_selected_blur_xy(0, step);
            } else {
                s.nudge_logo_xy(0, step);
            }
            true
        }
        Key::Delete if is_blur => {
            s.delete_selected_blur_mask();
            true
        }
        Key::Text(t) => match t.to_ascii_lowercase().as_str() {
            " " => {
                s.toggle_play();
                true
            }
            "d" if is_blur => {
                s.duplicate_selected_blur_mask();
                true
            }
            "k" if is_blur => {
                s.add_mask_keyframe_at_playhead();
                true
            }
            "w" if is_blur => {
                s.draw_mask = !s.draw_mask;
                true
            }
            "l" if !is_blur => {
                s.add_extra_logo_slot();
                true
            }
            "r" => {
                s.reset_overlay_layout();
                true
            }
            "1" => {
                if is_blur {
                    s.add_blur_mask_preset("mosaic_tr");
                } else {
                    s.settings.logo.placement_mode = LogoPlacementMode::Anchor;
                    s.settings.logo.position = LogoPosition::TopLeft;
                    s.sync_logo_inputs_from_settings();
                    s.settings_dirty = true;
                }
                true
            }
            "2" => {
                if is_blur {
                    s.add_blur_mask_preset("mosaic_tl");
                } else {
                    s.settings.logo.placement_mode = LogoPlacementMode::Anchor;
                    s.settings.logo.position = LogoPosition::TopRight;
                    s.sync_logo_inputs_from_settings();
                    s.settings_dirty = true;
                }
                true
            }
            "3" => {
                if is_blur {
                    s.add_blur_mask_preset("hardsub_bottom");
                } else {
                    s.settings.logo.placement_mode = LogoPlacementMode::Anchor;
                    s.settings.logo.position = LogoPosition::BottomLeft;
                    s.sync_logo_inputs_from_settings();
                    s.settings_dirty = true;
                }
                true
            }
            "4" => {
                if is_blur {
                    s.add_blur_mask_preset("glass");
                } else {
                    s.settings.logo.placement_mode = LogoPlacementMode::Anchor;
                    s.settings.logo.position = LogoPosition::BottomRight;
                    s.sync_logo_inputs_from_settings();
                    s.settings_dirty = true;
                }
                true
            }
            _ => false,
        },
        _ => false,
    }
}

fn handle_assa_single_keys(s: &mut State, ev: &KeyEvent) -> bool {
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
                    s.save_active_video_project();
                    s.toast = Some("Reset subtitle position to 0,0 (Ctrl+Z to undo).".into());
                }
                return true;
            }
            "+" | "=" => {
                s.push_design_undo("Font Size +2");
                let hi = *ass_limits::FONT_SIZE.end();
                s.settings.ass_style.font_size = (s.settings.ass_style.font_size + 2).min(hi);
                s.settings_dirty = true;
                s.save_active_video_project();
                return true;
            }
            "-" => {
                s.push_design_undo("Font Size −2");
                let lo = *ass_limits::FONT_SIZE.start();
                s.settings.ass_style.font_size = s.settings.ass_style.font_size.saturating_sub(2).max(lo);
                s.settings_dirty = true;
                s.save_active_video_project();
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

fn handle_export_single_keys(s: &mut State, ev: &KeyEvent) -> bool {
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
                let cur = all.iter().position(|&p| p == s.settings.export_platform).unwrap_or(0);
                s.settings.export_platform = all[(cur + 1) % all.len()];
                s.settings_dirty = true;
                let _ = s.settings.save();
                s.toast = Some(format!("Platform preset: {}", s.settings.export_platform.label()));
                true
            }
            _ => false,
        },
        _ => false,
    }
}

fn handle_sync_single_keys(s: &mut State, ev: &KeyEvent) -> bool {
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

// ─── Interactive Searchable Keyboard Shortcuts Cheat Sheet Modal (`?` / `F1`) ─

struct ShortcutGroup {
    title: &'static str,
    badge: &'static str,
    items: &'static [(&'static str, &'static str)],
}

const SHORTCUT_GROUPS: &[ShortcutGroup] = &[
    ShortcutGroup {
        title: "Navigation, Undo & Global Power Chords",
        badge: "GLOBAL",
        items: &[
            ("?  /  F1", "Open / Close Keyboard Shortcuts Cheat Sheet"),
            ("Hold Ctrl", "Reveal shortcut keys beside Studio buttons"),
            ("Alt + 1 .. 9", "Switch Tabs (Dashboard → Compare & Merge)"),
            ("Alt + T / G / D", "AI Translate · Glossaries · Downloads"),
            ("Ctrl + ,", "Open Studio Settings"),
            ("Ctrl + O / ⇧O", "Open Video/Audio · Import Subtitles"),
            ("Ctrl + S / ⇧S", "Save Active · Save Translated .SRT"),
            ("Ctrl + Z / Y (⇧Z)", "Smart Undo / Redo (Subtitles OR ASSA/Logo/Masks)"),
            ("Ctrl + Shift + A", "1-Click Full Auto Episode (5-Stage Pipeline)"),
            ("Ctrl + Shift + X", "AI Fix + Translate All Cues"),
            ("Ctrl + Shift + E", "✨ AI Scout New Names & Places (Living Memory)"),
            ("Ctrl + Shift + F", "AI Fix Single Translated Cue (with/without prompt)"),
            ("Ctrl + Shift + T / B", "Render 10s Test Clip · Render Full MP4"),
            ("Ctrl + Alt + S / G", "Auto-Sync to Audio · Rescue Missing Speech Gaps"),
            ("Ctrl + L / ⇧L", "3×3 Layout Picker · Cycle Layout (L1–L9)"),
            ("Ctrl + Alt + 1..9", "Jump Directly to Studio Layout 1–9"),
            ("Ctrl + B / ⇧I / ⇧M / ⇧W", "Toggle Sidebar · Inspector · Monitor · Wave"),
            ("Ctrl + T  ·  Ctrl + +/−/0", "Toggle Dark/Light Theme · UI Zoom"),
            ("F7 / F8 / F9 / F10", "Consistency Fix · Netflix QC · 1:1 Frame · Detect Shots"),
            ("Esc", "Close Modal · Clear Selection · Unfocus Input"),
        ],
    },
    ShortcutGroup {
        title: "Playback & Shuttle",
        badge: "STUDIO",
        items: &[
            ("Space  /  K", "Play / Pause Video & Audio"),
            ("J  /  L", "Jump −5s / +5s  (Hold Shift for ±1s)"),
            ("←  /  →", "Step −1 Frame / +1 Frame  (Shift = ±1s)"),
            ("P  /  R", "Audition Cue/Selection · Loop Selected Cue"),
            ("[  /  ]", "Cycle Playback Speed (0.5× → 2.0×)"),
            ("U  /  M", "Mute/Unmute Audio · Open External mpv"),
        ],
    },
    ShortcutGroup {
        title: "Subtitle Editing, Bulk Select & Search",
        badge: "STUDIO",
        items: &[
            ("↑  /  ↓   (or Alt+↑/↓)", "Select Previous / Next Cue"),
            ("Home  /  End", "Jump to First / Last Cue"),
            ("A  /  Ctrl+A  /  ⇧A", "Toggle Bulk Check · Select All · Clear Selection"),
            ("Ctrl + F  /  /", "Focus Cue Search Box"),
            ("Ctrl + H  /  E", "Toggle Inline Find & Replace Bar"),
            ("Q  /  W", "Previous / Next Find Match or QC Issue"),
            ("I  /  O   (or F11/F12)", "Set Cue In / Out Timecode to Playhead"),
            ("Alt+←/→  (⇧ = End)", "Nudge Cue Start / End by ±100ms"),
            ("N  /  Insert  /  ⇧N / Alt+N", "Insert Cue · Before · After"),
            ("S  /  G  /  D  /  Del", "Split · Merge · Duplicate · Delete Cue"),
            ("T  /  V  /  B", "Toggle ♪ Music · List/Source · TR/UR/Both"),
            ("Ctrl+Alt+F", "Quick Fix Selected Cue"),
            ("Ctrl + I  /  Ctrl + U", "Toggle Inline <i> Italic / <u> Underline"),
            ("Z", "Zoom & Center Waveform on Playhead (15s)"),
            ("F2 / F3 / F4 / F6", "Filter: All · Voice · ♪ Music · QC Issues"),
            ("F5", "Start Transcription (Vulkan Whisper)"),
        ],
    },
    ShortcutGroup {
        title: "Waveform & Precision Zoom",
        badge: "WAVEFORM",
        items: &[
            ("Wheel / ⇧Wheel / Alt+Wheel", "Zoom · Pan Left/Right · Vertical Gain"),
            ("Drag / Double-Click", "Select Audio Range · Play / Pause"),
        ],
    },
    ShortcutGroup {
        title: "ASSA Designer, Logo & Mosaic Studio",
        badge: "DESIGN",
        items: &[
            ("ASSA: A / X / S", "Canvas Tool: Arrange · Box Padding · Shadow"),
            ("ASSA: 1 / 2 / 3", "Border: Outline · Opaque Box · Unified Box"),
            ("ASSA: + / −  ·  R", "Font Size ±2px · Reset Position Offset"),
            ("ASSA: D / M / B / ← →", "Cycle Night/Snow/Split · ♪ · Bilingual · Cue"),
            ("Logo/Mask: Tab", "Switch Logo Watermark ↔ Mosaic Masks"),
            ("Logo/Mask: ← ↑ ↓ → (⇧=2px)", "Nudge Logo or Selected Mask (Undoable!)"),
            ("Logo/Mask: 1 / 2 / 3 / 4", "Snap Logo Corner or Add Mosaic Preset"),
            ("Logo/Mask: L / W / K", "+ Extra Watermark · Draw Mask · + Keyframe"),
            ("Logo/Mask: D / Del / R", "Duplicate · Delete Mask · Reset Logo/Mask"),
            ("Every Number Control: ↺", "Revert single figure one step back"),
        ],
    },
    ShortcutGroup {
        title: "Export, Sync, QC, Compare, AI & Glossaries",
        badge: "WORKFLOWS",
        items: &[
            ("Ctrl + Enter", "Execute Primary Action on Active Page"),
            ("Dashboard: Enter / A / T / B", "Open Studio · Full Auto · Transcribe · Queue"),
            ("Batch Queue: Space / A / C / S / R", "Start/Pause · +Episodes · +Current · Skip · Retry"),
            ("Export: 1..4 / T / K / E / P", "Track · Test 10s · Soft MKV · Export All · Platform"),
            ("Sync: S / [ / ] / D / N", "Auto-Sync Audio · Prev/Next Cut · Detect · Snap"),
            ("Sync: I / O / A / 1 / 2", "In=Vid · Out=Vid · Align All · Pt1 / Pt2"),
            ("Edit & QC: N / C / A / G / U", "Netflix QC · Common · Consistency · Gaps · Urdu"),
            ("Compare: 1..3 / O / U / A", "Filter · Open File · vs Undo · Adopt All Diffs"),
            ("AI Tab: F / O / M / P / S / V / T", "Fix+Tr · Orig · Missing · Polish · Scout · ♂/♀ · TM"),
            ("Glossaries: S / A / F / N", "Scan Episode · AI Scout · Fix ASR · +New Bible"),
            ("Downloads: R / D / I", "Verify All · Download Missing · Install Menu"),
            ("Settings: 1..6 / E / I", "Switch Tabs · Export / Import .cinesubprofile"),
        ],
    },
];

pub fn shortcuts_modal_overlay(s: &State, p: &Palette) -> El {
    let q = s.shortcuts_filter.text.trim().to_ascii_lowercase();

    let mut left_col = col().grow(1.0).min_w(0.0).gap(12.0);
    let mut right_col = col().grow(1.0).min_w(0.0).gap(12.0);
    let mut shown_groups = 0usize;

    for (gi, grp) in SHORTCUT_GROUPS.iter().enumerate() {
        let filtered: Vec<(&str, &str)> = grp
            .items
            .iter()
            .copied()
            .chain(WAVEFORM_ACTIONS.iter().filter(|_| grp.badge == "WAVEFORM")
                .map(|&(_, title, keys)| (keys, title)))
            .filter(|(k, d)| {
                q.is_empty()
                    || k.to_ascii_lowercase().contains(&q)
                    || d.to_ascii_lowercase().contains(&q)
                    || grp.title.to_ascii_lowercase().contains(&q)
            })
            .collect();
        if filtered.is_empty() {
            continue;
        }
        shown_groups += 1;

        let mut card = col()
            .key(format!("sc-grp-{gi}"))
            .w_full()
            .padding(12.0)
            .gap(6.0)
            .radius(p.r_md)
            .fill(p.card)
            .border(1.0, p.border)
            .child(
                row()
                    .w_full()
                    .center_y()
                    .justify_between()
                    .pb(4.0)
                    .child(text(grp.title).font(p.font_label()).color(p.fg))
                    .child(ui::badge(p, grp.badge, BadgeVariant::Secondary)),
            );

        for (ii, (keys, desc)) in filtered.iter().enumerate() {
            if ii > 0 {
                card = card.child(ui::separator(p));
            }
            card = card.child(
                row()
                    .w_full()
                    .py(2.0)
                    .gap(8.0)
                    .center_y()
                    .justify_between()
                    .child(
                        text(*desc)
                            .font(p.font_small())
                            .color(p.fg_secondary),
                    )
                    .child(ui::kbd_sm(p, keys)),
            );
        }

        if gi % 2 == 0 {
            left_col = left_col.child(card);
        } else {
            right_col = right_col.child(card);
        }
    }

    let body = if shown_groups == 0 {
        el().w_full()
            .h(180.0)
            .center()
            .child(
                text(format!("No shortcuts matching \"{}\"", s.shortcuts_filter.text))
                    .font(p.font_body())
                    .color(p.fg_muted),
            )
    } else {
        row()
            .w_full()
            .gap(12.0)
            .child(left_col)
            .child(right_col)
    };

    let dialog = col()
        .key("shortcuts-modal-dialog")
        .w(p.sz(920.0).min(1160.0))
        .h(p.sz(640.0).min(760.0))
        .padding(18.0)
        .gap(12.0)
        .radius(p.r_md)
        .fill(p.popover)
        .border(1.0, p.border_strong)
        .box_shadow(rune::Shadow {
            x: 0.0,
            y: 14.0,
            blur: 40.0,
            spread: 0.0,
            color: ui::rgba(0, 0, 0, 0.55),
            inset: false,
        })
        .child(
            row()
                .w_full()
                .gap(10.0)
                .center_y()
                .child(
                    col()
                        .gap(2.0)
                        .child(text("Keyboard Shortcuts").font(p.font_h1()).color(p.fg))
                        .child(
                            text("Press ? or F1 anytime to toggle · Single-key shortcuts pause automatically while typing in text fields.")
                                .font(p.font_small())
                                .color(p.fg_muted),
                        ),
                )
                .child(spacer())
                .child(
                    text_input(&s.shortcuts_filter, p.font_small())
                        .key("shortcuts-search")
                        .label("Search shortcuts")
                        .placeholder("Filter shortcuts...", p.fg_muted)
                        .color(p.fg)
                        .w(p.sz(210.0))
                        .h(p.sz(30.0))
                        .px(9.0)
                        .py(5.0)
                        .radius(p.r_sm)
                        .fill(p.input_bg)
                        .border(1.0, p.border)
                        .focus_border(p.ring)
                        .on_edit(|s: &mut State| &mut s.shortcuts_filter),
                )
                .child(
                    ui::button_sm_kbd(p, "sc-close", "Close", "Esc", BtnVariant::Outline)
                        .on_press(|s: &mut State| s.shortcuts_modal_open = false),
                ),
        )
        .child(ui::separator(p))
        .child(
            col()
                .key("shortcuts-modal-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec { stick_bottom: false })
                .child(body),
        );

    el().key("shortcuts-modal-backdrop")
        .pin_frac(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(ui::rgba(0, 0, 0, 0.62))
        .center()
        .cursor(Cursor::Default)
        .on_press(|s: &mut State| s.shortcuts_modal_open = false)
        .child(
            el().on_press(|_s: &mut State| {})
                .child(dialog),
        )
}
