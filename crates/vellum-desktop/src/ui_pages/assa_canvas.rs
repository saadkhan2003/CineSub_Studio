use super::{assa_pro::custom_preview_sample_bar, stage::wysiwyg_stage};
use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::{AssCanvasTool, AssaBgMode, AssaDesignTab, State};
use crate::ui::{icons::Icon, video_scrubber_bar};
use rune::{El, ScrollSpec, col, el, row, spacer, text};
use vellum_core::edit::{LogoPlacementMode, LogoPosition};
use vellum_core::subtitle::{AssBorderStyle, AssStyleConfig, format_short_ts};

pub(super) fn designer_canvas(s: &State, p: &Palette, style: &AssStyleConfig) -> El {
    let is_logo_tab = s.assa_tab == AssaDesignTab::LogoWatermark;
    let (vw, vh) = s.video_size;
    let (lx, ly, lw, lh) = s.settings.logo.resolve_rect(vw, vh, s.logo_aspect);
    col()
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
                                "Overlay Preview"
                            } else {
                                "Preview"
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
                                                "‹",
                                                if has_cues {
                                                    BtnVariant::Outline
                                                } else {
                                                    BtnVariant::Disabled
                                                },
                                            )
                                            .help("Previous subtitle cue")
                                            .on_press(|s: &mut State| s.step_export_preview_cue(-1)),
                                        )
                                        .child(
                                            ui::button_sm(
                                                p,
                                                "as-tr-next-cue",
                                                "›",
                                                if has_cues {
                                                    BtnVariant::Outline
                                                } else {
                                                    BtnVariant::Disabled
                                                },
                                            )
                                            .help("Next subtitle cue")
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
                    row().w_full().center_y().gap(6.0)
                        .child(text("Canvas background").font(p.font_micro()).color(p.fg_muted))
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
                } else {
                    el()
                })
                .child(if !is_logo_tab {
                    custom_preview_sample_bar(s, p)
                } else {
                    el()
                })
                .child(
                    text(if is_logo_tab {
                        "Drag the logo to move it. Corners resize and the round handle rotates."
                    } else {
                        match s.ass_canvas_tool {
                            Some(AssCanvasTool::Arrange) => "Drag the subtitle to move it. Corners resize, side handles stretch, and the round handle rotates.",
                            Some(AssCanvasTool::BoxPadding) => "Drag the square to adjust the box padding horizontally and vertically.",
                            Some(AssCanvasTool::Shadow) => "Drag on the subtitle to move its shadow.",
                            None => "Choose a tool to edit the subtitle on the video.",
                        }
                    })
                    .font(p.font_micro())
                    .color(p.fg_muted)
                    .w_full()
                    .wrap(),
                ),
        )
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
