use super::cue_list::studio_cue_pane;
use super::inspector::{studio_right_dock, time_nudge_row};
use super::monitor::studio_monitor_pane;
use super::waveform::studio_timeline_dock;
use crate::settings::StudioLayout;
use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::{ActiveSplitter, NavPage, State};
use rune::tok::motion;
use rune::{Color, Cursor, Drag, El, Phase, Tx, col, el, row, spacer, text, text_input};
use vellum_core::subtitle::format_ts;

// ─── Page 2: Subtitle Studio (9 Switchable Subtitle Edit Draggable Layouts) ──

#[derive(Copy, Clone)]
pub(super) enum MonitorSizing {
    FixedWidth(f32),
    FixedHeight(f32),
    Flex(f32),
}

fn splitter_right_dock(s: &State, p: &Palette) -> El {
    ui::v_splitter(
        p,
        "split-right-dock",
        s.active_splitter == ActiveSplitter::RightDock,
    )
    .on_drag(|s: &mut State, d: &mut Drag, _tx: &mut Tx| match d.phase {
        Phase::Down => {
            if d.clicks == 2 {
                s.settings.right_panel_width = 348.0;
                s.settings_dirty = true;
                return;
            }
            d.data = s.settings.right_panel_width;
            s.active_splitter = ActiveSplitter::RightDock;
        }
        Phase::Move => {
            s.settings.right_panel_width = (d.data - d.dx).clamp(260.0, 580.0);
        }
        Phase::Up => {
            if d.cancelled {
                s.settings.right_panel_width = d.data;
            } else {
                s.settings_dirty = true;
            }
            s.active_splitter = ActiveSplitter::None;
        }
    })
}

fn responsive_monitor_width(s: &State, p: &Palette, win_size: (f32, f32)) -> f32 {
    let win_w = win_size.0.max(900.0);
    let win_h = win_size.1.max(540.0);
    let sidebar_w = if s.settings.show_sidebar {
        s.settings.sidebar_width + 5.0
    } else {
        0.0
    };
    let inspector_w = if s.settings.show_right_panel
        && matches!(
            s.settings.studio_layout,
            StudioLayout::SideBySide | StudioLayout::WaveformMaster
        ) {
        s.settings.right_panel_width + 5.0
    } else {
        0.0
    };
    let avail_w = (win_w - sidebar_w - inspector_w).max(560.0);
    let min_cue_w = (460.0 * (1.0 + (p.scale - 1.0) * 0.45)).min(avail_w * 0.52);
    let max_share_w = (avail_w - min_cue_w).clamp(300.0, 960.0);

    // For top side-by-side layouts (Classic SE / Pro 3-Pane / Waveform Master), cap monitor width
    // to match the top viewport's 16:9 aspect width so the video fills snugly with no black sidebars.
    let fit_cap = if matches!(
        s.settings.studio_layout,
        StudioLayout::ClassicSe | StudioLayout::SideBySide | StudioLayout::WaveformMaster
    ) {
        let header_h = p.sz(48.0) + 1.0;
        let status_h = if s.settings.show_status_bar {
            p.sz(26.0) + 1.0
        } else {
            0.0
        };
        let editor_h =
            if s.settings.show_right_panel && s.settings.studio_layout == StudioLayout::ClassicSe {
                s.settings.editor_bar_height + 5.0
            } else {
                0.0
            };
        let timeline_h = if s.settings.show_timeline {
            let base = if s.settings.studio_layout == StudioLayout::WaveformMaster {
                s.settings.timeline_height.max(220.0)
            } else {
                s.settings.timeline_height
            };
            base + 5.0
        } else {
            0.0
        };
        let top_h = (win_h - header_h - status_h - editor_h - timeline_h).max(200.0);
        let video_h = (top_h - p.sz(30.0) - p.sz(34.0) - 14.0).max(120.0);
        let (vw, vh) = s.video_size;
        let aspect = (vw.max(16) as f32 / vh.max(16) as f32).clamp(0.4, 3.5);
        (video_h * aspect + 14.0).clamp(300.0, 960.0)
    } else {
        960.0
    };

    let cap = max_share_w.min(fit_cap).max(280.0);
    s.settings.monitor_width.clamp(280.0, cap)
}

