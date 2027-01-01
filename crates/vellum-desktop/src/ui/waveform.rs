use super::icons::Icon;
use super::shell::truncate_middle;
use super::waveform_render::{cached_minimap_pixels, cached_waveform_pixels, nice_ruler_step_s};
use crate::settings::StudioLayout;
use crate::shadcn::{self as ui, BtnVariant, Palette};
use crate::state::{CueDragMode, State};
use rune::{Cursor, Drag, El, Phase, SurfaceFit, Tx, WheelEvent, col, el, row, spacer, text};
use vellum_core::edit::QcReport;
use vellum_core::subtitle::{BurnTrackMode, format_short_ts};

const TRACK_HEADER_W: f32 = 96.0;

/// Computes normalized [0.0, 1.0] logarithmic zoom slider position from current `waveform_zoom`.
/// `0.0` = Full Fit (`1.0×`), `1.0` = Ultra-Precision Zoom (`dur_s / 2.5s`).
fn zoom_to_slider_frac(zoom: f64, dur_s: f64) -> f32 {
    let max_z = (dur_s / 2.5).clamp(2.0, 200.0);
    if max_z <= 1.05 || zoom <= 1.01 {
        return 0.0;
    }
    ((zoom.ln() / max_z.ln()).clamp(0.0, 1.0)) as f32
}

fn slider_frac_to_span_s(frac: f64, dur_s: f64) -> f64 {
    let max_z = (dur_s / 2.5).clamp(2.0, 200.0);
    let zoom = max_z.powf(frac.clamp(0.0, 1.0));
    (dur_s / zoom).clamp(2.5, dur_s.max(2.5))
}

fn track_badge(code: &str, fill: rune::Color, fg: rune::Color) -> El {
    el().px(5.0).py(1.5).radius(3.0).fill(fill).child(
        text(code)
            .font(rune::tok::TextStyle::new(9.5, 700.0).mono())
            .color(fg),
    )
}

fn cue_drag_target(target: El, index: usize, mode: CueDragMode, view_span_ms: f64) -> El {
    target.on_drag(
        move |s: &mut State, d: &mut Drag, _tx: &mut Tx| match d.phase {
            Phase::Down => {
                s.begin_cue_drag(index);
                d.data_xy = [
                    (view_span_ms / f64::from(s.subtitle_lane_width.max(1.0))) as f32,
                    0.0,
                ];
            }
            Phase::Move if !d.cancelled && (d.dx.abs() > 1.5 || d.data_xy[1] > 0.0) => {
                d.data_xy[1] = 1.0;
                s.update_cue_drag(index, mode, (d.dx * d.data_xy[0]).round() as i64);
            }
            Phase::Up => {
                s.end_cue_drag(mode, d.cancelled);
                if !d.cancelled && d.data_xy[1] == 0.0 {
                    s.select_cue(index);
                }
            }
            Phase::Move => {}
        },
    )
}

