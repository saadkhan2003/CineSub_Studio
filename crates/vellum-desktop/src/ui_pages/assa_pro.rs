//! Enterprise Pro ASSA Designer controls: Broadcast Safe Guides, Live Preview Sample Bar,
//! Generated `.ASS` Inspector, 3D Perspective/Shear & Case Transform, Bilingual/Music/Speaker
//! Track Styling, and Pro Motion & Karaoke Controls.

use super::assa_inspector::color_picker;
use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::{AssColorTarget, State};
use crate::ui_tools::visual_number_control;
use rune::{El, col, row, spacer, text, text_input};
use vellum_core::subtitle::{AssEffect, AssStyleConfig, AssTextTransform, ass_limits};

macro_rules! pro_control {
    ($s:expr, $p:expr, $style:expr, $key:literal, $label:literal, $unit:literal, $field:ident, $limits:ident, $step:literal) => {
        visual_number_control(
            $s,
            $p,
            $key,
            ($label, $unit),
            $style.$field as f64,
            AssStyleConfig::default().$field as f64,
            *ass_limits::$limits.start() as f64..=*ass_limits::$limits.end() as f64,
            $step,
            |s, value| {
                s.settings.ass_style.$field = value as _;
                s.settings_dirty = true;
                s.mark_project_unsaved();
            },
        )
    };
}

/// Live custom sample text bar + Broadcast Safe Guides (90%/80%) + `.ASS` Code Inspector toggles.
pub(super) fn custom_preview_sample_bar(s: &State, p: &Palette) -> El {
    let has_custom = !s.ass_sample_text_input.text.trim().is_empty();
    row()
        .key("assa-sample-bar")
        .w_full()
        .gap(5.0)
        .center_y()
        .child(
            text_input(&s.ass_sample_text_input, p.font_small())
                .key("as-sample-txt")
                .label("Preview Text")
                .placeholder(
                    "Type custom test text (Urdu, RTL, 2-line, long sentence)...",
                    p.fg_muted,
                )
                .color(p.fg)
                .grow(1.0)
                .h(p.sz(28.0))
                .px(8.0)
                .py(4.0)
                .radius(p.r_sm)
                .fill(p.input_bg)
                .border(1.0, p.border)
                .focus_border(p.ring)
                .on_edit(|s: &mut State| &mut s.ass_sample_text_input),
        )
        .child(if has_custom {
            ui::button_sm(p, "as-sample-clr", "Clear", BtnVariant::Ghost)
                .px(7.0)
                .help("Return preview to live cue at playhead")
                .on_press(|s: &mut State| s.ass_sample_text_input.replace_text(""))
        } else {
            rune::el()
        })
        .child(
            ui::button_sm(
                p,
                "as-safe-guides",
                "Safe Guides",
                if s.ass_show_safe_guides {
                    BtnVariant::AccentSoft
                } else {
                    BtnVariant::Outline
                },
            )
            .px(8.0)
            .help("Toggle Broadcast Action-Safe (90%), Title-Safe (80%) & Center Crosshair")
            .on_press(|s: &mut State| s.ass_show_safe_guides = !s.ass_show_safe_guides),
        )
        .child(
            ui::button_sm(
                p,
                "as-code-toggle",
                ".ASS Code",
                if s.ass_show_code_preview {
                    BtnVariant::AccentSoft
                } else {
                    BtnVariant::Outline
                },
            )
            .px(8.0)
            .help("Inspect the live generated [V4+ Styles] ASSA definition")
            .on_press(|s: &mut State| {
                s.ass_show_code_preview =
                    !(s.ass_show_code_preview && s.assa_tab == crate::state::AssaDesignTab::Styles);
                if s.ass_show_code_preview {
                    s.open_assa_tab(crate::state::AssaDesignTab::Styles);
                }
            }),
        )
}