fn splitter_monitor_v(s: &State, p: &Palette, monitor_on_left: bool, current_w: f32) -> El {
    ui::v_splitter(
        p,
        "split-monitor-v",
        s.active_splitter == ActiveSplitter::Monitor,
    )
    .on_drag(
        move |s: &mut State, d: &mut Drag, _tx: &mut Tx| match d.phase {
            Phase::Down => {
                if d.clicks == 2 {
                    s.settings.monitor_width = 760.0;
                    s.settings_dirty = true;
                    return;
                }
                d.data = current_w;
                s.active_splitter = ActiveSplitter::Monitor;
            }
            Phase::Move => {
                let next = if monitor_on_left {
                    d.data + d.dx
                } else {
                    d.data - d.dx
                };
                s.settings.monitor_width = next.clamp(280.0, 960.0);
            }
            Phase::Up => {
                if d.cancelled {
                    s.settings.monitor_width = d.data;
                } else {
                    s.settings_dirty = true;
                }
                s.active_splitter = ActiveSplitter::None;
            }
        },
    )
}

fn splitter_monitor_h(s: &State, p: &Palette, monitor_on_bottom: bool) -> El {
    ui::h_splitter(
        p,
        "split-monitor-h",
        s.active_splitter == ActiveSplitter::Monitor,
    )
    .on_drag(
        move |s: &mut State, d: &mut Drag, _tx: &mut Tx| match d.phase {
            Phase::Down => {
                if d.clicks == 2 {
                    s.settings.player_height = 240.0;
                    s.settings_dirty = true;
                    return;
                }
                d.data = s.settings.player_height;
                s.active_splitter = ActiveSplitter::Monitor;
            }
            Phase::Move => {
                let next = if monitor_on_bottom {
                    d.data - d.dy
                } else {
                    d.data + d.dy
                };
                s.settings.player_height = next.clamp(150.0, 480.0);
            }
            Phase::Up => {
                if d.cancelled {
                    s.settings.player_height = d.data;
                } else {
                    s.settings_dirty = true;
                }
                s.active_splitter = ActiveSplitter::None;
            }
        },
    )
}

fn splitter_timeline_h(s: &State, p: &Palette) -> El {
    ui::h_splitter(
        p,
        "split-timeline",
        s.active_splitter == ActiveSplitter::Timeline,
    )
    .on_drag(|s: &mut State, d: &mut Drag, _tx: &mut Tx| match d.phase {
        Phase::Down => {
            if d.clicks == 2 {
                s.settings.timeline_height = 136.0;
                s.settings_dirty = true;
                return;
            }
            d.data = s.settings.timeline_height;
            s.active_splitter = ActiveSplitter::Timeline;
        }
        Phase::Move => {
            s.settings.timeline_height = (d.data - d.dy).clamp(112.0, 360.0);
        }
        Phase::Up => {
            if d.cancelled {
                s.settings.timeline_height = d.data;
            } else {
                s.settings_dirty = true;
            }
            s.active_splitter = ActiveSplitter::None;
        }
    })
}

fn splitter_editor_h(s: &State, p: &Palette) -> El {
    ui::h_splitter(
        p,
        "split-editor-bar",
        s.active_splitter == ActiveSplitter::EditorBar,
    )
    .on_drag(|s: &mut State, d: &mut Drag, _tx: &mut Tx| match d.phase {
        Phase::Down => {
            if d.clicks == 2 {
                s.settings.editor_bar_height = 148.0;
                s.settings_dirty = true;
                return;
            }
            d.data = s.settings.editor_bar_height;
            s.active_splitter = ActiveSplitter::EditorBar;
        }
        Phase::Move => {
            s.settings.editor_bar_height = (d.data - d.dy).clamp(116.0, 270.0);
        }
        Phase::Up => {
            if d.cancelled {
                s.settings.editor_bar_height = d.data;
            } else {
                s.settings_dirty = true;
            }
            s.active_splitter = ActiveSplitter::None;
        }
    })
}

