use super::controls::{kv_line, visual_number_control};
use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::State;
use rune::{El, col, el, row, text, text_input};
use vellum_core::edit::{
    LOGO_BACKING_CHARCOAL, LOGO_BACKING_CRIMSON, LogoPlacementMode, LogoPosition, LogoSizeMode,
};

// ─── Style Sub-Tab 1: Pixel-Exact & Flexible Logo / Watermark Studio ─────────

pub(crate) fn style_logo_tab(s: &State, p: &Palette) -> El {
    let (vw, vh) = s.video_size;
    let (rx, ry, rw, rh) = s.settings.logo.resolve_rect(vw, vh, s.logo_aspect);
    let logo_name = if s.settings.logo.logo_path.trim().is_empty() {
        "No logo image chosen".to_string()
    } else {
        std::path::Path::new(s.settings.logo.logo_path.trim())
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("logo.png")
            .to_string()
    };

    // Coordinate mode tabs: Anchor | Pixels | Percent
    let mut mode_row = row().w_full().gap(3.0);
    for &m in LogoPlacementMode::ALL {
        let active = s.settings.logo.placement_mode == m;
        mode_row = mode_row.child(
            ui::button_sm(
                p,
                format!("lg-mode-{}", m.label()),
                m.label(),
                if active {
                    BtnVariant::Primary
                } else {
                    BtnVariant::Outline
                },
            )
            .grow(1.0)
            .on_press(move |s: &mut State| {
                // Keep visual position continuous when switching modes!
                let (cvw, cvh) = s.video_size;
                let (cx, cy, cw, ch) = s.settings.logo.resolve_rect(cvw, cvh, s.logo_aspect);
                s.settings.logo.x_px = cx;
                s.settings.logo.y_px = cy;
                s.settings.logo.x_pct =
                    (cx as f32 / (cvw as i32 - cw as i32).max(1) as f32 * 100.0).clamp(0.0, 100.0);
                s.settings.logo.y_pct =
                    (cy as f32 / (cvh as i32 - ch as i32).max(1) as f32 * 100.0).clamp(0.0, 100.0);
                s.settings.logo.placement_mode = m;
                s.sync_logo_inputs_from_settings();
                s.settings_dirty = true;
            }),
        );
    }

    // 3x3 9-Point Anchor Grid
    let mut anchor_grid = col().w_full().gap(3.0);
    for chunk in LogoPosition::GRID.chunks(3) {
        let mut r = row().w_full().gap(3.0);
        for &pos in chunk {
            let active = s.settings.logo.placement_mode == LogoPlacementMode::Anchor
                && s.settings.logo.position == pos;
            r = r.child(
                ui::button_sm(
                    p,
                    format!("lg-pos-{}", pos.short_label()),
                    pos.short_label(),
                    if active {
                        BtnVariant::AccentSoft
                    } else {
                        BtnVariant::Outline
                    },
                )
                .grow(1.0)
                .on_press(move |s: &mut State| {
                    s.settings.logo.placement_mode = LogoPlacementMode::Anchor;
                    s.settings.logo.position = pos;
                    s.settings.logo.offset_x_px = 0;
                    s.settings.logo.offset_y_px = 0;
                    s.settings_dirty = true;
                }),
            );
        }
        anchor_grid = anchor_grid.child(r);
    }

    let lg_def = vellum_core::edit::LogoOverlayConfig::default();
    let placement_controls = match s.settings.logo.placement_mode {
        LogoPlacementMode::Anchor => col()
            .w_full()
            .gap(5.0)
            .child(anchor_grid)
            .child(ui::inspector_row(
                p,
                "lg-mgn",
                "Edge Margin",
                "",
                visual_number_control(
                    s,
                    p,
                    "lg-mgn-st",
                    ("Edge margin", "px"),
                    s.settings.logo.margin_px as f64,
                    lg_def.margin_px as f64,
                    0.0..=400.0,
                    2.0,
                    |s, value| {
                        s.settings.logo.margin_px = value as _;
                        s.settings_dirty = true;
                    },
                ),
            ))
            .child(ui::inspector_row(
                p,
                "lg-offx",
                "Offset X",
                "",
                visual_number_control(
                    s,
                    p,
                    "lg-ox",
                    ("Horizontal offset", "px"),
                    s.settings.logo.offset_x_px as f64,
                    lg_def.offset_x_px as f64,
                    -1920.0..=1920.0,
                    2.0,
                    |s, value| {
                        s.settings.logo.offset_x_px = value as _;
                        s.settings_dirty = true;
                    },
                ),
            ))
            .child(ui::inspector_row(
                p,
                "lg-offy",
                "Offset Y",
                "",
                visual_number_control(
                    s,
                    p,
                    "lg-oy",
                    ("Vertical offset", "px"),
                    s.settings.logo.offset_y_px as f64,
                    lg_def.offset_y_px as f64,
                    -1080.0..=1080.0,
                    2.0,
                    |s, value| {
                        s.settings.logo.offset_y_px = value as _;
                        s.settings_dirty = true;
                    },
                ),
            )),
        LogoPlacementMode::Pixels => col()
            .w_full()
            .gap(5.0)
            .child(
                row()
                    .w_full()
                    .gap(4.0)
                    .center_y()
                    .child(text("X (px)").font(p.font_micro()).color(p.fg_muted))
                    .child(
                        text_input(&s.logo_x_input, p.font_mono_sm())
                            .key("lg-x-in")
                            .label("Logo X pixels")
                            .placeholder("X", p.fg_muted)
                            .color(p.fg)
                            .grow(1.0)
                            .h(p.sz(26.0))
                            .px(6.0)
                            .py(4.0)
                            .radius(p.r_sm)
                            .fill(p.input_bg)
                            .border(1.0, p.border)
                            .focus_border(p.ring)
                            .on_edit(|s: &mut State| &mut s.logo_x_input),
                    )
                    .child(text("Y (px)").font(p.font_micro()).color(p.fg_muted))
                    .child(
                        text_input(&s.logo_y_input, p.font_mono_sm())
                            .key("lg-y-in")
                            .label("Logo Y pixels")
                            .placeholder("Y", p.fg_muted)
                            .color(p.fg)
                            .grow(1.0)
                            .h(p.sz(26.0))
                            .px(6.0)
                            .py(4.0)
                            .radius(p.r_sm)
                            .fill(p.input_bg)
                            .border(1.0, p.border)
                            .focus_border(p.ring)
                            .on_edit(|s: &mut State| &mut s.logo_y_input),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .gap(3.0)
                    .child(
                        ui::button_sm(p, "lg-nx-m10", "←10", BtnVariant::Outline)
                            .grow(1.0)
                            .on_press(|s: &mut State| s.nudge_logo_xy(-10, 0)),
                    )
                    .child(
                        ui::button_sm(p, "lg-nx-m1", "←1", BtnVariant::Outline)
                            .grow(1.0)
                            .on_press(|s: &mut State| s.nudge_logo_xy(-1, 0)),
                    )
                    .child(
                        ui::button_sm(p, "lg-nx-p1", "1→", BtnVariant::Outline)
                            .grow(1.0)
                            .on_press(|s: &mut State| s.nudge_logo_xy(1, 0)),
                    )
                    .child(
                        ui::button_sm(p, "lg-nx-p10", "10→", BtnVariant::Outline)
                            .grow(1.0)
                            .on_press(|s: &mut State| s.nudge_logo_xy(10, 0)),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .gap(3.0)
                    .child(
                        ui::button_sm(p, "lg-ny-m10", "↑10", BtnVariant::Outline)
                            .grow(1.0)
                            .on_press(|s: &mut State| s.nudge_logo_xy(0, -10)),
                    )
                    .child(
                        ui::button_sm(p, "lg-ny-m1", "↑1", BtnVariant::Outline)
                            .grow(1.0)
                            .on_press(|s: &mut State| s.nudge_logo_xy(0, -1)),
                    )
                    .child(
                        ui::button_sm(p, "lg-ny-p1", "1↓", BtnVariant::Outline)
                            .grow(1.0)
                            .on_press(|s: &mut State| s.nudge_logo_xy(0, 1)),
                    )
                    .child(
                        ui::button_sm(p, "lg-ny-p10", "10↓", BtnVariant::Outline)
                            .grow(1.0)
                            .on_press(|s: &mut State| s.nudge_logo_xy(0, 10)),
                    ),
            ),
        LogoPlacementMode::Percent => col()
            .w_full()
            .gap(5.0)
            .child(ui::inspector_row(
                p,
                "lg-xpct",
                "Horizontal X %",
                "",
                visual_number_control(
                    s,
                    p,
                    "lg-xp",
                    ("Horizontal position", "%"),
                    s.settings.logo.x_pct as f64,
                    lg_def.x_pct as f64,
                    0.0..=100.0,
                    1.0,
                    |s, value| {
                        s.settings.logo.x_pct = value as _;
                        s.settings_dirty = true;
                    },
                ),
            ))
            .child(ui::inspector_row(
                p,
                "lg-ypct",
                "Vertical Y %",
                "",
                visual_number_control(
                    s,
                    p,
                    "lg-yp",
                    ("Vertical position", "%"),
                    s.settings.logo.y_pct as f64,
                    lg_def.y_pct as f64,
                    0.0..=100.0,
                    1.0,
                    |s, value| {
                        s.settings.logo.y_pct = value as _;
                        s.settings_dirty = true;
                    },
                ),
            )),
    };

    let size_controls = match s.settings.logo.size_mode {
        LogoSizeMode::PercentWidth => ui::inspector_row(
            p,
            "lg-sc-pct",
            "Width (% of Video)",
            "",
            visual_number_control(
                s,
                p,
                "lg-scp",
                ("Logo width", "%"),
                s.settings.logo.scale_pct as f64,
                lg_def.scale_pct as f64,
                2.0..=80.0,
                1.0,
                |s, value| {
                    s.settings.logo.scale_pct = value as _;
                    s.settings_dirty = true;
                },
            ),
        ),
        LogoSizeMode::ExactPixels => col()
            .w_full()
            .gap(4.0)
            .child(
                row()
                    .w_full()
                    .gap(4.0)
                    .center_y()
                    .child(text("W").font(p.font_micro()).color(p.fg_muted))
                    .child(
                        text_input(&s.logo_w_input, p.font_mono_sm())
                            .key("lg-w-in")
                            .label("Logo width px")
                            .placeholder("192", p.fg_muted)
                            .color(p.fg)
                            .grow(1.0)
                            .h(p.sz(26.0))
                            .px(6.0)
                            .py(4.0)
                            .radius(p.r_sm)
                            .fill(p.input_bg)
                            .border(1.0, p.border)
                            .focus_border(p.ring)
                            .on_edit(|s: &mut State| &mut s.logo_w_input),
                    )
                    .child(text("H").font(p.font_micro()).color(p.fg_muted))
                    .child(
                        text_input(&s.logo_h_input, p.font_mono_sm())
                            .key("lg-h-in")
                            .label("Logo height px")
                            .placeholder("192", p.fg_muted)
                            .color(p.fg)
                            .grow(1.0)
                            .h(p.sz(26.0))
                            .px(6.0)
                            .py(4.0)
                            .radius(p.r_sm)
                            .fill(p.input_bg)
                            .border(1.0, p.border)
                            .focus_border(p.ring)
                            .on_edit(|s: &mut State| &mut s.logo_h_input),
                    ),
            )
            .child(ui::inspector_row(
                p,
                "lg-lock-asp",
                "Lock Aspect Ratio",
                "",
                ui::switch_pill(p, "lg-sw-asp", s.settings.logo.lock_aspect).on_press(
                    |s: &mut State| {
                        s.settings.logo.lock_aspect = !s.settings.logo.lock_aspect;
                        s.settings_dirty = true;
                    },
                ),
            )),
    };

    col()
        .w_full()
        .gap(6.0)
        .child(ui::inspector_header(
            p,
            "LOGO / WATERMARK STUDIO",
            Some(
                ui::switch_pill(p, "lg-sw-en", s.settings.logo.enabled).on_press(
                    |s: &mut State| {
                        s.settings.logo.enabled = !s.settings.logo.enabled;
                        s.settings_dirty = true;
                    },
                ),
            ),
        ))
        .child(
            row()
                .w_full()
                .gap(4.0)
                .child(
                    ui::button_sm(p, "lg-pick", "Choose Logo", BtnVariant::Outline)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.start_logo_picker()),
                )
                .child(
                    ui::button_sm(p, "lg-clr", "Clear", BtnVariant::Ghost)
                        .on_press(|s: &mut State| s.clear_logo()),
                ),
        )
        .child(
            text(format!("{logo_name} · Drag directly on video!"))
                .font(p.font_micro())
                .color(if s.logo_pixels.is_some() {
                    p.accent
                } else {
                    p.fg_muted
                }),
        )
        .child(kv_line(
            p,
            "Output Canvas",
            &format!("{rx},{ry}px · {rw}×{rh} on {vw}×{vh}"),
        ))
        .child(el().py(2.0).child(ui::separator(p)))
        .child(ui::inspector_header(p, "POSITION MODE", None))
        .child(mode_row)
        .child(placement_controls)
        .child(el().py(2.0).child(ui::separator(p)))
        .child(ui::inspector_header(
            p,
            "SIZE & DIMENSIONS",
            Some(
                row()
                    .gap(3.0)
                    .child(
                        ui::button_sm(
                            p,
                            "lg-sz-pct",
                            "% Width",
                            if s.settings.logo.size_mode == LogoSizeMode::PercentWidth {
                                BtnVariant::AccentSoft
                            } else {
                                BtnVariant::Outline
                            },
                        )
                        .on_press(|s: &mut State| {
                            s.settings.logo.size_mode = LogoSizeMode::PercentWidth;
                            s.settings_dirty = true;
                        }),
                    )
                    .child(
                        ui::button_sm(
                            p,
                            "lg-sz-px",
                            "Exact px",
                            if s.settings.logo.size_mode == LogoSizeMode::ExactPixels {
                                BtnVariant::AccentSoft
                            } else {
                                BtnVariant::Outline
                            },
                        )
                        .on_press(|s: &mut State| {
                            let (cvw, cvh) = s.video_size;
                            let (_, _, cw, ch) =
                                s.settings.logo.resolve_rect(cvw, cvh, s.logo_aspect);
                            s.settings.logo.width_px = cw;
                            s.settings.logo.height_px = ch;
                            s.settings.logo.size_mode = LogoSizeMode::ExactPixels;
                            s.sync_logo_inputs_from_settings();
                            s.settings_dirty = true;
                        }),
                    ),
            ),
        ))
        .child(size_controls)
        .child(el().py(2.0).child(ui::separator(p)))
        .child(ui::inspector_header(
            p,
            "OPAQUE BACKING PLATE",
            Some(
                ui::switch_pill(p, "lg-sw-backing", s.settings.logo.backing_enabled).on_press(
                    |s: &mut State| {
                        s.settings.logo.backing_enabled = !s.settings.logo.backing_enabled;
                        s.settings_dirty = true;
                    },
                ),
            ),
        ))
        .child(ui::inspector_row(
            p,
            "lg-backing-color",
            "Plate Color",
            "Solid plate fills the logo box to cover an existing watermark",
            row()
                .gap(4.0)
                .child(
                    ui::button_sm(
                        p,
                        "lg-backing-charcoal",
                        "Charcoal",
                        if s.settings.logo.backing_enabled
                            && s.settings
                                .logo
                                .backing_color_hex
                                .trim()
                                .eq_ignore_ascii_case(LOGO_BACKING_CHARCOAL)
                        {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Outline
                        },
                    )
                    .on_press(|s: &mut State| {
                        s.settings.logo.backing_color_hex = LOGO_BACKING_CHARCOAL.to_string();
                        s.settings.logo.backing_enabled = true;
                        s.settings_dirty = true;
                    }),
                )
                .child(
                    ui::button_sm(
                        p,
                        "lg-backing-crimson",
                        "Crimson",
                        if s.settings.logo.backing_enabled
                            && s.settings
                                .logo
                                .backing_color_hex
                                .trim()
                                .eq_ignore_ascii_case(LOGO_BACKING_CRIMSON)
                        {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Outline
                        },
                    )
                    .on_press(|s: &mut State| {
                        s.settings.logo.backing_color_hex = LOGO_BACKING_CRIMSON.to_string();
                        s.settings.logo.backing_enabled = true;
                        s.settings_dirty = true;
                    }),
                ),
        ))
        .child(
            text("Plate stays opaque while the logo keeps its opacity; both fade together.")
                .font(p.font_micro())
                .color(p.fg_muted),
        )
        .child(el().py(2.0).child(ui::separator(p)))
        .child(ui::inspector_header(p, "OPACITY, ROTATION & TIMING", None))
        .child(ui::inspector_row(
            p,
            "lg-op",
            "Opacity",
            "",
            visual_number_control(
                s,
                p,
                "lg-op-st",
                ("Logo opacity", "%"),
                s.settings.logo.opacity_pct as f64,
                lg_def.opacity_pct as f64,
                10.0..=100.0,
                1.0,
                |s, value| {
                    s.settings.logo.opacity_pct = value as _;
                    s.settings_dirty = true;
                },
            ),
        ))
        .child(ui::inspector_row(
            p,
            "lg-rot",
            "Rotation (°)",
            "Live preview & MP4 burn",
            visual_number_control(
                s,
                p,
                "lg-rot-st",
                ("Logo rotation", "°"),
                s.settings.logo.rotation_deg as f64,
                lg_def.rotation_deg as f64,
                -180.0..=180.0,
                1.0,
                |s, value| {
                    s.settings.logo.rotation_deg = value as _;
                    s.settings_dirty = true;
                },
            ),
        ))
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(3.0)
                        .child(text("Start (s)").font(p.font_micro()).color(p.fg_muted))
                        .child(
                            text_input(&s.logo_start_input, p.font_mono_sm())
                                .key("lg-st-s")
                                .label("Logo start sec")
                                .placeholder("0.0", p.fg_muted)
                                .color(p.fg)
                                .w_full()
                                .h(p.sz(28.0))
                                .px(7.0)
                                .py(4.0)
                                .radius(p.r_sm)
                                .fill(p.input_bg)
                                .border(1.0, p.border)
                                .focus_border(p.ring)
                                .on_edit(|s: &mut State| &mut s.logo_start_input),
                        ),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(3.0)
                        .child(text("End (s)").font(p.font_micro()).color(p.fg_muted))
                        .child(
                            text_input(&s.logo_end_input, p.font_mono_sm())
                                .key("lg-en-s")
                                .label("Logo end sec")
                                .placeholder("End", p.fg_muted)
                                .color(p.fg)
                                .w_full()
                                .h(p.sz(28.0))
                                .px(7.0)
                                .py(4.0)
                                .radius(p.r_sm)
                                .fill(p.input_bg)
                                .border(1.0, p.border)
                                .focus_border(p.ring)
                                .on_edit(|s: &mut State| &mut s.logo_end_input),
                        ),
                ),
        )
        .child(ui::inspector_row(
            p,
            "lg-fade-in",
            "Fade-In (ms)",
            "Smooth alpha ramp",
            visual_number_control(
                s,
                p,
                "lg-fi-st",
                ("Fade-in", "ms"),
                s.settings.logo.fade_in_ms as f64,
                lg_def.fade_in_ms as f64,
                0.0..=5000.0,
                100.0,
                |s, v| {
                    s.settings.logo.fade_in_ms = v as u32;
                    s.settings_dirty = true;
                },
            ),
        ))
        .child(ui::inspector_row(
            p,
            "lg-fade-out",
            "Fade-Out (ms)",
            "Smooth exit ramp",
            visual_number_control(
                s,
                p,
                "lg-fo-st",
                ("Fade-out", "ms"),
                s.settings.logo.fade_out_ms as f64,
                lg_def.fade_out_ms as f64,
                0.0..=5000.0,
                100.0,
                |s, v| {
                    s.settings.logo.fade_out_ms = v as u32;
                    s.settings_dirty = true;
                },
            ),
        ))
        .child(el().py(2.0).child(ui::separator(p)))
        .child(ui::inspector_header(
            p,
            "EXTRA WATERMARKS & SAVED PRESETS",
            Some(
                ui::button_sm(p, "lg-add-extra", "+ Layer", BtnVariant::Outline)
                    .help("Add a secondary watermark layer (e.g. social handle or channel banner)")
                    .on_press(|s: &mut State| s.add_extra_logo_slot()),
            ),
        ))
        .child({
            let mut extra_col = col().w_full().gap(5.0);
            for (ei, ex) in s.settings.extra_logos.iter().enumerate() {
                let nm = std::path::Path::new(ex.logo_path.trim())
                    .file_name()
                    .and_then(|n| n.to_str())
                    .filter(|s| !s.is_empty())
                    .unwrap_or("No image");
                extra_col = extra_col.child(
                    col()
                        .key(format!("lg-ex-row-{ei}"))
                        .w_full()
                        .padding(6.0)
                        .gap(4.0)
                        .radius(p.r_sm)
                        .fill(p.bg)
                        .border(1.0, if ex.enabled { p.border } else { p.muted })
                        .child(
                            row()
                                .w_full()
                                .gap(4.0)
                                .center_y()
                                .child(ui::badge(
                                    p,
                                    format!("L{}", ei + 2),
                                    if ex.enabled {
                                        BadgeVariant::Accent
                                    } else {
                                        BadgeVariant::Secondary
                                    },
                                ))
                                .child(
                                    text(format!("{nm} · {}%", ex.scale_pct))
                                        .font(p.font_micro())
                                        .color(if ex.enabled {
                                            p.fg_secondary
                                        } else {
                                            p.fg_muted
                                        })
                                        .grow(1.0)
                                        .min_w(0.0),
                                )
                                .child(
                                    ui::button_sm(
                                        p,
                                        format!("lg-ex-en-{ei}"),
                                        if ex.enabled { "ON" } else { "OFF" },
                                        if ex.enabled {
                                            BtnVariant::AccentSoft
                                        } else {
                                            BtnVariant::Outline
                                        },
                                    )
                                    .px(5.0)
                                    .on_press(move |s: &mut State| s.toggle_extra_logo_enabled(ei)),
                                )
                                .child(
                                    ui::button_sm(
                                        p,
                                        format!("lg-ex-rm-{ei}"),
                                        "×",
                                        BtnVariant::Ghost,
                                    )
                                    .px(4.0)
                                    .on_press(move |s: &mut State| s.remove_extra_logo_slot(ei)),
                                ),
                        )
                        .child(
                            row()
                                .w_full()
                                .gap(4.0)
                                .center_y()
                                .child(
                                    ui::button_sm(
                                        p,
                                        format!("lg-ex-img-{ei}"),
                                        "Img",
                                        BtnVariant::Outline,
                                    )
                                    .px(6.0)
                                    .help("Choose PNG/WebP/SVG image for this watermark layer")
                                    .on_press(move |s: &mut State| s.pick_extra_logo_image(ei)),
                                )
                                .child(
                                    ui::button_sm(
                                        p,
                                        format!("lg-ex-pos-{ei}"),
                                        format!("Pos: {}", ex.position.short_label()),
                                        BtnVariant::Outline,
                                    )
                                    .grow(1.0)
                                    .help("Cycle corner anchor position")
                                    .on_press(move |s: &mut State| s.cycle_extra_logo_position(ei)),
                                )
                                .child(
                                    ui::button_sm(
                                        p,
                                        format!("lg-ex-sm-{ei}"),
                                        "−",
                                        BtnVariant::Outline,
                                    )
                                    .px(6.0)
                                    .help("Decrease layer size")
                                    .on_press(
                                        move |s: &mut State| s.adjust_extra_logo_scale(ei, -2),
                                    ),
                                )
                                .child(
                                    ui::button_sm(
                                        p,
                                        format!("lg-ex-sp-{ei}"),
                                        "+",
                                        BtnVariant::Outline,
                                    )
                                    .px(6.0)
                                    .help("Increase layer size")
                                    .on_press(
                                        move |s: &mut State| s.adjust_extra_logo_scale(ei, 2),
                                    ),
                                ),
                        ),
                );
            }
            extra_col
        })
        .child(
            row()
                .w_full()
                .gap(4.0)
                .child(
                    text_input(&s.logo_preset_name_input, p.font_small())
                        .key("lg-pre-name")
                        .label("Logo preset name")
                        .placeholder("Channel preset name...", p.fg_muted)
                        .color(p.fg)
                        .grow(1.0)
                        .h(p.sz(26.0))
                        .px(6.0)
                        .py(4.0)
                        .radius(p.r_sm)
                        .fill(p.input_bg)
                        .border(1.0, p.border)
                        .focus_border(p.ring)
                        .on_edit(|s: &mut State| &mut s.logo_preset_name_input),
                )
                .child(
                    ui::button_sm(p, "lg-pre-save", "Save Preset", BtnVariant::Outline)
                        .on_press(|s: &mut State| s.save_named_logo_preset()),
                ),
        )
        .child({
            let mut pre_col = col().w_full().gap(3.0);
            for (pi, pre) in s.settings.saved_logo_presets.iter().enumerate() {
                pre_col = pre_col.child(
                    row()
                        .w_full()
                        .gap(4.0)
                        .center_y()
                        .child(
                            ui::button_sm(
                                p,
                                format!("lg-pre-ap-{pi}"),
                                pre.name.clone(),
                                BtnVariant::Outline,
                            )
                            .grow(1.0)
                            .on_press(move |s: &mut State| s.apply_named_logo_preset(pi)),
                        )
                        .child(
                            ui::button_sm(p, format!("lg-pre-dl-{pi}"), "×", BtnVariant::Ghost)
                                .on_press(move |s: &mut State| s.delete_named_logo_preset(pi)),
                        ),
                );
            }
            pre_col
        })
}
