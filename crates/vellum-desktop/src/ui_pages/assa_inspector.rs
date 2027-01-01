use super::assa_pro::{
    card_3d_transform_and_case, card_bilingual_and_tracks, card_motion_and_karaoke,
    shadow_preset_row,
};
use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::{AssCanvasTool, AssColorTarget, State};
use crate::ui_tools::{visual_number_control, visual_optional_number_control};
use rune::{Color, Cursor, El, col, el, row, spacer, text, text_input};
use rune_headless::{Hsv, color_picker::ColorPicker};
use vellum_core::subtitle::{
    AssAlignment, AssBorderStyle, AssColorPreset, AssStyleConfig, ass_limits,
};

macro_rules! style_control {
    ($s:expr, $p:expr, $style:expr, $key:literal, $label:literal, $unit:literal, $field:ident, $limits:ident, $step:literal) => {
        visual_number_control(
            $s,
            $p,
            $key,
            ($label, $unit),
            $style.$field as f64,
            vellum_core::subtitle::AssStyleConfig::default().$field as f64,
            *ass_limits::$limits.start() as f64..=*ass_limits::$limits.end() as f64,
            $step,
            |s, value| {
                s.settings.ass_style.$field = value as _;
                s.settings_dirty = true;
            },
        )
    };
}

pub(super) fn typography(s: &State, p: &Palette, style: &AssStyleConfig) -> El {
    let rec_font = s.settings.target_lang.default_font();
    let rec_label = format!(
        "{rec_font} ({} Recommended)",
        s.settings.target_lang.short_code()
    );
    let font_chips = super::font_picker::font_picker(s, p, style, rec_font, rec_label);

    ui::card_padded(p, "assa-typo-card", 14.0)
        .w_full()
        .gap(8.0)
        .child(ui::card_header(p, "Typography & Installed Fonts", ""))
        .child(
            text_input(&s.ass_font_input, p.font_mono_sm())
                .key("as-font-in")
                .label("Font Family")
                .placeholder("Type any installed font name...", p.fg_muted)
                .color(p.fg)
                .w_full()
                .h(p.sz(30.0))
                .px(8.0)
                .py(5.0)
                .radius(p.r_sm)
                .fill(p.input_bg)
                .border(1.0, p.border)
                .focus_border(p.ring)
                .on_edit(|s: &mut State| &mut s.ass_font_input),
        )
        .child(font_chips)
        .child(ui::inspector_row(
            p,
            "as-fsz",
            "Font Size (1080p)",
            "Drag the number to adjust or click to type",
            style_control!(
                s,
                p,
                style,
                "as-fsz-st",
                "Font Size",
                "px",
                font_size,
                FONT_SIZE,
                2.0
            ),
        ))
        .child(
            row()
                .w_full()
                .gap(4.0)
                .child(
                    ui::button_sm(
                        p,
                        "as-b",
                        "Bold",
                        if style.bold {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Outline
                        },
                    )
                    .grow(1.0)
                    .on_press(|s: &mut State| {
                        s.settings.ass_style.bold = !s.settings.ass_style.bold;
                        s.settings_dirty = true;
                    }),
                )
                .child(
                    ui::button_sm(
                        p,
                        "as-i",
                        "Italic",
                        if style.italic {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Outline
                        },
                    )
                    .grow(1.0)
                    .on_press(|s: &mut State| {
                        s.settings.ass_style.italic = !s.settings.ass_style.italic;
                        s.settings_dirty = true;
                    }),
                )
                .child(
                    ui::button_sm(
                        p,
                        "as-u",
                        "Under",
                        if style.underline {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Outline
                        },
                    )
                    .grow(1.0)
                    .on_press(|s: &mut State| {
                        s.settings.ass_style.underline = !s.settings.ass_style.underline;
                        s.settings_dirty = true;
                    }),
                )
                .child(
                    ui::button_sm(
                        p,
                        "as-s",
                        "Strike",
                        if style.strikeout {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Outline
                        },
                    )
                    .grow(1.0)
                    .on_press(|s: &mut State| {
                        s.settings.ass_style.strikeout = !s.settings.ass_style.strikeout;
                        s.settings_dirty = true;
                    }),
                )
                .child(
                    ui::button_sm(
                        p,
                        "as-mg",
                        "♪ Gold",
                        if style.music_italic_gold {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Outline
                        },
                    )
                    .grow(1.0)
                    .on_press(|s: &mut State| {
                        s.settings.ass_style.music_italic_gold =
                            !s.settings.ass_style.music_italic_gold;
                        s.settings_dirty = true;
                    }),
                ),
        )
        .child(ui::inspector_row(
            p,
            "as-scx",
            "Scale X / Y",
            "",
            row()
                .gap(6.0)
                .child(style_control!(
                    s,
                    p,
                    style,
                    "as-scx-st",
                    "Horizontal Scale",
                    "X %",
                    scale_x,
                    SCALE,
                    5.0
                ))
                .child(style_control!(
                    s,
                    p,
                    style,
                    "as-scy-st",
                    "Vertical Scale",
                    "Y %",
                    scale_y,
                    SCALE,
                    5.0
                )),
        ))
        .child(ui::inspector_row(
            p,
            "as-spacing-angle",
            "Spacing / Rotation",
            "",
            row()
                .gap(6.0)
                .child(style_control!(
                    s,
                    p,
                    style,
                    "as-sp-st",
                    "Letter Spacing",
                    "px",
                    spacing,
                    SPACING,
                    0.5
                ))
                .child(style_control!(
                    s,
                    p,
                    style,
                    "as-angle-st",
                    "Rotation",
                    "°",
                    angle,
                    ANGLE,
                    0.5
                )),
        ))
}