pub(super) fn page_studio(s: &State, p: &Palette, win_size: (f32, f32)) -> El {
    let qc = s.qc_report();
    let show_v = s.settings.show_player;
    let show_w = s.settings.show_timeline;
    let show_e = s.settings.show_right_panel;
    let eff_mon_w = responsive_monitor_width(s, p, win_size);

    match s.settings.studio_layout {
        // 1 — Pro 3-Pane: Left [ List | Video ] over [ Waveform ] | Right [ Inspector ]
        StudioLayout::SideBySide => {
            let upper = if show_v {
                row()
                    .key("studio-l1-top")
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .child(studio_cue_pane(s, p, &qc))
                    .child(splitter_monitor_v(s, p, false, eff_mon_w))
                    .child(studio_monitor_pane(
                        s,
                        p,
                        MonitorSizing::FixedWidth(eff_mon_w),
                    ))
            } else {
                studio_cue_pane(s, p, &qc)
            };
            let mut center = col()
                .key("studio-center")
                .grow(1.0)
                .min_w(0.0)
                .h_full()
                .fill(p.bg)
                .child(upper);
            if show_w {
                center = center
                    .child(splitter_timeline_h(s, p))
                    .child(studio_timeline_dock(s, p, &qc));
            }
            let mut root = row()
                .key("page-studio")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(center);
            if show_e {
                root = root
                    .child(splitter_right_dock(s, p))
                    .child(studio_right_dock(s, p));
            }
            root
        }

        // 2 — SE Classic: Top [ List | Video ] / Mid [ Horizontal Editor Bar ] / Bot [ Full Waveform ]
        StudioLayout::ClassicSe => {
            let top = if show_v {
                row()
                    .key("studio-l2-top")
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .child(studio_cue_pane(s, p, &qc))
                    .child(splitter_monitor_v(s, p, false, eff_mon_w))
                    .child(studio_monitor_pane(
                        s,
                        p,
                        MonitorSizing::FixedWidth(eff_mon_w),
                    ))
            } else {
                studio_cue_pane(s, p, &qc)
            };
            let mut root = col()
                .key("page-studio")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .fill(p.bg)
                .child(top);
            if show_e {
                root = root
                    .child(splitter_editor_h(s, p))
                    .child(studio_editor_strip(s, p));
            }
            if show_w {
                root = root
                    .child(splitter_timeline_h(s, p))
                    .child(studio_timeline_dock(s, p, &qc));
            }
            root
        }

        // 3 — Video Right: Left [ List / Editor Bar ] | Right [ Video / Waveform ]
        StudioLayout::VideoRight => {
            let mut left_col = col()
                .key("studio-l3-left")
                .grow(1.0)
                .min_w(0.0)
                .h_full()
                .fill(p.bg)
                .child(studio_cue_pane(s, p, &qc));
            if show_e {
                left_col = left_col
                    .child(splitter_editor_h(s, p))
                    .child(studio_editor_strip(s, p));
            }
            let mut root = row()
                .key("page-studio")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(left_col);
            if show_v || show_w {
                let side_w = eff_mon_w.max(360.0);
                let mut right_col = col().key("studio-l3-right").w(side_w).h_full().fill(p.bg);
                if show_v {
                    right_col =
                        right_col.child(studio_monitor_pane(s, p, MonitorSizing::Flex(1.0)));
                }
                if show_v && show_w {
                    right_col = right_col.child(splitter_timeline_h(s, p));
                }
                if show_w {
                    right_col = right_col.child(studio_timeline_dock(s, p, &qc));
                }
                root = root
                    .child(splitter_monitor_v(s, p, false, side_w))
                    .child(right_col);
            }
            root
        }

        // 4 — Video Left: Left [ Video / Waveform ] | Right [ List / Editor Bar ]
        StudioLayout::VideoLeft => {
            let mut right_col = col()
                .key("studio-l4-right")
                .grow(1.0)
                .min_w(0.0)
                .h_full()
                .fill(p.bg)
                .child(studio_cue_pane(s, p, &qc));
            if show_e {
                right_col = right_col
                    .child(splitter_editor_h(s, p))
                    .child(studio_editor_strip(s, p));
            }
            let mut root = row().key("page-studio").w_full().grow(1.0).min_h(0.0);
            if show_v || show_w {
                let side_w = eff_mon_w.max(360.0);
                let mut left_col = col().key("studio-l4-left").w(side_w).h_full().fill(p.bg);
                if show_v {
                    left_col = left_col.child(studio_monitor_pane(s, p, MonitorSizing::Flex(1.0)));
                }
                if show_v && show_w {
                    left_col = left_col.child(splitter_timeline_h(s, p));
                }
                if show_w {
                    left_col = left_col.child(studio_timeline_dock(s, p, &qc));
                }
                root = root
                    .child(left_col)
                    .child(splitter_monitor_v(s, p, true, side_w));
            }
            root.child(right_col)
        }

        // 5 — Cinema Stack: Left [ Video / List / Waveform ] | Right [ Inspector ]
        StudioLayout::Stacked => {
            let mut center = col()
                .key("studio-center")
                .grow(1.0)
                .min_w(0.0)
                .h_full()
                .fill(p.bg);
            if show_v {
                center = center
                    .child(studio_monitor_pane(
                        s,
                        p,
                        MonitorSizing::FixedHeight(s.settings.player_height),
                    ))
                    .child(splitter_monitor_h(s, p, false));
            }
            center = center.child(studio_cue_pane(s, p, &qc));
            if show_w {
                center = center
                    .child(splitter_timeline_h(s, p))
                    .child(studio_timeline_dock(s, p, &qc));
            }
            let mut root = row()
                .key("page-studio")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(center);
            if show_e {
                root = root
                    .child(splitter_right_dock(s, p))
                    .child(studio_right_dock(s, p));
            }
            root
        }

        // 6 — Top Monitor: Top [ Video | Inspector ] / Mid [ Waveform ] / Bot [ Full List ]
        StudioLayout::TopVideoInspector => {
            let mut root = col()
                .key("page-studio")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .fill(p.bg);
            if show_v || show_e {
                let mut top_row = row()
                    .key("studio-l6-top")
                    .w_full()
                    .h(s.settings.player_height.max(240.0));
                if show_v {
                    top_row = top_row.child(studio_monitor_pane(s, p, MonitorSizing::Flex(1.0)));
                }
                if show_v && show_e {
                    top_row = top_row.child(splitter_right_dock(s, p));
                }
                if show_e {
                    top_row = top_row.child(studio_right_dock(s, p));
                }
                root = root.child(top_row).child(splitter_monitor_h(s, p, false));
            }
            if show_w {
                root = root
                    .child(studio_timeline_dock(s, p, &qc))
                    .child(splitter_timeline_h(s, p));
            }
            root.child(studio_cue_pane(s, p, &qc))
        }

        // 7 — Wide List Top: Top [ Full-Width List ] / Mid [ Video | Inspector ] / Bot [ Waveform ]
        StudioLayout::FullListTop => {
            let mut root = col()
                .key("page-studio")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .fill(p.bg)
                .child(studio_cue_pane(s, p, &qc));
            if show_v || show_e {
                let mut mid_row = row()
                    .key("studio-l7-mid")
                    .w_full()
                    .h(s.settings.player_height.max(230.0));
                if show_v {
                    mid_row = mid_row.child(studio_monitor_pane(s, p, MonitorSizing::Flex(1.0)));
                }
                if show_v && show_e {
                    mid_row = mid_row.child(splitter_right_dock(s, p));
                }
                if show_e {
                    mid_row = mid_row.child(studio_right_dock(s, p));
                }
                root = root.child(splitter_monitor_h(s, p, true)).child(mid_row);
            }
            if show_w {
                root = root
                    .child(splitter_timeline_h(s, p))
                    .child(studio_timeline_dock(s, p, &qc));
            }
            root
        }

        // 8 — Waveform Pro: Top [ Video | List | Inspector ] / Bot [ Extra-Tall Full-Width Waveform ]
        StudioLayout::WaveformMaster => {
            let mut top_row = row().key("studio-l8-top").w_full().grow(1.0).min_h(0.0);
            if show_v {
                top_row = top_row
                    .child(studio_monitor_pane(
                        s,
                        p,
                        MonitorSizing::FixedWidth(eff_mon_w),
                    ))
                    .child(splitter_monitor_v(s, p, true, eff_mon_w));
            }
            top_row = top_row.child(studio_cue_pane(s, p, &qc));
            if show_e {
                top_row = top_row
                    .child(splitter_right_dock(s, p))
                    .child(studio_right_dock(s, p));
            }
            let mut root = col()
                .key("page-studio")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .fill(p.bg)
                .child(top_row);
            if show_w {
                root = root
                    .child(splitter_timeline_h(s, p))
                    .child(studio_timeline_dock(s, p, &qc));
            }
            root
        }

        // 9 — Clean Focus: Full-Height Cue List | Right Cue Inspector (Optional Video/Wave if toggled on)
        StudioLayout::CleanEditor => {
            let mut left = col()
                .key("studio-l9-left")
                .grow(1.0)
                .min_w(0.0)
                .h_full()
                .fill(p.bg);
            if show_v {
                left = left
                    .child(studio_monitor_pane(
                        s,
                        p,
                        MonitorSizing::FixedHeight(s.settings.player_height),
                    ))
                    .child(splitter_monitor_h(s, p, false));
            }
            left = left.child(studio_cue_pane(s, p, &qc));
            if show_w {
                left = left
                    .child(splitter_timeline_h(s, p))
                    .child(studio_timeline_dock(s, p, &qc));
            }
            let mut root = row()
                .key("page-studio")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(left);
            if show_e {
                root = root
                    .child(splitter_right_dock(s, p))
                    .child(studio_right_dock(s, p));
            }
            root
        }
    }
}

