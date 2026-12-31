use super::assa_pro::{
    ass_code_inspector_card, card_3d_transform_and_case, card_bilingual_and_tracks,
    card_motion_and_karaoke, custom_preview_sample_bar, shadow_preset_row,
};
use super::stage::wysiwyg_stage;
use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::{AssCanvasTool, AssColorTarget, AssaBgMode, AssaDesignTab, NavPage, State};
use crate::ui::icons::Icon;
use crate::ui::video_scrubber_bar;
use crate::ui_tools::{style_logo_tab, visual_number_control, visual_optional_number_control};
use rune::{Color, Cursor, El, ScrollSpec, col, el, row, spacer, text, text_input};
use rune_headless::{Hsv, color_picker::ColorPicker};
use vellum_core::edit::{LogoPlacementMode, LogoPosition};
use vellum_core::subtitle::{
    AssAlignment, AssBorderStyle, AssColorPreset, ass_limits, format_short_ts,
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

// ─── Page A: Full Visual .ASS Subtitle Designer Studio ───────────────────────

pub fn page_assa_designer(s: &State, p: &Palette) -> El {
    // Include in-progress Font / #HEX text edits so the generated ASSA definition and every
    // preview on this page update immediately on the same frame as typing.
    let live_style = s.live_ass_style();
    let style = &live_style;
    let is_logo_tab = s.assa_tab == AssaDesignTab::LogoWatermark;
    let (vw, vh) = s.video_size;
    let (lx, ly, lw, lh) = s.settings.logo.resolve_rect(vw, vh, s.logo_aspect);
    let logo_active = s.settings.logo.enabled && !s.settings.logo.logo_path.trim().is_empty();

    // Custom saved user presets
    let mut custom_list = col().w_full();
    if s.settings.saved_ass_presets.is_empty() {
        custom_list = custom_list.child(
            text("Save a style to reuse it across episodes.")
                .font(p.font_small())
                .color(p.fg_muted)
                .w_full()
                .wrap(),
        );
    } else {
        for (idx, preset) in s.settings.saved_ass_presets.iter().enumerate() {
            custom_list = custom_list
                .child(
                    row()
                        .key(format!("as-mypre-{idx}"))
                        .w_full()
                        .px(4.0)
                        .py(6.0)
                        .gap(8.0)
                        .center_y()
                        .hover_fill(p.hover)
                        .radius(p.r_sm)
                        .child(
                            text(preset.name.clone())
                                .font(p.font_label())
                                .color(p.fg)
                                .grow(1.0),
                        )
                        .child(
                            text(format!(
                                "{} · {}px",
                                preset.style.font_name, preset.style.font_size
                            ))
                            .font(p.font_mono_sm())
                            .color(p.fg_muted),
                        )
                        .child(
                            ui::button_sm(
                                p,
                                format!("as-my-load-{idx}"),
                                "Apply",
                                BtnVariant::AccentSoft,
                            )
                            .on_press(move |s: &mut State| s.apply_custom_ass_preset(idx)),
                        )
                        .child(
                            ui::button_sm(p, format!("as-my-del-{idx}"), "×", BtnVariant::Ghost)
                                .on_press(move |s: &mut State| s.delete_custom_ass_preset(idx)),
                        ),
                )
                .child(ui::separator(p));
        }
    }

    // Left column: Live 16:9 Cinema Stage + Presets + Live [V4+ Styles] ASS Code
    let left_col = col()
        .key("assa-left-col")
        .grow(1.15)
        .min_w(0.0)
        .h_full()
        .gap(12.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .child(
            ui::card_padded(p, "assa-preview-card", 14.0)
                .w_full()
                .gap(10.0)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(8.0)
                        .child(
                            text(if is_logo_tab {
                                "Interactive 1:1 Video Canvas"
                            } else {
                                "Live .ASS & Logo Preview"
                            })
                            .font(p.font_h2())
                            .color(p.fg),
                        )
                        .child(spacer())
                        .child(if is_logo_tab {
                            ui::badge(
                                p,
                                format!("X:{lx}  Y:{ly}  {lw}×{lh}px"),
                                BadgeVariant::Accent,
                            )
                        } else {
                            row()
                                .gap(4.0)
                                .child(
                                    ui::button_sm(
                                        p,
                                        "as-pv-dlg",
                                        "Dialogue",
                                        if !s.ass_preview_music {
                                            BtnVariant::Primary
                                        } else {
                                            BtnVariant::Outline
                                        },
                                    )
                                    .on_press(|s: &mut State| s.ass_preview_music = false),
                                )
                                .child(
                                    ui::button_sm(
                                        p,
                                        "as-pv-mus",
                                        "♪ Music",
                                        if s.ass_preview_music {
                                            BtnVariant::AccentSoft
                                        } else {
                                            BtnVariant::Outline
                                        },
                                    )
                                    .on_press(|s: &mut State| s.ass_preview_music = true),
                                )
                                .child(
                                    ui::button_sm(
                                        p,
                                        "as-pv-trk-orig",
                                        s.source_lang_code(),
                                        if s.settings.burn_track_mode
                                            == vellum_core::subtitle::BurnTrackMode::OriginalOnly
                                        {
                                            BtnVariant::Primary
                                        } else {
                                            BtnVariant::Outline
                                        },
                                    )
                                    .on_press(|s: &mut State| {
                                        s.settings.burn_track_mode =
                                            vellum_core::subtitle::BurnTrackMode::OriginalOnly;
                                        s.ass_preview_bilingual = false;
                                        s.settings_dirty = true;
                                        s.mark_project_unsaved();
                                    }),
                                )
                                .child(
                                    ui::button_sm(
                                        p,
                                        "as-pv-trk-tr",
                                        s.settings.target_lang.code().to_ascii_uppercase(),
                                        if s.settings.burn_track_mode
                                            == vellum_core::subtitle::BurnTrackMode::TranslatedOnly
                                        {
                                            BtnVariant::Primary
                                        } else {
                                            BtnVariant::Outline
                                        },
                                    )
                                    .on_press(|s: &mut State| {
                                        s.settings.burn_track_mode =
                                            vellum_core::subtitle::BurnTrackMode::TranslatedOnly;
                                        s.ass_preview_bilingual = false;
                                        s.settings_dirty = true;
                                        s.mark_project_unsaved();
                                    }),
                                )
                                .child(
                                    ui::button_sm(
                                        p,
                                        "as-pv-trk-both",
                                        "Both",
                                        if s.settings.burn_track_mode
                                            == vellum_core::subtitle::BurnTrackMode::Bilingual
                                        {
                                            BtnVariant::AccentSoft
                                        } else {
                                            BtnVariant::Outline
                                        },
                                    )
                                    .on_press(|s: &mut State| {
                                        s.settings.burn_track_mode =
                                            vellum_core::subtitle::BurnTrackMode::Bilingual;
                                        s.ass_preview_bilingual = true;
                                        s.settings_dirty = true;
                                        s.mark_project_unsaved();
                                    }),
                                )
                        }),
                )
                .child(wysiwyg_stage(
                    s,
                    p,
                    "assa-pv",
                    is_logo_tab,
                    !is_logo_tab,
                    Some(s.ass_preview_music),
                    Some(
                        s.settings.burn_track_mode == vellum_core::subtitle::BurnTrackMode::Bilingual,
                    ),
                ))
                .child({
                    let has_media = !s.input_path.text.trim().is_empty();
                    let has_cues = !s.segments.is_empty();
                    let dur_s = s.effective_duration_s().max(0.1);
                    let is_playing = s.player.as_ref().is_some_and(|pl| pl.is_playing());
                    let can_set_logo_time =
                        is_logo_tab && has_media && s.settings.logo.enabled && s.logo_pixels.is_some();
                    col()
                        .key("assa-video-transport")
                        .w_full()
                        .gap(4.0)
                        .child(video_scrubber_bar(
                            p,
                            "assa-pv-scrub",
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
                                    ui::button_sm(p, "as-tr-b5", "−5s", BtnVariant::Ghost)
                                        .px(6.0)
                                        .on_press(|s: &mut State| s.seek_player_delta_s(-5.0)),
                                )
                                .child(
                                    ui::button_sm(p, "as-tr-bf", "−1f", BtnVariant::Ghost)
                                        .px(6.0)
                                        .on_press(|s: &mut State| s.step_player_frames(-1)),
                                )
                                .child(
                                    ui::button_sm_icon(
                                        p,
                                        "as-tr-play",
                                        if is_playing { Icon::Pause } else { Icon::Play },
                                        "",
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
                                    .w(p.sz(32.0))
                                    .h(p.sz(32.0))
                                    .radius(p.sz(16.0))
                                    .px(0.0)
                                    .on_press(|s: &mut State| s.toggle_play()),
                                )
                                .child(
                                    ui::button_sm(p, "as-tr-ff", "+1f", BtnVariant::Ghost)
                                        .px(6.0)
                                        .on_press(|s: &mut State| s.step_player_frames(1)),
                                )
                                .child(
                                    ui::button_sm(p, "as-tr-f5", "+5s", BtnVariant::Ghost)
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
                                .child(if can_set_logo_time {
                                    row()
                                        .gap(4.0)
                                        .child(
                                            ui::button_sm(
                                                p,
                                                "lg-playhead-start",
                                                "Set Start",
                                                BtnVariant::Outline,
                                            )
                                            .help("Start the logo overlay at the preview playhead")
                                            .on_press(|s: &mut State| {
                                                s.set_overlay_time_at_playhead(false)
                                            }),
                                        )
                                        .child(
                                            ui::button_sm(
                                                p,
                                                "lg-playhead-end",
                                                "Set End",
                                                BtnVariant::Outline,
                                            )
                                            .help("End the logo overlay at the preview playhead")
                                            .on_press(|s: &mut State| {
                                                s.set_overlay_time_at_playhead(true)
                                            }),
                                        )
                                } else {
                                    row()
                                        .gap(4.0)
                                        .child(
                                            ui::button_sm(
                                                p,
                                                "as-tr-prev-cue",
                                                "◀ Cue",
                                                if has_cues {
                                                    BtnVariant::Outline
                                                } else {
                                                    BtnVariant::Disabled
                                                },
                                            )
                                            .on_press(|s: &mut State| s.step_export_preview_cue(-1)),
                                        )
                                        .child(
                                            ui::button_sm(
                                                p,
                                                "as-tr-next-cue",
                                                "Cue ▶",
                                                if has_cues {
                                                    BtnVariant::Outline
                                                } else {
                                                    BtnVariant::Disabled
                                                },
                                            )
                                            .on_press(|s: &mut State| s.step_export_preview_cue(1)),
                                        )
                                }),
                        )
                })
                .child(if is_logo_tab {
                    row()
                        .w_full()
                        .gap(5.0)
                        .center_y()
                        .child(ui::section_label(p, "SNAP LOGO"))
                        .child(
                            ui::button_sm(p, "lg-snap-tl", "Top-Left", BtnVariant::Outline)
                                .on_press(|s: &mut State| {
                                    s.settings.logo.placement_mode = LogoPlacementMode::Anchor;
                                    s.settings.logo.position = LogoPosition::TopLeft;
                                    s.sync_logo_inputs_from_settings();
                                    s.settings_dirty = true;
                                }),
                        )
                        .child(
                            ui::button_sm(p, "lg-snap-tr", "Top-Right", BtnVariant::Outline)
                                .on_press(|s: &mut State| {
                                    s.settings.logo.placement_mode = LogoPlacementMode::Anchor;
                                    s.settings.logo.position = LogoPosition::TopRight;
                                    s.sync_logo_inputs_from_settings();
                                    s.settings_dirty = true;
                                }),
                        )
                        .child(
                            ui::button_sm(p, "lg-snap-bl", "Bottom-Left", BtnVariant::Outline)
                                .on_press(|s: &mut State| {
                                    s.settings.logo.placement_mode = LogoPlacementMode::Anchor;
                                    s.settings.logo.position = LogoPosition::BottomLeft;
                                    s.sync_logo_inputs_from_settings();
                                    s.settings_dirty = true;
                                }),
                        )
                        .child(
                            ui::button_sm(p, "lg-snap-br", "Bottom-Right", BtnVariant::Outline)
                                .on_press(|s: &mut State| {
                                    s.settings.logo.placement_mode = LogoPlacementMode::Anchor;
                                    s.settings.logo.position = LogoPosition::BottomRight;
                                    s.sync_logo_inputs_from_settings();
                                    s.settings_dirty = true;
                                }),
                        )
                        .child(
                            ui::button_sm(p, "lg-snap-c", "Center", BtnVariant::Outline)
                                .on_press(|s: &mut State| {
                                    s.settings.logo.placement_mode = LogoPlacementMode::Anchor;
                                    s.settings.logo.position = LogoPosition::Center;
                                    s.sync_logo_inputs_from_settings();
                                    s.settings_dirty = true;
                                }),
                        )
                        .child(spacer())
                        .child(
                            ui::button_sm_icon(
                                p,
                                "lg-design-undo",
                                Icon::Undo,
                                "",
                                if s.design_undo_stack.is_empty() {
                                    BtnVariant::Disabled
                                } else {
                                    BtnVariant::Outline
                                },
                            )
                            .w(p.sz(30.0))
                            .px(0.0)
                            .help("Undo last logo change (Ctrl+Z)")
                            .on_press(|s: &mut State| {
                                s.undo_design();
                            }),
                        )
                        .child(
                            ui::button_sm_icon(
                                p,
                                "lg-design-redo",
                                Icon::Redo,
                                "",
                                if s.design_redo_stack.is_empty() {
                                    BtnVariant::Disabled
                                } else {
                                    BtnVariant::Outline
                                },
                            )
                            .w(p.sz(30.0))
                            .px(0.0)
                            .help("Redo logo change (Ctrl+Y)")
                            .on_press(|s: &mut State| {
                                s.redo_design();
                            }),
                        )
                } else {
                    row()
                        .w_full()
                        .gap(5.0)
                        .center_y()
                        .child(canvas_tool(
                            s,
                            p,
                            AssCanvasTool::Arrange,
                            "Arrange",
                            "Move, resize, stretch and rotate the subtitle",
                        ))
                        .child(canvas_tool(
                            s,
                            p,
                            AssCanvasTool::BoxPadding,
                            "Box",
                            "Adjust background padding on the canvas",
                        ))
                        .child(canvas_tool(
                            s,
                            p,
                            AssCanvasTool::Shadow,
                            "Shadow",
                            "Move the subtitle shadow on the canvas",
                        ))
                        .child(el().w(1.0).h(16.0).fill(p.border))
                        .child({
                            let mut bg_row = row().gap(2.0).center_y();
                            for &bm in AssaBgMode::ALL {
                                bg_row = bg_row.child(
                                    ui::button_sm(
                                        p,
                                        format!("as-bg-{}", bm.label()),
                                        bm.label(),
                                        if s.assa_bg_mode == bm {
                                            BtnVariant::AccentSoft
                                        } else {
                                            BtnVariant::Ghost
                                        },
                                    )
                                    .px(6.0)
                                    .help(
                                        "Test subtitle legibility on Video / Dark Night / Bright Snow / Split canvas",
                                    )
                                    .on_press(move |s: &mut State| s.assa_bg_mode = bm),
                                );
                            }
                            bg_row
                        })
                        .child(spacer())
                        .child(
                            ui::button_sm_icon(
                                p,
                                "as-design-undo",
                                Icon::Undo,
                                "",
                                if s.design_undo_stack.is_empty() {
                                    BtnVariant::Disabled
                                } else {
                                    BtnVariant::Outline
                                },
                            )
                            .w(p.sz(30.0))
                            .px(0.0)
                            .help("Undo last style/position change (Ctrl+Z)")
                            .on_press(|s: &mut State| {
                                s.undo_design();
                            }),
                        )
                        .child(
                            ui::button_sm_icon(
                                p,
                                "as-design-redo",
                                Icon::Redo,
                                "",
                                if s.design_redo_stack.is_empty() {
                                    BtnVariant::Disabled
                                } else {
                                    BtnVariant::Outline
                                },
                            )
                            .w(p.sz(30.0))
                            .px(0.0)
                            .help("Redo style/position change (Ctrl+Y)")
                            .on_press(|s: &mut State| {
                                s.redo_design();
                            }),
                        )
                        .child(
                            ui::button_sm(
                                p,
                                "as-reset-position",
                                "Reset Pos",
                                if style.position_offset() == (0, 0) {
                                    BtnVariant::Disabled
                                } else {
                                    BtnVariant::Outline
                                },
                            )
                            .px(8.0)
                            .help("Reset subtitle canvas position offset to 0,0 (R)")
                            .on_press(|s: &mut State| {
                                if s.settings.ass_style.position_offset() != (0, 0) {
                                    s.push_design_undo("Reset Position");
                                    s.settings.ass_style.set_position_offset(0, 0);
                                    s.settings_dirty = true;
                                    s.mark_project_unsaved();
                                }
                            }),
                        )
                        .child(
                            ui::button_sm(p, "as-reset-style", "Reset", BtnVariant::Outline)
                                .px(9.0)
                                .help("Reset all .ASS typography, colors & box settings to default (Ctrl+Z to undo)")
                                .on_press(|s: &mut State| s.reset_ass_style_defaults()),
                        )
                })
                .child(if !is_logo_tab {
                    custom_preview_sample_bar(s, p)
                } else {
                    el()
                })
                .child(
                    text(if is_logo_tab {
                        "Drag the logo to move it. Corners resize and the round handle rotates. Press Tab to switch back to ASSA Subtitles."
                    } else {
                        match s.ass_canvas_tool {
                            Some(AssCanvasTool::Arrange) => "Drag the subtitle to move it. Corners resize, side handles stretch, and the round handle rotates.",
                            Some(AssCanvasTool::BoxPadding) => "Drag the square to adjust the box padding horizontally and vertically.",
                            Some(AssCanvasTool::Shadow) => "Drag on the subtitle to move its shadow.",
                            None => "Choose a tool to edit the subtitle on the video, or switch to Logo Watermark (Tab).",
                        }
                    })
                    .font(p.font_micro())
                    .color(p.fg_muted)
                    .w_full()
                    .wrap(),
                ),
        )
        .child(if !is_logo_tab {
            ass_code_inspector_card(s, p, style)
        } else {
            el()
        })
        .child({
            let builtins = vellum_core::subtitle::AssStyleConfig::builtin_commercial_presets();
            let mut b_grid = col().w_full().gap(5.0);
            for (ci, chunk) in builtins.chunks(4).enumerate() {
                let mut b_row = row().w_full().gap(5.0);
                for (bi, (bname, bdesc, bstyle)) in chunk.iter().enumerate() {
                    let bname_s = (*bname).to_string();
                    let style_c = bstyle.clone();
                    b_row = b_row.child(
                        ui::button_sm(
                            p,
                            format!("as-builtin-{ci}-{bi}"),
                            *bname,
                            BtnVariant::Outline,
                        )
                        .grow(1.0)
                        .help(*bdesc)
                        .on_press(move |s: &mut State| {
                            s.apply_builtin_ass_preset(&bname_s, style_c.clone());
                        }),
                    );
                }
                b_grid = b_grid.child(b_row);
            }
            ui::card_padded(p, "assa-presets-card", 14.0)
                .w_full()
                .gap(10.0)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(6.0)
                        .child(text("Commercial Presets & My Styles").font(p.font_h2()).color(p.fg))
                        .child(spacer())
                        .child(
                            ui::button_sm(p, "as-imp-tpl", "Import .ASS", BtnVariant::Outline)
                                .on_press(|s: &mut State| s.pick_import_ass_template()),
                        )
                        .child(
                            ui::button_sm(p, "as-exp-tpl", "Export .ASS", BtnVariant::Outline)
                                .on_press(|s: &mut State| s.pick_export_ass_template()),
                        ),
                )
                .child(b_grid)
                .child(ui::separator(p))
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .child(
                            text_input(&s.ass_preset_name_input, p.font_small())
                                .key("as-save-name")
                                .label("Style name")
                                .placeholder("Save current look as My Style...", p.fg_muted)
                                .color(p.fg)
                                .grow(1.0)
                                .h(p.sz(30.0))
                                .px(8.0)
                                .py(5.0)
                                .radius(p.r_sm)
                                .fill(p.input_bg)
                                .border(1.0, p.border)
                                .focus_border(p.ring)
                                .on_edit(|s: &mut State| &mut s.ass_preset_name_input),
                        )
                        .child(
                            ui::button_sm(p, "as-save-pre", "Save My Style", BtnVariant::Primary)
                                .on_press(|s: &mut State| s.save_custom_ass_preset()),
                        ),
                )
                .child(custom_list)
        })
        .child(el().h(8.0));

    // Right column: Full self-design ASSA controls (Font Picker, Colors & Swatches, 9-Pt Alignment, Box/Outline, Effects)
    let rec_font = s.settings.target_lang.default_font();
    let rec_label = format!(
        "{rec_font} ({} Recommended)",
        s.settings.target_lang.short_code()
    );
    let mut font_chips = col().w_full().gap(4.0).child(
        ui::button_sm(
            p,
            "as-font-rec",
            rec_label,
            if style.font_name.eq_ignore_ascii_case(rec_font) {
                BtnVariant::Primary
            } else {
                BtnVariant::Outline
            },
        )
        .w_full()
        .h(p.sz(28.0))
        .help("Use the recommended broadcast font for the active target language")
        .on_press(move |s: &mut State| s.set_ass_font(rec_font)),
    );
    let font_query = s.ass_font_input.text.trim().to_ascii_lowercase();
    let is_exact_font = s
        .system_fonts
        .iter()
        .any(|f| f.eq_ignore_ascii_case(font_query.trim()));
    let other_fonts: Vec<_> = s
        .system_fonts
        .iter()
        .filter(|name| !name.eq_ignore_ascii_case(rec_font))
        .filter(|name| {
            font_query.is_empty()
                || is_exact_font
                || name.to_ascii_lowercase().contains(&font_query)
        })
        .take(12)
        .collect();
    for chunk in other_fonts.chunks(3) {
        let mut r = row().w_full().gap(4.0);
        for fname in chunk {
            let active = style.font_name.eq_ignore_ascii_case(fname);
            let f_clone = (*fname).clone();
            r = r.child(
                ui::button_sm(
                    p,
                    format!("as-fnt-{fname}"),
                    fname.as_str(),
                    if active {
                        BtnVariant::Primary
                    } else {
                        BtnVariant::Outline
                    },
                )
                .grow(1.0)
                .on_press(move |s: &mut State| s.set_ass_font(&f_clone)),
            );
        }
        font_chips = font_chips.child(r);
    }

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

    let tab_switcher = row()
        .key("assa-mode-tabs")
        .w_full()
        .padding(3.0)
        .gap(4.0)
        .radius(18.0)
        .fill(p.input_bg)
        .border(1.0, p.border)
        .child(
            ui::button_sm_icon(
                p,
                "assa-tab-sub",
                Icon::AssaDesigner,
                "ASSA Subtitles",
                if !is_logo_tab {
                    BtnVariant::Primary
                } else {
                    BtnVariant::Ghost
                },
            )
            .grow(1.0)
            .on_press(|s: &mut State| s.assa_tab = AssaDesignTab::SubtitleStyle),
        )
        .child(
            ui::button_sm_icon(
                p,
                "assa-tab-logo",
                Icon::Film,
                if logo_active {
                    "Logo Watermark · ON"
                } else {
                    "Logo Watermark"
                },
                if is_logo_tab {
                    BtnVariant::Primary
                } else {
                    BtnVariant::Ghost
                },
            )
            .grow(1.0)
            .on_press(|s: &mut State| s.assa_tab = AssaDesignTab::LogoWatermark),
        );

    let assa_right_cards = col()
        .key("assa-sub-cards")
        .w_full()
        .gap(12.0)
        .child(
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
                    "Drag the slider or type a value",
                    style_control!(s, p, style, "as-fsz-st", "Font Size", "px", font_size, FONT_SIZE, 2.0),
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
                                if style.bold { BtnVariant::AccentSoft } else { BtnVariant::Outline },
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
                                if style.italic { BtnVariant::AccentSoft } else { BtnVariant::Outline },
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
                                if style.underline { BtnVariant::AccentSoft } else { BtnVariant::Outline },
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
                                if style.strikeout { BtnVariant::AccentSoft } else { BtnVariant::Outline },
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
                    "Horizontal / Vertical Scale",
                    "",
                    row()
                        .gap(6.0)
                        .child(style_control!(s, p, style, "as-scx-st", "Horizontal Scale", "X %", scale_x, SCALE, 5.0))
                        .child(style_control!(s, p, style, "as-scy-st", "Vertical Scale", "Y %", scale_y, SCALE, 5.0)),
                ))
                .child(ui::inspector_row(
                    p,
                    "as-spacing-angle",
                    "Letter Spacing / Rotation",
                    "",
                    row()
                        .gap(6.0)
                        .child(style_control!(s, p, style, "as-sp-st", "Letter Spacing", "px", spacing, SPACING, 0.5))
                        .child(style_control!(s, p, style, "as-angle-st", "Rotation", "°", angle, ANGLE, 0.5)),
                )),
        )
        .child(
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
                                    .child(visual_number_control(s, p, "as-cpl", ("Characters per Line", "ch"), s.settings.max_wrap_chars as f64, 42.0, 24.0..=84.0, 2.0, |s, value| s.set_max_wrap_chars(value as usize)))),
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
                ),
        )
        .child(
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
                        .child(box_bg_swatch(p, "as-bgsw-blk", "#000000", (0, 0, 0), &style.back_color_hex))
                        .child(box_bg_swatch(p, "as-bgsw-obs", "#0B0D14", (11, 13, 20), &style.back_color_hex))
                        .child(box_bg_swatch(p, "as-bgsw-nvy", "#0A1428", (10, 20, 40), &style.back_color_hex))
                        .child(box_bg_swatch(p, "as-bgsw-sep", "#1A120B", (26, 18, 11), &style.back_color_hex))
                        .child(box_bg_swatch(p, "as-bgsw-emr", "#071E17", (7, 30, 23), &style.back_color_hex))
                        .child(box_bg_swatch(p, "as-bgsw-win", "#24090E", (36, 9, 14), &style.back_color_hex)),
                )
                .child(
                    row().w_full().gap(6.0)
                        .child(hex_field(s, p, AssColorTarget::Text, style.resolved_primary_rgb()))
                        .child(hex_field(s, p, AssColorTarget::Outline, style.resolved_outline_rgb()))
                        .child(hex_field(s, p, AssColorTarget::Background, style.resolved_back_rgb()))
                        .child(hex_field(s, p, AssColorTarget::Shadow, style.resolved_shadow_rgb())),
                )
                .child(
                    row().w_full().gap(6.0).center_y()
                        .child(
                            hex_field(s, p, AssColorTarget::BoxBorder, style.resolved_box_border_rgb())
                                .w(p.sz(124.0)),
                        )
                        .child(
                            col().grow(1.0).gap(4.0)
                                .child(ui::inspector_row(
                                    p,
                                    "as-txt-ol-op",
                                    "Text / Outline Opacity",
                                    "",
                                    row()
                                        .gap(6.0)
                                        .child(style_control!(s, p, style, "as-txtop-st", "Text Opacity", "T%", text_opacity_pct, OPACITY, 5.0))
                                        .child(style_control!(s, p, style, "as-olop-st", "Outline Opacity", "O%", outline_opacity_pct, OPACITY, 5.0)),
                                )),
                        ),
                )
                .child(s.ass_color_target.filter(|t| matches!(
                    t,
                    AssColorTarget::Text
                        | AssColorTarget::Outline
                        | AssColorTarget::Background
                        | AssColorTarget::Shadow
                        | AssColorTarget::BoxBorder
                )).map_or_else(el, |target| {
                    let rgb = match target {
                        AssColorTarget::Text => style.resolved_primary_rgb(),
                        AssColorTarget::Outline => style.resolved_outline_rgb(),
                        AssColorTarget::Background => style.resolved_back_rgb(),
                        AssColorTarget::Shadow => style.resolved_shadow_rgb(),
                        _ => style.resolved_box_border_rgb(),
                    };
                    color_picker(p, target, rgb, s.ass_color_hue)
                })),
        )
        .child(
            ui::card_padded(p, "assa-layout-card", 14.0)
                .w_full()
                .gap(10.0)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .justify_between()
                        .child(text("Box, Outline, Shadow & Alignment").font(p.font_h2()).color(p.fg))
                        .child(ui::badge(
                            p,
                            format!("\\an{} · {}", style.alignment.ass_num(), style.border_style.label()),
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
                                s.settings.ass_style.box_full_width =
                                    !s.settings.ass_style.box_full_width;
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
                        .child(style_control!(s, p, style, "as-op-st", "Box Opacity", "%", back_opacity_pct, OPACITY, 5.0))
                        .child(style_control!(s, p, style, "as-brad-st", "Corner Radius", "px", box_radius, BOX_RADIUS, 2.0)),
                ))
                .child(ui::inspector_row(
                    p,
                    "as-box-pad",
                    "Box Padding X / Y",
                    "Horizontal and vertical inset around the subtitle",
                    row()
                        .gap(6.0)
                        .child(style_control!(s, p, style, "as-px-st", "Horizontal Box Padding", "X", box_pad_x, BOX_PAD_X, 2.0))
                        .child(style_control!(s, p, style, "as-py-st", "Vertical Box Padding", "Y", box_pad_y, BOX_PAD_Y, 2.0)),
                ))
                .child(ui::inspector_row(
                    p,
                    "as-ol-bl",
                    "Outline / Box Border / Blur",
                    "",
                    row()
                        .gap(4.0)
                        .child(style_control!(s, p, style, "as-ol-st", "Outline Width", "O", outline_width, OUTLINE, 0.5))
                        .child(style_control!(s, p, style, "as-bb-st", "Box Border", "B", box_border_px, BOX_BORDER, 0.5))
                        .child(style_control!(s, p, style, "as-blur-st", "Blur", "Bl", blur, BLUR, 0.5)),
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
                        .child(style_control!(s, p, style, "as-sh-st", "Shadow Depth", "px", shadow_depth, SHADOW_DEPTH, 0.5))
                        .child(style_control!(s, p, style, "as-shop-st", "Shadow Opacity", "%", shadow_opacity_pct, OPACITY, 5.0)),
                ))
                .child(ui::inspector_row(
                    p,
                    "as-sh-xy",
                    "Shadow Offset X / Y",
                    "\\xshad & \\yshad in .ASS",
                    row()
                        .gap(6.0)
                        .child(style_control!(s, p, style, "as-shx-st", "Horizontal Shadow Offset", "X", shadow_x, SHADOW_OFFSET, 0.5))
                        .child(style_control!(s, p, style, "as-shy-st", "Vertical Shadow Offset", "Y", shadow_y, SHADOW_OFFSET, 0.5)),
                ))
                .child(ui::separator(p))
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
                                    style_control!(s, p, style, "as-mv-st", "Vertical Margin", "px", margin_v, MARGIN_V, 6.0),
                                ))
                                .child(ui::inspector_row(
                                    p,
                                    "as-mlr-row",
                                    "Margin L",
                                    "",
                                    style_control!(s, p, style, "as-mlr-st", "Left Margin", "px", margin_l, MARGIN_H, 10.0),
                                ))
                                .child(ui::inspector_row(
                                    p,
                                    "as-mr-row",
                                    "Margin R",
                                    "",
                                    style_control!(s, p, style, "as-mr-st", "Right Margin", "px", margin_r, MARGIN_H, 10.0),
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
                        .child(style_control!(s, p, style, "as-offx-st", "Position Offset X", "X", position_offset_x, OFFSET_X, 4.0))
                        .child(style_control!(s, p, style, "as-offy-st", "Position Offset Y", "Y", position_offset_y, OFFSET_Y, 4.0)),
                )),
        )
        .child(card_3d_transform_and_case(s, p, style))
        .child(card_bilingual_and_tracks(s, p, style, hex_field))
        .child(card_motion_and_karaoke(s, p, style, hex_field))
        .child(
            ui::card_padded(p, "assa-actions-card", 12.0)
                .w_full()
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .child(
                            ui::button_sm(
                                p,
                                "as-save-btn",
                                if s.has_unsaved_changes() { "Save Style •" } else { "Save Style" },
                                if s.has_unsaved_changes() { BtnVariant::Primary } else { BtnVariant::Outline },
                            )
                            .grow(1.0)
                            .on_press(|s: &mut State| s.save_all_changes("ASSA style")),
                        )
                        .child(
                            ui::button_sm(p, "as-exp-ass", "Export .ASS", BtnVariant::Secondary)
                                .grow(1.0)
                                .on_press(|s: &mut State| s.export_styled_ass(false)),
                        )
                        .child(
                            ui::button_sm(p, "as-go-burn", "Burn to Video →", BtnVariant::Primary)
                                .grow(1.0)
                                .on_press(|s: &mut State| s.open_page(NavPage::ExportBurn)),
                        ),
                ),
        )
        .child(el().h(8.0));

    let logo_right_card = ui::card_padded(p, "assa-logo-card", 16.0)
        .w_full()
        .gap(10.0)
        .child(style_logo_tab(s, p))
        .child(ui::separator(p))
        .child(
            row()
                .w_full()
                .pt(2.0)
                .gap(8.0)
                .child(
                    ui::button_sm(p, "lg-pg-reset", "Reset Logo", BtnVariant::Outline)
                        .on_press(|s: &mut State| s.reset_overlay_layout()),
                )
                .child(
                    ui::button_sm_kbd(
                        p,
                        "lg-pg-save",
                        if s.has_unsaved_changes() {
                            "Save Layout •"
                        } else {
                            "Save Layout"
                        },
                        "⌃S",
                        if s.has_unsaved_changes() {
                            BtnVariant::Primary
                        } else {
                            BtnVariant::Secondary
                        },
                    )
                    .grow(1.0)
                    .on_press(|s: &mut State| s.save_all_changes("Logo layout")),
                )
                .child(
                    ui::button_sm(p, "lg-pg-burn", "Burn to Video →", BtnVariant::Primary)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.open_page(NavPage::ExportBurn)),
                ),
        );

    let right_col = col()
        .key("assa-right-col")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .gap(12.0)
        .child(tab_switcher)
        .child(
            col()
                .key("assa-right-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(if is_logo_tab {
                    logo_right_card
                } else {
                    assa_right_cards
                }),
        );

    row()
        .key("page-assa-designer")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(18.0)
        .gap(16.0)
        .child(left_col)
        .child(right_col)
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

fn canvas_tool(s: &State, p: &Palette, tool: AssCanvasTool, label: &str, hint: &str) -> El {
    let variant = if s.ass_canvas_tool == Some(tool) {
        BtnVariant::AccentSoft
    } else {
        BtnVariant::Outline
    };
    ui::button_sm(p, format!("as-tool-{label}"), label, variant)
        .px(9.0)
        .help(hint)
        .on_press(move |s: &mut State| {
            if s.ass_canvas_tool == Some(tool) {
                s.ass_canvas_tool = None;
            } else {
                if tool == AssCanvasTool::BoxPadding && !s.settings.ass_style.border_style.is_box()
                {
                    s.settings.ass_style.border_style = AssBorderStyle::OpaqueBox;
                    s.settings_dirty = true;
                    s.mark_project_unsaved();
                }
                s.ass_canvas_tool = Some(tool);
            }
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