/// Live generated ASS style definition for the style library.
pub(super) fn ass_code_inspector_card(s: &State, p: &Palette, style: &AssStyleConfig) -> El {
    if !s.ass_show_code_preview {
        return rune::el();
    }
    let code = style.preview_style_lines();
    let code_copy = code.clone();
    ui::card_padded(p, "assa-code-card", 12.0)
        .w_full()
        .gap(8.0)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(6.0)
                .child(
                    text("Generated [V4+ Styles] Definition")
                        .font(p.font_h2())
                        .color(p.fg),
                )
                .child(spacer())
                .child(
                    ui::button_sm(p, "as-copy-code", "Copy .ASS", BtnVariant::Outline).on_press(
                        move |s: &mut State, tx: &mut rune::Tx| {
                            tx.copy(code_copy.clone());
                            s.toast = Some(
                                "Copied generated [V4+ Styles] line to clipboard.".to_string(),
                            );
                        },
                    ),
                ),
        )
        .child(
            rune::el()
                .w_full()
                .padding(8.0)
                .radius(p.r_sm)
                .fill(p.input_bg)
                .border(1.0, p.border)
                .child(
                    text(code)
                        .font(p.font_mono_sm())
                        .color(p.fg_secondary)
                        .w_full()
                        .wrap_anywhere(),
                ),
        )
}