/// Compact Horizontal Cue Editor Strip for Subtitle Edit Layouts 2, 3, and 4.
fn studio_editor_strip(s: &State, p: &Palette) -> El {
    let strip_h = s.settings.editor_bar_height.clamp(116.0, 270.0);
    let Some(seg) = s.selected_segment().cloned() else {
        return el()
            .key("studio-editor-strip-empty")
            .w_full()
            .h(strip_h)
            .center()
            .fill(p.sidebar)
            .child(
                text("Click any subtitle row above to edit its timecode, original dialogue, and translation.")
                    .font(p.font_small())
                    .color(p.fg_muted),
            );
    };

    let idx = seg.index;
    let dur_s = (seg.end_ms - seg.start_ms) as f64 / 1000.0;
    let cps = if dur_s > 0.05 {
        seg.text.chars().count() as f64 / dur_s
    } else {
        0.0
    };
    let lang_lbl = s.settings.target_lang.short_label().to_uppercase();

    let timing_col = col()
        .w(p.sz(262.0))
        .h_full()
        .gap(5.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(text(format!("#{idx:02}")).font(p.font_h2()).color(p.fg))
                        .child(
                            text(format!("{dur_s:.2}s · {cps:.0} cps"))
                                .font(p.font_mono_sm())
                                .color(if cps > 20.5 { p.warning } else { p.fg_muted }),
                        ),
                )
                .child(
                    row()
                        .gap(3.0)
                        .child(
                            ui::button_sm(
                                p,
                                "es-type",
                                if seg.is_music { "♪ Music" } else { "Voice" },
                                if seg.is_music {
                                    BtnVariant::AccentSoft
                                } else {
                                    BtnVariant::Outline
                                },
                            )
                            .px(6.0)
                            .on_press(move |s: &mut State| {
                                if let Some(x) = s.segments.iter_mut().find(|c| c.index == idx) {
                                    x.is_music = !x.is_music;
                                    s.dirty = true;
                                }
                            }),
                        )
                        .child(
                            ui::button_sm(p, "es-prev", "↑", BtnVariant::Outline)
                                .px(6.0)
                                .on_press(|s: &mut State| s.select_adjacent(-1)),
                        )
                        .child(
                            ui::button_sm(p, "es-next", "↓", BtnVariant::Outline)
                                .px(6.0)
                                .on_press(|s: &mut State| s.select_adjacent(1)),
                        ),
                ),
        )
        .child(time_nudge_row(
            p,
            "Start",
            &format_ts(seg.start_ms, ','),
            true,
        ))
        .child(time_nudge_row(p, "End", &format_ts(seg.end_ms, ','), false))
        .child(
            row()
                .w_full()
                .gap(3.0)
                .child(
                    ui::button_sm(p, "es-add-a", "+Cue", BtnVariant::Outline)
                        .px(6.0)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.insert_cue(true)),
                )
                .child(
                    ui::button_sm(p, "es-split", "Split", BtnVariant::Outline)
                        .px(6.0)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.split_selected_cue_at_playhead()),
                )
                .child(
                    ui::button_sm(p, "es-merge", "Merge", BtnVariant::Outline)
                        .px(6.0)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.merge_selected_with_next()),
                )
                .child(
                    ui::button_sm(p, "es-del", "Del", BtnVariant::Destructive)
                        .px(6.0)
                        .on_press(|s: &mut State| s.delete_selected_cue()),
                ),
        );

    let orig_col = col()
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .gap(4.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    row()
                        .gap(4.0)
                        .center_y()
                        .child(ui::section_label(
                            p,
                            &format!("ORIGINAL ({})", s.source_lang_code()),
                        ))
                        .child({
                            let cur_sp = seg.actor.as_deref().unwrap_or("").trim();
                            row()
                                .gap(2.0)
                                .center_y()
                                .child(
                                    ui::button_sm(
                                        p,
                                        "es-sp-m",
                                        if cur_sp.ends_with("(M)") {
                                            cur_sp
                                        } else {
                                            "♂ (M)"
                                        },
                                        if cur_sp.ends_with("(M)") {
                                            BtnVariant::AccentSoft
                                        } else {
                                            BtnVariant::Ghost
                                        },
                                    )
                                    .px(5.0)
                                    .on_press(|s: &mut State| s.set_selected_speaker_gender('M')),
                                )
                                .child(
                                    ui::button_sm(
                                        p,
                                        "es-sp-f",
                                        if cur_sp.ends_with("(F)") {
                                            cur_sp
                                        } else {
                                            "♀ (F)"
                                        },
                                        if cur_sp.ends_with("(F)") {
                                            BtnVariant::AccentSoft
                                        } else {
                                            BtnVariant::Ghost
                                        },
                                    )
                                    .px(5.0)
                                    .on_press(|s: &mut State| s.set_selected_speaker_gender('F')),
                                )
                        }),
                )
                .child(
                    row()
                        .gap(3.0)
                        .child(
                            ui::button_sm(p, "es-fmt-i", "I", BtnVariant::Ghost)
                                .px(6.0)
                                .on_press(|s: &mut State| s.apply_inline_cue_tag("i")),
                        )
                        .child(
                            ui::button_sm(p, "es-fmt-b", "B", BtnVariant::Ghost)
                                .px(6.0)
                                .on_press(|s: &mut State| s.apply_inline_cue_tag("b")),
                        )
                        .child(
                            ui::button_sm(p, "es-fmt-top", "Top", BtnVariant::Ghost)
                                .px(6.0)
                                .on_press(|s: &mut State| s.apply_inline_cue_tag("top")),
                        ),
                ),
        )
        .child(
            text_input(&s.cue_editor, p.font_cue())
                .key("es-orig-edit")
                .label("Original subtitle text")
                .placeholder("Original subtitle cue text...", p.fg_muted)
                .color(p.fg)
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .padding(8.0)
                .radius(p.r_sm)
                .fill(p.input_bg)
                .border(1.0, p.border)
                .focus_border(p.ring)
                .on_edit(|s: &mut State| &mut s.cue_editor),
        );

    let tr_col = col()
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .gap(4.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(ui::section_label(p, &lang_lbl))
                .child(
                    row()
                        .gap(4.0)
                        .center_y()
                        .child(
                            ui::button_sm_kbd(
                                p,
                                "es-ai-fix-cue",
                                if s.cue_ai_running {
                                    "Fixing..."
                                } else {
                                    "AI Fix Cue"
                                },
                                "⇧^F",
                                BtnVariant::Secondary,
                            )
                            .px(6.0)
                            .on_press(|s: &mut State| s.open_single_cue_ai_modal()),
                        )
                        .child(
                            ui::button_sm(p, "es-ai-quick", "Quick Fix", BtnVariant::Outline)
                                .px(6.0)
                                .on_press(|s: &mut State| s.start_single_cue_ai_fix(None)),
                        )
                        .child(
                            ui::button_sm(p, "es-go-tr", "All →", BtnVariant::Ghost)
                                .px(6.0)
                                .on_press(|s: &mut State| s.open_page(NavPage::Translator)),
                        ),
                ),
        )
        .child(
            text_input(
                &s.translation_editor,
                p.translation_font_for(p.font_cue(), Some(&s.translation_editor.text)),
            )
            .key("es-tr-edit")
            .label("Translated subtitle text")
            .placeholder("Translation...", p.fg_muted)
            .color(p.info)
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .padding(8.0)
            .radius(p.r_sm)
            .fill(p.input_bg)
            .border(1.0, p.border)
            .focus_border(p.ring)
            .on_edit(|s: &mut State| &mut s.translation_editor),
        );

    row()
        .key("studio-editor-strip")
        .w_full()
        .h(strip_h)
        .px(12.0)
        .py(8.0)
        .gap(12.0)
        .fill(p.sidebar)
        .child(timing_col)
        .child(el().w(1.0).h_full().fill(p.border))
        .child(orig_col)
        .child(tr_col)
}