pub(super) fn layout(s: &State, p: &Palette, style: &AssStyleConfig) -> El {
    col()
        .w_full()
        .gap(10.0)
        .child(line_card(s, p, style))
        .child(placement_card(s, p, style))
        .child(card_bilingual_and_tracks(s, p, style, hex_field))
}

fn line_card(s: &State, p: &Palette, style: &AssStyleConfig) -> El {
    ui::card_padded(p, "assa-wordlimit-card", 14.0)
                .w_full().gap(8.0)
                .child(
                    row().w_full().gap(5.0).center_y()
                        .child(text("Subtitle Lines").font(p.font_h2()).color(p.fg))
                        .child(spacer())
                        .child(line_mode_button(p, "Auto (up to 2)", false, style.single_line))
                        .child(line_mode_button(p, "One Line", true, style.single_line)),
                )
                .child(if style.single_line {
                    ui::inspector_row(
                        p, "as-ai-line-length", "AI line target", "AI keeps longer wording when needed for meaning.",
                        visual_number_control(s, p, "as-cpl", ("Preferred AI line length", "ch"),
                            s.settings.max_wrap_chars as f64, 42.0, 24.0..=84.0, 2.0,
                            |s, value| s.set_max_wrap_chars(value as usize)),
                    )
                } else {
                    col().w_full().gap(8.0)
                        .child(
                            row().w_full().gap(10.0).center_y()
                                .child(col().gap(2.0).grow(1.0)
                                    .child(text("Words / Line").font(p.font_micro()).color(p.fg_muted))
                                    .child(visual_number_control(s, p, "as-wpl", ("Words per Line", "w"), s.settings.max_words_per_line as f64, vellum_core::subtitle::DEFAULT_MAX_WORDS_PER_LINE as f64, 3.0..=20.0, 1.0, |s, value| s.set_max_words_per_line(value as usize))))
                                .child(col().gap(2.0).grow(1.0)
                                    .child(text("Chars / Line").font(p.font_micro()).color(p.fg_muted))
                                    .child(visual_number_control(s, p, "as-cpl", ("Target Characters per Line", "ch"), s.settings.max_wrap_chars as f64, 42.0, 24.0..=84.0, 2.0, |s, value| s.set_max_wrap_chars(value as usize)))),
                        )
                        .child(ui::inspector_row(
                            p,
                            "as-line-gap",
                            "Line Spacing (2-Line Gap)",
                            "Negative values pull Line 1 & Line 2 closer (ideal for Nastaleeq / tall fonts)",
                            style_control!(s, p, style, "as-lgap-st", "Line Spacing", "px", line_spacing_px, LINE_SPACING, 4.0),
                        ))
                })
                .child(
                    row().w_full().gap(8.0).center_y()
                        .child(text("Words / Cue").font(p.font_small()).color(p.fg).grow(1.0))
                        .child(visual_optional_number_control(
                            s, p, "as-wpc", ("Words per Cue (clear for Off)", "w"),
                            (s.settings.max_words_per_cue != 0).then_some(s.settings.max_words_per_cue as f64),
                            Some(vellum_core::subtitle::DEFAULT_MAX_WORDS_PER_CUE as f64),
                            4.0..=30.0, 1.0,
                            |s, value| s.set_max_words_per_cue(value.unwrap_or(0.0) as usize),
                        ))
                        .child(ui::button_sm(p, "as-split-now", "Split Long Cues", BtnVariant::Secondary)
                            .on_press(|s: &mut State| s.apply_split_by_max_words())),
                )
}

