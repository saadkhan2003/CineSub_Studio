use super::stage::wysiwyg_stage;
use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::{AssaDesignTab, ExportPreviewMode, JobStatus, NavPage, State};
use crate::ui::dropdown::{DropdownKind, select_trigger};
use crate::ui::video_scrubber_bar;
use crate::ui_tools::kv_line;
use rune::{El, ScrollSpec, SurfaceFit, col, el, row, spacer, text};
use vellum_core::edit::ExportPlatformPreset;
use vellum_core::format_eta;
use vellum_core::subtitle::{BurnTrackMode, OutputFormat, format_short_ts};

// ─── Page C: Dedicated Render, Burn-In & 9-Format Export Studio ──────────────

pub fn page_export_burn(s: &State, p: &Palette) -> El {
    let stats = s.stats();
    let qc = s.qc_report();
    let has_cues = !s.segments.is_empty();
    let has_media = !s.input_path.text.trim().is_empty();
    let track = s.settings.burn_track_mode;
    let ext_path = s.settings.burn_external_sub_path.trim();
    let ext_name = if ext_path.is_empty() {
        "No external .srt / .ass selected".to_string()
    } else {
        std::path::Path::new(ext_path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(ext_path)
            .to_string()
    };
    let can_burn = has_media
        && !s.is_running()
        && if track == BurnTrackMode::ExternalFile {
            !ext_path.is_empty()
        } else {
            has_cues
        };

    // Subtitle Track Selector Dropdown
    let track_dd = select_trigger(
        p,
        "eb-dd-track",
        None,
        track.label(),
        Some((track.short_label(), BadgeVariant::Accent)),
        DropdownKind::BurnTrackMode,
        s.open_dropdown == Some(DropdownKind::BurnTrackMode),
    );

    let track_hint = match track {
        BurnTrackMode::OriginalOnly => {
            "Burns ONLY the original source-language subtitle track using your custom .ASS design."
        }
        BurnTrackMode::TranslatedOnly => {
            "Burns ONLY the translated subtitle track using your custom .ASS font & box."
        }
        BurnTrackMode::Bilingual => {
            "Burns BOTH Original + Translated subtitles stacked together on video."
        }
        BurnTrackMode::ExternalFile => {
            "Burns ANY external .srt / .ass / .vtt file directly onto your video without changing Studio cues."
        }
    };

    let (vw, vh) = s.video_size;
    let (rx, ry, rw, rh) = s.settings.logo.resolve_rect(vw, vh, s.logo_aspect);
    let logo_summary = if s.settings.logo.enabled && !s.settings.logo.logo_path.trim().is_empty() {
        format!(
            "ON · ({rx},{ry}) · {rw}×{rh}px · {}% · {:.0}°{}",
            s.settings.logo.opacity_pct,
            s.settings.logo.rotation_deg,
            if s.settings.logo.backing_enabled {
                " · opaque backing"
            } else {
                ""
            }
        )
    } else {
        "OFF (enable to watermark MP4)".to_string()
    };

    let eb_unsaved = s.has_unsaved_changes();
    let mut burn_card = ui::card_padded(p, "eb-burn-card", 16.0)
        .w_full()
        .gap(10.0)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    text("Burn Subtitles & Logo onto Video (MP4 / MKV)")
                        .font(p.font_h2())
                        .color(p.fg),
                )
                .child(spacer())
                .child(
                    ui::button_sm(
                        p,
                        "eb-save-preset",
                        if eb_unsaved {
                            "Save Settings •"
                        } else {
                            "Save Settings"
                        },
                        if eb_unsaved {
                            BtnVariant::Primary
                        } else {
                            BtnVariant::Outline
                        },
                    )
                    .help("Save encoder, quality, track & project settings permanently")
                    .on_press(|s: &mut State| s.save_all_changes("Export & Burn settings")),
                ),
        )
        .child(
            row()
                .w_full()
                .px(10.0)
                .py(7.0)
                .gap(8.0)
                .center_y()
                .radius(p.r_sm)
                .fill(p.input_bg)
                .border(1.0, p.border)
                .child(ui::badge(
                    p,
                    if s.player_audio_only {
                        "AUDIO"
                    } else {
                        "VIDEO"
                    },
                    BadgeVariant::Secondary,
                ))
                .child(
                    el().grow(1.0)
                        .min_w(0.0)
                        .clip_x()
                        .child(text(s.active_filename()).font(p.font_mono_sm()).color(p.fg)),
                )
                .child(
                    ui::button_sm(p, "eb-pick-vid", "Browse Media", BtnVariant::Outline)
                        .on_press(|s: &mut State| s.start_file_picker(false, false)),
                ),
        )
        .child(ui::inspector_header(
            p,
            "SUBTITLE TRACK TO BURN / REMUX",
            None,
        ))
        .child(track_dd)
        .child(
            text(track_hint)
                .font(p.font_small())
                .color(p.fg_muted)
                .w_full()
                .wrap(),
        );

    if track == BurnTrackMode::ExternalFile {
        burn_card = burn_card
            .child(
                row()
                    .w_full()
                    .px(10.0)
                    .py(7.0)
                    .gap(6.0)
                    .center_y()
                    .radius(p.r_sm)
                    .fill(p.bg)
                    .border(1.0, p.accent)
                    .child(
                        text(ext_name)
                            .font(p.font_mono_sm())
                            .color(if ext_path.is_empty() {
                                p.fg_muted
                            } else {
                                p.accent
                            })
                            .grow(1.0)
                            .min_w(0.0),
                    )
                    .child(
                        ui::button_sm(
                            p,
                            "eb-pick-extsub",
                            "Choose .SRT / .ASS",
                            BtnVariant::Primary,
                        )
                        .on_press(|s: &mut State| s.start_burn_sub_picker()),
                    )
                    .child(
                        ui::button_sm(p, "eb-clr-extsub", "Clear", BtnVariant::Ghost)
                            .on_press(|s: &mut State| s.clear_burn_external_sub()),
                    ),
            )
            .child(ui::inspector_row(
                p,
                "eb-ext-st",
                "Apply My .ASS Designer Style",
                "Off preserves native styling if external file is .ASS",
                ui::switch_pill(p, "eb-sw-extst", s.settings.burn_apply_style_to_external)
                    .on_press(|s: &mut State| {
                        s.settings.burn_apply_style_to_external =
                            !s.settings.burn_apply_style_to_external;
                        s.settings_dirty = true;
                    }),
            ));
    }

    burn_card = burn_card
        .child(ui::separator(p))
        .child(ui::inspector_row(
            p,
            "eb-ass-sum",
            ".ASS Design",
            &format!(
                "{} · {}px · {} · {}",
                s.settings.ass_style.font_name,
                s.settings.ass_style.font_size,
                s.settings.ass_style.alignment.label(),
                s.settings.ass_style.border_style.label()
            ),
            ui::button_sm(p, "eb-edit-ass", "Customize .ASS →", BtnVariant::Outline)
                .on_press(|s: &mut State| s.open_page(NavPage::AssaDesigner)),
        ))
        .child(ui::inspector_row(
            p,
            "eb-lg-sum",
            "Logo Overlay",
            &logo_summary,
            row()
                .gap(6.0)
                .center_y()
                .child(
                    ui::switch_pill(p, "eb-sw-lg", s.settings.logo.enabled).on_press(
                        |s: &mut State| {
                            s.settings.logo.enabled = !s.settings.logo.enabled;
                            s.settings_dirty = true;
                        },
                    ),
                )
                .child(
                    ui::button_sm(p, "eb-edit-lg", "Position →", BtnVariant::Outline)
                        .on_press(|s: &mut State| {
                            s.assa_tab = AssaDesignTab::LogoWatermark;
                            s.open_page(NavPage::AssaDesigner);
                        }),
                ),
        ))
        .child(ui::separator(p))
        .child({
            let hw_list = &s.hw_encoders_detected;
            let hw_badge_lbl = if hw_list.is_empty() {
                "CPU x264 Only".to_string()
            } else {
                format!("GPU Ready: {}", hw_list[0].label())
            };
            let enc_dd = select_trigger(
                p,
                "eb-dd-enc",
                Some("VIDEO ENCODER"),
                s.settings.video_encoder.label(),
                None,
                DropdownKind::VideoEncoder,
                s.open_dropdown == Some(DropdownKind::VideoEncoder),
            );
            let qual_dd = select_trigger(
                p,
                "eb-dd-qual",
                Some("QUALITY"),
                format!(
                    "{} (CRF {})",
                    s.settings.render_quality.label(),
                    s.settings.render_quality.crf()
                ),
                None,
                DropdownKind::RenderQuality,
                s.open_dropdown == Some(DropdownKind::RenderQuality),
            );
            let plat_dd = select_trigger(
                p,
                "eb-dd-plat",
                Some("ASPECT & PLATFORM"),
                s.settings.export_platform.label(),
                None,
                DropdownKind::ExportPlatform,
                s.open_dropdown == Some(DropdownKind::ExportPlatform),
            );
            let mut social_box = el();
            if s.settings.export_platform == ExportPlatformPreset::Vertical9x16 {
                social_box = col()
                    .w_full()
                    .padding(8.0)
                    .gap(6.0)
                    .radius(p.r_sm)
                    .fill(p.input_bg)
                    .border(1.0, p.accent_border)
                    .child(
                        row()
                            .w_full()
                            .gap(8.0)
                            .center_y()
                            .child(ui::section_label(p, "9:16 SHORTS / TIKTOK / REELS KARAOKE"))
                            .child(spacer())
                            .child(
                                ui::switch_pill(p, "eb-sw-kar", s.settings.use_social_karaoke_on_9x16)
                                    .on_press(|s: &mut State| s.toggle_social_karaoke_on_9x16()),
                            ),
                    )
                    .child(select_trigger(
                        p,
                        "eb-dd-social",
                        None,
                        s.settings.social_caption_style.label(),
                        Some(("9:16 Karaoke", BadgeVariant::Accent)),
                        DropdownKind::SocialCaptionStyle,
                        s.open_dropdown == Some(DropdownKind::SocialCaptionStyle),
                    ));
            }
            col()
                .w_full()
                .padding(10.0)
                .gap(8.0)
                .radius(p.r_sm)
                .fill(p.muted)
                .border(1.0, p.border)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .child(ui::section_label(p, "HARDWARE GPU ENCODER & OUTPUT"))
                        .child(spacer())
                        .child(ui::badge(
                            p,
                            hw_badge_lbl,
                            if !hw_list.is_empty() {
                                BadgeVariant::Success
                            } else {
                                BadgeVariant::Secondary
                            },
                        )),
                )
                .child(row().w_full().gap(8.0).child(enc_dd.grow(1.0)).child(qual_dd.grow(1.0)))
                .child(plat_dd)
                .child(social_box)
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(
                            ui::switch_pill(p, "eb-norm-lufs", s.settings.normalize_loudness)
                                .on_press(|s: &mut State| {
                                    s.settings.normalize_loudness = !s.settings.normalize_loudness;
                                    s.settings_dirty = true;
                                }),
                        )
                        .child(
                            text("Broadcast −14 LUFS Audio")
                                .font(p.font_small())
                                .color(p.fg_secondary),
                        )
                        .child(spacer())
                        .child(
                            ui::switch_pill(p, "eb-open-after", s.settings.post_render_open_folder)
                                .on_press(|s: &mut State| {
                                    s.settings.post_render_open_folder =
                                        !s.settings.post_render_open_folder;
                                    s.settings_dirty = true;
                                }),
                        )
                        .child(
                            text("Open Folder on Done")
                                .font(p.font_small())
                                .color(p.fg_secondary),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .gap(5.0)
                        .center_y()
                        .child(
                            ui::button_sm(
                                p,
                                "eb-pick-intro",
                                if s.settings.intro_clip_path.trim().is_empty() {
                                    "+ Intro Clip".to_string()
                                } else {
                                    format!(
                                        "Intro: {}",
                                        std::path::Path::new(s.settings.intro_clip_path.trim())
                                            .file_name()
                                            .and_then(|n| n.to_str())
                                            .unwrap_or("clip")
                                    )
                                },
                                if s.settings.intro_clip_path.trim().is_empty() {
                                    BtnVariant::Outline
                                } else {
                                    BtnVariant::AccentSoft
                                },
                            )
                            .grow(1.0)
                            .on_press(|s: &mut State| s.pick_intro_clip()),
                        )
                        .child(
                            ui::button_sm(
                                p,
                                "eb-pick-outro",
                                if s.settings.outro_clip_path.trim().is_empty() {
                                    "+ Outro Clip".to_string()
                                } else {
                                    format!(
                                        "Outro: {}",
                                        std::path::Path::new(s.settings.outro_clip_path.trim())
                                            .file_name()
                                            .and_then(|n| n.to_str())
                                            .unwrap_or("clip")
                                    )
                                },
                                if s.settings.outro_clip_path.trim().is_empty() {
                                    BtnVariant::Outline
                                } else {
                                    BtnVariant::AccentSoft
                                },
                            )
                            .grow(1.0)
                            .on_press(|s: &mut State| s.pick_outro_clip()),
                        )
                        .child(if !s.settings.intro_clip_path.trim().is_empty()
                            || !s.settings.outro_clip_path.trim().is_empty()
                        {
                            ui::button_sm(p, "eb-clr-io", "Clear", BtnVariant::Ghost)
                                .on_press(|s: &mut State| {
                                    s.settings.intro_clip_path.clear();
                                    s.settings.outro_clip_path.clear();
                                    s.settings_dirty = true;
                                })
                        } else {
                            el()
                        }),
                )
        })
        .child({
            let extra_n = s
                .settings
                .extra_logos
                .iter()
                .filter(|l| l.enabled && !l.logo_path.trim().is_empty())
                .count();
            let mut summary_parts = vec![
                s.settings.export_platform.label().to_string(),
                s.settings.video_encoder.label().to_string(),
                format!("CRF {}", s.settings.render_quality.crf()),
            ];
            if s.settings.normalize_loudness {
                summary_parts.push("−14 LUFS".to_string());
            }
            if extra_n > 0 {
                summary_parts.push(format!("+{extra_n} Extra Logo"));
            }
            if !s.settings.intro_clip_path.trim().is_empty() {
                summary_parts.push("Intro".to_string());
            }
            if !s.settings.outro_clip_path.trim().is_empty() {
                summary_parts.push("Outro".to_string());
            }
            row()
                .key("eb-render-summary")
                .w_full()
                .px(9.0)
                .py(5.0)
                .gap(6.0)
                .center_y()
                .radius(p.r_sm)
                .fill(p.bg)
                .border(1.0, p.border)
                .child(ui::badge(p, "PIPELINE", BadgeVariant::Secondary))
                .child(
                    text(summary_parts.join(" · "))
                        .font(p.font_mono_sm())
                        .color(p.fg_secondary)
                        .grow(1.0)
                        .min_w(0.0)
                        .wrap(),
                )
        })
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(
                    ui::button_kbd(
                        p,
                        "eb-burn-go",
                        {
                            let has_lg = s.settings.logo.enabled && s.logo_pixels.is_some();
                            if s.burn_running {
                                "Rendering MP4...".to_string()
                            } else if has_lg {
                                format!("▶ Render MP4 ({} + Logo)", track.short_label())
                            } else {
                                format!("▶ Render MP4 ({})", track.short_label())
                            }
                        },
                        "⌃↵",
                        if can_burn { BtnVariant::Primary } else { BtnVariant::Disabled },
                    )
                    .grow(1.5)
                    .help("Choose a filename and folder for the rendered MP4")
                    .on_press(|s: &mut State| s.start_burn_mp4()),
                )
                .child(
                    ui::button_icon(
                        p,
                        "eb-test-10s",
                        crate::ui::icons::Icon::Play,
                        "Test 10s Clip",
                        if can_burn { BtnVariant::AccentSoft } else { BtnVariant::Disabled },
                    )
                    .grow(0.85)
                    .help("Render a 10-second sample MP4 around the playhead in ~3 seconds to verify subtitles & logo!")
                    .on_press(|s: &mut State| s.render_10s_test_clip()),
                )
                .child(if s.has_ephemeral_test_clip() {
                    ui::button_sm(p, "eb-save-clip-as", "Save Clip As…", BtnVariant::Outline)
                        .help("Save this temporary 10s test clip permanently before auto-cleanup")
                        .on_press(|s: &mut State| s.save_last_test_clip_as())
                } else {
                    el().w(0.0)
                }),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(
                    ui::button_sm(
                        p,
                        "eb-remux-mkv",
                        "Soft-Sub MKV",
                        if can_burn { BtnVariant::Outline } else { BtnVariant::Disabled },
                    )
                    .grow(1.0)
                    .help("Lossless soft-subtitle .MKV container (zero re-encoding)")
                    .on_press(|s: &mut State| s.start_remux_mkv()),
                )
                .child(
                    ui::button_sm(
                        p,
                        "eb-remux-mp4",
                        "Soft-Sub MP4",
                        if can_burn { BtnVariant::Outline } else { BtnVariant::Disabled },
                    )
                    .grow(1.0)
                    .help("Lossless multi-track soft-subtitle .MP4 (mov_text: Original + Translated)")
                    .on_press(|s: &mut State| s.start_remux_mp4()),
                )
                .child(
                    ui::button_sm(
                        p,
                        "eb-extract",
                        "Extract Subs",
                        if has_media && !s.is_running() {
                            BtnVariant::Outline
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .grow(1.0)
                    .on_press(|s: &mut State| s.start_extract_embedded_subs()),
                ),
        );

    let export_track = if track == BurnTrackMode::ExternalFile {
        BurnTrackMode::OriginalOnly
    } else {
        track
    };

    let export_card = ui::card_padded(p, "eb-export-card", 16.0)
        .w_full()
        .gap(10.0)
        .child(ui::card_header(
            p,
            "Export Subtitle Files (9 Formats)",
            &format!("Track: {}", export_track.label()),
        ))
        .child(
            row()
                .w_full()
                .gap(5.0)
                .child(
                    ui::button_sm(p, "eb-ex-srt", ".SRT", BtnVariant::Outline)
                        .grow(1.0)
                        .on_press(move |s: &mut State| s.export_for_track(OutputFormat::Srt, export_track)),
                )
                .child(
                    ui::button_sm(p, "eb-ex-ass", ".ASS Styled", BtnVariant::AccentSoft)
                        .grow(1.0)
                        .on_press(move |s: &mut State| s.export_for_track(OutputFormat::Ass, export_track)),
                )
                .child(
                    ui::button_sm(p, "eb-ex-vtt", ".VTT", BtnVariant::Outline)
                        .grow(1.0)
                        .on_press(move |s: &mut State| s.export_for_track(OutputFormat::Vtt, export_track)),
                )
                .child(
                    ui::button_sm(p, "eb-ex-sbv", ".SBV", BtnVariant::Outline)
                        .grow(1.0)
                        .on_press(move |s: &mut State| s.export_for_track(OutputFormat::Sbv, export_track)),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(5.0)
                .child(
                    ui::button_sm(p, "eb-ex-ttml", ".TTML", BtnVariant::Outline)
                        .grow(1.0)
                        .on_press(move |s: &mut State| s.export_for_track(OutputFormat::Ttml, export_track)),
                )
                .child(
                    ui::button_sm(p, "eb-ex-csv", ".CSV", BtnVariant::Outline)
                        .grow(1.0)
                        .on_press(move |s: &mut State| s.export_for_track(OutputFormat::Csv, export_track)),
                )
                .child(
                    ui::button_sm(p, "eb-ex-txt", ".TXT", BtnVariant::Outline)
                        .grow(1.0)
                        .on_press(move |s: &mut State| s.export_for_track(OutputFormat::Txt, export_track)),
                )
                .child(
                    ui::button_sm(p, "eb-ex-json", ".JSON", BtnVariant::Outline)
                        .grow(1.0)
                        .on_press(move |s: &mut State| s.export_for_track(OutputFormat::Json, export_track)),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(
                    ui::button_sm(
                        p,
                        "eb-ex-all",
                        "Export All Core Formats",
                        if has_cues { BtnVariant::Secondary } else { BtnVariant::Disabled },
                    )
                    .grow(1.0)
                    .on_press(move |s: &mut State| s.export_for_track(OutputFormat::All, export_track)),
                )
                .child(
                    ui::button_sm(p, "eb-open-dir", "Open Folder", BtnVariant::Ghost)
                        .on_press(|s: &mut State| s.open_output_folder()),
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
                        "eb-ex-review-html",
                        "Review Sheet (.HTML)",
                        if has_cues { BtnVariant::AccentSoft } else { BtnVariant::Disabled },
                    )
                    .grow(1.0)
                    .help("Standalone interactive HTML proof sheet with search, QC flags, RTL support, PDF print & reviewer notes")
                    .on_press(|s: &mut State| s.export_review_html()),
                )
                .child(
                    ui::button_sm(
                        p,
                        "eb-ex-review-csv",
                        "Review .CSV",
                        if has_cues { BtnVariant::Outline } else { BtnVariant::Disabled },
                    )
                    .grow(0.8)
                    .help("Excel-ready UTF-8 BOM CSV with timecodes, CPS, speakers & QC flags")
                    .on_press(|s: &mut State| s.export_review_csv()),
                )
                .child(
                    ui::button_sm(
                        p,
                        "eb-ex-karaoke-ass",
                        "Karaoke 9:16 (.ASS)",
                        if has_cues { BtnVariant::Outline } else { BtnVariant::Disabled },
                    )
                    .grow(1.0)
                    .help("Export vertical 9:16 kinetic word-pop .ASS using Whisper word timestamps")
                    .on_press(move |s: &mut State| {
                        let use_tr = export_track == BurnTrackMode::TranslatedOnly;
                        s.export_vertical_karaoke_ass(use_tr);
                    }),
                ),
        );

    let stats_card = ui::card_padded(p, "eb-stats-card", 16.0)
        .w_full()
        .gap(6.0)
        .child(ui::card_header(p, "Subtitle Telemetry & QC Status", ""))
        .child(kv_line(
            p,
            "Cues / Words",
            &format!(
                "{} cues ({} ♪) · {} words",
                stats.total_cues, stats.music_cues, stats.total_words
            ),
        ))
        .child(kv_line(
            p,
            "Duration",
            &format!(
                "avg {:.2}s · {:.2}–{:.2}s",
                stats.avg_dur_s, stats.min_dur_s, stats.max_dur_s
            ),
        ))
        .child(kv_line(
            p,
            "Reading Speed",
            &format!("avg {:.1} · max {:.1} CPS", stats.avg_cps, stats.max_cps),
        ))
        .child(kv_line(
            p,
            "Translated",
            &format!(
                "{} / {} cues ({})",
                stats.translated_cues,
                stats.total_cues,
                s.settings.target_lang.short_label()
            ),
        ))
        .child(kv_line(
            p,
            "Netflix QC Pass",
            &format!(
                "{:.0}% ({} issues)",
                stats.netflix_pass_pct, qc.total_issues
            ),
        ))
        .child(kv_line(
            p,
            "Word Alignment",
            &format!(
                "{} / {} cues (Whisper timestamps)",
                s.segments.iter().filter(|c| !c.words.is_empty()).count(),
                stats.total_cues
            ),
        ));

    // Live Render & Export Monitor Card (shows real-time FFmpeg progress bar, speed, FPS, ETA, Cancel, or Watch button!)
    let render_monitor: Option<El> = if s.burn_running {
        let (pct, detail_line, out_name) = if let Some(ref bp) = s.burn_progress {
            let name = bp
                .output_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("output.mp4")
                .to_string();
            let mb = bp.size_kb as f64 / 1024.0;
            let cur = format_short_ts((bp.out_time_s * 1000.0).round() as i64);
            let tot = format_short_ts((bp.total_s * 1000.0).round() as i64);
            (
                bp.percent.clamp(0.01, 1.0),
                format!(
                    "{cur} / {tot} · {} · {:.0} fps · {:.1} MB · ETA {}",
                    bp.speed,
                    bp.fps,
                    mb,
                    format_eta(bp.eta_s)
                ),
                name,
            )
        } else {
            (
                0.04,
                "Initializing FFmpeg libx264 pipeline...".to_string(),
                format!("{}_{}.mp4", s.active_filename(), track.file_suffix()),
            )
        };
        let pct_i = (pct * 100.0).round() as i32;
        Some(
            ui::card_padded(p, "eb-render-monitor", 16.0)
                .w_full()
                .gap(9.0)
                .border(1.5, p.accent)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(8.0)
                        .child(ui::badge(p, "RENDERING", BadgeVariant::Accent))
                        .child(
                            el().grow(1.0)
                                .min_w(0.0)
                                .clip_x()
                                .child(text(out_name).font(p.font_mono_sm()).color(p.fg)),
                        )
                        .child(text(format!("{pct_i}%")).font(p.font_h2()).color(p.accent))
                        .child(
                            ui::button_sm(p, "eb-cancel-burn", "Cancel", BtnVariant::Destructive)
                                .on_press(|s: &mut State| s.cancel_burn_mp4()),
                        ),
                )
                .child(ui::progress_bar(p, pct, p.accent, 8.0))
                .child(
                    text(detail_line)
                        .font(p.font_mono_sm())
                        .color(p.fg_secondary)
                        .w_full()
                        .wrap(),
                ),
        )
    } else if let JobStatus::Error(ref err) = s.status {
        Some(
            ui::card_padded(p, "eb-render-err", 14.0)
                .w_full()
                .gap(6.0)
                .fill(p.destructive_soft)
                .border(1.0, p.destructive_border)
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(ui::badge(p, "RENDER ERROR", BadgeVariant::Destructive))
                        .child(
                            text(err.clone())
                                .font(p.font_small())
                                .color(p.fg)
                                .grow(1.0)
                                .wrap(),
                        ),
                ),
        )
    } else if let Some(ref rendered) = s.last_rendered_video {
        let name = rendered
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("rendered.mp4")
            .to_string();
        let size_str = std::fs::metadata(rendered)
            .map(|m| format!("{:.1} MB", m.len() as f64 / (1024.0 * 1024.0)))
            .unwrap_or_default();
        let path_for_open = rendered.clone();
        let render_directory = rendered.parent().map(std::path::Path::to_path_buf);
        Some(
            ui::card_padded(p, "eb-render-done", 14.0)
                .w_full()
                .gap(8.0)
                .border(1.0, p.success)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(8.0)
                        .child(ui::badge(p, "RENDER COMPLETE", BadgeVariant::Success))
                        .child(
                            el().grow(1.0).min_w(0.0).clip_x().child(
                                text(format!("{name}  ({size_str})"))
                                    .font(p.font_mono_sm())
                                    .color(p.fg),
                            ),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .child(
                            ui::button_sm(
                                p,
                                "eb-watch-inline",
                                "▶ Preview Here",
                                BtnVariant::Primary,
                            )
                            .grow(1.0)
                            .on_press({
                                let p_prev = path_for_open.clone();
                                move |s: &mut State| s.load_completed_video_preview(&p_prev)
                            }),
                        )
                        .child(
                            ui::button_sm(p, "eb-watch-out", "Open in mpv", BtnVariant::Outline)
                                .on_press(move |s: &mut State| {
                                    s.open_file_externally(&path_for_open)
                                }),
                        )
                        .child(
                            ui::button_sm(p, "eb-done-dir", "Folder", BtnVariant::Ghost).on_press(
                                move |s: &mut State| {
                                    if let Some(folder) = &render_directory {
                                        s.open_file_externally(folder);
                                    }
                                },
                            ),
                        ),
                ),
        )
    } else {
        None
    };

    // Recent Exports & Rendered Files History Card
    let mut exports_list = col().w_full();
    if s.saved_files.is_empty() {
        exports_list = exports_list.child(
            text("Exported .SRT / .ASS files and rendered .MP4 / .MKV videos will appear here for 1-click playback.")
                .font(p.font_small())
                .color(p.fg_muted)
                .w_full()
                .wrap(),
        );
    } else {
        for (idx, path) in s.saved_files.iter().rev().take(6).enumerate() {
            let fname = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("export")
                .to_string();
            let sz = std::fs::metadata(path)
                .map(|m| {
                    let b = m.len();
                    if b >= 1024 * 1024 {
                        format!("{:.1} MB", b as f64 / (1024.0 * 1024.0))
                    } else {
                        format!("{} KB", (b / 1024).max(1))
                    }
                })
                .unwrap_or_default();
            let p_open = path.clone();
            let ext_upper = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_uppercase())
                .unwrap_or_else(|| "FILE".to_string());
            let is_video_ext = matches!(ext_upper.as_str(), "MP4" | "MKV" | "WEBM");
            let ext_variant = if is_video_ext {
                BadgeVariant::Accent
            } else if ext_upper == "ASS" {
                BadgeVariant::Info
            } else {
                BadgeVariant::Secondary
            };
            let mut hrow = row()
                .key(format!("eb-hist-{idx}"))
                .w_full()
                .px(4.0)
                .py(7.0)
                .gap(8.0)
                .center_y()
                .hover_fill(p.hover)
                .radius(p.r_sm)
                .child(ui::badge(p, format!(".{ext_upper}"), ext_variant))
                .child(
                    el().grow(1.0)
                        .min_w(0.0)
                        .clip_x()
                        .child(text(fname).font(p.font_mono_sm()).color(p.fg)),
                )
                .child(text(sz).font(p.font_mono_sm()).color(p.fg_muted));
            if is_video_ext {
                let p_prev = path.clone();
                hrow = hrow.child(
                    ui::button_sm(
                        p,
                        format!("eb-hist-pv-{idx}"),
                        "Preview",
                        BtnVariant::AccentSoft,
                    )
                    .on_press(move |s: &mut State| s.load_completed_video_preview(&p_prev)),
                );
            }
            hrow = hrow.child(
                ui::button_sm(p, format!("eb-hist-op-{idx}"), "Open", BtnVariant::Ghost)
                    .on_press(move |s: &mut State| s.open_file_externally(&p_open)),
            );
            exports_list = exports_list.child(hrow).child(ui::separator(p));
        }
    }

    let recent_card = ui::card_padded(p, "eb-recent-card", 16.0)
        .w_full()
        .gap(8.0)
        .child(
            row()
                .w_full()
                .center_y()
                .child(
                    text("Recent Exports & Renders")
                        .font(p.font_h2())
                        .color(p.fg),
                )
                .child(spacer())
                .child(
                    text(format!("{} files", s.saved_files.len()))
                        .font(p.font_mono_sm())
                        .color(p.fg_muted),
                ),
        )
        .child(exports_list);

    // Interactive Final Output Preview Card (Live WYSIWYG · 1:1 Pixel-Exact FFmpeg Frame · Completed MP4 Player)
    let has_completed = s.last_rendered_video.is_some();
    let pv_mode = s.export_preview_mode;
    let pv_stage: El = match pv_mode {
        ExportPreviewMode::LiveWysiwyg => wysiwyg_stage(
            s,
            p,
            "eb-live-pv",
            false,
            false,
            None,
            Some(track == BurnTrackMode::Bilingual),
        ),
        ExportPreviewMode::ExactFfmpegFrame => {
            let inner = if s.exact_preview_loading {
                col()
                    .w_full()
                    .h_full()
                    .center()
                    .gap(6.0)
                    .child(ui::badge(p, "FFMPEG LIBASS", BadgeVariant::Accent))
                    .child(
                        text("Rendering 1:1 pixel-exact burned frame...")
                            .font(p.font_small())
                            .color(p.fg_secondary),
                    )
            } else if let Some(ref px) = s.exact_preview_pixels {
                el().key("eb-exact-frame")
                    .aspect_fit(s.exact_preview_aspect)
                    .pixels_fit(px, SurfaceFit::Fit)
                    .border(1.0, ui::rgba(255, 255, 255, 0.10))
            } else {
                col()
                    .w_full()
                    .h_full()
                    .center()
                    .gap(8.0)
                    .child(
                        text("Render a 1:1 pixel-exact FFmpeg frame (~0.4s) to verify libass subtitle rendering, font & logo placement before burning.")
                            .font(p.font_small())
                            .color(p.fg_muted)
                            .w_full()
                            .max_w(p.sz(360.0))
                            .wrap(),
                    )
                    .child(
                        ui::button_sm(
                            p,
                            "eb-render-exact-cta",
                            "Render 1:1 FFmpeg Frame",
                            if has_media { BtnVariant::Primary } else { BtnVariant::Disabled },
                        )
                        .on_press(|s: &mut State| s.render_exact_preview_now()),
                    )
            };
            el().key("eb-exact-stage")
                .w_full()
                .h(p.sz(320.0))
                .padding(10.0)
                .center()
                .radius(p.r_md)
                .fill(ui::rgb(6, 6, 9))
                .border(1.0, p.border)
                .clip_rounded(p.r_md)
                .child(inner)
        }
        ExportPreviewMode::CompletedVideo => {
            let aspect = (vw.max(16) as f32 / vh.max(16) as f32).clamp(0.4, 3.5);
            let inner = if let Some(ref rp) = s.rendered_player {
                el().key("eb-completed-video-surface")
                    .aspect_fit(aspect)
                    .video(rp, SurfaceFit::Fit)
                    .border(1.0, ui::rgba(255, 255, 255, 0.12))
            } else {
                col()
                    .w_full()
                    .h_full()
                    .center()
                    .gap(6.0)
                    .child(
                        text("Click 'Render Burn-In MP4' on the left — your finished video will play right here automatically.")
                            .font(p.font_small())
                            .color(p.fg_muted)
                            .w_full()
                            .max_w(p.sz(340.0))
                            .wrap(),
                    )
            };
            el().key("eb-completed-stage")
                .w_full()
                .h(p.sz(320.0))
                .padding(10.0)
                .center()
                .radius(p.r_md)
                .fill(ui::rgb(6, 6, 9))
                .border(1.0, if has_completed { p.success } else { p.border })
                .clip_rounded(p.r_md)
                .child(inner)
        }
    };

    let (cur_t, cur_d, is_playing_now) = if pv_mode == ExportPreviewMode::CompletedVideo {
        (
            s.rendered_player_time_s,
            s.rendered_player_dur_s.max(0.1),
            s.rendered_player.as_ref().is_some_and(|p| p.is_playing()),
        )
    } else {
        (
            s.player_time_s,
            s.effective_duration_s().max(0.1),
            s.player.as_ref().is_some_and(|p| p.is_playing()),
        )
    };
    let is_completed_mode = pv_mode == ExportPreviewMode::CompletedVideo;
    let pv_controls = col()
        .key("eb-video-transport")
        .w_full()
        .gap(4.0)
        .child(video_scrubber_bar(
            p,
            "eb-pv-scrub",
            cur_t,
            cur_d,
            if is_completed_mode {
                p.success
            } else {
                p.accent
            },
            is_completed_mode,
        ))
        .child(
            row()
                .w_full()
                .gap(4.0)
                .center_y()
                .child(
                    ui::button_sm(p, "eb-pv-b5", "−5s", BtnVariant::Ghost)
                        .px(6.0)
                        .on_press(move |s: &mut State| {
                            if s.export_preview_mode == ExportPreviewMode::CompletedVideo {
                                s.seek_rendered_delta_s(-5.0);
                            } else {
                                s.seek_player_delta_s(-5.0);
                            }
                        }),
                )
                .child(
                    ui::button_sm(p, "eb-pv-bf", "−1f", BtnVariant::Ghost)
                        .px(6.0)
                        .on_press(move |s: &mut State| {
                            if s.export_preview_mode == ExportPreviewMode::CompletedVideo {
                                s.step_rendered_frames(-1);
                            } else {
                                s.step_player_frames(-1);
                            }
                        }),
                )
                .child(
                    ui::button_sm_icon(
                        p,
                        "eb-pv-play",
                        if is_playing_now {
                            crate::ui::icons::Icon::Pause
                        } else {
                            crate::ui::icons::Icon::Play
                        },
                        "",
                        if has_media {
                            if is_playing_now {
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
                    .on_press(move |s: &mut State| {
                        if s.export_preview_mode == ExportPreviewMode::CompletedVideo {
                            s.toggle_rendered_play_pause();
                        } else {
                            s.export_preview_mode = ExportPreviewMode::LiveWysiwyg;
                            s.toggle_play();
                        }
                    }),
                )
                .child(
                    ui::button_sm(p, "eb-pv-ff", "+1f", BtnVariant::Ghost)
                        .px(6.0)
                        .on_press(move |s: &mut State| {
                            if s.export_preview_mode == ExportPreviewMode::CompletedVideo {
                                s.step_rendered_frames(1);
                            } else {
                                s.step_player_frames(1);
                            }
                        }),
                )
                .child(
                    ui::button_sm(p, "eb-pv-f5", "+5s", BtnVariant::Ghost)
                        .px(6.0)
                        .on_press(move |s: &mut State| {
                            if s.export_preview_mode == ExportPreviewMode::CompletedVideo {
                                s.seek_rendered_delta_s(5.0);
                            } else {
                                s.seek_player_delta_s(5.0);
                            }
                        }),
                )
                .child(
                    text(format!(
                        "{} / {}",
                        format_short_ts((cur_t * 1000.0).round() as i64),
                        format_short_ts((cur_d * 1000.0).round() as i64)
                    ))
                    .font(p.font_mono_sm())
                    .color(p.fg_muted),
                )
                .child(spacer())
                .child(
                    ui::button_sm(
                        p,
                        "eb-pv-prev",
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
                        "eb-pv-next",
                        "Cue ▶",
                        if has_cues {
                            BtnVariant::Outline
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .on_press(|s: &mut State| s.step_export_preview_cue(1)),
                )
                .child(
                    ui::button_sm(
                        p,
                        "eb-pv-snap",
                        if s.exact_preview_loading {
                            "Rendering..."
                        } else {
                            "1:1 Frame"
                        },
                        if has_media && !s.exact_preview_loading {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .on_press(|s: &mut State| s.render_exact_preview_now()),
                ),
        );

    let preview_card = ui::card_padded(p, "eb-preview-card", 14.0)
        .w_full()
        .gap(8.0)
        .child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(text("Final Video Preview").font(p.font_h2()).color(p.fg))
                .child(spacer())
                .child(
                    ui::button_sm(
                        p,
                        "eb-pm-live",
                        "Live",
                        if pv_mode == ExportPreviewMode::LiveWysiwyg {
                            BtnVariant::Primary
                        } else {
                            BtnVariant::Outline
                        },
                    )
                    .on_press(|s: &mut State| {
                        s.export_preview_mode = ExportPreviewMode::LiveWysiwyg;
                    }),
                )
                .child(
                    ui::button_sm(
                        p,
                        "eb-pm-exact",
                        "1:1 FFmpeg",
                        if pv_mode == ExportPreviewMode::ExactFfmpegFrame {
                            BtnVariant::Primary
                        } else {
                            BtnVariant::Outline
                        },
                    )
                    .on_press(|s: &mut State| s.render_exact_preview_now()),
                )
                .child(
                    ui::button_sm(
                        p,
                        "eb-pm-done",
                        if has_completed {
                            "Completed Video ✓"
                        } else {
                            "Completed Video"
                        },
                        if pv_mode == ExportPreviewMode::CompletedVideo {
                            BtnVariant::Primary
                        } else if has_completed {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .on_press(|s: &mut State| {
                        if let Some(p_out) = s.last_rendered_video.clone() {
                            s.load_completed_video_preview(&p_out);
                        }
                    }),
                ),
        )
        .child(pv_stage)
        .child(pv_controls);

    let mut left_pane = col()
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .gap(12.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        });
    if let Some(mon) = render_monitor {
        left_pane = left_pane.child(mon);
    }
    left_pane = left_pane.child(burn_card).child(stats_card);

    row()
        .key("page-export-burn")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(18.0)
        .gap(16.0)
        .child(left_pane.child(el().h(8.0)))
        .child(
            col()
                .grow(1.15)
                .min_w(0.0)
                .h_full()
                .gap(14.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(preview_card)
                .child(export_card)
                .child(recent_card)
                .child(el().h(8.0)),
        )
}