/// Visual 3×3 Miniature Layout Picker Overlay (Subtitle Edit Choose Layout style) + Panel Visibility Manager.
pub(super) fn studio_layout_picker_overlay(s: &State, p: &Palette) -> El {
    let mut grid = col().w_full().gap(10.0);
    for chunk in StudioLayout::ALL.chunks(3) {
        let mut r = row().w_full().gap(10.0);
        for &lay in chunk {
            let active = s.settings.studio_layout == lay;
            r = r.child(
                col()
                    .key(format!("lay-card-{}", lay.number()))
                    .grow(1.0)
                    .min_w(0.0)
                    .padding(10.0)
                    .gap(7.0)
                    .radius(p.r_md)
                    .cursor(Cursor::Pointer)
                    .fill(if active { p.accent_soft } else { p.input_bg })
                    .hover_fill(if active { p.accent_soft } else { p.hover })
                    .border(
                        if active { 1.5 } else { 1.0 },
                        if active { p.accent } else { p.border },
                    )
                    .motion(motion::SNAPPY)
                    .on_press(move |s: &mut State| s.apply_studio_layout(lay))
                    .child(layout_thumbnail(p, lay))
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .justify_between()
                            .child(
                                text(format!("{}. {}", lay.number(), lay.label()))
                                    .font(p.font_label())
                                    .color(if active { p.fg } else { p.fg }),
                            )
                            .child(if active {
                                ui::badge(p, "Active", BadgeVariant::Accent)
                            } else {
                                el()
                            }),
                    )
                    .child(
                        text(lay.description())
                            .font(p.font_micro())
                            .color(p.fg_muted)
                            .w_full()
                            .wrap(),
                    ),
            );
        }
        grid = grid.child(r);
    }

    let legend = row()
        .gap(10.0)
        .center_y()
        .child(mini_legend_dot(p, p.muted, p.border_strong, "List"))
        .child(mini_legend_dot(p, p.accent_soft, p.accent, "Video"))
        .child(mini_legend_dot(p, p.warning_soft, p.warning, "Wave"))
        .child(mini_legend_dot(p, p.success_soft, p.success, "Editor"));

    let panel_bar = row()
        .w_full()
        .px(12.0)
        .py(9.0)
        .gap(12.0)
        .center_y()
        .radius(p.r_sm)
        .fill(p.input_bg)
        .border(1.0, p.border)
        .child(ui::section_label(p, "PANELS"))
        .child(
            ui::button_sm(
                p,
                "lp-tog-vid",
                if s.settings.show_player {
                    "Video ✓"
                } else {
                    "Video"
                },
                if s.settings.show_player {
                    BtnVariant::AccentSoft
                } else {
                    BtnVariant::Outline
                },
            )
            .on_press(|s: &mut State| {
                s.settings.show_player = !s.settings.show_player;
                s.settings_dirty = true;
            }),
        )
        .child(
            ui::button_sm(
                p,
                "lp-tog-wf",
                if s.settings.show_timeline {
                    "Waveform ✓"
                } else {
                    "Waveform"
                },
                if s.settings.show_timeline {
                    BtnVariant::AccentSoft
                } else {
                    BtnVariant::Outline
                },
            )
            .on_press(|s: &mut State| {
                s.settings.show_timeline = !s.settings.show_timeline;
                s.settings_dirty = true;
            }),
        )
        .child(
            ui::button_sm(
                p,
                "lp-tog-ed",
                if s.settings.show_right_panel {
                    "Editor ✓"
                } else {
                    "Editor"
                },
                if s.settings.show_right_panel {
                    BtnVariant::AccentSoft
                } else {
                    BtnVariant::Outline
                },
            )
            .on_press(|s: &mut State| {
                s.settings.show_right_panel = !s.settings.show_right_panel;
                s.settings_dirty = true;
            }),
        )
        .child(
            ui::button_sm(
                p,
                "lp-tog-tb",
                if s.settings.show_studio_toolbar {
                    "Search ✓"
                } else {
                    "Search"
                },
                if s.settings.show_studio_toolbar {
                    BtnVariant::AccentSoft
                } else {
                    BtnVariant::Outline
                },
            )
            .on_press(|s: &mut State| {
                s.settings.show_studio_toolbar = !s.settings.show_studio_toolbar;
                s.settings_dirty = true;
            }),
        )
        .child(spacer())
        .child(
            ui::button_sm(p, "lp-reset-split", "Reset Dividers", BtnVariant::Outline)
                .on_press(|s: &mut State| s.reset_studio_splitters()),
        );

    let modal = col()
        .key("studio-layout-modal")
        .w(p.sz(800.0))
        .padding(24.0)
        .gap(16.0)
        .radius(24.0)
        .fill(p.popover)
        .border(1.0, p.border)
        .shadow(
            12.0,
            36.0,
            ui::rgba(0, 0, 0, if p.is_light { 0.18 } else { 0.56 }),
        )
        .on_press(|_s: &mut State| {})
        .child(
            row()
                .w_full()
                .center_y()
                .gap(10.0)
                .child(
                    col()
                        .gap(2.0)
                        .child(text("Choose Studio Layout (9 Layouts)").font(p.font_h1()).color(p.fg))
                        .child(
                            text("Subtitle Edit-style workspaces — drag any divider to resize or toggle individual panels below.")
                                .font(p.font_small())
                                .color(p.fg_muted),
                        ),
                )
                .child(spacer())
                .child(legend)
                .child(
                    ui::button_sm(p, "lp-close", "✕", BtnVariant::Ghost)
                        .on_press(|s: &mut State| s.layout_picker_open = false),
                ),
        )
        .child(grid)
        .child(panel_bar);

    el().key("studio-layout-backdrop")
        .pin_frac(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(ui::rgba(4, 5, 8, 0.72))
        .center()
        .on_press(|s: &mut State| s.layout_picker_open = false)
        .child(modal)
}