fn placement_card(s: &State, p: &Palette, style: &AssStyleConfig) -> El {
    let mut align_grid = col().w(p.sz(168.0)).gap(4.0);
    for chunk in AssAlignment::GRID.chunks(3) {
        let mut r = row().w_full().gap(4.0);
        for &al in chunk {
            let active = style.alignment == al;
            r = r.child(
                ui::button_sm(
                    p,
                    format!("as-al-{}", al.label()),
                    al.label(),
                    if active {
                        BtnVariant::Primary
                    } else {
                        BtnVariant::Outline
                    },
                )
                .grow(1.0)
                .on_press(move |s: &mut State| {
                    s.settings.ass_style.alignment = al;
                    s.settings.ass_style.set_position_offset(0, 0);
                    s.settings_dirty = true;
                }),
            );
        }
        align_grid = align_grid.child(r);
    }

    ui::card_padded(p, "assa-placement-card", 14.0)
        .w_full()
        .gap(10.0)
        .child(ui::card_header(p, "Position & Margins", ""))
        .child(
            row()
                .w_full()
                .gap(12.0)
                .child(
                    col()
                        .gap(5.0)
                        .child(ui::section_label(p, "9-POINT ANCHOR"))
                        .child(align_grid),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(6.0)
                        .child(ui::section_label(p, "MARGINS"))
                        .child(ui::inspector_row(
                            p,
                            "as-mv-row",
                            "Margin V",
                            "",
                            style_control!(
                                s,
                                p,
                                style,
                                "as-mv-st",
                                "Vertical Margin",
                                "px",
                                margin_v,
                                MARGIN_V,
                                6.0
                            ),
                        ))
                        .child(ui::inspector_row(
                            p,
                            "as-mlr-row",
                            "Margin L",
                            "",
                            style_control!(
                                s,
                                p,
                                style,
                                "as-mlr-st",
                                "Left Margin",
                                "px",
                                margin_l,
                                MARGIN_H,
                                10.0
                            ),
                        ))
                        .child(ui::inspector_row(
                            p,
                            "as-mr-row",
                            "Margin R",
                            "",
                            style_control!(
                                s,
                                p,
                                style,
                                "as-mr-st",
                                "Right Margin",
                                "px",
                                margin_r,
                                MARGIN_H,
                                10.0
                            ),
                        )),
                ),
        )
        .child(ui::inspector_row(
            p,
            "as-pos-off-xy",
            "Fine Position Offset X / Y",
            "Exact 1080p pixel shift from anchor (matches canvas drag)",
            row()
                .gap(6.0)
                .child(style_control!(
                    s,
                    p,
                    style,
                    "as-offx-st",
                    "Position Offset X",
                    "X",
                    position_offset_x,
                    OFFSET_X,
                    4.0
                ))
                .child(style_control!(
                    s,
                    p,
                    style,
                    "as-offy-st",
                    "Position Offset Y",
                    "Y",
                    position_offset_y,
                    OFFSET_Y,
                    4.0
                )),
        ))
}

