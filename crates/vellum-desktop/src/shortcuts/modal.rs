use super::WAVEFORM_ACTIONS;
use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::State;
use rune::{Cursor, El, ScrollSpec, col, el, row, spacer, text, text_input};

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
            (
                "Ctrl + Z / Y (⇧Z)",
                "Smart Undo / Redo (Subtitles OR ASSA & Logo)",
            ),
            (
                "Ctrl + Shift + A",
                "1-Click Full Auto Episode (5-Stage Pipeline)",
            ),
            ("Ctrl + Shift + X", "AI Fix + Translate All Cues"),
            (
                "Ctrl + Shift + E",
                "AI Scout New Names & Places (Living Memory)",
            ),
            (
                "Ctrl + Shift + F",
                "AI Fix Single Translated Cue (with/without prompt)",
            ),
            (
                "Ctrl + Shift + T / B",
                "Render 10s Test Clip · Render Full MP4",
            ),
            (
                "Ctrl + Alt + S / G",
                "Auto-Sync to Audio · Rescue Missing Speech Gaps",
            ),
            ("Ctrl + L / ⇧L", "3×3 Layout Picker · Cycle Layout (L1–L9)"),
            ("Ctrl + Alt + 1..9", "Jump Directly to Studio Layout 1–9"),
            (
                "Ctrl + B / ⇧I / ⇧M / ⇧W",
                "Toggle Sidebar · Inspector · Monitor · Wave",
            ),
            (
                "Ctrl + T  ·  Ctrl + +/−/0",
                "Toggle Dark/Light Theme · UI Zoom",
            ),
            (
                "F7 / F8 / F9 / F10",
                "Consistency Fix · Netflix QC · 1:1 Frame · Detect Shots",
            ),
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
            (
                "A  /  Ctrl+A  /  ⇧A",
                "Toggle Bulk Check · Select All · Clear Selection",
            ),
            ("Ctrl + F  /  /", "Focus Cue Search Box"),
            ("Ctrl + H  /  E", "Toggle Inline Find & Replace Bar"),
            ("Q  /  W", "Previous / Next Find Match or QC Issue"),
            (
                "I  /  O   (or F11/F12)",
                "Set Cue In / Out Timecode to Playhead",
            ),
            ("Alt+←/→  (⇧ = End)", "Nudge Cue Start / End by ±100ms"),
            ("N  /  Insert  /  ⇧N / Alt+N", "Insert Cue · Before · After"),
            (
                "S  /  G  /  D  /  Del",
                "Split · Merge · Duplicate · Delete Cue",
            ),
            ("T  /  V  /  B", "Toggle ♪ Music · List/Source · TR/UR/Both"),
            ("Ctrl+Alt+F", "Quick Fix Selected Cue"),
            (
                "Ctrl + I  /  Ctrl + U",
                "Toggle Inline <i> Italic / <u> Underline",
            ),
            ("Z", "Zoom & Center Waveform on Playhead (15s)"),
            (
                "F2 / F3 / F4 / F6",
                "Filter: All · Voice · ♪ Music · QC Issues",
            ),
            ("F5", "Start Transcription (Vulkan Whisper)"),
        ],
    },
    ShortcutGroup {
        title: "Waveform & Precision Zoom",
        badge: "WAVEFORM",
        items: &[
            (
                "Wheel / ⇧Wheel / Alt+Wheel",
                "Zoom · Pan Left/Right · Vertical Gain",
            ),
            ("Drag / Double-Click", "Select Audio Range · Play / Pause"),
        ],
    },
    ShortcutGroup {
        title: "ASSA & Logo Designer",
        badge: "DESIGN",
        items: &[
            ("Tab", "Switch ASSA Subtitles ↔ Logo Watermark"),
            (
                "ASSA: A / X / S",
                "Canvas Tool: Arrange · Box Padding · Shadow",
            ),
            (
                "ASSA: 1 / 2 / 3",
                "Border: Outline · Opaque Box · Unified Box",
            ),
            (
                "ASSA: + / −  ·  R",
                "Font Size ±2px · Reset Position Offset",
            ),
            (
                "ASSA: D / M / B / ← →",
                "Cycle Night/Snow/Split · ♪ · Bilingual · Cue",
            ),
            ("Logo: ← ↑ ↓ → (⇧=2px)", "Nudge Logo Watermark (Undoable!)"),
            (
                "Logo: 1 / 2 / 3 / 4",
                "Snap Logo Corner (TL / TR / BL / BR)",
            ),
            (
                "Logo: L  ·  R",
                "+ Extra Watermark Layer · Reset Logo Layout",
            ),
            (
                "Every Number Control: ↺",
                "Revert single figure one step back",
            ),
        ],
    },
    ShortcutGroup {
        title: "Export, Sync, QC, Compare, AI & Glossaries",
        badge: "WORKFLOWS",
        items: &[
            ("Ctrl + Enter", "Execute Primary Action on Active Page"),
            (
                "Dashboard: Enter / A / T / B",
                "Open Studio · Full Auto · Transcribe · Queue",
            ),
            (
                "Batch Queue: Space / A / C / S / R",
                "Start/Pause · +Episodes · +Current · Skip · Retry",
            ),
            (
                "Export: 1..4 / T / K / E / P",
                "Track · Test 10s · Soft MKV · Export All · Platform",
            ),
            (
                "Sync: S / [ / ] / D / N",
                "Auto-Sync Audio · Prev/Next Cut · Detect · Snap",
            ),
            (
                "Sync: I / O / A / 1 / 2",
                "In=Vid · Out=Vid · Align All · Pt1 / Pt2",
            ),
            (
                "Edit & QC: N / C / A / G / U",
                "Netflix QC · Common · Consistency · Gaps · Urdu",
            ),
            (
                "Compare: 1..3 / O / U / A",
                "Filter · Open File · vs Undo · Adopt All Diffs",
            ),
            (
                "AI Tab: F / O / M / P / S / V / T",
                "Fix+Tr · Orig · Missing · Polish · Scout · ♂/♀ · TM",
            ),
            (
                "Glossaries: S / A / F / N",
                "Scan Episode · AI Scout · Fix ASR · +New Bible",
            ),
            (
                "Downloads: R / D / I",
                "Verify All · Download Missing · Install Menu",
            ),
            (
                "Settings: 1..6 / E / I",
                "Switch Tabs · Export / Import .vellumprofile",
            ),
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
            .chain(
                WAVEFORM_ACTIONS
                    .iter()
                    .filter(|_| grp.badge == "WAVEFORM")
                    .map(|&(_, title, keys)| (keys, title)),
            )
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
                    .child(text(*desc).font(p.font_small()).color(p.fg_secondary))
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
        el().w_full().h(180.0).center().child(
            text(format!(
                "No shortcuts matching \"{}\"",
                s.shortcuts_filter.text
            ))
            .font(p.font_body())
            .color(p.fg_muted),
        )
    } else {
        row().w_full().gap(12.0).child(left_col).child(right_col)
    };

    let dialog = col()
        .key("shortcuts-modal-dialog")
        .w(p.sz(920.0).min(1160.0))
        .h(p.sz(640.0).min(760.0))
        .padding(24.0)
        .gap(14.0)
        .radius(24.0)
        .fill(p.popover)
        .border(1.0, p.border)
        .shadow(
            12.0,
            36.0,
            ui::rgba(0, 0, 0, if p.is_light { 0.18 } else { 0.56 }),
        )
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
        .child(el().on_press(|_s: &mut State| {}).child(dialog))
}