fn mini_legend_dot(p: &Palette, fill: Color, border: Color, lbl: &str) -> El {
    row()
        .gap(4.0)
        .center_y()
        .child(
            el().w(9.0)
                .h(9.0)
                .radius(2.0)
                .fill(fill)
                .border(1.0, border),
        )
        .child(text(lbl).font(p.font_micro()).color(p.fg_secondary))
}

fn mini_box(p: &Palette, fill: Color, border: Color, tag: &str) -> El {
    el().radius(2.0)
        .fill(fill)
        .border(1.0, border)
        .center()
        .child(text(tag).font(p.font_micro()).color(p.fg_secondary))
}

fn layout_thumbnail(p: &Palette, lay: StudioLayout) -> El {
    let b_list = || mini_box(p, p.muted, p.border_strong, "List");
    let b_vid = || mini_box(p, p.accent_soft, p.accent, "Video");
    let b_wave = || mini_box(p, p.warning_soft, p.warning, "Wave");
    let b_edit = || mini_box(p, p.success_soft, p.success, "Edit");

    let inner = match lay {
        StudioLayout::SideBySide => row()
            .w_full()
            .h_full()
            .gap(3.0)
            .child(
                col()
                    .grow(2.2)
                    .h_full()
                    .gap(3.0)
                    .child(
                        row()
                            .w_full()
                            .grow(2.0)
                            .gap(3.0)
                            .child(b_list().grow(1.3).h_full())
                            .child(b_vid().grow(1.0).h_full()),
                    )
                    .child(b_wave().w_full().grow(0.9)),
            )
            .child(b_edit().grow(0.95).h_full()),
        StudioLayout::ClassicSe => col()
            .w_full()
            .h_full()
            .gap(3.0)
            .child(
                row()
                    .w_full()
                    .grow(1.7)
                    .gap(3.0)
                    .child(b_list().grow(1.3).h_full())
                    .child(b_vid().grow(1.0).h_full()),
            )
            .child(b_edit().w_full().grow(0.9))
            .child(b_wave().w_full().grow(0.9)),
        StudioLayout::VideoRight => row()
            .w_full()
            .h_full()
            .gap(3.0)
            .child(
                col()
                    .grow(1.3)
                    .h_full()
                    .gap(3.0)
                    .child(b_list().w_full().grow(1.6))
                    .child(b_edit().w_full().grow(1.0)),
            )
            .child(
                col()
                    .grow(1.0)
                    .h_full()
                    .gap(3.0)
                    .child(b_vid().w_full().grow(1.5))
                    .child(b_wave().w_full().grow(1.0)),
            ),
        StudioLayout::VideoLeft => row()
            .w_full()
            .h_full()
            .gap(3.0)
            .child(
                col()
                    .grow(1.0)
                    .h_full()
                    .gap(3.0)
                    .child(b_vid().w_full().grow(1.5))
                    .child(b_wave().w_full().grow(1.0)),
            )
            .child(
                col()
                    .grow(1.3)
                    .h_full()
                    .gap(3.0)
                    .child(b_list().w_full().grow(1.6))
                    .child(b_edit().w_full().grow(1.0)),
            ),
        StudioLayout::Stacked => row()
            .w_full()
            .h_full()
            .gap(3.0)
            .child(
                col()
                    .grow(2.1)
                    .h_full()
                    .gap(3.0)
                    .child(b_vid().w_full().grow(1.2))
                    .child(b_list().w_full().grow(1.2))
                    .child(b_wave().w_full().grow(0.8)),
            )
            .child(b_edit().grow(1.0).h_full()),
        StudioLayout::TopVideoInspector => col()
            .w_full()
            .h_full()
            .gap(3.0)
            .child(
                row()
                    .w_full()
                    .grow(1.4)
                    .gap(3.0)
                    .child(b_vid().grow(1.2).h_full())
                    .child(b_edit().grow(1.0).h_full()),
            )
            .child(b_wave().w_full().grow(0.8))
            .child(b_list().w_full().grow(1.3)),
        StudioLayout::FullListTop => col()
            .w_full()
            .h_full()
            .gap(3.0)
            .child(b_list().w_full().grow(1.4))
            .child(
                row()
                    .w_full()
                    .grow(1.3)
                    .gap(3.0)
                    .child(b_vid().grow(1.2).h_full())
                    .child(b_edit().grow(1.0).h_full()),
            )
            .child(b_wave().w_full().grow(0.8)),
        StudioLayout::WaveformMaster => col()
            .w_full()
            .h_full()
            .gap(3.0)
            .child(
                row()
                    .w_full()
                    .grow(1.5)
                    .gap(3.0)
                    .child(b_vid().grow(1.0).h_full())
                    .child(b_list().grow(1.3).h_full())
                    .child(b_edit().grow(1.0).h_full()),
            )
            .child(b_wave().w_full().grow(1.4)),
        StudioLayout::CleanEditor => row()
            .w_full()
            .h_full()
            .gap(3.0)
            .child(b_list().grow(1.7).h_full())
            .child(b_edit().grow(1.0).h_full()),
    };

    el().w_full()
        .h(p.sz(68.0))
        .padding(4.0)
        .radius(p.r_sm)
        .fill(p.bg)
        .border(1.0, p.border)
        .child(inner)
}