pub(super) fn effects(s: &State, p: &Palette, style: &AssStyleConfig) -> El {
    col()
        .w_full()
        .gap(10.0)
        .child(colors_card(s, p, style))
        .child(box_card(s, p, style))
        .child(card_3d_transform_and_case(s, p, style))
        .child(card_motion_and_karaoke(s, p, style, hex_field))
}

fn colors_card(s: &State, p: &Palette, style: &AssStyleConfig) -> El {
    let mut color_swatches = col().w_full().gap(4.0);
    for chunk in AssColorPreset::ALL.chunks(3) {
        let mut r = row().w_full().gap(4.0);
        for &c in chunk {
            let active = style.custom_hex.trim().is_empty() && style.primary_color == c;
            let (cr, cg, cb) = c.rgb();
            r = r.child(
                row()
                    .key(format!("as-sw-{}", c.label()))
                    .grow(1.0)
                    .h(p.sz(28.0))
                    .px(8.0)
                    .gap(6.0)
                    .center_y()
                    .radius(p.r_sm)
                    .cursor(Cursor::Pointer)
                    .fill(if active { p.accent_soft } else { p.bg })
                    .hover_fill(p.hover)
                    .border(1.0, if active { p.accent } else { p.border })
                    .on_press(move |s: &mut State| {
                        s.settings.ass_style.primary_color = c;
                        s.settings.ass_style.custom_hex.clear();
                        s.ass_custom_hex_input.replace_text("");
                        s.settings_dirty = true;
                    })
                    .child(
                        el().w(11.0)
                            .h(11.0)
                            .radius(2.0)
                            .fill(ui::rgb(cr, cg, cb))
                            .border(1.0, ui::rgba(0, 0, 0, 0.35)),
                    )
                    .child(text(c.label()).font(p.font_small()).color(p.fg)),
            );
        }
        color_swatches = color_swatches.child(r);
    }

    ui::card_padded(p, "assa-color-card", 14.0)
        .w_full()
        .gap(8.0)
        .child(ui::card_header(p, "Colors & Custom #HEX", ""))
        .child(color_swatches)
        .child(
            row()
                .w_full()
                .gap(4.0)
                .center_y()
                .child(text("Box BG").font(p.font_micro()).color(p.fg_muted))
                .child(box_bg_swatch(
                    p,
                    "as-bgsw-blk",
                    "#000000",
                    (0, 0, 0),
                    &style.back_color_hex,
                ))
                .child(box_bg_swatch(
                    p,
                    "as-bgsw-obs",
                    "#0B0D14",
                    (11, 13, 20),
                    &style.back_color_hex,
                ))
                .child(box_bg_swatch(
                    p,
                    "as-bgsw-nvy",
                    "#0A1428",
                    (10, 20, 40),
                    &style.back_color_hex,
                ))
                .child(box_bg_swatch(
                    p,
                    "as-bgsw-sep",
                    "#1A120B",
                    (26, 18, 11),
                    &style.back_color_hex,
                ))
                .child(box_bg_swatch(
                    p,
                    "as-bgsw-emr",
                    "#071E17",
                    (7, 30, 23),
                    &style.back_color_hex,
                ))
                .child(box_bg_swatch(
                    p,
                    "as-bgsw-win",
                    "#24090E",
                    (36, 9, 14),
                    &style.back_color_hex,
                )),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(hex_field(
                    s,
                    p,
                    AssColorTarget::Text,
                    style.resolved_primary_rgb(),
                ))
                .child(hex_field(
                    s,
                    p,
                    AssColorTarget::Outline,
                    style.resolved_outline_rgb(),
                ))
                .child(hex_field(
                    s,
                    p,
                    AssColorTarget::Background,
                    style.resolved_back_rgb(),
                ))
                .child(hex_field(
                    s,
                    p,
                    AssColorTarget::Shadow,
                    style.resolved_shadow_rgb(),
                )),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(
                    hex_field(
                        s,
                        p,
                        AssColorTarget::BoxBorder,
                        style.resolved_box_border_rgb(),
                    )
                    .w(p.sz(124.0)),
                )
                .child(
                    col().grow(1.0).gap(4.0).child(ui::inspector_row(
                        p,
                        "as-txt-ol-op",
                        "Text / Outline Opacity",
                        "",
                        row()
                            .gap(6.0)
                            .child(style_control!(
                                s,
                                p,
                                style,
                                "as-txtop-st",
                                "Text Opacity",
                                "T%",
                                text_opacity_pct,
                                OPACITY,
                                5.0
                            ))
                            .child(style_control!(
                                s,
                                p,
                                style,
                                "as-olop-st",
                                "Outline Opacity",
                                "O%",
                                outline_opacity_pct,
                                OPACITY,
                                5.0
                            )),
                    )),
                ),
        )
        .child(
            s.ass_color_target
                .filter(|t| {
                    matches!(
                        t,
                        AssColorTarget::Text
                            | AssColorTarget::Outline
                            | AssColorTarget::Background
                            | AssColorTarget::Shadow
                            | AssColorTarget::BoxBorder
                    )
                })
                .map_or_else(el, |target| {
                    let rgb = match target {
                        AssColorTarget::Text => style.resolved_primary_rgb(),
                        AssColorTarget::Outline => style.resolved_outline_rgb(),
                        AssColorTarget::Background => style.resolved_back_rgb(),
                        AssColorTarget::Shadow => style.resolved_shadow_rgb(),
                        _ => style.resolved_box_border_rgb(),
                    };
                    color_picker(p, target, rgb, s.ass_color_hue)
                }),
        )
}

