use super::stage::wysiwyg_stage_sized;
use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::{NavPage, OverlayStudioTab, State};
use crate::ui::video_scrubber_bar;
use crate::ui_tools::{style_logo_tab, visual_number_control, visual_optional_number_control};
use cinesub_core::edit::{BlurEffectStyle, MaskShape, MosaicQuality, MosaicShape};
use cinesub_core::subtitle::format_short_ts;
use rune::{Cursor, El, ScrollSpec, col, el, row, spacer, text, text_input};

// ─── Page B: Full-Screen Visual Logo, Watermark & Blur / Glass Mask Studio ───

fn style_blur_masks_tab(s: &State, p: &Palette) -> El {
    let masks = &s.settings.blur_masks;
    let active_cnt = masks.iter().filter(|m| m.enabled).count();

    let mut out = col()
        .key("style-blur-masks-tab")
        .w_full()
        .gap(10.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(ui::section_label(p, "ADD MOSAIC / MASK ZONE"))
                .child(ui::badge(
                    p,
                    format!("{active_cnt} active"),
                    if active_cnt > 0 {
                        BadgeVariant::Accent
                    } else {
                        BadgeVariant::Secondary
                    },
                )),
        )
        .child(
            row()
                .w_full()
                .gap(5.0)
                .child(
                    ui::button_sm_kbd(p, "bm-add-tr", "+ Mosaic TR", "1", BtnVariant::Primary)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.add_blur_mask_preset("mosaic_tr")),
                )
                .child(
                    ui::button_sm_kbd(p, "bm-add-tl", "+ Mosaic TL", "2", BtnVariant::Outline)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.add_blur_mask_preset("mosaic_tl")),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(5.0)
                .child(
                    ui::button_sm_kbd(p, "bm-add-sub", "+ Hardsub", "3", BtnVariant::Outline)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.add_blur_mask_preset("hardsub_bottom")),
                )
                .child(
                    ui::button_sm_kbd(p, "bm-add-mos", "+ Glass", "4", BtnVariant::Outline)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.add_blur_mask_preset("glass")),
                ),
        );

    if masks.is_empty() {
        return out.child(
            ui::card_padded(p, "bm-empty", 14.0)
                .w_full()
                .gap(6.0)
                .child(
                    text("No mosaic or mask zones on this video yet")
                        .font(p.font_label())
                        .color(p.fg),
                )
                .child(
                    text("Add a crisp Pixel Mosaic zone above to cover a channel logo (e.g. TRT 1, ATV), sponsor badge, or hardcoded subtitles with square mosaic tiles. Drag on the video frame — FFmpeg burns exact pixel blocks.")
                        .font(p.font_small())
                        .color(p.fg_muted)
                        .wrap(),
                ),
        );
    }

    // Layer List
    let mut layer_list = col().w_full().gap(4.0);
    for m in masks {
        let mid = m.id;
        let is_sel = s.selected_blur_mask_id == Some(mid);
        let enabled = m.enabled;
        layer_list = layer_list.child(
            row()
                .key(format!("bm-item-{mid}"))
                .w_full()
                .px(8.0)
                .py(6.0)
                .gap(6.0)
                .center_y()
                .radius(p.r_sm)
                .fill(if is_sel { p.accent_soft } else { p.input_bg })
                .border(1.0, if is_sel { p.accent } else { p.border })
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut State| s.select_blur_mask(mid))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(
                            text(&m.label)
                                .font(p.font_small())
                                .color(if enabled { p.fg } else { p.fg_muted }),
                        )
                        .child(
                            text(if m.style == BlurEffectStyle::Pixelate {
                                format!(
                                    "{} ({}) · {}×{} @ {},{}",
                                    m.mosaic_quality.label(),
                                    m.mosaic_shape.label(),
                                    m.width_px,
                                    m.height_px,
                                    m.x_px,
                                    m.y_px
                                )
                            } else {
                                format!(
                                    "{} · {}×{} @ {},{}",
                                    m.style.label(),
                                    m.width_px,
                                    m.height_px,
                                    m.x_px,
                                    m.y_px
                                )
                            })
                            .font(p.font_micro())
                            .color(p.fg_muted),
                        ),
                )
                .child(
                    ui::switch_pill(p, format!("bm-sw-{mid}"), enabled).on_press(
                        move |s: &mut State| {
                            if let Some(x) = s.settings.blur_masks.iter_mut().find(|x| x.id == mid) {
                                x.enabled = !x.enabled;
                                s.settings_dirty = true;
                            }
                            s.save_active_video_project();
                        },
                    ),
                ),
        );
    }

    out = out
        .child(ui::separator(p))
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(ui::section_label(p, "MASK LAYERS"))
                .child(
                    row()
                        .gap(4.0)
                        .child(
                            ui::button_sm_kbd(p, "bm-dup", "Dup", "D", BtnVariant::Outline)
                                .px(7.0)
                                .on_press(|s: &mut State| s.duplicate_selected_blur_mask()),
                        )
                        .child(
                            ui::button_sm_kbd(p, "bm-del", "Delete", "Del", BtnVariant::Destructive)
                                .px(7.0)
                                .on_press(|s: &mut State| s.delete_selected_blur_mask()),
                        ),
                ),
        )
        .child(layer_list);

    let Some(sel) = s.selected_blur_mask().cloned() else {
        return out;
    };
    let sel_id = sel.id;

    // Style 4-Way Picker
    let mut style_grid = col().w_full().gap(4.0);
    for chunk in BlurEffectStyle::ALL.chunks(2) {
        let mut r = row().w_full().gap(5.0);
        for &st in chunk {
            let active = sel.style == st;
            r = r.child(
                ui::button_sm(
                    p,
                    format!("bm-st-{}", st.short_label()),
                    st.label(),
                    if active { BtnVariant::Primary } else { BtnVariant::Outline },
                )
                .grow(1.0)
                .on_press(move |s: &mut State| {
                    if let Some(m) = s.settings.blur_masks.iter_mut().find(|m| m.id == sel_id) {
                        m.style = st;
                        if st == BlurEffectStyle::FrostedGlass && m.tint_opacity_pct == 0 {
                            m.tint_opacity_pct = 18;
                        } else if st == BlurEffectStyle::SolidCover && m.tint_opacity_pct < 60 {
                            m.tint_opacity_pct = 85;
                        }
                        s.settings_dirty = true;
                    }
                    s.save_active_video_project();
                }),
            );
        }
        style_grid = style_grid.child(r);
    }

    // Frosted Glass Tint Swatches
    let swatches: &[(&str, &str, (u8, u8, u8))] = &[
        ("Ice", "#FFFFFF", (255, 255, 255)),
        ("Mist", "#E2E8F0", (226, 232, 240)),
        ("Smoke", "#0A0D14", (10, 13, 20)),
        ("Slate", "#1E293B", (30, 41, 59)),
        ("Warm", "#FEF3C7", (254, 243, 199)),
    ];
    let mut swatch_row = row().w_full().gap(5.0).center_y();
    for &(name, hex, (r, g, b)) in swatches {
        let active = sel.tint_hex.eq_ignore_ascii_case(hex);
        swatch_row = swatch_row.child(
            row()
                .key(format!("bm-sw-{name}"))
                .px(6.0)
                .py(4.0)
                .gap(4.0)
                .center_y()
                .radius(p.r_sm)
                .fill(if active { p.accent_soft } else { p.input_bg })
                .border(1.0, if active { p.accent } else { p.border })
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut State| {
                    if let Some(m) = s.settings.blur_masks.iter_mut().find(|m| m.id == sel_id) {
                        m.tint_hex = hex.to_string();
                        s.settings_dirty = true;
                    }
                    s.sync_blur_inputs_from_selected();
                    s.save_active_video_project();
                })
                .child(
                    el().w(10.0)
                        .h(10.0)
                        .radius(2.0)
                        .fill(ui::rgb(r, g, b))
                        .border(1.0, p.border_strong),
                )
                .child(text(name).font(p.font_micro()).color(p.fg)),
        );
    }

    out = out
        .child(ui::separator(p))
        .child(ui::section_label(p, "FILTER TYPE"))
        .child(style_grid);

    if sel.style == BlurEffectStyle::Pixelate {
        // 12-Way Adobe Premiere / After Effects / DaVinci Resolve Mosaic Style Grid (3×4)
        let mut q_grid = col().w_full().gap(4.0);
        for chunk in MosaicQuality::ALL.chunks(3) {
            let mut r = row().w_full().gap(4.0);
            for &mq in chunk {
                let active = sel.mosaic_quality == mq;
                r = r.child(
                    ui::button_sm(
                        p,
                        format!("bm-mq-{}", mq.label()),
                        mq.label(),
                        if active { BtnVariant::AccentSoft } else { BtnVariant::Outline },
                    )
                    .grow(1.0)
                    .px(5.0)
                    .on_press(move |s: &mut State| {
                        if let Some(m) = s.settings.blur_masks.iter_mut().find(|m| m.id == sel_id) {
                            m.mosaic_quality = mq;
                            if mq == MosaicQuality::SoftBlend {
                                m.sharp_colors = false;
                            } else if mq == MosaicQuality::Crystal {
                                m.sharp_colors = true;
                            }
                            s.settings_dirty = true;
                        }
                        s.save_active_video_project();
                    }),
                );
            }
            q_grid = q_grid.child(r);
        }

        // 3-Way Pixel Shape Selector
        let mut shape_row = row().w_full().gap(4.0);
        for &sh in MosaicShape::ALL {
            let active = sel.mosaic_shape == sh;
            shape_row = shape_row.child(
                ui::button_sm(
                    p,
                    format!("bm-ms-{}", sh.label()),
                    sh.label(),
                    if active { BtnVariant::Primary } else { BtnVariant::Outline },
                )
                .grow(1.0)
                .px(6.0)
                .on_press(move |s: &mut State| {
                    if let Some(m) = s.settings.blur_masks.iter_mut().find(|m| m.id == sel_id) {
                        m.mosaic_shape = sh;
                        m.h_blocks_override = 0;
                        m.v_blocks_override = 0;
                        s.settings_dirty = true;
                    }
                    s.save_active_video_project();
                }),
            );
        }

        // 1-Click Tile Size Presets
        let size_presets: &[(u32, &str)] = &[
            (8, "8px Fine"),
            (14, "14px"),
            (22, "22px"),
            (34, "34px"),
            (48, "48px"),
        ];
        let mut sz_row = row().w_full().gap(4.0);
        for &(px_val, lbl) in size_presets {
            let active = sel.blur_strength == px_val && sel.h_blocks_override == 0 && sel.v_blocks_override == 0;
            sz_row = sz_row.child(
                ui::button_sm(
                    p,
                    format!("bm-sz-{px_val}"),
                    lbl,
                    if active { BtnVariant::AccentSoft } else { BtnVariant::Outline },
                )
                .grow(1.0)
                .px(4.0)
                .on_press(move |s: &mut State| {
                    if let Some(m) = s.settings.blur_masks.iter_mut().find(|m| m.id == sel_id) {
                        m.blur_strength = px_val;
                        m.h_blocks_override = 0;
                        m.v_blocks_override = 0;
                        s.settings_dirty = true;
                    }
                    s.save_active_video_project();
                }),
            );
        }

        out = out
            .child(ui::section_label(p, "MOSAIC VERSION / LOOK (12 STUDIO STYLES)"))
            .child(q_grid)
            .child(
                text(sel.mosaic_quality.description())
                    .font(p.font_micro())
                    .color(p.fg_muted),
            )
            .child(ui::section_label(p, "TILE SHAPE & QUICK SIZE"))
            .child(shape_row)
            .child(sz_row)
            .child(
                row()
                    .w_full()
                    .center_y()
                    .justify_between()
                    .child(
                        text("Premiere Sharp Colors (Hard vs Soft Blend)")
                            .font(p.font_small())
                            .color(p.fg_muted),
                    )
                    .child(
                        ui::switch_pill(p, "bm-sharp-sw", sel.sharp_colors).on_press(
                            move |s: &mut State| {
                                if let Some(m) =
                                    s.settings.blur_masks.iter_mut().find(|m| m.id == sel_id)
                                {
                                    m.sharp_colors = !m.sharp_colors;
                                    s.settings_dirty = true;
                                }
                                s.save_active_video_project();
                            },
                        ),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .gap(6.0)
                    .center_y()
                    .child(text("H×V Blocks").font(p.font_small()).color(p.fg_muted))
                    .child(spacer())
                    .child(visual_optional_number_control(
                        s, p, "bm-hb", ("Horizontal blocks (Off = auto)", "H"), (sel.h_blocks_override != 0).then_some(sel.h_blocks_override as f64), 2.0..=64.0, 2.0,
                        move |s, value| {
                            if let Some(mask) = s.settings.blur_masks.iter_mut().find(|mask| mask.id == sel_id) {
                                mask.h_blocks_override = value.unwrap_or(0.0) as _;
                                s.settings_dirty = true;
                            }
                        },
                    ))
                    .child(visual_optional_number_control(
                        s, p, "bm-vb", ("Vertical blocks (Off = auto)", "V"), (sel.v_blocks_override != 0).then_some(sel.v_blocks_override as f64), 2.0..=48.0, 2.0,
                        move |s, value| {
                            if let Some(mask) = s.settings.blur_masks.iter_mut().find(|mask| mask.id == sel_id) {
                                mask.v_blocks_override = value.unwrap_or(0.0) as _;
                                s.settings_dirty = true;
                            }
                        },
                    ))
                    .child(
                        ui::button_sm(p, "bm-hv-auto", "Auto", BtnVariant::Ghost)
                            .px(5.0)
                            .on_press(move |s: &mut State| {
                                if let Some(m) =
                                    s.settings.blur_masks.iter_mut().find(|m| m.id == sel_id)
                                {
                                    m.h_blocks_override = 0;
                                    m.v_blocks_override = 0;
                                    s.settings_dirty = true;
                                }
                                s.save_active_video_project();
                            }),
                    ),
            );
    }

    // Premiere Pro Mask Shape (Rectangle vs Ellipse/Oval), Feather & Opacity
    let mut geom_row = row().w_full().gap(4.0);
    for &ms in MaskShape::ALL {
        let active = sel.mask_shape == ms;
        geom_row = geom_row.child(
            ui::button_sm(
                p,
                format!("bm-geom-{}", ms.label()),
                ms.label(),
                if active { BtnVariant::Primary } else { BtnVariant::Outline },
            )
            .grow(1.0)
            .on_press(move |s: &mut State| {
                if let Some(m) = s.settings.blur_masks.iter_mut().find(|m| m.id == sel_id) {
                    m.mask_shape = ms;
                    s.settings_dirty = true;
                }
                s.save_active_video_project();
            }),
        );
    }

    out = out
        .child(ui::section_label(p, "MASK SHAPE, FEATHER & OPACITY (PREMIERE PRO)"))
        .child(geom_row)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(text("Mask Feather / Opacity").font(p.font_small()).color(p.fg_muted))
                .child(
                    row()
                        .gap(6.0)
                        .child(visual_number_control(
                        s, p, "bm-feather", ("Feather", "px"), sel.feather_px as f64, 0.0..=48.0, 2.0,
                        move |s, value| {
                            if let Some(mask) = s.settings.blur_masks.iter_mut().find(|mask| mask.id == sel_id) {
                                mask.feather_px = value as _;
                                s.settings_dirty = true;
                            }
                        },
                    ))
                        .child(visual_number_control(
                        s, p, "bm-op", ("Mask opacity", "%"), sel.mask_opacity_pct as f64, 10.0..=100.0, 1.0,
                        move |s, value| {
                            if let Some(mask) = s.settings.blur_masks.iter_mut().find(|mask| mask.id == sel_id) {
                                mask.mask_opacity_pct = value as _;
                                s.settings_dirty = true;
                            }
                        },
                    )),
                ),
        );

    out = out
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    text(if sel.style == BlurEffectStyle::Pixelate {
                        "Mosaic Tile Size"
                    } else {
                        "Blur Strength"
                    })
                    .font(p.font_small())
                    .color(p.fg_muted),
                )
                .child(visual_number_control(
                        s, p, "bm-blur-str", ("Blur strength / mosaic tile size", "px"), sel.blur_strength as f64, 4.0..=60.0, 1.0,
                        move |s, value| {
                            if let Some(mask) = s.settings.blur_masks.iter_mut().find(|mask| mask.id == sel_id) {
                                mask.blur_strength = value as _;
                                s.settings_dirty = true;
                            }
                        },
                    )),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(text("Corner Radius").font(p.font_small()).color(p.fg_muted))
                .child(visual_number_control(
                        s, p, "bm-radius", ("Corner radius", "px"), sel.corner_radius as f64, 0.0..=64.0, 1.0,
                        move |s, value| {
                            if let Some(mask) = s.settings.blur_masks.iter_mut().find(|mask| mask.id == sel_id) {
                                mask.corner_radius = value as _;
                                s.settings_dirty = true;
                            }
                        },
                    )),
        );

    if matches!(
        sel.style,
        BlurEffectStyle::FrostedGlass | BlurEffectStyle::SolidCover
    ) {
        out = out
            .child(
                row()
                    .w_full()
                    .center_y()
                    .justify_between()
                    .child(text("Glass Tint Opacity").font(p.font_small()).color(p.fg_muted))
                    .child(visual_number_control(
                        s, p, "bm-tint-op", ("Tint opacity", "%"), sel.tint_opacity_pct as f64, 0.0..=100.0, 1.0,
                        move |s, value| {
                            if let Some(mask) = s.settings.blur_masks.iter_mut().find(|mask| mask.id == sel_id) {
                                mask.tint_opacity_pct = value as _;
                                s.settings_dirty = true;
                            }
                        },
                    )),
            )
            .child(swatch_row)
            .child(
                row()
                    .w_full()
                    .gap(6.0)
                    .center_y()
                    .child(text("Tint #HEX").font(p.font_small()).color(p.fg_muted))
                    .child(
                        text_input(&s.blur_tint_hex_input, p.font_mono_sm())
                            .key("bm-hex-in")
                            .label("Glass tint hex")
                            .placeholder("#E2E8F0", p.fg_muted)
                            .color(p.fg)
                            .grow(1.0)
                            .h(p.sz(26.0))
                            .px(7.0)
                            .py(4.0)
                            .radius(p.r_sm)
                            .fill(p.input_bg)
                            .border(1.0, p.border)
                            .focus_border(p.ring)
                            .on_edit(|s: &mut State| &mut s.blur_tint_hex_input),
                    )
                    .child(
                        ui::button_sm(p, "bm-hex-apply", "Apply", BtnVariant::Outline)
                            .px(8.0)
                            .on_press(|s: &mut State| {
                                s.sync_text_settings();
                                s.save_active_video_project();
                            }),
                    ),
            );
    }

    out = out
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(text("Frosted Glass Edge Rim").font(p.font_small()).color(p.fg_muted))
                .child(
                    ui::switch_pill(p, "bm-border-sw", sel.border_enabled).on_press(
                        move |s: &mut State| {
                            if let Some(m) = s.settings.blur_masks.iter_mut().find(|m| m.id == sel_id) {
                                m.border_enabled = !m.border_enabled;
                                s.settings_dirty = true;
                            }
                            s.save_active_video_project();
                        },
                    ),
                ),
        )
        .child(ui::separator(p))
        .child(ui::section_label(p, "EXACT POSITION & SIZE (VIDEO PX)"))
        .child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(text("X").font(p.font_mono_sm()).color(p.fg_muted))
                .child(
                    text_input(&s.blur_x_input, p.font_mono_sm())
                        .key("bm-x-in")
                        .label("Blur X")
                        .color(p.fg)
                        .grow(1.0)
                        .h(p.sz(26.0))
                        .px(6.0)
                        .py(4.0)
                        .radius(p.r_sm)
                        .fill(p.input_bg)
                        .border(1.0, p.border)
                        .focus_border(p.ring)
                        .on_edit(|s: &mut State| &mut s.blur_x_input),
                )
                .child(text("Y").font(p.font_mono_sm()).color(p.fg_muted))
                .child(
                    text_input(&s.blur_y_input, p.font_mono_sm())
                        .key("bm-y-in")
                        .label("Blur Y")
                        .color(p.fg)
                        .grow(1.0)
                        .h(p.sz(26.0))
                        .px(6.0)
                        .py(4.0)
                        .radius(p.r_sm)
                        .fill(p.input_bg)
                        .border(1.0, p.border)
                        .focus_border(p.ring)
                        .on_edit(|s: &mut State| &mut s.blur_y_input),
                )
                .child(text("W").font(p.font_mono_sm()).color(p.fg_muted))
                .child(
                    text_input(&s.blur_w_input, p.font_mono_sm())
                        .key("bm-w-in")
                        .label("Blur Width")
                        .color(p.fg)
                        .grow(1.0)
                        .h(p.sz(26.0))
                        .px(6.0)
                        .py(4.0)
                        .radius(p.r_sm)
                        .fill(p.input_bg)
                        .border(1.0, p.border)
                        .focus_border(p.ring)
                        .on_edit(|s: &mut State| &mut s.blur_w_input),
                )
                .child(text("H").font(p.font_mono_sm()).color(p.fg_muted))
                .child(
                    text_input(&s.blur_h_input, p.font_mono_sm())
                        .key("bm-h-in")
                        .label("Blur Height")
                        .color(p.fg)
                        .grow(1.0)
                        .h(p.sz(26.0))
                        .px(6.0)
                        .py(4.0)
                        .radius(p.r_sm)
                        .fill(p.input_bg)
                        .border(1.0, p.border)
                        .focus_border(p.ring)
                        .on_edit(|s: &mut State| &mut s.blur_h_input),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(4.0)
                .center_y()
                .child(
                    ui::button_sm(p, "bm-apply-xy", "Apply Px", BtnVariant::Outline)
                        .on_press(|s: &mut State| {
                            s.sync_text_settings();
                            s.save_active_video_project();
                        }),
                )
                .child(spacer())
                .child(
                    ui::button_sm(p, "bm-n-l", "←", BtnVariant::Outline)
                        .px(7.0)
                        .on_press(|s: &mut State| s.nudge_selected_blur_xy(-10, 0)),
                )
                .child(
                    ui::button_sm(p, "bm-n-u", "↑", BtnVariant::Outline)
                        .px(7.0)
                        .on_press(|s: &mut State| s.nudge_selected_blur_xy(0, -10)),
                )
                .child(
                    ui::button_sm(p, "bm-n-d", "↓", BtnVariant::Outline)
                        .px(7.0)
                        .on_press(|s: &mut State| s.nudge_selected_blur_xy(0, 10)),
                )
                .child(
                    ui::button_sm(p, "bm-n-r", "→", BtnVariant::Outline)
                        .px(7.0)
                        .on_press(|s: &mut State| s.nudge_selected_blur_xy(10, 0)),
                ),
        )
        .child(ui::separator(p))
        .child(ui::section_label(p, "TIME RANGE (OPTIONAL · BLANK = ENTIRE VIDEO)"))
        .child(
            row()
                .w_full()
                .gap(5.0)
                .center_y()
                .child(
                    text_input(&s.blur_start_input, p.font_mono_sm())
                        .key("bm-st-in")
                        .label("Start seconds")
                        .placeholder("Start s", p.fg_muted)
                        .color(p.fg)
                        .grow(1.0)
                        .h(p.sz(26.0))
                        .px(6.0)
                        .py(4.0)
                        .radius(p.r_sm)
                        .fill(p.input_bg)
                        .border(1.0, p.border)
                        .focus_border(p.ring)
                        .on_edit(|s: &mut State| &mut s.blur_start_input),
                )
                .child(
                    text_input(&s.blur_end_input, p.font_mono_sm())
                        .key("bm-en-in")
                        .label("End seconds")
                        .placeholder("End s", p.fg_muted)
                        .color(p.fg)
                        .grow(1.0)
                        .h(p.sz(26.0))
                        .px(6.0)
                        .py(4.0)
                        .radius(p.r_sm)
                        .fill(p.input_bg)
                        .border(1.0, p.border)
                        .focus_border(p.ring)
                        .on_edit(|s: &mut State| &mut s.blur_end_input),
                )
                .child(
                    ui::button_sm(p, "bm-in-now", "In=Now", BtnVariant::Outline)
                        .px(6.0)
                        .on_press(move |s: &mut State| {
                            let t = s.player_time_s;
                            if let Some(m) = s.settings.blur_masks.iter_mut().find(|m| m.id == sel_id) {
                                m.start_sec = Some((t * 10.0).round() / 10.0);
                                s.settings_dirty = true;
                            }
                            s.sync_blur_inputs_from_selected();
                            s.save_active_video_project();
                        }),
                )
                .child(
                    ui::button_sm(p, "bm-out-now", "Out=Now", BtnVariant::Outline)
                        .px(6.0)
                        .on_press(move |s: &mut State| {
                            let t = s.player_time_s;
                            if let Some(m) = s.settings.blur_masks.iter_mut().find(|m| m.id == sel_id) {
                                m.end_sec = Some((t * 10.0).round() / 10.0);
                                s.settings_dirty = true;
                            }
                            s.sync_blur_inputs_from_selected();
                            s.save_active_video_project();
                        }),
                )
                .child(
                    ui::button_sm(p, "bm-time-all", "All", BtnVariant::Ghost)
                        .px(5.0)
                        .on_press(move |s: &mut State| {
                            if let Some(m) = s.settings.blur_masks.iter_mut().find(|m| m.id == sel_id) {
                                m.start_sec = None;
                                m.end_sec = None;
                                s.settings_dirty = true;
                            }
                            s.sync_blur_inputs_from_selected();
                            s.save_active_video_project();
                        }),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(ui::inspector_row(
                    p,
                    "bm-fi",
                    "Fade-In (ms)",
                    "",
                    visual_number_control(
                        s, p, "bm-fi-ctl", ("Fade-in", "ms"), sel.fade_in_ms as f64, 0.0..=5000.0, 100.0,
                        move |s, v| {
                            if let Some(m) = s.settings.blur_masks.iter_mut().find(|m| m.id == sel_id) {
                                m.fade_in_ms = v as u32;
                                s.settings_dirty = true;
                            }
                        },
                    ),
                ))
                .child(ui::inspector_row(
                    p,
                    "bm-fo",
                    "Fade-Out (ms)",
                    "",
                    visual_number_control(
                        s, p, "bm-fo-ctl", ("Fade-out", "ms"), sel.fade_out_ms as f64, 0.0..=5000.0, 100.0,
                        move |s, v| {
                            if let Some(m) = s.settings.blur_masks.iter_mut().find(|m| m.id == sel_id) {
                                m.fade_out_ms = v as u32;
                                s.settings_dirty = true;
                            }
                        },
                    ),
                )),
        )
        .child(ui::separator(p))
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(ui::section_label(p, "CORNER-SWITCH KEYFRAMES"))
                .child(
                    ui::button_sm(p, "bm-kf-add", "+ Keyframe @ Now", BtnVariant::AccentSoft)
                        .help("Record current mask X/Y at the playhead so the mask hops corners automatically during playback & render")
                        .on_press(|s: &mut State| s.add_mask_keyframe_at_playhead()),
                ),
        )
        .child({
            let mut kf_col = col().w_full().gap(3.0);
            if sel.keyframes.is_empty() {
                kf_col = kf_col.child(
                    text("No keyframes yet — move mask at another timestamp and click '+ Keyframe @ Now'.")
                        .font(p.font_micro())
                        .color(p.fg_muted)
                        .w_full()
                        .wrap(),
                );
            } else {
                for (ki, kf) in sel.keyframes.iter().enumerate() {
                    let kt = kf.time_s;
                    kf_col = kf_col.child(
                        row()
                            .w_full()
                            .gap(4.0)
                            .center_y()
                            .child(
                                ui::button_sm(
                                    p,
                                    format!("bm-kf-go-{ki}"),
                                    format!("@{:.2}s → {},{}px", kf.time_s, kf.x_px, kf.y_px),
                                    BtnVariant::Outline,
                                )
                                .grow(1.0)
                                .on_press(move |s: &mut State| {
                                    s.seek_player_ms((kt * 1000.0).round() as i64);
                                }),
                            )
                            .child(
                                ui::button_sm(p, format!("bm-kf-rm-{ki}"), "×", BtnVariant::Ghost)
                                    .on_press(move |s: &mut State| s.remove_mask_keyframe(ki)),
                            ),
                    );
                }
            }
            kf_col
        });

    out
}

