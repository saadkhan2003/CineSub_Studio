mod modal;
mod page_keys;

pub use modal::shortcuts_modal_overlay;

use crate::settings::StudioLayout;
use crate::state::{NavPage, SegmentFilter, State};
use rune::{Key, KeyEvent, Tx};
use vellum_core::translate::ProofreadScope;

/// Actions that users can interactively rebind in Settings → Paths & Shortcuts.
pub const REBINDABLE_ACTIONS: &[(&str, &str, &str)] = &[
    ("save", "Save Active Subtitles / Settings", "Ctrl+S"),
    ("transcribe", "Start Transcription", "F5"),
    (
        "full_auto",
        "1-Click Full Auto Episode (5 Stages)",
        "Ctrl+Shift+A",
    ),
    (
        "ai_fix_translate",
        "AI Fix + Translate All Cues",
        "Ctrl+Shift+X",
    ),
    (
        "scout_entities",
        "AI Scout New Names & Places",
        "Ctrl+Shift+E",
    ),
    ("single_cue_ai", "AI Fix Single Cue", "Ctrl+Shift+F"),
    ("inline_replace", "Toggle Inline Find & Replace", "Ctrl+H"),
    (
        "auto_sync",
        "Auto-Sync Subtitles to Video Audio",
        "Ctrl+Alt+S",
    ),
    (
        "rescue_gaps",
        "Rescue All Missing Speech Gaps",
        "Ctrl+Alt+G",
    ),
    ("layout_picker", "Open 3×3 Layout Picker", "Ctrl+L"),
    ("quick_split", "Split Cue at Playhead", "S"),
    ("quick_merge", "Merge Cue with Next", "G"),
    ("toggle_theme", "Toggle Dark / Light Theme", "Ctrl+T"),
    (
        "test_10s_clip",
        "Render 10s Test Clip Preview",
        "Ctrl+Shift+T",
    ),
    ("burn_mp4", "Render Burn-In MP4", "Ctrl+Shift+B"),
];

// Button keys, full hover labels, and their primary keyboard shortcuts.
pub(super) const WAVEFORM_ACTIONS: &[(&str, &str, &str)] = &[
    ("st-undo", "Undo edit", "Ctrl+Z"),
    ("st-redo", "Redo edit", "Ctrl+Y"),
    (
        "tl-play-sel",
        "Play waveform selection or selected cue",
        "P",
    ),
    ("tl-add-cue", "Add cue from selection or playhead", "N"),
    (
        "tl-rescue-sel",
        "Transcribe selection (missing speech rescue)",
        "Shift+T",
    ),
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
    (
        "st-toggle-player",
        "Show or hide the video monitor",
        "Ctrl+Shift+M",
    ),
];

