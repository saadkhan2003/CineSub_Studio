use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::State;
use rune::{El, col, el, row, text, text_input};

pub(crate) fn page_sync_cards(s: &State, p: &Palette) -> El {
    let has_cues = !s.segments.is_empty();
    let v_act = if has_cues {
        BtnVariant::Outline
    } else {
        BtnVariant::Disabled
    };
    let pt1_lbl = match (s.sync_pt1_src_ms, s.sync_pt1_dst_ms) {
        (Some(a), Some(b)) => format!("Pt1 {:.2}s → {:.2}s", a as f64 / 1000.0, b as f64 / 1000.0),
        _ => "Set Point 1".to_string(),
    };
    let pt2_lbl = match (s.sync_pt2_src_ms, s.sync_pt2_dst_ms) {
        (Some(a), Some(b)) => format!("Pt2 {:.2}s → {:.2}s", a as f64 / 1000.0, b as f64 / 1000.0),
        _ => "Set Point 2".to_string(),
    };
    let has_any_pt = s.sync_pt1_src_ms.is_some() || s.sync_pt2_src_ms.is_some();
    let both_pts = s.sync_pt1_src_ms.is_some() && s.sync_pt2_src_ms.is_some();
    let drift_preview = match (
        s.sync_pt1_src_ms,
        s.sync_pt1_dst_ms,
        s.sync_pt2_src_ms,
        s.sync_pt2_dst_ms,
    ) {
        (Some(s1), Some(d1), Some(s2), Some(d2)) => {
            if (s2 - s1).abs() < 500 {
                (
                    "Pick two DIFFERENT cues at least 0.5s apart (early cue + late cue)."
                        .to_string(),
                    p.warning,
                    false,
                )
            } else {
                let scale = (d2 - d1) as f64 / (s2 - s1) as f64;
                let off_ms = d1 as f64 - s1 as f64 * scale;
                (
                    format!(
                        "Ready · Speed {:.3}% · Offset {:+.0} ms",
                        scale * 100.0,
                        off_ms
                    ),
                    p.success,
                    true,
                )
            }
        }
        _ => {
            let sel_info = s
                .selected_segment()
                .map(|c| {
                    format!(
                        "Selected #{:02} ({:.2}s)",
                        c.index,
                        c.start_ms as f64 / 1000.0
                    )
                })
                .unwrap_or_else(|| "Select a cue on the left".to_string());
            (
                format!("{sel_info} · Video {:.2}s", s.player_time_s),
                p.fg_muted,
                false,
            )
        }
    };

    let shift_card = ui::card_padded(p, "sync-card-shift", 14.0)
        .w_full()
        .gap(8.0)
        .child(ui::card_header(
            p,
            "Time Shift & 1-Click Point Sync",
            "Offset all cues, shift from selected, or align selected cue straight to video.",
        ))
        .child(
            row()
                .w_full()
                .gap(4.0)
                .child(
                    ui::button_sm(p, "tl-sh-m1000", "−1s", v_act)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.apply_shift(false, -1000)),
                )
                .child(
                    ui::button_sm(p, "tl-sh-m500", "−.5", v_act)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.apply_shift(false, -500)),
                )
                .child(
                    ui::button_sm(p, "tl-sh-m100", "−.1", v_act)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.apply_shift(false, -100)),
                )
                .child(
                    ui::button_sm(p, "tl-sh-p100", "+.1", v_act)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.apply_shift(false, 100)),
                )
                .child(
                    ui::button_sm(p, "tl-sh-p500", "+.5", v_act)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.apply_shift(false, 500)),
                )
                .child(
                    ui::button_sm(p, "tl-sh-p1000", "+1s", v_act)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.apply_shift(false, 1000)),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(4.0)
                .center_y()
                .child(
                    text_input(&s.shift_ms_input, p.font_mono_sm())
                        .key("tl-shift-ms")
                        .label("Shift ms")
                        .placeholder("ms", p.fg_muted)
                        .color(p.fg)
                        .w(p.sz(62.0))
                        .h(p.sz(28.0))
                        .px(7.0)
                        .py(5.0)
                        .radius(p.r_sm)
                        .fill(p.input_bg)
                        .border(1.0, p.border)
                        .focus_border(p.ring)
                        .on_edit(|s: &mut State| &mut s.shift_ms_input),
                )
                .child(
                    ui::button_sm(p, "tl-sh-c-m", "−All", v_act)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.apply_custom_shift(false, -1)),
                )
                .child(
                    ui::button_sm(p, "tl-sh-c-p", "+All", v_act)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.apply_custom_shift(false, 1)),
                )
                .child(
                    ui::button_sm(p, "tl-sh-f-m", "−Sel→", v_act)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.apply_custom_shift(true, -1)),
                )
                .child(
                    ui::button_sm(p, "tl-sh-f-p", "+Sel→", v_act)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.apply_custom_shift(true, 1)),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(5.0)
                .child(
                    ui::button_sm_kbd(
                        p,
                        "tl-sync-all-vid",
                        "Align All to Video",
                        "A",
                        if s.selected_index.is_some() {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .grow(1.0)
                    .on_press(|s: &mut State| s.sync_selected_to_playhead(false)),
                )
                .child(
                    ui::button_sm(
                        p,
                        "tl-sync-sel-vid",
                        "Align Sel→ to Video",
                        if s.selected_index.is_some() {
                            BtnVariant::Outline
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .grow(1.0)
                    .on_press(|s: &mut State| s.sync_selected_to_playhead(true)),
                ),
        );

    let drift_card = ui::card_padded(p, "sync-card-drift", 14.0)
        .w_full()
        .gap(8.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(text("2-Point Visual Drift Sync").font(p.font_h2()).color(p.fg))
                .child(if has_any_pt {
                    ui::button_sm(p, "tl-clr-pts", "Clear", BtnVariant::Ghost)
                        .on_press(|s: &mut State| s.clear_sync_points())
                } else {
                    el()
                }),
        )
        .child(
            text("1) Click early cue → scrub video to its speech → Set Point 1.  2) Click late cue → scrub video → Set Point 2.")
                .font(p.font_micro())
                .color(p.fg_muted)
                .w_full()
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(
                    ui::button_sm(
                        p,
                        "tl-pt1",
                        pt1_lbl,
                        if s.sync_pt1_src_ms.is_some() { BtnVariant::AccentSoft } else { v_act },
                    )
                    .grow(1.0)
                    .on_press(|s: &mut State| s.set_sync_point(1)),
                )
                .child(
                    ui::button_sm(
                        p,
                        "tl-pt2",
                        pt2_lbl,
                        if s.sync_pt2_src_ms.is_some() { BtnVariant::AccentSoft } else { v_act },
                    )
                    .grow(1.0)
                    .on_press(|s: &mut State| s.set_sync_point(2)),
                ),
        )
        .child(
            text(drift_preview.0)
                .font(p.font_mono_sm())
                .color(drift_preview.1)
                .w_full()
                .wrap(),
        )
        .child(
            ui::button_sm(
                p,
                "tl-apply-2pt",
                "Apply 2-Point Drift Sync",
                if both_pts && drift_preview.2 { BtnVariant::Primary } else { BtnVariant::Disabled },
            )
            .w_full()
            .on_press(|s: &mut State| s.apply_two_point_sync()),
        )
        .child(
            row()
                .w_full()
                .gap(4.0)
                .center_y()
                .child(
                    ui::button_sm_icon(
                        p,
                        "tl-auto-sync-audio",
                        crate::ui::icons::Icon::Wand,
                        format!("Auto-Sync (±{:.0}s)", s.sync_max_offset_s),
                        if has_cues && s.waveform_peaks.len() >= 32 {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .grow(1.0)
                    .help("Cross-correlates subtitle activity with the decoded video audio waveform to auto-fix global timing offset")
                    .on_press(|s: &mut State| s.run_auto_sync_to_audio()),
                )
                .child(
                    ui::button_sm(
                        p,
                        "tl-asw-5",
                        "±5s",
                        if (s.sync_max_offset_s - 5.0).abs() < 0.5 {
                            BtnVariant::Primary
                        } else {
                            BtnVariant::Outline
                        },
                    )
                    .px(5.0)
                    .on_press(|s: &mut State| s.sync_max_offset_s = 5.0),
                )
                .child(
                    ui::button_sm(
                        p,
                        "tl-asw-12",
                        "±12s",
                        if (s.sync_max_offset_s - 12.0).abs() < 0.5 {
                            BtnVariant::Primary
                        } else {
                            BtnVariant::Outline
                        },
                    )
                    .px(5.0)
                    .on_press(|s: &mut State| s.sync_max_offset_s = 12.0),
                )
                .child(
                    ui::button_sm(
                        p,
                        "tl-asw-30",
                        "±30s",
                        if (s.sync_max_offset_s - 30.0).abs() < 0.5 {
                            BtnVariant::Primary
                        } else {
                            BtnVariant::Outline
                        },
                    )
                    .px(5.0)
                    .on_press(|s: &mut State| s.sync_max_offset_s = 30.0),
                ),
        );

    let fps_card = ui::card_padded(p, "sync-card-fps", 14.0)
        .w_full()
        .gap(8.0)
        .child(ui::card_header(
            p,
            "Framerate & Speed %",
            "Convert PAL/NTSC frame timing or scale playback speed.",
        ))
        .child(
            row()
                .w_full()
                .gap(5.0)
                .child(
                    ui::button_sm(p, "tl-fps-1", "25 → 23.976", v_act)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.apply_fps_convert(25.0, 23.976)),
                )
                .child(
                    ui::button_sm(p, "tl-fps-2", "23.976 → 25", v_act)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.apply_fps_convert(23.976, 25.0)),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(5.0)
                .child(
                    ui::button_sm(p, "tl-fps-3", "24 → 25", v_act)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.apply_fps_convert(24.0, 25.0)),
                )
                .child(
                    ui::button_sm(p, "tl-fps-4", "23.976 → 29.97", v_act)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.apply_fps_convert(23.976, 29.97)),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(
                    text_input(&s.speed_pct_input, p.font_mono_sm())
                        .key("tl-spd-in")
                        .label("Speed percent")
                        .placeholder("104.27", p.fg_muted)
                        .color(p.fg)
                        .grow(1.0)
                        .h(p.sz(28.0))
                        .px(8.0)
                        .py(5.0)
                        .radius(p.r_sm)
                        .fill(p.input_bg)
                        .border(1.0, p.border)
                        .focus_border(p.ring)
                        .on_edit(|s: &mut State| &mut s.speed_pct_input),
                )
                .child(
                    ui::button_sm(p, "tl-spd-go", "Apply Speed %", v_act)
                        .on_press(|s: &mut State| s.apply_speed_percent()),
                ),
        );

    let dur_shots_card = ui::card_padded(p, "sync-card-dur", 14.0)
        .w_full()
        .gap(8.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    text("Duration, Gaps & Shot Cuts")
                        .font(p.font_h2())
                        .color(p.fg),
                )
                .child(ui::badge(
                    p,
                    format!("{} cuts", s.shot_changes_ms.len()),
                    if s.shot_changes_ms.is_empty() {
                        BadgeVariant::Secondary
                    } else {
                        BadgeVariant::Info
                    },
                )),
        )
        .child(
            row()
                .w_full()
                .gap(5.0)
                .child(
                    ui::button_sm(p, "tl-opt-cps", "Optimal 17 CPS", v_act)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.apply_optimal_cps(17.0)),
                )
                .child(
                    ui::button_sm(p, "tl-lim", "Limits 1–6s", v_act)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.apply_limits()),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(4.0)
                .child(
                    ui::button_sm(p, "tl-mingap", "Gap ≥84ms", v_act)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.apply_min_gap_ms(84)),
                )
                .child(
                    ui::button_sm(p, "tl-brg", "Bridge 250", v_act)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.apply_bridge_gaps(250)),
                )
                .child(
                    ui::button_sm(p, "tl-dur-m", "−.2s", v_act)
                        .on_press(|s: &mut State| s.apply_adjust_duration(-200)),
                )
                .child(
                    ui::button_sm(p, "tl-dur-p", "+.2s", v_act)
                        .on_press(|s: &mut State| s.apply_adjust_duration(200)),
                ),
        )
        .child(ui::separator(p))
        .child(
            row()
                .w_full()
                .gap(5.0)
                .child(
                    ui::button_sm(
                        p,
                        "tl-det-shots",
                        "Detect Shots",
                        if s.is_running() {
                            BtnVariant::Disabled
                        } else {
                            BtnVariant::Outline
                        },
                    )
                    .grow(1.0)
                    .on_press(|s: &mut State| s.start_detect_shot_changes()),
                )
                .child(
                    ui::button_sm(
                        p,
                        "tl-snap-shots",
                        "Snap to Shots",
                        if !s.shot_changes_ms.is_empty() && has_cues {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .grow(1.0)
                    .on_press(|s: &mut State| s.apply_snap_to_shots()),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(5.0)
                .child(
                    ui::button_sm(
                        p,
                        "tl-prev-cut",
                        "◀ Prev Cut",
                        if !s.shot_changes_ms.is_empty() {
                            BtnVariant::Outline
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .grow(1.0)
                    .on_press(|s: &mut State| s.jump_shot_cut(-1)),
                )
                .child(
                    ui::button_sm(
                        p,
                        "tl-next-cut",
                        "Next Cut ▶",
                        if !s.shot_changes_ms.is_empty() {
                            BtnVariant::Outline
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .grow(1.0)
                    .on_press(|s: &mut State| s.jump_shot_cut(1)),
                ),
        );

    col()
        .w_full()
        .gap(12.0)
        .child(shift_card)
        .child(drift_card)
        .child(fps_card)
        .child(dur_shots_card)
        .child(el().h(8.0))
}