/// Pro 3D Perspective (`\frx`, `\fry`), Faux-Italic Shear (`\fax`, `\fay`), and Text Case Transform card.
pub(super) fn card_3d_transform_and_case(s: &State, p: &Palette, style: &AssStyleConfig) -> El {
    let has_3d = style.tilt_x.abs() > 0.05
        || style.tilt_y.abs() > 0.05
        || style.shear_x.abs() > 0.005
        || style.shear_y.abs() > 0.005
        || style.text_transform != AssTextTransform::None;

    let mut case_row = row().w_full().gap(4.0);
    for &tf in AssTextTransform::ALL {
        let active = style.text_transform == tf;
        case_row = case_row.child(
            ui::button_sm(
                p,
                format!("as-case-{}", tf.label()),
                tf.label(),
                if active {
                    BtnVariant::Primary
                } else {
                    BtnVariant::Outline
                },
            )
            .grow(1.0)
            .help("Non-destructive visual case transform applied at render/export time")
            .on_press(move |s: &mut State| {
                s.settings.ass_style.text_transform = tf;
                s.settings_dirty = true;
                s.mark_project_unsaved();
            }),
        );
    }

    ui::card_padded(p, "assa-3d-card", 14.0)
        .w_full()
        .gap(8.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    text("3D Perspective, Slant & Case Transform")
                        .font(p.font_h2())
                        .color(p.fg),
                )
                .child(
                    ui::button_sm(
                        p,
                        "as-3d-reset",
                        "Reset 3D",
                        if has_3d {
                            BtnVariant::Outline
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .px(8.0)
                    .on_press(|s: &mut State| {
                        s.push_design_undo("Reset 3D Transform");
                        s.settings.ass_style.tilt_x = 0.0;
                        s.settings.ass_style.tilt_y = 0.0;
                        s.settings.ass_style.shear_x = 0.0;
                        s.settings.ass_style.shear_y = 0.0;
                        s.settings.ass_style.text_transform = AssTextTransform::None;
                        s.settings_dirty = true;
                        s.mark_project_unsaved();
                    }),
                ),
        )
        .child(ui::section_label(
            p,
            "TEXT CASE TRANSFORM (NON-DESTRUCTIVE)",
        ))
        .child(case_row)
        .child(ui::inspector_row(
            p,
            "as-3d-tilt",
            "3D Tilt X / Y",
            "Perspective pitch & yaw (\\frx & \\fry)",
            row()
                .gap(6.0)
                .child(pro_control!(
                    s,
                    p,
                    style,
                    "as-frx-st",
                    "3D Tilt X",
                    "X°",
                    tilt_x,
                    TILT,
                    1.0
                ))
                .child(pro_control!(
                    s,
                    p,
                    style,
                    "as-fry-st",
                    "3D Tilt Y",
                    "Y°",
                    tilt_y,
                    TILT,
                    1.0
                )),
        ))
        .child(ui::inspector_row(
            p,
            "as-3d-shear",
            "Slant / Shear X / Y",
            "Faux-italic slant even on Nastaleeq / Regular fonts (\\fax & \\fay)",
            row()
                .gap(6.0)
                .child(pro_control!(
                    s,
                    p,
                    style,
                    "as-fax-st",
                    "Horizontal Slant",
                    "X",
                    shear_x,
                    SHEAR,
                    0.02
                ))
                .child(pro_control!(
                    s,
                    p,
                    style,
                    "as-fay-st",
                    "Vertical Shear",
                    "Y",
                    shear_y,
                    SHEAR,
                    0.02
                )),
        ))
}

/// Bilingual Secondary Track, Music Track & Speaker Color-Coding card.
pub(super) fn card_bilingual_and_tracks(
    s: &State,
    p: &Palette,
    style: &AssStyleConfig,
    hex_field_fn: impl Fn(&State, &Palette, AssColorTarget, (u8, u8, u8)) -> El,
) -> El {
    ui::card_padded(p, "assa-tracks-card", 14.0)
        .w_full()
        .gap(8.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(text("Bilingual, Music & Speaker Tracks").font(p.font_h2()).color(p.fg))
                .child(ui::badge(
                    p,
                    format!("Tr {}%", style.translation_scale_pct),
                    BadgeVariant::Outline,
                )),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(hex_field_fn(s, p, AssColorTarget::Translation, style.resolved_translation_rgb()))
                .child(hex_field_fn(s, p, AssColorTarget::Music, style.resolved_music_rgb())),
        )
        .child(
            s.ass_color_target
                .filter(|t| matches!(t, AssColorTarget::Translation | AssColorTarget::Music))
                .map_or_else(rune::el, |target| {
                    let rgb = if target == AssColorTarget::Translation {
                        style.resolved_translation_rgb()
                    } else {
                        style.resolved_music_rgb()
                    };
                    color_picker(p, target, rgb, s.ass_color_hue)
                }),
        )
        .child(ui::inspector_row(
            p,
            "as-tr-metrics",
            "Translation Size / Track Gap",
            "Relative scale (%) & vertical spacing between tracks in Bilingual mode",
            row()
                .gap(6.0)
                .child(pro_control!(s, p, style, "as-trsc-st", "Translation Scale", "%", translation_scale_pct, TRANSLATION_SCALE, 2.0))
                .child(pro_control!(s, p, style, "as-trgap-st", "Bilingual Gap", "px", bilingual_gap_px, BILINGUAL_GAP, 2.0)),
        ))
        .child(
            row()
                .w_full()
                .gap(4.0)
                .child(
                    ui::button_sm(
                        p,
                        "as-tr-pos",
                        if style.translation_below {
                            "Translation: Below"
                        } else {
                            "Translation: Above"
                        },
                        BtnVariant::Outline,
                    )
                    .grow(1.0)
                    .help("Choose whether the Translation track sits above or below the Original track")
                    .on_press(|s: &mut State| {
                        s.settings.ass_style.translation_below = !s.settings.ass_style.translation_below;
                        s.settings_dirty = true;
                        s.mark_project_unsaved();
                    }),
                )
                .child(
                    ui::button_sm(
                        p,
                        "as-mus-notes",
                        if style.music_notes_wrap { "♪ Wrap Notes: ON" } else { "♪ Wrap Notes: OFF" },
                        if style.music_notes_wrap { BtnVariant::AccentSoft } else { BtnVariant::Outline },
                    )
                    .grow(1.0)
                    .help("Automatically frame music cues with ♪ ... ♪ icons")
                    .on_press(|s: &mut State| {
                        s.settings.ass_style.music_notes_wrap = !s.settings.ass_style.music_notes_wrap;
                        s.settings_dirty = true;
                        s.mark_project_unsaved();
                    }),
                )
                .child(
                    ui::button_sm(
                        p,
                        "as-spk-color",
                        if style.color_code_speakers { "Speaker Colors: ON" } else { "Speaker Colors: OFF" },
                        if style.color_code_speakers { BtnVariant::AccentSoft } else { BtnVariant::Outline },
                    )
                    .grow(1.0)
                    .help("Automatically color-code distinct diarized character names in .ASS output")
                    .on_press(|s: &mut State| {
                        s.settings.ass_style.color_code_speakers = !s.settings.ass_style.color_code_speakers;
                        s.settings_dirty = true;
                        s.mark_project_unsaved();
                    }),
                ),
        )
}

/// Pro Motion Effects, Fade In/Out Timing, Edge Softness (`\be`) & Karaoke Controls card.
pub(super) fn card_motion_and_karaoke(
    s: &State,
    p: &Palette,
    style: &AssStyleConfig,
    hex_field_fn: impl Fn(&State, &Palette, AssColorTarget, (u8, u8, u8)) -> El,
) -> El {
    let mut fx_grid = col().w_full().gap(4.0);
    for chunk in AssEffect::ALL.chunks(4) {
        let mut r = row().w_full().gap(4.0);
        for &fx in chunk {
            let active = style.effect == fx;
            r = r.child(
                ui::button_sm(
                    p,
                    format!("as-fx-{}", fx.label()),
                    fx.label(),
                    if active {
                        BtnVariant::Primary
                    } else {
                        BtnVariant::Outline
                    },
                )
                .grow(1.0)
                .on_press(move |s: &mut State| {
                    s.settings.ass_style.effect = fx;
                    s.settings_dirty = true;
                    s.mark_project_unsaved();
                }),
            );
        }
        fx_grid = fx_grid.child(r);
    }

    let mut card = ui::card_padded(p, "assa-fx-card", 14.0)
        .w_full()
        .gap(8.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    text("Motion Effects, Timing & Karaoke")
                        .font(p.font_h2())
                        .color(p.fg),
                )
                .child(ui::badge(p, style.effect.label(), BadgeVariant::Accent)),
        )
        .child(fx_grid)
        .child(ui::inspector_row(
            p,
            "as-fade-ms",
            "Fade-In / Fade-Out",
            "Transition timing in milliseconds (\\fad)",
            row()
                .gap(6.0)
                .child(pro_control!(
                    s,
                    p,
                    style,
                    "as-fin-st",
                    "Fade In",
                    "ms",
                    fade_in_ms,
                    FADE_MS,
                    20.0
                ))
                .child(pro_control!(
                    s,
                    p,
                    style,
                    "as-fout-st",
                    "Fade Out",
                    "ms",
                    fade_out_ms,
                    FADE_MS,
                    20.0
                )),
        ))
        .child(ui::inspector_row(
            p,
            "as-edge-be",
            "Edge Anti-Alias Softness",
            "ASS \\be border softening passes (great for clean Anime/Broadcast edges)",
            pro_control!(
                s,
                p,
                style,
                "as-be-st",
                "Edge Blur",
                "be",
                edge_blur,
                EDGE_BLUR,
                1.0
            ),
        ));

    if style.effect == AssEffect::Karaoke {
        card = card
            .child(ui::separator(p))
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .center_y()
                    .child(
                        col()
                            .grow(1.0)
                            .gap(4.0)
                            .child(ui::section_label(p, "KARAOKE SWEEP MODE"))
                            .child(
                                row()
                                    .w_full()
                                    .gap(4.0)
                                    .child(
                                        ui::button_sm(
                                            p,
                                            "as-kar-kf",
                                            "Smooth Sweep (\\kf)",
                                            if style.karaoke_smooth {
                                                BtnVariant::Primary
                                            } else {
                                                BtnVariant::Outline
                                            },
                                        )
                                        .grow(1.0)
                                        .on_press(
                                            |s: &mut State| {
                                                s.settings.ass_style.karaoke_smooth = true;
                                                s.settings_dirty = true;
                                                s.mark_project_unsaved();
                                            },
                                        ),
                                    )
                                    .child(
                                        ui::button_sm(
                                            p,
                                            "as-kar-k",
                                            "Word Jump (\\k)",
                                            if !style.karaoke_smooth {
                                                BtnVariant::Primary
                                            } else {
                                                BtnVariant::Outline
                                            },
                                        )
                                        .grow(1.0)
                                        .on_press(
                                            |s: &mut State| {
                                                s.settings.ass_style.karaoke_smooth = false;
                                                s.settings_dirty = true;
                                                s.mark_project_unsaved();
                                            },
                                        ),
                                    ),
                            ),
                    )
                    .child(
                        hex_field_fn(
                            s,
                            p,
                            AssColorTarget::KaraokeSecondary,
                            style.resolved_karaoke_secondary_rgb(),
                        )
                        .w(p.sz(140.0)),
                    ),
            )
            .child(
                s.ass_color_target
                    .filter(|t| *t == AssColorTarget::KaraokeSecondary)
                    .map_or_else(rune::el, |target| {
                        color_picker(
                            p,
                            target,
                            style.resolved_karaoke_secondary_rgb(),
                            s.ass_color_hue,
                        )
                    }),
            );
    }

    card
}