fn box_card(s: &State, p: &Palette, style: &AssStyleConfig) -> El {
    ui::card_padded(p, "assa-box-card", 14.0)
        .w_full()
        .gap(10.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(text("Box, Outline & Shadow").font(p.font_h2()).color(p.fg))
                .child(ui::badge(
                    p,
                    style.border_style.label(),
                    BadgeVariant::Accent,
                )),
        )
        .child(
            row()
                .w_full()
                .gap(5.0)
                .child(
                    ui::button_sm(
                        p,
                        "as-bs-ol",
                        "Outline (No Box)",
                        if style.border_style == AssBorderStyle::OutlineAndShadow {
                            BtnVariant::Primary
                        } else {
                            BtnVariant::Outline
                        },
                    )
                    .grow(1.0)
                    .on_press(|s: &mut State| {
                        s.settings.ass_style.border_style = AssBorderStyle::OutlineAndShadow;
                        if s.ass_canvas_tool == Some(AssCanvasTool::BoxPadding) {
                            s.ass_canvas_tool = Some(AssCanvasTool::Arrange);
                        }
                        s.settings_dirty = true;
                    }),
                )
                .child(
                    ui::button_sm(
                        p,
                        "as-bs-bx",
                        "Opaque Box",
                        if style.border_style == AssBorderStyle::OpaqueBox {
                            BtnVariant::Primary
                        } else {
                            BtnVariant::Outline
                        },
                    )
                    .grow(1.0)
                    .on_press(|s: &mut State| {
                        s.settings.ass_style.border_style = AssBorderStyle::OpaqueBox;
                        s.settings_dirty = true;
                    }),
                )
                .child(
                    ui::button_sm(
                        p,
                        "as-bs-ubx",
                        "Unified Box",
                        if style.border_style == AssBorderStyle::UnifiedBox {
                            BtnVariant::Primary
                        } else {
                            BtnVariant::Outline
                        },
                    )
                    .grow(1.0)
                    .on_press(|s: &mut State| {
                        s.settings.ass_style.border_style = AssBorderStyle::UnifiedBox;
                        s.settings_dirty = true;
                    }),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(5.0)
                .child(
                    ui::button_sm(
                        p,
                        "as-box-fullw",
                        if style.box_full_width {
                            "Full-Width Bar: ON"
                        } else {
                            "Full-Width Bar: OFF"
                        },
                        if style.box_full_width {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Outline
                        },
                    )
                    .grow(1.0)
                    .help("Span the box across the entire frame width (broadcast lower-third bar)")
                    .on_press(|s: &mut State| {
                        s.settings.ass_style.box_full_width = !s.settings.ass_style.box_full_width;
                        if s.settings.ass_style.box_full_width
                            && !s.settings.ass_style.border_style.is_box()
                        {
                            s.settings.ass_style.border_style = AssBorderStyle::UnifiedBox;
                        }
                        s.settings_dirty = true;
                        s.mark_project_unsaved();
                    }),
                )
                .child(
                    ui::button_sm(
                        p,
                        "as-box-txtol",
                        if style.text_outline_in_box {
                            "Text Stroke in Box: ON"
                        } else {
                            "Text Stroke in Box: OFF"
                        },
                        if style.text_outline_in_box {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Outline
                        },
                    )
                    .grow(1.0)
                    .help("Keep crisp text outline & drop shadow even inside translucent Box mode")
                    .on_press(|s: &mut State| {
                        s.settings.ass_style.text_outline_in_box =
                            !s.settings.ass_style.text_outline_in_box;
                        s.settings_dirty = true;
                        s.mark_project_unsaved();
                    }),
                ),
        )
        .child(ui::inspector_row(
            p,
            "as-box-op-rad",
            "Box Opacity / Corner Radius",
            "",
            row()
                .gap(6.0)
                .child(style_control!(
                    s,
                    p,
                    style,
                    "as-op-st",
                    "Box Opacity",
                    "%",
                    back_opacity_pct,
                    OPACITY,
                    5.0
                ))
                .child(style_control!(
                    s,
                    p,
                    style,
                    "as-brad-st",
                    "Corner Radius",
                    "px",
                    box_radius,
                    BOX_RADIUS,
                    2.0
                )),
        ))
        .child(ui::inspector_row(
            p,
            "as-box-pad",
            "Box Padding X / Y",
            "Horizontal and vertical inset around the subtitle",
            row()
                .gap(6.0)
                .child(style_control!(
                    s,
                    p,
                    style,
                    "as-px-st",
                    "Horizontal Box Padding",
                    "X",
                    box_pad_x,
                    BOX_PAD_X,
                    2.0
                ))
                .child(style_control!(
                    s,
                    p,
                    style,
                    "as-py-st",
                    "Vertical Box Padding",
                    "Y",
                    box_pad_y,
                    BOX_PAD_Y,
                    2.0
                )),
        ))
        .child(ui::inspector_row(
            p,
            "as-ol-bl",
            "Outline / Box Border / Blur",
            "",
            row()
                .gap(4.0)
                .child(style_control!(
                    s,
                    p,
                    style,
                    "as-ol-st",
                    "Outline Width",
                    "O",
                    outline_width,
                    OUTLINE,
                    0.5
                ))
                .child(style_control!(
                    s,
                    p,
                    style,
                    "as-bb-st",
                    "Box Border",
                    "B",
                    box_border_px,
                    BOX_BORDER,
                    0.5
                ))
                .child(style_control!(
                    s,
                    p,
                    style,
                    "as-blur-st",
                    "Blur",
                    "Bl",
                    blur,
                    BLUR,
                    0.5
                )),
        ))
        .child(ui::separator(p))
        .child(shadow_preset_row(p))
        .child(ui::inspector_row(
            p,
            "as-sh-dp-op",
            "Shadow Depth / Opacity",
            "",
            row()
                .gap(6.0)
                .child(style_control!(
                    s,
                    p,
                    style,
                    "as-sh-st",
                    "Shadow Depth",
                    "px",
                    shadow_depth,
                    SHADOW_DEPTH,
                    0.5
                ))
                .child(style_control!(
                    s,
                    p,
                    style,
                    "as-shop-st",
                    "Shadow Opacity",
                    "%",
                    shadow_opacity_pct,
                    OPACITY,
                    5.0
                )),
        ))
        .child(ui::inspector_row(
            p,
            "as-sh-xy",
            "Shadow Offset X / Y",
            "\\xshad & \\yshad in .ASS",
            row()
                .gap(6.0)
                .child(style_control!(
                    s,
                    p,
                    style,
                    "as-shx-st",
                    "Horizontal Shadow Offset",
                    "X",
                    shadow_x,
                    SHADOW_OFFSET,
                    0.5
                ))
                .child(style_control!(
                    s,
                    p,
                    style,
                    "as-shy-st",
                    "Vertical Shadow Offset",
                    "Y",
                    shadow_y,
                    SHADOW_OFFSET,
                    0.5
                )),
        ))
}

fn line_mode_button(p: &Palette, label: &str, single_line: bool, current: bool) -> El {
    ui::button_sm(
        p,
        format!("line-mode-{single_line}"),
        label,
        if single_line == current {
            BtnVariant::AccentSoft
        } else {
            BtnVariant::Outline
        },
    )
    .on_press(move |s: &mut State| {
        s.settings.ass_style.single_line = single_line;
        s.settings_dirty = true;
        s.mark_project_unsaved();
    })
}

fn box_bg_swatch(
    p: &Palette,
    key: &str,
    hex: &'static str,
    rgb_t: (u8, u8, u8),
    active_hex: &str,
) -> El {
    let active = active_hex.trim().eq_ignore_ascii_case(hex);
    el().key(key)
        .grow(1.0)
        .h(p.sz(22.0))
        .radius(p.r_sm)
        .cursor(Cursor::Pointer)
        .fill(ui::rgb(rgb_t.0, rgb_t.1, rgb_t.2))
        .border(
            if active { 2.0 } else { 1.0 },
            if active { p.accent } else { p.border_strong },
        )
        .on_press(move |s: &mut State| {
            s.settings.ass_style.back_color_hex = hex.to_string();
            s.ass_back_hex_input.replace_text(hex.to_string());
            s.settings_dirty = true;
        })
}

fn hex_field(s: &State, p: &Palette, target: AssColorTarget, (r, g, b): (u8, u8, u8)) -> El {
    let (label, edit) = match target {
        AssColorTarget::Text => ("Text", &s.ass_custom_hex_input),
        AssColorTarget::Outline => ("Outline", &s.ass_outline_hex_input),
        AssColorTarget::Background => ("Box", &s.ass_back_hex_input),
        AssColorTarget::Shadow => ("Shadow", &s.ass_shadow_hex_input),
        AssColorTarget::BoxBorder => ("Box Border", &s.ass_box_border_hex_input),
        AssColorTarget::Translation => ("Translation", &s.ass_translation_hex_input),
        AssColorTarget::Music => ("Music ♪", &s.ass_music_hex_input),
        AssColorTarget::KaraokeSecondary => ("Karaoke Next", &s.ass_karaoke_hex_input),
    };
    let hex = format!("#{r:02X}{g:02X}{b:02X}");
    let hint = format!("Pick {label} color");
    col()
        .key(label)
        .grow(1.0)
        .min_w(0.0)
        .gap(3.0)
        .child(
            row()
                .gap(4.0)
                .center_y()
                .child(
                    el().key("pick")
                        .size(p.sz(17.0), p.sz(17.0))
                        .radius(p.r_sm)
                        .fill(ui::rgb(r, g, b))
                        .border(
                            1.0,
                            if s.ass_color_target == Some(target) {
                                p.accent
                            } else {
                                p.border
                            },
                        )
                        .label(&hint)
                        .help(hint)
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut State| {
                            s.ass_color_target =
                                (s.ass_color_target != Some(target)).then_some(target);
                            s.ass_color_hue = Hsv::from_srgb8([r, g, b]).h;
                        }),
                )
                .child(text(label).font(p.font_micro()).color(p.fg_muted)),
        )
        .child(
            text_input(edit, p.font_mono_sm())
                .key("hex")
                .label(format!("{label} color hex"))
                .placeholder(hex, p.fg_muted)
                .color(p.fg)
                .w_full()
                .h(p.sz(28.0))
                .px(7.0)
                .py(4.0)
                .radius(p.r_sm)
                .fill(p.input_bg)
                .border(1.0, p.border)
                .focus_border(p.ring)
                .on_edit(move |s: &mut State| color_edit(s, target)),
        )
}