/// Full-Width Commercial NLE Waveform & Subtitle Timeline Dock (DaVinci Fairlight / Premiere style):
/// - **Top NLE Command Bar**: Grouped Edit/Timing pills, Digital LCD Timecode, Draggable Zoom Slider + `5s/15s/30s/Fit`
/// - **Specialized Left Track Headers (`96px`)**: `TIME` (`◎`), `S1 SUB` (`Snap`), `A1 AUD` (`Gain` + `Spec`), `NAV` (`Follow`)
/// - **Multi-Lane Canvas**: Precision Ruler + Playhead Shield, Tall `44px` NLE Subtitle Clips, HiDPI Emerald/Indigo/Amber Waveform, and `26px` Draggable Episode Minimap
pub(super) fn studio_timeline_dock(s: &State, p: &Palette, qc: &QcReport) -> El {
    let dur_s = s.effective_duration_s();
    let (view_start_s, view_end_s) = s.waveform_window();
    let view_span_s = (view_end_s - view_start_s).max(0.5);
    let view_start_ms = (view_start_s * 1000.0).round() as i64;
    let view_end_ms = (view_end_s * 1000.0).round() as i64;
    let view_span_ms = (view_span_s * 1000.0).max(500.0);

    let play_in_view = s.player_time_s >= view_start_s && s.player_time_s <= view_end_s;
    let play_frac = ((s.player_time_s - view_start_s) / view_span_s).clamp(0.0, 0.998) as f32;
    let can_undo = !s.undo_stack.is_empty();
    let can_redo = !s.redo_stack.is_empty();
    let has_sel = s.selected_index.is_some();
    let drag_range = s.waveform_selection.and_then(|(a, b)| {
        let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
        if (hi - lo) >= 0.18 {
            Some((lo, hi))
        } else {
            None
        }
    });
    let zoomed = s.waveform_zoom > 1.05;
    let is_5s = zoomed && (view_span_s - 5.0).abs() < 1.0;
    let is_15s = zoomed && (view_span_s - 15.0).abs() < 2.0;
    let is_30s = zoomed && (view_span_s - 30.0).abs() < 3.5;
    let compact_wf = p.scale >= 1.22
        || matches!(
            s.settings.studio_layout,
            StudioLayout::VideoRight | StudioLayout::VideoLeft
        );
    let btn_px = if compact_wf { 5.0 } else { 7.0 };

    let span_badge = if !zoomed {
        "Fit".to_string()
    } else if view_span_s < 60.0 {
        format!("{view_span_s:.1}s")
    } else {
        format!("{:.1}m", view_span_s / 60.0)
    };

    // ─── Zone 1: Clean 3-Cluster Material 3 NLE Command Toolbar ──────────────
    let undo_cluster = row()
        .padding(2.0)
        .gap(2.0)
        .radius(14.0)
        .fill(p.input_bg)
        .border(1.0, p.border)
        .child(
            ui::button_sm_icon(
                p,
                "st-undo",
                Icon::Undo,
                "",
                if can_undo {
                    BtnVariant::Ghost
                } else {
                    BtnVariant::Disabled
                },
            )
            .w(p.sz(26.0))
            .h(p.sz(22.0))
            .px(0.0)
            .on_press(|s: &mut State| s.undo()),
        )
        .child(
            ui::button_sm_icon(
                p,
                "st-redo",
                Icon::Redo,
                "",
                if can_redo {
                    BtnVariant::Ghost
                } else {
                    BtnVariant::Disabled
                },
            )
            .w(p.sz(26.0))
            .h(p.sz(22.0))
            .px(0.0)
            .on_press(|s: &mut State| s.redo()),
        );

    let edit_cluster = row()
        .gap(4.0)
        .center_y()
        .child(
            ui::button_sm_icon(
                p,
                "tl-play-sel",
                Icon::Play,
                if drag_range.is_some() { "Sel" } else { "Cue" },
                if drag_range.is_some() {
                    BtnVariant::Primary
                } else if has_sel {
                    BtnVariant::AccentSoft
                } else {
                    BtnVariant::Outline
                },
            )
            .h(p.sz(26.0))
            .px(btn_px + 3.0)
            .on_press(|s: &mut State| s.play_waveform_selection_or_cue()),
        )
        .child(
            ui::button_sm_icon(
                p,
                "tl-add-cue",
                Icon::Plus,
                if compact_wf {
                    "Subtitle"
                } else {
                    "Add Subtitle"
                },
                if s.is_running() {
                    BtnVariant::Disabled
                } else {
                    BtnVariant::Outline
                },
            )
            .h(p.sz(26.0))
            .px(btn_px + 3.0)
            .help("Add an empty subtitle at the current playhead")
            .on_press(|s: &mut State| s.insert_cue_at_playhead()),
        )
        .child(
            ui::button_sm_icon(
                p,
                "tl-rescue-sel",
                Icon::Wand,
                if compact_wf { "Rescue" } else { "Rescue Sel" },
                if s.is_running() {
                    BtnVariant::Disabled
                } else if drag_range.is_some() {
                    BtnVariant::Primary
                } else {
                    BtnVariant::Outline
                },
            )
            .h(p.sz(26.0))
            .px(btn_px + 3.0)
            .on_press(|s: &mut State| s.start_rescue_transcribe_selection()),
        );

    let timing_cluster = row()
        .padding(2.0)
        .gap(1.0)
        .radius(14.0)
        .fill(p.input_bg)
        .border(1.0, p.border)
        .child(
            ui::button_sm_kbd(
                p,
                "tr-set-in",
                "In",
                if compact_wf { "" } else { "I" },
                BtnVariant::Ghost,
            )
            .h(p.sz(22.0))
            .px(7.0)
            .on_press(|s: &mut State| s.set_selected_in_from_playhead()),
        )
        .child(
            ui::button_sm_kbd(
                p,
                "tr-set-out",
                "Out",
                if compact_wf { "" } else { "O" },
                BtnVariant::Ghost,
            )
            .h(p.sz(22.0))
            .px(7.0)
            .on_press(|s: &mut State| s.set_selected_out_from_playhead()),
        )
        .child(
            ui::button_sm_kbd(
                p,
                "tr-loop",
                "Loop",
                if compact_wf { "" } else { "R" },
                if s.loop_selected_cue {
                    BtnVariant::AccentSoft
                } else {
                    BtnVariant::Ghost
                },
            )
            .h(p.sz(22.0))
            .px(7.0)
            .on_press(|s: &mut State| s.loop_selected_cue = !s.loop_selected_cue),
        );

    // Center Digital LCD Timecode Pill
    let mut center_lcd = row()
        .key("tl-live-tc")
        .h(p.sz(26.0))
        .px(12.0)
        .gap(6.0)
        .center_y()
        .radius(13.0)
        .fill(p.bg)
        .border(1.0, p.border)
        .child(
            text(format_short_ts((s.player_time_s * 1000.0).round() as i64))
                .font(rune::tok::TextStyle::new(11.5, 700.0).mono())
                .color(p.accent),
        )
        .child(text("/").font(p.font_micro()).color(p.fg_muted))
        .child(
            text(format_short_ts((dur_s * 1000.0).round() as i64))
                .font(p.font_mono_sm())
                .color(p.fg_muted),
        )
        .child(el().w(1.0).h(11.0).fill(p.border))
        .child(
            text(span_badge)
                .font(rune::tok::TextStyle::new(10.0, 600.0).mono())
                .color(if zoomed { p.success } else { p.fg_secondary }),
        );

    if let Some((a, b)) = drag_range {
        center_lcd = center_lcd.child(
            ui::button_sm(
                p,
                "wf-clr-sel",
                format!("Sel {:.2}s ×", b - a),
                BtnVariant::AccentSoft,
            )
            .h(p.sz(19.0))
            .px(5.0)
            .on_press(|s: &mut State| s.waveform_selection = None),
        );
    }

    // Interactive Logarithmic Zoom Slider (DaVinci / Premiere style)
    let z_frac = zoom_to_slider_frac(s.waveform_zoom, dur_s);
    let z_right_inset = (1.0 - z_frac).clamp(0.0, 1.0);
    let zoom_slider = el()
        .key("wf-zoom-slider")
        .w(if compact_wf { 64.0 } else { 92.0 })
        .h(p.sz(22.0))
        .cursor(Cursor::Pointer)
        .help("Drag smoothly to zoom timeline from Full Fit down to 2.5s frame precision")
        .on_drag(move |s: &mut State, d: &mut Drag, _tx: &mut Tx| {
            if !d.cancelled && matches!(d.phase, Phase::Down | Phase::Move) {
                let f = (d.x / d.w.max(1.0)).clamp(0.0, 1.0) as f64;
                let dur = s.effective_duration_s();
                if f <= 0.03 {
                    s.reset_waveform_zoom();
                } else {
                    let span = slider_frac_to_span_s(f, dur);
                    s.set_waveform_span_s(span);
                }
            }
        })
        // Rail
        .child(
            el().pin_frac(Some(0.0), Some(0.42), Some(0.0), Some(0.42))
                .radius(2.0)
                .fill(p.border_strong),
        )
        // Active fill
        .child(
            el().pin_frac(Some(0.0), Some(0.42), Some(z_right_inset), Some(0.42))
                .radius(2.0)
                .fill(p.accent),
        )
        // Thumb knob
        .child(
            el().pin_frac(
                Some((z_frac * 0.88).clamp(0.0, 0.88)),
                Some(0.22),
                None,
                Some(0.22),
            )
            .w(10.0)
            .radius(5.0)
            .fill(p.fg)
            .border(1.5, p.accent),
        );

    let zoom_cluster = row()
        .gap(3.0)
        .center_y()
        .child(
            ui::button_sm(p, "wf-zm-out", "−", BtnVariant::Ghost)
                .h(p.sz(22.0))
                .px(4.5)
                .help("Zoom Out (Ctrl+-)")
                .on_press(|s: &mut State| s.zoom_waveform(1.0 / 1.45, 0.5)),
        )
        .child(zoom_slider)
        .child(
            ui::button_sm(p, "wf-zm-in", "+", BtnVariant::Ghost)
                .h(p.sz(22.0))
                .px(4.5)
                .help("Zoom In (Ctrl+=)")
                .on_press(|s: &mut State| s.zoom_waveform(1.45, 0.5)),
        )
        .child(
            row()
                .padding(1.5)
                .gap(1.0)
                .radius(p.r_sm)
                .fill(p.input_bg)
                .border(1.0, p.border)
                .child(
                    ui::button_sm(
                        p,
                        "wf-sp-5",
                        "5s",
                        if is_5s {
                            BtnVariant::Primary
                        } else {
                            BtnVariant::Ghost
                        },
                    )
                    .h(p.sz(20.0))
                    .px(5.0)
                    .on_press(|s: &mut State| s.set_waveform_span_s(5.0)),
                )
                .child(
                    ui::button_sm(
                        p,
                        "wf-sp-15",
                        "15s",
                        if is_15s {
                            BtnVariant::Primary
                        } else {
                            BtnVariant::Ghost
                        },
                    )
                    .h(p.sz(20.0))
                    .px(5.0)
                    .on_press(|s: &mut State| s.set_waveform_span_s(15.0)),
                )
                .child(
                    ui::button_sm(
                        p,
                        "wf-sp-30",
                        "30s",
                        if is_30s {
                            BtnVariant::Primary
                        } else {
                            BtnVariant::Ghost
                        },
                    )
                    .h(p.sz(20.0))
                    .px(5.0)
                    .on_press(|s: &mut State| s.set_waveform_span_s(30.0)),
                )
                .child(
                    ui::button_sm(
                        p,
                        "wf-zm-fit",
                        "Fit",
                        if !zoomed {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Ghost
                        },
                    )
                    .h(p.sz(20.0))
                    .px(5.5)
                    .on_press(|s: &mut State| s.reset_waveform_zoom()),
                ),
        )
        .child(
            ui::button_sm(
                p,
                "st-toggle-player",
                if s.settings.show_player {
                    "Monitor"
                } else {
                    "+ Mon"
                },
                if s.settings.show_player {
                    BtnVariant::AccentSoft
                } else {
                    BtnVariant::Outline
                },
            )
            .h(p.sz(22.0))
            .px(6.0)
            .on_press(|s: &mut State| {
                s.settings.show_player = !s.settings.show_player;
                s.settings_dirty = true;
            }),
        );

    let bar = row()
        .key("timeline-toolbar")
        .w_full()
        .h(p.sz(34.0))
        .px(10.0)
        .gap(6.0)
        .center_y()
        .fill(p.sidebar)
        .child(undo_cluster)
        .child(edit_cluster)
        .child(timing_cluster)
        .child(spacer())
        .child(center_lcd)
        .child(spacer())
        .child(zoom_cluster);

    // ─── Lane 1: Precision Timecode Ruler + Playhead Shield ──────────────────
    let step_s = nice_ruler_step_s(view_span_s);
    let mut ruler_track = el()
        .key("timeline-ruler")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .fill(if p.is_light {
            ui::rgb(241, 245, 249)
        } else {
            ui::rgb(13, 16, 22)
        })
        .clip_rounded(0.0)
        .cursor(Cursor::Pointer)
        .on_drag(move |s: &mut State, d: &mut Drag, _tx: &mut Tx| {
            if !d.cancelled && matches!(d.phase, Phase::Down | Phase::Move) {
                let frac = (d.x / d.w.max(1.0)).clamp(0.0, 1.0) as f64;
                let (vs, ve) = s.waveform_window();
                s.seek_player_seconds(vs + (ve - vs) * frac);
            }
        });

    let minor_step = (step_s * 0.25).max(0.05);
    let first_minor = (view_start_s / minor_step).ceil() * minor_step;
    let mut mtk = first_minor;
    let mut mi = 0usize;
    while mtk <= view_end_s && mi < 110 {
        let tf = ((mtk - view_start_s) / view_span_s) as f32;
        if (0.003..=0.997).contains(&tf) {
            ruler_track = ruler_track.child(
                el().key(format!("tl-mtk-{mi}"))
                    .pin_frac(Some(tf), None, None, Some(0.0))
                    .w(1.0)
                    .h(5.0)
                    .fill(p.border),
            );
        }
        mtk += minor_step;
        mi += 1;
    }

    let first_tick = (view_start_s / step_s).ceil() * step_s;
    let mut tk = first_tick;
    let mut ti = 0usize;
    while tk <= view_end_s && ti < 28 {
        let tf = ((tk - view_start_s) / view_span_s) as f32;
        if (0.003..=0.945).contains(&tf) {
            ruler_track = ruler_track.child(
                row()
                    .key(format!("tl-tick-{ti}"))
                    .pin_frac(Some(tf), Some(0.0), None, Some(0.0))
                    .gap(4.0)
                    .center_y()
                    .child(el().w(1.0).h(12.0).fill(p.border_strong))
                    .child(
                        text(format_short_ts((tk * 1000.0).round() as i64))
                            .font(rune::tok::TextStyle::new(10.0, 600.0).mono())
                            .color(p.fg_muted),
                    ),
            );
        }
        tk += step_s;
        ti += 1;
    }
    if play_in_view {
        ruler_track = ruler_track.child(
            el().key("tl-playhead-cap")
                .pin_frac(Some(play_frac), Some(0.10), None, Some(0.0))
                .ml(-6.0)
                .w(13.0)
                .radius(3.0)
                .center()
                .fill(ui::rgb(244, 63, 94))
                .border(1.0, ui::rgba(255, 255, 255, 0.55))
                .child(
                    text("▼")
                        .font(rune::tok::TextStyle::new(8.0, 700.0))
                        .color(ui::rgb(255, 255, 255)),
                ),
        );
    }

    let ruler_header = row()
        .w(TRACK_HEADER_W)
        .h_full()
        .px(8.0)
        .gap(4.0)
        .center_y()
        .justify_between()
        .fill(p.sidebar)
        .child(
            text("TIME")
                .font(rune::tok::TextStyle::new(9.5, 700.0).mono())
                .color(p.fg_muted),
        )
        .child(
            ui::button_sm(p, "wf-center-btn", "◎", BtnVariant::Ghost)
                .h(p.sz(18.0))
                .px(4.0)
                .help("Center timeline on playhead (G)")
                .on_press(|s: &mut State| {
                    let t = s.player_time_s;
                    s.center_waveform_on(t);
                }),
        );

    let ruler_row = row()
        .key("timeline-ruler-row")
        .w_full()
        .h(24.0)
        .child(ruler_header)
        .child(el().w(1.0).h_full().fill(p.border_strong))
        .child(ruler_track);

    // ─── Lane 2: S1 Subtitle Clips Track (44px Commercial NLE Clips) ─────────
    let sub_lane_bg = if p.is_light {
        ui::rgb(244, 247, 251)
    } else {
        ui::rgb(12, 15, 22)
    };
    let mut sub_track = el()
        .key("timeline-sub-track")
        .on_layout(|s: &mut State, [_, _, width, _]| s.subtitle_lane_width = width)
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .fill(sub_lane_bg)
        .clip_rounded(0.0)
        .cursor(Cursor::Pointer)
        .on_drag(move |s: &mut State, d: &mut Drag, _tx: &mut Tx| {
            if !d.cancelled && matches!(d.phase, Phase::Down) {
                let frac = (d.x / d.w.max(1.0)).clamp(0.0, 1.0) as f64;
                let (vs, ve) = s.waveform_window();
                s.seek_player_seconds(vs + (ve - vs) * frac);
            }
        });

    let mut stk = first_tick;
    let mut sti = 0usize;
    while stk <= view_end_s && sti < 28 {
        let tf = ((stk - view_start_s) / view_span_s) as f32;
        if (0.003..=0.997).contains(&tf) {
            sub_track = sub_track.child(
                el().key(format!("tl-sg-{sti}"))
                    .pin_frac(Some(tf), Some(0.0), None, Some(0.0))
                    .w(1.0)
                    .fill(if p.is_light {
                        ui::rgba(148, 163, 184, 0.22)
                    } else {
                        ui::rgba(255, 255, 255, 0.045)
                    }),
            );
        }
        stk += step_s;
        sti += 1;
    }

    for (seg_pos, seg) in s
        .segments
        .iter()
        .enumerate()
        .filter(|(_, seg)| seg.end_ms >= view_start_ms && seg.start_ms <= view_end_ms)
        .take(120)
    {
        let vis_start_ms = seg.start_ms.max(view_start_ms);
        let vis_end_ms = seg.end_ms.min(view_end_ms).max(vis_start_ms + 80);
        let full_dur_s = (seg.end_ms - seg.start_ms).max(0) as f64 / 1000.0;
        let left_f =
            (((vis_start_ms - view_start_ms) as f64 / view_span_ms) as f32).clamp(0.0, 0.985);
        let min_right = (left_f + 0.009).min(1.0);
        let right_end =
            (((vis_end_ms - view_start_ms) as f64 / view_span_ms) as f32).clamp(min_right, 1.0);
        let right_inset = (1.0 - right_end).clamp(0.0, 0.99);
        let selected = s.selected_index == Some(seg.index);
        let has_err = qc.has_issue(seg.index);
        let idx = seg.index;

        let translated = s.settings.burn_track_mode == BurnTrackMode::TranslatedOnly
            || seg.text.trim().is_empty();
        let cue_display_raw = seg.review_text(translated);

        // Live Reading-Speed (CPS) & Overlap Heat Analysis
        let is_overlap = (seg_pos > 0 && s.segments[seg_pos - 1].end_ms > seg.start_ms)
            || (seg_pos + 1 < s.segments.len() && seg.end_ms > s.segments[seg_pos + 1].start_ms);
        let cps = cue_display_raw.chars().count() as f64 / full_dur_s.max(0.1);
        let max_cps = if translated
            && seg
                .translation
                .as_deref()
                .is_some_and(|t| !t.trim().is_empty())
        {
            s.settings.target_lang.netflix_max_cps()
        } else {
            20.0
        };
        let is_fast_cps = !seg.is_music && cps > max_cps;
        let is_dur_warn = !seg.is_music && (full_dur_s < 0.83 || full_dur_s > 7.0);

        let block_w = (right_end - left_f).max(0.0);
        let pad_gap = if block_w > 0.012 { 0.0014 } else { 0.0 };
        let pinned_left = (left_f + pad_gap).min(0.99);
        let pinned_right = (right_inset + pad_gap).min(0.99);

        let (clip_fill, clip_hover, top_bar_c, border_c, fg) = if selected {
            (
                if p.is_light {
                    ui::rgba(99, 102, 241, 0.16)
                } else {
                    ui::rgba(79, 70, 229, 0.34)
                },
                if p.is_light {
                    ui::rgba(99, 102, 241, 0.22)
                } else {
                    ui::rgba(99, 102, 241, 0.42)
                },
                if is_overlap {
                    p.destructive
                } else if is_fast_cps {
                    p.warning
                } else {
                    p.accent
                },
                if is_overlap || has_err {
                    p.destructive
                } else if is_fast_cps {
                    p.warning
                } else {
                    p.accent
                },
                p.fg,
            )
        } else if seg.is_music {
            (
                if p.is_light {
                    ui::rgba(245, 158, 11, 0.14)
                } else {
                    ui::rgba(161, 98, 7, 0.26)
                },
                if p.is_light {
                    ui::rgba(245, 158, 11, 0.22)
                } else {
                    ui::rgba(180, 115, 18, 0.36)
                },
                if is_overlap { p.destructive } else { p.warning },
                if is_overlap || has_err {
                    p.destructive
                } else {
                    p.warning_border
                },
                if p.is_light {
                    ui::rgb(146, 64, 14)
                } else {
                    ui::rgb(254, 240, 138)
                },
            )
        } else if is_overlap {
            (
                if p.is_light {
                    ui::rgba(239, 68, 68, 0.13)
                } else {
                    ui::rgba(153, 27, 27, 0.32)
                },
                if p.is_light {
                    ui::rgba(239, 68, 68, 0.20)
                } else {
                    ui::rgba(185, 28, 28, 0.42)
                },
                p.destructive,
                p.destructive,
                p.fg,
            )
        } else if is_fast_cps || is_dur_warn {
            (
                if p.is_light {
                    ui::rgba(245, 158, 11, 0.11)
                } else {
                    ui::rgba(120, 53, 15, 0.28)
                },
                if p.is_light {
                    ui::rgba(245, 158, 11, 0.18)
                } else {
                    ui::rgba(146, 64, 14, 0.38)
                },
                p.warning,
                p.warning_border,
                p.fg,
            )
        } else {
            (
                if p.is_light {
                    ui::rgb(255, 255, 255)
                } else {
                    ui::rgb(21, 28, 40)
                },
                if p.is_light {
                    ui::rgb(248, 250, 252)
                } else {
                    ui::rgb(28, 38, 54)
                },
                if has_err {
                    p.destructive
                } else {
                    ui::rgb(45, 212, 191)
                },
                if has_err {
                    p.destructive
                } else {
                    p.border_strong
                },
                p.fg,
            )
        };

        let clip_body = if block_w > 0.11 {
            let preview_txt = truncate_middle(cue_display_raw, 36);
            let base = rune::tok::TextStyle::new(11.0, 500.0);
            let mut styled = p.translation_font_for(base, Some(&preview_txt));
            if styled.size > 15.5 {
                styled.size = 15.5;
                styled.line_height = 20.0;
            }
            col()
                .w_full()
                .h_full()
                .pt(4.0)
                .pb(2.0)
                .px(7.0)
                .gap(1.0)
                .justify_center()
                .clip_x()
                .child(
                    row()
                        .w_full()
                        .gap(5.0)
                        .center_y()
                        .child(
                            text(if seg.is_music {
                                format!("♪#{idx:02}")
                            } else {
                                format!("#{idx:02}")
                            })
                            .font(rune::tok::TextStyle::new(9.5, 700.0).mono())
                            .color(if selected {
                                p.accent
                            } else if is_overlap {
                                p.destructive
                            } else if seg.is_music || is_fast_cps {
                                p.warning
                            } else {
                                ui::rgb(45, 212, 191)
                            }),
                        )
                        .child(
                            text(format!("{full_dur_s:.1}s"))
                                .font(rune::tok::TextStyle::new(9.0, 500.0).mono())
                                .color(p.fg_muted),
                        )
                        .child(
                            text(format!("{:.0}c", cps))
                                .font(
                                    rune::tok::TextStyle::new(
                                        8.5,
                                        if is_fast_cps { 700.0 } else { 500.0 },
                                    )
                                    .mono(),
                                )
                                .color(if is_fast_cps { p.warning } else { p.fg_muted }),
                        )
                        .child(if is_overlap {
                            text("OVL")
                                .font(rune::tok::TextStyle::new(8.5, 700.0).mono())
                                .color(p.destructive)
                        } else if has_err {
                            text("● QC")
                                .font(rune::tok::TextStyle::new(8.5, 700.0).mono())
                                .color(p.destructive)
                        } else {
                            el()
                        }),
                )
                .child(
                    el().w_full()
                        .clip_x()
                        .child(text(preview_txt).font(styled).color(fg)),
                )
        } else if block_w > 0.032 {
            el().w_full().h_full().center().child(
                text(if seg.is_music {
                    format!("♪{idx:02}")
                } else {
                    format!("#{idx:02}")
                })
                .font(rune::tok::TextStyle::new(9.5, 700.0).mono())
                .color(fg),
            )
        } else {
            el()
        };

        let mut blk = el()
            .key(format!("tl-blk-{idx}"))
            .pin_frac(
                Some(pinned_left),
                Some(0.08),
                Some(pinned_right),
                Some(0.08),
            )
            .radius(4.0)
            .fill(clip_fill)
            .hover_fill(clip_hover)
            .border(if selected { 1.5 } else { 1.0 }, border_c)
            .cursor(Cursor::Grab)
            .clip_rounded(4.0)
            // Top 2.5px NLE Clip Header Accent Bar
            .child(
                el().pin_frac(Some(0.0), Some(0.0), Some(0.0), None)
                    .h(2.5)
                    .fill(top_bar_c),
            )
            .child(clip_body);

        blk = cue_drag_target(blk, idx, CueDragMode::Move, view_span_ms);
        for (side, mode, visible) in [
            (
                "start",
                CueDragMode::ResizeStart,
                seg.start_ms >= view_start_ms,
            ),
            ("end", CueDragMode::ResizeEnd, seg.end_ms <= view_end_ms),
        ] {
            if visible {
                let left = (side == "start").then_some(0.0);
                let right = (side == "end").then_some(0.0);
                let handle = el()
                    .key(format!("tl-trim-{side}-{idx}"))
                    .pin_frac(left, Some(0.0), right, Some(0.0))
                    .w(11.0)
                    .max_w_frac(0.33)
                    .center()
                    .cursor(Cursor::ResizeEw)
                    .hover_fill(p.hover)
                    .help(if side == "start" {
                        "Drag to trim the subtitle start"
                    } else {
                        "Drag to trim the subtitle end"
                    })
                    .child(el().w(2.0).h(13.0).radius(1.0).fill(if selected {
                        p.fg
                    } else {
                        border_c
                    }));
                blk = blk.child(cue_drag_target(handle, idx, mode, view_span_ms));
            }
        }

        sub_track = sub_track.child(blk);
    }

    if play_in_view {
        sub_track = sub_track.child(
            el().key("timeline-sub-playhead")
                .pin_frac(Some(play_frac), Some(0.0), None, Some(0.0))
                .w(2.0)
                .fill(ui::rgb(244, 63, 94)),
        );
    }

    let sub_header = col()
        .w(TRACK_HEADER_W)
        .h_full()
        .px(7.0)
        .py(4.0)
        .gap(3.0)
        .justify_center()
        .fill(p.sidebar)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(track_badge("S1", p.accent_soft, p.accent))
                .child(
                    text(format!("{} cues", s.segments.len()))
                        .font(rune::tok::TextStyle::new(9.5, 500.0).mono())
                        .color(p.fg_muted),
                ),
        )
        .child(
            ui::button_sm(
                p,
                "wf-snap-btn",
                if s.waveform_snap_shots {
                    "🧲 Snap ON"
                } else {
                    "Snap OFF"
                },
                if s.waveform_snap_shots {
                    BtnVariant::AccentSoft
                } else {
                    BtnVariant::Ghost
                },
            )
            .w_full()
            .h(p.sz(17.0))
            .px(4.0)
            .help("Magnetic snap cue edges to video shot changes (180ms)")
            .on_press(|s: &mut State| {
                s.waveform_snap_shots = !s.waveform_snap_shots;
                s.toast = Some(if s.waveform_snap_shots {
                    "Magnetic Shot-Cut Snap ON (180ms)".to_string()
                } else {
                    "Magnetic Shot-Cut Snap OFF".to_string()
                });
            }),
        );

    let sub_lane_row = row()
        .key("timeline-sub-row")
        .w_full()
        .h(46.0)
        .child(sub_header)
        .child(el().w(1.0).h_full().fill(p.border_strong))
        .child(sub_track);

    // ─── Lane 3: A1 HiDPI Audio Waveform Track ───────────────────────────────
    let wf_pixels = cached_waveform_pixels(s, p.is_light, view_start_s, view_end_s, dur_s, step_s);

    let mut stage = el()
        .key("timeline-waveform-stage")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .clip_rounded(0.0)
        .cursor(Cursor::ResizeColumn)
        .on_wheel(|s: &mut State, ev: WheelEvent, _tx: &mut Tx| {
            if ev.mods.alt && ev.dy.abs() > 0.1 {
                if ev.dy < 0.0 {
                    s.adjust_waveform_vzoom(1.15);
                } else {
                    s.adjust_waveform_vzoom(1.0 / 1.15);
                }
            } else if ev.dx.abs() > ev.dy.abs() && ev.dx.abs() > 0.1 {
                let delta_frac = (ev.dx as f64 / 320.0).clamp(-0.35, 0.35);
                s.pan_waveform(delta_frac);
            } else if ev.mods.shift && ev.dy.abs() > 0.1 {
                let delta_frac = (ev.dy as f64 / 320.0).clamp(-0.35, 0.35);
                s.pan_waveform(delta_frac);
            } else if ev.dy.abs() > 0.1 {
                let (vs, ve) = s.waveform_window();
                let anchor = if s.player_time_s >= vs && s.player_time_s <= ve {
                    ((s.player_time_s - vs) / (ve - vs).max(0.1)).clamp(0.05, 0.95)
                } else {
                    0.5
                };
                if ev.dy < 0.0 {
                    s.zoom_waveform(1.30, anchor);
                } else {
                    s.zoom_waveform(1.0 / 1.30, anchor);
                }
            }
            true
        })
        .on_drag(move |s: &mut State, d: &mut Drag, _tx: &mut Tx| {
            if d.cancelled {
                return;
            }
            let frac = (d.x / d.w.max(1.0)).clamp(0.0, 1.0) as f64;
            let (vs, ve) = s.waveform_window();
            let t_now = vs + (ve - vs) * frac;
            match d.phase {
                Phase::Down => {
                    d.data = t_now as f32;
                    s.waveform_selection = None;
                    s.seek_player_seconds(t_now);
                    if d.clicks == 2 {
                        s.toggle_play();
                    }
                }
                Phase::Move => {
                    if d.dx.abs() > 6.0 {
                        let t0 = d.data as f64;
                        s.waveform_selection = Some((t0, t_now));
                    } else {
                        s.seek_player_seconds(t_now);
                    }
                }
                Phase::Up => {
                    if let Some((a, b)) = s.waveform_selection {
                        if (b - a).abs() < 0.18 {
                            s.waveform_selection = None;
                        }
                    }
                }
            }
        })
        .child(
            el().key("timeline-wf-gpu-tex")
                .pin_frac(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .pixels_fit(&wf_pixels, SurfaceFit::Fill),
        );

    // Luminous alignment curtain for active cue
    if let Some(seg) = s.selected_segment() {
        if seg.end_ms >= view_start_ms && seg.start_ms <= view_end_ms {
            let sl = (((seg.start_ms.max(view_start_ms) - view_start_ms) as f64 / view_span_ms)
                as f32)
                .clamp(0.0, 0.995);
            let sr_end = (((seg.end_ms.min(view_end_ms) - view_start_ms) as f64 / view_span_ms)
                as f32)
                .clamp((sl + 0.004).min(1.0), 1.0);
            let sr = (1.0 - sr_end).clamp(0.0, 0.996);
            stage = stage
                .child(
                    el().key("timeline-sel-guide")
                        .pin_frac(Some(sl), Some(0.0), Some(sr), Some(0.0))
                        .fill(ui::rgba(99, 102, 241, 0.10)),
                )
                .child(
                    el().key("timeline-sel-in-line")
                        .pin_frac(Some(sl), Some(0.0), None, Some(0.0))
                        .w(1.5)
                        .fill(ui::rgba(129, 140, 248, 0.78)),
                )
                .child(
                    el().key("timeline-sel-out-line")
                        .pin_frac(Some(sr_end), Some(0.0), None, Some(0.0))
                        .w(1.5)
                        .fill(ui::rgba(129, 140, 248, 0.78)),
                );
        }
    }

    // Dragged Cyan Range Selection Overlay
    if let Some((a, b)) = drag_range {
        if b >= view_start_s && a <= view_end_s {
            let sl = (((a.max(view_start_s) - view_start_s) / view_span_s) as f32).clamp(0.0, 0.99);
            let sr_end = (((b.min(view_end_s) - view_start_s) / view_span_s) as f32)
                .clamp((sl + 0.005).min(1.0), 1.0);
            let sr = (1.0 - sr_end).clamp(0.0, 0.995);
            stage = stage.child(
                el().key("timeline-drag-sel")
                    .pin_frac(Some(sl), Some(0.0), Some(sr), Some(0.0))
                    .fill(ui::rgba(6, 182, 212, 0.18))
                    .border(1.5, ui::rgba(34, 211, 238, 0.95))
                    .child(
                        el().pin_frac(Some(0.0), None, None, Some(0.0))
                            .px(6.0)
                            .py(2.0)
                            .radius(2.0)
                            .fill(ui::rgba(6, 182, 212, 0.95))
                            .child(
                                text(format!("{:.2}s", b - a))
                                    .font(rune::tok::TextStyle::new(10.0, 700.0).mono())
                                    .color(ui::rgb(6, 14, 18)),
                            ),
                    ),
            );
        }
    }

    // Shot-Change Markers
    for (ci, &cut_ms) in s
        .shot_changes_ms
        .iter()
        .filter(|&&ms| ms >= view_start_ms && ms <= view_end_ms)
        .take(120)
        .enumerate()
    {
        let cf = (((cut_ms - view_start_ms) as f64 / view_span_ms) as f32).clamp(0.0, 0.998);
        stage = stage.child(
            el().key(format!("tl-shot-{ci}"))
                .pin_frac(Some(cf), Some(0.0), None, Some(0.0))
                .w(1.0)
                .fill(ui::rgba(56, 189, 248, 0.72)),
        );
    }

    // Continuous Playhead Laser Needle
    if play_in_view {
        stage = stage.child(
            el().key("timeline-playhead")
                .pin_frac(Some(play_frac), Some(0.0), None, Some(0.0))
                .w(2.0)
                .fill(ui::rgb(244, 63, 94)),
        );
    }

    let aud_header = col()
        .w(TRACK_HEADER_W)
        .h_full()
        .px(7.0)
        .py(5.0)
        .gap(4.0)
        .justify_between()
        .fill(p.sidebar)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(track_badge(
                    "A1",
                    ui::rgba(16, 185, 129, 0.16),
                    ui::rgb(45, 212, 191),
                ))
                .child(
                    text("0dB")
                        .font(rune::tok::TextStyle::new(8.5, 500.0).mono())
                        .color(p.fg_muted),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(3.0)
                .child(
                    ui::button_sm(
                        p,
                        "wf-vzoom-btn",
                        format!("↕{:.1}×", s.waveform_vzoom),
                        if s.waveform_vzoom > 1.05 {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Outline
                        },
                    )
                    .grow(1.0)
                    .h(p.sz(19.0))
                    .px(3.0)
                    .help("Boost vertical waveform gain (Alt+Wheel) to see quiet speech")
                    .on_press(|s: &mut State| s.cycle_waveform_vzoom()),
                )
                .child(
                    ui::button_sm(
                        p,
                        "wf-spec-btn",
                        "Spec",
                        if s.waveform_spectrogram {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Outline
                        },
                    )
                    .grow(1.0)
                    .h(p.sz(19.0))
                    .px(3.0)
                    .help("Toggle Heat-Energy Spectrogram coloring")
                    .on_press(|s: &mut State| s.waveform_spectrogram = !s.waveform_spectrogram),
                ),
        );

    let wf_lane_row = row()
        .key("timeline-wf-row")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(aud_header)
        .child(el().w(1.0).h_full().fill(p.border_strong))
        .child(stage);

    // ─── Lane 4: Interactive 26px Full-Episode Overview Navigator ────────────
    let minimap_px = cached_minimap_pixels(s, p.is_light, dur_s, view_start_s, view_end_s, zoomed);
    let thumb_left = (view_start_s / dur_s.max(0.1)).clamp(0.0, 0.95) as f32;
    let min_thumb_right = (thumb_left as f64 + 0.03).min(1.0);
    let thumb_right = (view_end_s / dur_s.max(0.1)).clamp(min_thumb_right, 1.0) as f32;
    let thumb_right_inset = (1.0 - thumb_right).clamp(0.0, 0.97);
    let global_play_frac = (s.player_time_s / dur_s.max(0.1)).clamp(0.0, 0.996) as f32;

    let h_minimap = el()
        .key("timeline-h-scrollbar")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .cursor(Cursor::Grab)
        .clip_rounded(0.0)
        .on_drag(|s: &mut State, d: &mut Drag, _tx: &mut Tx| {
            if !d.cancelled && matches!(d.phase, Phase::Down | Phase::Move) {
                let frac = (d.x / d.w.max(1.0)).clamp(0.0, 1.0) as f64;
                let target_center = frac * s.effective_duration_s();
                s.center_waveform_on(target_center);
            }
        })
        .on_wheel(|s: &mut State, ev: WheelEvent, _tx: &mut Tx| {
            let delta = if ev.dx.abs() > ev.dy.abs() {
                ev.dx
            } else {
                ev.dy
            };
            if delta.abs() > 0.1 {
                s.pan_waveform((delta as f64 / 320.0).clamp(-0.35, 0.35));
            }
            true
        })
        .child(
            el().key("timeline-minimap-tex")
                .pin_frac(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .pixels_fit(&minimap_px, SurfaceFit::Fill),
        )
        .child(
            el().key("timeline-h-thumb")
                .pin_frac(
                    Some(thumb_left),
                    Some(0.06),
                    Some(thumb_right_inset),
                    Some(0.06),
                )
                .radius(3.0)
                .fill(if zoomed {
                    ui::rgba(99, 102, 241, 0.22)
                } else {
                    ui::rgba(148, 163, 184, 0.08)
                })
                .border(1.5, if zoomed { p.accent } else { p.border_strong }),
        )
        .child(
            el().key("timeline-h-playdot")
                .pin_frac(Some(global_play_frac), Some(0.0), None, Some(0.0))
                .w(2.0)
                .fill(ui::rgb(244, 63, 94)),
        );

    let nav_header = row()
        .w(TRACK_HEADER_W)
        .h_full()
        .px(7.0)
        .gap(4.0)
        .center_y()
        .justify_between()
        .fill(p.sidebar)
        .child(
            text("NAV")
                .font(rune::tok::TextStyle::new(9.0, 700.0).mono())
                .color(p.fg_muted),
        )
        .child(
            ui::button_sm(
                p,
                "wf-follow-btn",
                if s.waveform_follow_playhead {
                    "Follow"
                } else {
                    "Free"
                },
                if s.waveform_follow_playhead {
                    BtnVariant::AccentSoft
                } else {
                    BtnVariant::Ghost
                },
            )
            .h(p.sz(18.0))
            .px(5.0)
            .help("Auto-scroll timeline to follow playhead during playback")
            .on_press(|s: &mut State| {
                s.waveform_follow_playhead = !s.waveform_follow_playhead;
                if s.waveform_follow_playhead {
                    let t = s.player_time_s;
                    s.center_waveform_on(t);
                }
            }),
        );

    let minimap_row = row()
        .key("timeline-minimap-row")
        .w_full()
        .h(26.0)
        .child(nav_header)
        .child(el().w(1.0).h_full().fill(p.border_strong))
        .child(h_minimap);

    col()
        .key("studio-timeline-dock")
        .w_full()
        .h(s.settings.timeline_height.max(198.0))
        .fill(p.bg)
        .child(
            el().key("timeline-toolbar-scroll")
                .w_full()
                .min_w(0.0)
                .h(p.sz(34.0))
                .fill(p.sidebar)
                .scroll_x()
                .scroll_x_wheel(true)
                .child(bar),
        )
        .child(ui::separator(p))
        .child(ruler_row)
        .child(ui::separator(p))
        .child(sub_lane_row)
        .child(ui::separator(p))
        .child(wf_lane_row)
        .child(ui::separator(p))
        .child(minimap_row)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Runtime};

    fn timeline(s: &State, _: &mut Cx<State>) -> El {
        let p = Palette::from_settings(&s.settings);
        studio_timeline_dock(s, &p, &s.qc_report())
    }

    #[test]
    fn drag_trims_the_existing_subtitle_and_add_subtitle_uses_the_playhead() {
        let mut state = State::new();
        crate::scene_studio(&mut state);
        state.waveform_zoom = 1.0;
        state.waveform_snap_shots = false;
        state.player_time_s = 2.0;
        let mut runtime = Runtime::new(state, timeline, (1440.0, 300.0), Env::new(true, 1.0));
        runtime.frame(0.0);
        runtime.frame(0.016);

        let original = runtime.state.segments.clone();
        let (x, y) = runtime.find("tl-trim-end-1").expect("end trim handle");
        assert!(
            runtime.state.subtitle_lane_width > 0.0,
            "timeline lane is laid out"
        );
        runtime.pointer_move(x, y);
        runtime.pointer_down(x, y);
        runtime.frame(0.032);
        assert_eq!(
            runtime.state.waveform_drag_orig.map(|drag| drag.0),
            Some(1),
            "press on trim handle at ({x}, {y}), hit {:?}",
            runtime.element_at(x, y).map(|e| e.path().to_string())
        );
        runtime.pointer_move(x + 8.0, y);
        runtime.frame(0.048);
        assert!(
            runtime.state.segments[0].end_ms > original[0].end_ms,
            "drag updated timing before release"
        );
        runtime.pointer_up(x + 8.0, y);
        runtime.frame(0.064);
        assert_eq!(runtime.state.segments.len(), original.len());
        assert_eq!(runtime.state.segments[0].start_ms, original[0].start_ms);
        assert!(runtime.state.segments[0].end_ms > original[0].end_ms);
        assert!(runtime.state.waveform_selection.is_none());
        runtime.state.undo();
        assert_eq!(runtime.state.segments, original);

        runtime.state.player_time_s = 12.5;
        runtime.state.waveform_selection = Some((25.0, 30.0));
        runtime.frame(0.064);
        runtime.click("tl-add-cue");
        runtime.frame(0.080);
        let added = runtime
            .state
            .selected_segment()
            .expect("new cue is selected");
        assert_eq!((added.start_ms, added.end_ms), (12_500, 15_000));
        assert!(added.review_text(true).is_empty());
        assert_eq!(runtime.state.segments.len(), original.len() + 1);
        assert!(runtime.state.waveform_selection.is_none());
    }
}