/// 1-click Shadow Direction & Feel presets (`Off`, `Soft`, `Drop`, `Hard`, `Halo`).
pub(super) fn shadow_preset_row(p: &Palette) -> El {
    row()
        .key("as-sh-presets")
        .w_full()
        .gap(4.0)
        .center_y()
        .child(text("Presets").font(p.font_micro()).color(p.fg_muted))
        .child(
            ui::button_sm(p, "as-shp-off", "Off", BtnVariant::Outline)
                .grow(1.0)
                .on_press(|s: &mut State| {
                    s.settings.ass_style.shadow_depth = 0.0;
                    s.settings.ass_style.shadow_x = 0.0;
                    s.settings.ass_style.shadow_y = 0.0;
                    s.settings.ass_style.shadow_opacity_pct = 0;
                    s.settings_dirty = true;
                    s.mark_project_unsaved();
                }),
        )
        .child(
            ui::button_sm(p, "as-shp-soft", "Soft", BtnVariant::Outline)
                .grow(1.0)
                .on_press(|s: &mut State| {
                    s.settings.ass_style.shadow_depth = 2.0;
                    s.settings.ass_style.shadow_x = 0.0;
                    s.settings.ass_style.shadow_y = 2.5;
                    s.settings.ass_style.shadow_opacity_pct = 62;
                    s.settings.ass_style.blur = 0.6;
                    s.settings_dirty = true;
                    s.mark_project_unsaved();
                }),
        )
        .child(
            ui::button_sm(p, "as-shp-drop", "Classic Drop", BtnVariant::Outline)
                .grow(1.0)
                .on_press(|s: &mut State| {
                    s.settings.ass_style.shadow_depth = 2.5;
                    s.settings.ass_style.shadow_x = 2.5;
                    s.settings.ass_style.shadow_y = 2.5;
                    s.settings.ass_style.shadow_opacity_pct = 78;
                    s.settings.ass_style.blur = 0.0;
                    s.settings_dirty = true;
                    s.mark_project_unsaved();
                }),
        )
        .child(
            ui::button_sm(p, "as-shp-hard", "Hard 3D", BtnVariant::Outline)
                .grow(1.0)
                .on_press(|s: &mut State| {
                    s.settings.ass_style.shadow_depth = 4.0;
                    s.settings.ass_style.shadow_x = 4.0;
                    s.settings.ass_style.shadow_y = 4.0;
                    s.settings.ass_style.shadow_opacity_pct = 92;
                    s.settings.ass_style.blur = 0.0;
                    s.settings_dirty = true;
                    s.mark_project_unsaved();
                }),
        )
        .child(
            ui::button_sm(p, "as-shp-halo", "Halo", BtnVariant::Outline)
                .grow(1.0)
                .on_press(|s: &mut State| {
                    s.settings.ass_style.shadow_depth = 3.0;
                    s.settings.ass_style.shadow_x = 0.0;
                    s.settings.ass_style.shadow_y = 0.0;
                    s.settings.ass_style.shadow_opacity_pct = 75;
                    s.settings.ass_style.blur = 2.8;
                    s.settings_dirty = true;
                    s.mark_project_unsaved();
                }),
        )
}