fn color_edit(s: &mut State, target: AssColorTarget) -> &mut rune::TextEdit {
    match target {
        AssColorTarget::Text => &mut s.ass_custom_hex_input,
        AssColorTarget::Outline => &mut s.ass_outline_hex_input,
        AssColorTarget::Background => &mut s.ass_back_hex_input,
        AssColorTarget::Shadow => &mut s.ass_shadow_hex_input,
        AssColorTarget::BoxBorder => &mut s.ass_box_border_hex_input,
        AssColorTarget::Translation => &mut s.ass_translation_hex_input,
        AssColorTarget::Music => &mut s.ass_music_hex_input,
        AssColorTarget::KaraokeSecondary => &mut s.ass_karaoke_hex_input,
    }
}

pub(super) fn color_picker(
    p: &Palette,
    target: AssColorTarget,
    (r, g, b): (u8, u8, u8),
    last_hue: f32,
) -> El {
    let mut hsv = Hsv::from_srgb8([r, g, b]);
    if hsv.s == 0.0 {
        hsv.h = last_hue;
    }
    let write_color = move |s: &mut State, hsv: Hsv| {
        s.ass_color_hue = hsv.h;
        color_edit(s, target).replace_text(hsv.hex());
    };
    let picker = ColorPicker::new(hsv)
        .on_change(move |s: &mut State, hsv, _| write_color(s, hsv))
        .on_cancel(move |s: &mut State, hsv, _| write_color(s, hsv))
        .on_commit(move |s: &mut State, hsv, _| {
            write_color(s, hsv);
            s.sync_text_settings();
            s.settings_dirty = true;
            s.mark_project_unsaved();
        });
    let pure = Hsv::new(hsv.h, 1.0, 1.0).to_color();
    let thumb = |x, y, color| {
        el().pin_frac(Some(x), Some(y), None, None)
            .ml(-5.0)
            .mt(-5.0)
            .size(10.0, 10.0)
            .radius(5.0)
            .fill(color)
            .border(1.5, Color::WHITE)
    };
    let plane = el()
        .key("color-saturation")
        .w_full()
        .h(p.sz(90.0))
        .fill(pure)
        .radius(p.r_sm)
        .clip_rounded(p.r_sm)
        .cursor(Cursor::Crosshair)
        .child(el().w_full().h_full().linear_gradient(
            std::f32::consts::FRAC_PI_2,
            [(0.0, Color::WHITE), (1.0, Color::WHITE.alpha(0.0))],
        ))
        .child(
            el().w_full()
                .h_full()
                .gradient(Color::BLACK.alpha(0.0), Color::BLACK)
                .pin_frac(Some(0.0), Some(0.0), Some(0.0), Some(0.0)),
        )
        .child(thumb(hsv.s, 1.0 - hsv.v, hsv.to_color()));
    let stops: [(f32, Color); 7] = std::array::from_fn(|i| {
        (
            i as f32 / 6.0,
            Hsv::new(i as f32 * 60.0, 1.0, 1.0).to_color(),
        )
    });
    let hue = el()
        .key("color-hue")
        .w_full()
        .h(p.sz(18.0))
        .radius(p.r_sm)
        .clip_rounded(p.r_sm)
        .cursor(Cursor::Pointer)
        .linear_gradient(std::f32::consts::FRAC_PI_2, stops)
        .child(thumb(hsv.h / 360.0, 0.5, pure));
    picker
        .wire_group(
            col().key("ass-color-picker").w_full().gap(6.0),
            Some("Subtitle color"),
        )
        .child(picker.wire_plane(plane))
        .child(picker.wire_hue(hue))
}