pub fn page_logo_studio(s: &State, p: &Palette) -> El {
    let (vw, vh) = s.video_size;
    let is_blur_tab = s.overlay_tab == OverlayStudioTab::BlurMasks;
    let (rx, ry, rw, rh) = if is_blur_tab {
        s.selected_blur_mask()
            .map(|m| m.resolve_rect(vw, vh))
            .unwrap_or_else(|| s.settings.logo.resolve_rect(vw, vh, s.logo_aspect))
    } else {
        s.settings.logo.resolve_rect(vw, vh, s.logo_aspect)
    };
    let blur_active_cnt = s.settings.blur_masks.iter().filter(|m| m.enabled).count();
    let dur_s = s.effective_duration_s().max(0.1);
    let is_playing = s.player.as_ref().is_some_and(|pl| pl.is_playing());
    let has_media = !s.input_path.text.trim().is_empty();

    let quick_anchors = if is_blur_tab {
        row().w_full().gap(6.0).center_y()
            .child(
                ui::button_sm(p, "lg-draw-mask", if s.draw_mask { "Cancel Draw" } else { "Draw Mask" },
                    if s.draw_mask { BtnVariant::AccentSoft } else { BtnVariant::Outline })
                    .help("Draw a mosaic by dragging a rectangle directly on the video")
                    .on_press(|s: &mut State| {
                        s.draw_mask = !s.draw_mask;
                        s.mask_draw_rect = None;
                    }),
            )
    } else {
        row()
            .w_full()
            .gap(6.0)
            .center_y()
            .child(ui::section_label(p, "SNAP TO CORNER"))
            .child(spacer())
            .child(
                ui::button_sm(p, "lg-snap-tl", "Top-Left", BtnVariant::Outline).on_press(|s: &mut State| {
                    s.settings.logo.placement_mode = cinesub_core::edit::LogoPlacementMode::Anchor;
                    s.settings.logo.position = cinesub_core::edit::LogoPosition::TopLeft;
                    s.sync_logo_inputs_from_settings();
                    s.settings_dirty = true;
                }),
            )
            .child(
                ui::button_sm(p, "lg-snap-tr", "Top-Right", BtnVariant::Outline).on_press(|s: &mut State| {
                    s.settings.logo.placement_mode = cinesub_core::edit::LogoPlacementMode::Anchor;
                    s.settings.logo.position = cinesub_core::edit::LogoPosition::TopRight;
                    s.sync_logo_inputs_from_settings();
                    s.settings_dirty = true;
                }),
            )
            .child(
                ui::button_sm(p, "lg-snap-bl", "Bottom-Left", BtnVariant::Outline).on_press(|s: &mut State| {
                    s.settings.logo.placement_mode = cinesub_core::edit::LogoPlacementMode::Anchor;
                    s.settings.logo.position = cinesub_core::edit::LogoPosition::BottomLeft;
                    s.sync_logo_inputs_from_settings();
                    s.settings_dirty = true;
                }),
            )
            .child(
                ui::button_sm(p, "lg-snap-br", "Bottom-Right", BtnVariant::Outline).on_press(|s: &mut State| {
                    s.settings.logo.placement_mode = cinesub_core::edit::LogoPlacementMode::Anchor;
                    s.settings.logo.position = cinesub_core::edit::LogoPosition::BottomRight;
                    s.sync_logo_inputs_from_settings();
                    s.settings_dirty = true;
                }),
            )
            .child(
                ui::button_sm(p, "lg-snap-c", "Center", BtnVariant::Outline).on_press(|s: &mut State| {
                    s.settings.logo.placement_mode = cinesub_core::edit::LogoPlacementMode::Anchor;
                    s.settings.logo.position = cinesub_core::edit::LogoPosition::Center;
                    s.sync_logo_inputs_from_settings();
                    s.settings_dirty = true;
                }),
            )
    };

    let can_set_time = has_media && if is_blur_tab {
        s.selected_blur_mask().is_some()
    } else {
        s.settings.logo.enabled && s.logo_pixels.is_some()
    };
    let scrub_bar = col()
        .key("lg-video-transport")
        .w_full()
        .gap(4.0)
        .child(video_scrubber_bar(
            p,
            "lg-pv-scrub",
            s.player_time_s,
            dur_s,
            p.accent,
            false,
        ))
        .child(
            row()
                .w_full()
                .gap(4.0)
                .center_y()
                .child(
                    ui::button_sm(p, "lg-pv-b5", "−5s", BtnVariant::Ghost)
                        .px(6.0)
                        .on_press(|s: &mut State| s.seek_player_delta_s(-5.0)),
                )
                .child(
                    ui::button_sm(p, "lg-pv-bf", "−1f", BtnVariant::Ghost)
                        .px(6.0)
                        .on_press(|s: &mut State| s.step_player_frames(-1)),
                )
                .child(
                    ui::button_sm(
                        p,
                        "lg-pv-play",
                        if is_playing { "⏸ Pause" } else { "▶ Play" },
                        if has_media {
                            if is_playing {
                                BtnVariant::AccentSoft
                            } else {
                                BtnVariant::Primary
                            }
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .on_press(|s: &mut State| s.toggle_play()),
                )
                .child(
                    ui::button_sm(p, "lg-pv-ff", "+1f", BtnVariant::Ghost)
                        .px(6.0)
                        .on_press(|s: &mut State| s.step_player_frames(1)),
                )
                .child(
                    ui::button_sm(p, "lg-pv-f5", "+5s", BtnVariant::Ghost)
                        .px(6.0)
                        .on_press(|s: &mut State| s.seek_player_delta_s(5.0)),
                )
                .child(
                    text(format!(
                        "{} / {}",
                        format_short_ts((s.player_time_s * 1000.0).round() as i64),
                        format_short_ts((dur_s * 1000.0).round() as i64)
                    ))
                    .font(p.font_mono_sm())
                    .color(p.fg_muted),
                )
                .child(spacer())
                .child(if can_set_time {
                    row().gap(4.0)
                        .child(ui::button_sm(p, "lg-playhead-start", "Set Start", BtnVariant::Outline)
                            .help("Start the selected overlay at the preview playhead")
                            .on_press(|s: &mut State| s.set_overlay_time_at_playhead(false)))
                        .child(ui::button_sm(p, "lg-playhead-end", "Set End", BtnVariant::Outline)
                            .help("End the selected overlay at the preview playhead")
                            .on_press(|s: &mut State| s.set_overlay_time_at_playhead(true)))
                } else { el() }),
        );

    let left_col = col()
        .key("logo-page-left")
        .grow(1.25)
        .min_w(0.0)
        .h_full()
        .gap(14.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .child(
            ui::card_padded(p, "logo-canvas-card", 16.0)
                .w_full()
                .gap(12.0)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(6.0)
                        .child(text("Interactive 1:1 Video Canvas").font(p.font_h2()).color(p.fg))
                        .child(spacer())
                        .child(
                            ui::button_sm(
                                p,
                                "lg-design-undo",
                                "↶ Undo",
                                if s.design_undo_stack.is_empty() {
                                    BtnVariant::Disabled
                                } else {
                                    BtnVariant::Outline
                                },
                            )
                            .px(7.0)
                            .help("Undo last logo/mask change (Ctrl+Z)")
                            .on_press(|s: &mut State| {
                                s.undo_design();
                            }),
                        )
                        .child(
                            ui::button_sm(
                                p,
                                "lg-design-redo",
                                "↷ Redo",
                                if s.design_redo_stack.is_empty() {
                                    BtnVariant::Disabled
                                } else {
                                    BtnVariant::Outline
                                },
                            )
                            .px(7.0)
                            .help("Redo logo/mask change (Ctrl+Y)")
                            .on_press(|s: &mut State| {
                                s.redo_design();
                            }),
                        )
                        .child(ui::badge(
                            p,
                            format!("X:{rx}  Y:{ry}  {rw}×{rh}px"),
                            BadgeVariant::Accent,
                        )),
                )
                .child(wysiwyg_stage_sized(s, p, "logo-pg", true, false, None, None, 410.0))
                .child(scrub_bar)
                .child(ui::separator(p))
                .child(quick_anchors)
                .child(
                    row()
                        .w_full()
                        .pt(2.0)
                        .center_y()
                        .justify_between()
                        .child(
                            text(if s.draw_mask && is_blur_tab {
                                "Click and drag on the video to draw a mosaic."
                            } else if is_blur_tab {
                                "Drag a mask to move it. Drag any corner to resize it."
                            } else {
                                "Drag the logo to move it. Corners resize and the round handle rotates."
                            })
                            .font(p.font_small())
                            .color(p.fg_muted)
                            .grow(1.0).min_w(0.0).wrap(),
                        )
                        .child(
                            ui::button_sm(p, "lg-pg-burn", "Go to Export & Burn →", BtnVariant::Primary)
                                .on_press(|s: &mut State| s.page = NavPage::ExportBurn),
                        ),
                ),
        )
        .child(el().h(8.0));

    let right_col = ui::card_padded(p, "logo-controls-card", 16.0)
        .w(p.sz(416.0))
        .h_full()
        .gap(10.0)
        .child(
            row()
                .w_full()
                .padding(3.0)
                .gap(4.0)
                .radius(p.r_md)
                .fill(p.input_bg)
                .border(1.0, p.border)
                .child(
                    ui::button_sm(
                        p,
                        "ov-tab-logo",
                        "Logo Watermark",
                        if !is_blur_tab { BtnVariant::Primary } else { BtnVariant::Ghost },
                    )
                    .grow(1.0)
                    .on_press(|s: &mut State| {
                        s.overlay_tab = OverlayStudioTab::Logo;
                        s.draw_mask = false;
                    }),
                )
                .child(
                    ui::button_sm_kbd(
                        p,
                        "ov-tab-blur",
                        if blur_active_cnt > 0 {
                            format!("Mosaic Masks ({blur_active_cnt})")
                        } else {
                            "Mosaic Masks".to_string()
                        },
                        "Tab",
                        if is_blur_tab { BtnVariant::Primary } else { BtnVariant::Ghost },
                    )
                    .grow(1.0)
                    .on_press(|s: &mut State| s.overlay_tab = OverlayStudioTab::BlurMasks),
                ),
        )
        .child(
            col()
                .key("logo-controls-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec { stick_bottom: false })
                .child(if is_blur_tab {
                    style_blur_masks_tab(s, p)
                } else {
                    style_logo_tab(s, p)
                }),
        )
        .child(ui::separator(p))
        .child(
            row()
                .w_full()
                .pt(2.0)
                .gap(8.0)
                .child(
                    ui::button_sm(
                        p,
                        "lg-pg-reset",
                        if is_blur_tab { "Reset Mask" } else { "Reset Logo" },
                        BtnVariant::Outline,
                    )
                    .on_press(|s: &mut State| s.reset_overlay_layout()),
                )
                .child(
                    ui::button_sm_kbd(
                        p,
                        "lg-pg-save",
                        if s.settings_dirty { "Save Layout •" } else { "Save Layout" },
                        "⌃S",
                        BtnVariant::Primary,
                    )
                    .grow(1.0)
                    .on_press(|s: &mut State| s.save_settings()),
                ),
        );

    row()
        .key("page-logo-studio")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(18.0)
        .gap(16.0)
        .child(left_col)
        .child(right_col)
}