pub(crate) fn studio_button_shortcut(
    id: &str,
) -> Option<(&'static str, &'static str, &'static str)> {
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
        "cue-track-switch" | "mon-track-pills" => {
            ("Cycle original, translated and bilingual tracks", "B", "")
        }
        "studio-search" => ("Focus cue search", "Ctrl+F", ""),
        "studio-find-toggle" => (
            "Toggle inline Find & Replace bar",
            "Ctrl+H",
            "inline_replace",
        ),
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
        "es-ai-fix-cue" | "insp-ai-fix-cue" => (
            "Open AI Fix for selected cue",
            "Ctrl+Shift+F",
            "single_cue_ai",
        ),
        "es-ai-quick" | "insp-ai-quick" => ("Quick Fix selected cue", "Ctrl+Alt+F", ""),
        "es-go-tr" | "insp-go-tr" => ("Open AI Fix and Translate", "Alt+T", ""),
        "st-zm-out" => ("Reduce Studio UI zoom", "Ctrl+−", ""),
        "st-zm-in" => ("Increase Studio UI zoom", "Ctrl++", ""),
        "st-zm-rst" => ("Reset Studio UI zoom", "Ctrl+0", ""),
        "st-theme" => ("Toggle light or dark appearance", "Ctrl+T", "toggle_theme"),
        "st-shortcuts" => (
            "Open Keyboard Shortcuts · hold Ctrl anywhere to reveal hints",
            "F1",
            "",
        ),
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
        if s.pending_page_navigation.is_some() {
            s.cancel_page_navigation();
            return true;
        }
        if s.shortcut_capturing_action.is_some() {
            s.shortcut_capturing_action = None;
            s.toast = Some("Shortcut capture cancelled.".to_string());
            return true;
        }
        if s.close_confirm_open {
            s.close_confirm_open = false;
            return true;
        }
        if s.open_dropdown.is_some() {
            s.close_dropdown();
            return true;
        }
        if s.sidebar_notifs_open {
            s.sidebar_notifs_open = false;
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

    // While a searchable dropdown is open, route keyboard navigation (↑/↓/PgUp/PgDn/Tab/Enter/Esc)
    // and any unmodified typing directly into its search box, blocking single-key shortcuts.
    if s.open_dropdown.is_some() && !ctrl_or_cmd && !alt {
        if crate::ui::dropdown::dropdown_handle_nav_key(s, ev, tx) {
            return true;
        }
        match &ev.key {
            Key::Text(t) if !t.is_empty() && !t.chars().all(|c| c.is_control()) => {
                let mut next = s.dropdown_search.text.clone();
                next.push_str(t);
                s.dropdown_search.replace_text(next);
                s.dropdown_hover_idx = 0;
                tx.scroll_to_y("dd-scroll-list", 0.0);
                tx.focus("dd-search-input", false);
                return true;
            }
            Key::Backspace => {
                let mut next = s.dropdown_search.text.clone();
                next.pop();
                s.dropdown_search.replace_text(next);
                s.dropdown_hover_idx = 0;
                tx.scroll_to_y("dd-scroll-list", 0.0);
                tx.focus("dd-search-input", false);
                return true;
            }
            _ => return true,
        }
    }

    // Interactive shortcut rebinding capture mode (Settings → Storage & Shortcuts)
    if let Some(action_id) = s.shortcut_capturing_action.clone() {
        if let Some(chord) = format_key_chord(ev) {
            s.settings
                .custom_shortcuts
                .insert(action_id.clone(), chord.clone());
            s.shortcut_capturing_action = None;
            s.settings_dirty = true;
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
        if s.close_confirm_open {
            s.close_confirm_open = false;
            return true;
        }
        if s.open_dropdown.is_some() {
            s.close_dropdown();
            return true;
        }
        if s.sidebar_notifs_open {
            s.sidebar_notifs_open = false;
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
    let cmd_char: Option<char> = match &ev.key {
        Key::Command(c) => Some(c.to_ascii_lowercase()),
        Key::Text(t) if ctrl_or_cmd && t.chars().count() == 1 => {
            t.chars().next().map(|c| c.to_ascii_lowercase())
        }
        _ => None,
    };
    if let Some(c) = cmd_char {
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
                    NavPage::Studio
                    | NavPage::SyncTiming
                    | NavPage::EditQc
                    | NavPage::CompareMerge
                        if !s.segments.is_empty() =>
                    {
                        s.export_current(s.settings.output_format);
                    }
                    _ => {
                        s.save_all_changes(s.page.title());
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
                if s.page == NavPage::AssaDesigner {
                    if !s.undo_design() {
                        s.undo();
                    }
                } else {
                    s.undo();
                }
                return true;
            }
            ('z', true, false) | ('y', false, false) => {
                if s.page == NavPage::AssaDesigner {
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
                s.settings_dirty = true;
                return true;
            }
            ('i', true, false) => {
                s.settings.show_right_panel = !s.settings.show_right_panel;
                s.settings_dirty = true;
                return true;
            }
            ('m', true, false) => {
                s.settings.show_player = !s.settings.show_player;
                s.settings_dirty = true;
                return true;
            }
            ('w', true, false) => {
                s.settings.show_waveform = !s.settings.show_waveform;
                s.settings_dirty = true;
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
            ('d', false, false) if s.page == NavPage::Studio => {
                s.duplicate_selected_cue();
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
            NavPage::Settings | NavPage::AssaDesigner => s.save_settings(),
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
                    "5" | "6" => Some(NavPage::ExportBurn),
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
        NavPage::Dashboard => page_keys::handle_dashboard_single_keys(s, ev),
        NavPage::Studio => page_keys::handle_studio_single_keys(s, ev, tx),
        NavPage::BatchQueue => page_keys::handle_queue_single_keys(s, ev),
        NavPage::AssaDesigner => page_keys::handle_assa_single_keys(s, ev),
        NavPage::ExportBurn => page_keys::handle_export_single_keys(s, ev),
        NavPage::SyncTiming => page_keys::handle_sync_single_keys(s, ev),
        NavPage::EditQc => page_keys::handle_edit_qc_single_keys(s, ev),
        NavPage::CompareMerge => page_keys::handle_compare_single_keys(s, ev),
        NavPage::Translator => page_keys::handle_translator_single_keys(s, ev),
        NavPage::Glossaries => page_keys::handle_glossaries_single_keys(s, ev),
        NavPage::Downloads => page_keys::handle_downloads_single_keys(s, ev),
        NavPage::Settings => page_keys::handle_settings_single_keys(s, ev),
    }
}
