use super::stage::wysiwyg_stage_sized;
use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::State;
use crate::ui::video_scrubber_bar;
use crate::ui_tools::page_sync_cards;
use rune::{Color, Cursor, El, ScrollSpec, col, el, row, spacer, text};
use vellum_core::subtitle::format_short_ts;

// ─── Page D: Dedicated Sync, Drift & Shot-Change Timing Studio ───────────────

pub fn page_sync_timing(s: &State, p: &Palette) -> El {
    let has_media = !s.input_path.text.trim().is_empty();
    let dur_s = s.effective_duration_s().max(0.1);
    let is_playing = s.player.as_ref().is_some_and(|pl| pl.is_playing());
    let can_undo = !s.undo_stack.is_empty();
    let can_redo = !s.redo_stack.is_empty();

    // Live Visual Sync Video Monitor + Precision Transport & Scrubber
    let sync_video_card = ui::card_padded(p, "sync-video-card", 12.0)
        .w_full()
        .gap(8.0)
        .child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(text("Visual Sync Monitor").font(p.font_h2()).color(p.fg))
                .child(ui::badge(
                    p,
                    format!(
                        "{} / {}",
                        format_short_ts((s.player_time_s * 1000.0).round() as i64),
                        format_short_ts((dur_s * 1000.0).round() as i64)
                    ),
                    BadgeVariant::Accent,
                ))
                .child(spacer())
                .child(
                    ui::button_sm(
                        p,
                        "sync-undo",
                        "↶ Undo",
                        if can_undo {
                            BtnVariant::Outline
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .on_press(|s: &mut State| s.undo()),
                )
                .child(
                    ui::button_sm(
                        p,
                        "sync-redo",
                        "↷ Redo",
                        if can_redo {
                            BtnVariant::Outline
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .on_press(|s: &mut State| s.redo()),
                )
                .child(
                    ui::button_sm(
                        p,
                        "sync-save-btn",
                        if s.has_unsaved_changes() {
                            "Save Timing •"
                        } else {
                            "Save Timing"
                        },
                        if s.has_unsaved_changes() {
                            BtnVariant::Primary
                        } else {
                            BtnVariant::Outline
                        },
                    )
                    .help("Save synced subtitles & project permanently (Ctrl+S)")
                    .on_press(|s: &mut State| {
                        if !s.segments.is_empty() {
                            s.export_current(s.settings.output_format);
                        } else {
                            s.save_all_changes("Sync & Timing");
                        }
                    }),
                ),
        )
        .child(wysiwyg_stage_sized(
            s, p, "sync-pv", false, false, None, None, 224.0,
        ))
        .child(video_scrubber_bar(
            p,
            "syn-scrub",
            s.player_time_s,
            dur_s,
            p.accent,
            false,
        ))
        .child(
            row()
                .w_full()
                .gap(5.0)
                .center_y()
                .child(
                    ui::button_sm(p, "syn-b5", "−5s", BtnVariant::Ghost)
                        .px(6.0)
                        .on_press(|s: &mut State| s.seek_player_delta_s(-5.0)),
                )
                .child(
                    ui::button_sm(p, "syn-b1", "−1s", BtnVariant::Ghost)
                        .px(6.0)
                        .on_press(|s: &mut State| s.seek_player_delta_s(-1.0)),
                )
                .child(
                    ui::button_sm(p, "syn-bf", "−.1s", BtnVariant::Outline)
                        .px(6.0)
                        .on_press(|s: &mut State| s.seek_player_delta_s(-0.1)),
                )
                .child(
                    ui::button_sm(
                        p,
                        "syn-play",
                        if is_playing { "⏸ Pause" } else { "▶ Play" },
                        if has_media {
                            BtnVariant::Primary
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .on_press(|s: &mut State| s.toggle_play()),
                )
                .child(
                    ui::button_sm(p, "syn-ff", "+.1s", BtnVariant::Outline)
                        .px(6.0)
                        .on_press(|s: &mut State| s.seek_player_delta_s(0.1)),
                )
                .child(
                    ui::button_sm(p, "syn-f1", "+1s", BtnVariant::Ghost)
                        .px(6.0)
                        .on_press(|s: &mut State| s.seek_player_delta_s(1.0)),
                )
                .child(
                    ui::button_sm(p, "syn-f5", "+5s", BtnVariant::Ghost)
                        .px(6.0)
                        .on_press(|s: &mut State| s.seek_player_delta_s(5.0)),
                )
                .child(spacer())
                .child(
                    ui::button_sm_kbd(
                        p,
                        "syn-set-in",
                        "In=Vid",
                        "I",
                        if s.selected_index.is_some() {
                            BtnVariant::Outline
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .px(7.0)
                    .on_press(|s: &mut State| s.set_selected_in_from_playhead()),
                )
                .child(
                    ui::button_sm_kbd(
                        p,
                        "syn-set-out",
                        "Out=Vid",
                        "O",
                        if s.selected_index.is_some() {
                            BtnVariant::Outline
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .px(7.0)
                    .on_press(|s: &mut State| s.set_selected_out_from_playhead()),
                ),
        );

    let mut cue_list = col()
        .key("sync-cue-list")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        });

    if s.segments.is_empty() {
        cue_list = cue_list.child(
            col()
                .w_full()
                .py(36.0)
                .center()
                .gap(6.0)
                .child(text("No subtitles loaded").font(p.font_h2()).color(p.fg_secondary))
                .child(
                    text("Load or transcribe a video in Studio to inspect timecodes, CPS reading speed, and shot cuts.")
                        .font(p.font_small())
                        .color(p.fg_muted),
                ),
        );
    } else {
        for seg in &s.segments {
            let idx = seg.index;
            let start_ms = seg.start_ms;
            let selected = s.selected_index == Some(idx);
            let dur_c = (seg.end_ms - seg.start_ms) as f64 / 1000.0;
            let cps = if dur_c > 0.05 {
                seg.text.chars().count() as f64 / dur_c
            } else {
                0.0
            };
            let crosses_cut = s
                .shot_changes_ms
                .iter()
                .any(|&cut| cut > seg.start_ms + 80 && cut < seg.end_ms - 80);
            cue_list = cue_list
                .child(
                    row()
                        .key(format!("syn-row-{idx}"))
                        .w_full()
                        .px(12.0)
                        .py(7.0)
                        .gap(10.0)
                        .center_y()
                        .cursor(Cursor::Pointer)
                        .fill(if selected {
                            p.selected
                        } else {
                            Color::TRANSPARENT
                        })
                        .hover_fill(if selected { p.selected } else { p.hover })
                        .on_press(move |s: &mut State| s.select_cue_no_seek(idx))
                        .child(
                            el().w(p.sz(34.0)).child(
                                text(format!("#{idx:02}"))
                                    .font(p.font_mono_sm())
                                    .color(if selected { p.accent } else { p.fg_muted }),
                            ),
                        )
                        .child(
                            el().w(p.sz(142.0)).child(
                                text(format!(
                                    "{} → {}",
                                    format_short_ts(seg.start_ms),
                                    format_short_ts(seg.end_ms)
                                ))
                                .font(p.font_mono_sm())
                                .color(p.fg_secondary),
                            ),
                        )
                        .child(
                            row()
                                .w(p.sz(126.0))
                                .gap(4.0)
                                .center_y()
                                .child(
                                    text(format!("{dur_c:.2}s"))
                                        .font(p.font_mono_sm())
                                        .color(p.fg_muted),
                                )
                                .child(ui::badge(
                                    p,
                                    format!("{cps:.0} cps"),
                                    if cps > 20.5 {
                                        BadgeVariant::Warning
                                    } else {
                                        BadgeVariant::Secondary
                                    },
                                ))
                                .child(if crosses_cut {
                                    ui::badge(p, "CUT", BadgeVariant::Warning)
                                } else {
                                    el()
                                }),
                        )
                        .child(
                            text(if seg.is_music {
                                format!("♪ {} ♪", seg.text.trim_matches(|c| c == '♪' || c == ' '))
                            } else {
                                seg.text.clone()
                            })
                            .font(p.font_small())
                            .color(if seg.is_music { p.warning } else { p.fg })
                            .grow(1.0)
                            .min_w(0.0)
                            .wrap(),
                        )
                        .child(
                            ui::button_sm(p, format!("syn-jmp-{idx}"), "Seek", BtnVariant::Ghost)
                                .px(6.0)
                                .on_press(move |s: &mut State| {
                                    s.select_cue_no_seek(idx);
                                    s.seek_player_ms(start_ms);
                                }),
                        ),
                )
                .child(ui::separator(p));
        }
    }

    let table_card = ui::card(p, "sync-cues-card")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(
            row()
                .w_full()
                .px(14.0)
                .py(9.0)
                .gap(8.0)
                .center_y()
                .child(
                    text("Timecode & Reading Speed Table")
                        .font(p.font_h2())
                        .color(p.fg),
                )
                .child(
                    text("Click cue to select (keeps video position) · Click Seek to jump video")
                        .font(p.font_micro())
                        .color(p.fg_muted),
                )
                .child(spacer())
                .child(ui::badge(
                    p,
                    format!(
                        "{} cues · {} cuts",
                        s.segments.len(),
                        s.shot_changes_ms.len()
                    ),
                    BadgeVariant::Info,
                )),
        )
        .child(ui::separator(p))
        .child(
            row()
                .w_full()
                .h(p.sz(26.0))
                .px(12.0)
                .gap(10.0)
                .center_y()
                .fill(p.muted)
                .child(el().w(p.sz(34.0)).child(ui::section_label(p, "#")))
                .child(el().w(p.sz(142.0)).child(ui::section_label(p, "TIMECODE")))
                .child(
                    el().w(p.sz(126.0))
                        .child(ui::section_label(p, "DUR / SPEED")),
                )
                .child(el().grow(1.0).child(ui::section_label(p, "SUBTITLE TEXT")))
                .child(
                    el().w(p.sz(44.0))
                        .center()
                        .child(ui::section_label(p, "VID")),
                ),
        )
        .child(ui::separator(p))
        .child(cue_list);

    let left_col = col()
        .key("sync-left-col")
        .grow(1.25)
        .min_w(0.0)
        .h_full()
        .gap(12.0)
        .child(sync_video_card)
        .child(table_card);

    let right_col = col()
        .key("sync-tools-scroll")
        .w(p.sz(416.0))
        .h_full()
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(page_sync_cards(s, p));

    row()
        .key("page-sync-timing")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(18.0)
        .gap(16.0)
        .child(left_col)
        .child(right_col)
}
