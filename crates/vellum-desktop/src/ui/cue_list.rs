use super::dashboard::setup_missing_banner;
use super::icons::{Icon, icon_el};
use super::shell::{background_download_page, job_status_banner, truncate_middle};
use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::{JobStatus, NavPage, SegmentFilter, State, StudioViewMode};
use rune::tok::motion;
use rune::{Color, Cursor, El, ScrollSpec, col, el, row, spacer, text, text_input};
use vellum_core::edit::QcReport;
use vellum_core::subtitle::{BurnTrackMode, SourceViewFormat, TranscriptSegment, format_short_ts};

pub(super) fn studio_cue_pane(s: &State, p: &Palette, qc: &QcReport) -> El {
    let total = s.segments.len();
    let music_count = s.segments.iter().filter(|x| x.is_music).count();
    let dlg_count = total.saturating_sub(music_count);
    let qc_cues = qc.cue_issues.len();

    let mut out = col()
        .key("studio-cue-pane")
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .h_full()
        .fill(p.bg);

    if s.settings.show_studio_toolbar {
        let toolbar = row()
            .key("studio-toolbar")
            .w_full()
            .px(10.0)
            .py(6.0)
            .gap(6.0)
            .center_y()
            .fill(p.sidebar)
            .child(
                row()
                    .grow(1.0)
                    .min_w(p.sz(110.0))
                    .h(p.sz(30.0))
                    .px(10.0)
                    .gap(6.0)
                    .center_y()
                    .radius(15.0)
                    .fill(p.input_bg)
                    .border(1.0, p.border)
                    .child(icon_el(Icon::Search, p.sz(13.5), p.fg_muted))
                    .child(ui::studio_control(
                        p,
                        text_input(&s.search_query, p.font_small())
                            .key("studio-search")
                            .label("Filter subtitles")
                            .placeholder(
                                if p.scale >= 1.15 {
                                    "Search…"
                                } else {
                                    "Search cues…"
                                },
                                p.fg_muted,
                            )
                            .color(p.fg)
                            .grow(1.0)
                            .min_w(0.0)
                            .py(4.0)
                            .on_edit(|s: &mut State| &mut s.search_query),
                        "studio-search",
                    )),
            )
            .child(
                row()
                    .padding(2.0)
                    .gap(2.0)
                    .radius(15.0)
                    .fill(p.muted)
                    .border(1.0, p.border)
                    .child(filter_tab(
                        p,
                        "flt-all",
                        &format!("All ({total})"),
                        s.filter == SegmentFilter::All,
                        SegmentFilter::All,
                    ))
                    .child(filter_tab(
                        p,
                        "flt-dlg",
                        &format!("Voice ({dlg_count})"),
                        s.filter == SegmentFilter::Dialogue,
                        SegmentFilter::Dialogue,
                    ))
                    .child(filter_tab(
                        p,
                        "flt-mus",
                        &format!("♪ ({music_count})"),
                        s.filter == SegmentFilter::Music,
                        SegmentFilter::Music,
                    ))
                    .child(filter_tab(
                        p,
                        "flt-qc",
                        &format!("QC ({qc_cues})"),
                        s.filter == SegmentFilter::Issues,
                        SegmentFilter::Issues,
                    )),
            )
            .child(
                ui::button_sm(
                    p,
                    "studio-find-toggle",
                    "Replace",
                    if s.studio_find_open {
                        BtnVariant::AccentSoft
                    } else {
                        BtnVariant::Outline
                    },
                )
                .help("Toggle inline Find & Replace bar inside Studio")
                .on_press(|s: &mut State| s.studio_find_open = !s.studio_find_open),
            );
        out = out.child(toolbar).child(ui::separator(p));

        if s.studio_find_open {
            let match_n = s.find_match_indices().len();
            let has_query = !s.find_input.text.trim().is_empty();
            let find_bar = row()
                .key("studio-inline-replace-bar")
                .w_full()
                .px(10.0)
                .py(5.0)
                .gap(5.0)
                .center_y()
                .fill(p.card)
                .child(
                    text_input(&s.find_input, p.font_small())
                        .key("st-inline-find")
                        .label("Find")
                        .placeholder("Find text...", p.fg_muted)
                        .color(p.fg)
                        .grow(1.0)
                        .h(p.sz(25.0))
                        .px(8.0)
                        .py(4.0)
                        .radius(p.r_sm)
                        .fill(p.input_bg)
                        .border(1.0, p.border)
                        .focus_border(p.ring)
                        .on_edit(|s: &mut State| &mut s.find_input),
                )
                .child(if has_query {
                    ui::badge(
                        p,
                        format!("{match_n} match{}", if match_n == 1 { "" } else { "es" }),
                        if match_n > 0 {
                            BadgeVariant::Accent
                        } else {
                            BadgeVariant::Warning
                        },
                    )
                } else {
                    el()
                })
                .child(
                    ui::button_sm(
                        p,
                        "st-inline-prev",
                        "◀",
                        if match_n > 0 {
                            BtnVariant::Outline
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .px(5.0)
                    .help("Jump to previous matching cue")
                    .on_press(|s: &mut State| s.jump_find_match(-1)),
                )
                .child(
                    ui::button_sm(
                        p,
                        "st-inline-next",
                        "▶",
                        if match_n > 0 {
                            BtnVariant::Outline
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .px(5.0)
                    .help("Jump to next matching cue")
                    .on_press(|s: &mut State| s.jump_find_match(1)),
                )
                .child(
                    text_input(&s.replace_input, p.font_small())
                        .key("st-inline-rep")
                        .label("Replace")
                        .placeholder("Replace with...", p.fg_muted)
                        .color(p.fg)
                        .grow(1.0)
                        .h(p.sz(25.0))
                        .px(8.0)
                        .py(4.0)
                        .radius(p.r_sm)
                        .fill(p.input_bg)
                        .border(1.0, p.border)
                        .focus_border(p.ring)
                        .on_edit(|s: &mut State| &mut s.replace_input),
                )
                .child(
                    ui::button_sm(
                        p,
                        "st-inline-tr",
                        "+Trans",
                        if s.replace_in_translations {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Outline
                        },
                    )
                    .on_press(|s: &mut State| {
                        s.replace_in_translations = !s.replace_in_translations
                    }),
                )
                .child(
                    ui::button_sm(p, "st-inline-go", "Replace All", BtnVariant::Primary)
                        .on_press(|s: &mut State| s.apply_find_replace()),
                )
                .child(
                    ui::button_sm(p, "st-inline-close", "×", BtnVariant::Ghost)
                        .on_press(|s: &mut State| s.studio_find_open = false),
                );
            out = out.child(find_bar).child(ui::separator(p));
        }

        if let Some(stage_num) = s.full_auto_stage {
            let stage_name = match stage_num {
                1 => "1/5 Transcribe",
                2 => "2/5 Rescue Gaps",
                3 => "3/5 AI Fix & Translate",
                4 => "4/5 QC & Memory",
                _ => "5/5 Render MP4",
            };
            let auto_bar = row()
                .key("studio-full-auto-bar")
                .w_full()
                .px(10.0)
                .py(5.0)
                .gap(8.0)
                .center_y()
                .fill(p.accent_soft)
                .child(ui::badge(
                    p,
                    format!("FULL AUTO · {stage_name}"),
                    BadgeVariant::Accent,
                ))
                .child(
                    text("Pipeline advancing automatically across all 5 commercial stages...")
                        .font(p.font_micro())
                        .color(p.fg_secondary)
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(
                    ui::button_sm(p, "st-cancel-auto", "Cancel Auto", BtnVariant::Destructive)
                        .on_press(|s: &mut State| s.cancel_full_auto_episode()),
                );
            out = out.child(auto_bar).child(ui::separator(p));
        }

        if !s.selected_indices.is_empty() {
            let bulk_n = s.selected_indices.len();
            let bulk_bar = row()
                .key("studio-bulk-bar")
                .w_full()
                .px(10.0)
                .py(5.0)
                .gap(5.0)
                .center_y()
                .fill(p.accent_soft)
                .child(ui::badge(
                    p,
                    format!("{bulk_n} selected"),
                    BadgeVariant::Accent,
                ))
                .child(
                    ui::button_sm_icon(
                        p,
                        "blk-ai-fix",
                        crate::ui::icons::Icon::AiTranslate,
                        "AI Fix Sel",
                        if s.is_running() {
                            BtnVariant::Disabled
                        } else {
                            BtnVariant::Primary
                        },
                    )
                    .help("Translate / AI-fix ONLY the checked cues (saves tokens)")
                    .on_press(|s: &mut State| s.start_ai_fix_selected_cues()),
                )
                .child(
                    ui::button_sm(p, "blk-s-m", "−0.2s", BtnVariant::Outline)
                        .on_press(|s: &mut State| s.bulk_shift_selected(-200)),
                )
                .child(
                    ui::button_sm(p, "blk-s-p", "+0.2s", BtnVariant::Outline)
                        .on_press(|s: &mut State| s.bulk_shift_selected(200)),
                )
                .child(
                    ui::button_sm(p, "blk-mus", "♪ Music", BtnVariant::Outline)
                        .on_press(|s: &mut State| s.bulk_set_music_selected(true)),
                )
                .child(
                    ui::button_sm(p, "blk-voc", "Voice", BtnVariant::Outline)
                        .on_press(|s: &mut State| s.bulk_set_music_selected(false)),
                )
                .child(
                    ui::button_sm(p, "blk-tag-m", "(M)", BtnVariant::Outline)
                        .help("Tag all selected cues as Male speaker")
                        .on_press(|s: &mut State| s.bulk_tag_gender_selected('M')),
                )
                .child(
                    ui::button_sm(p, "blk-tag-f", "(F)", BtnVariant::Outline)
                        .help("Tag all selected cues as Female speaker")
                        .on_press(|s: &mut State| s.bulk_tag_gender_selected('F')),
                )
                .child(
                    ui::button_sm(p, "blk-del", "Delete", BtnVariant::Destructive)
                        .on_press(|s: &mut State| s.bulk_delete_selected()),
                )
                .child(spacer())
                .child(
                    ui::button_sm(p, "blk-clr", "Clear", BtnVariant::Ghost)
                        .on_press(|s: &mut State| s.clear_multi_selection()),
                );
            out = out.child(bulk_bar).child(ui::separator(p));
        }
    }

    if let Some(setup_b) = setup_missing_banner(s, p) {
        out = out.child(el().w_full().px(10.0).py(5.0).child(setup_b));
    }

    let foreground_job = background_download_page(s).is_none();
    let show_center_processing = foreground_job
        && s.audio_export_cancel.is_none()
        && s.segments.is_empty()
        && matches!(s.status, JobStatus::Running { .. });
    if !show_center_processing
        && matches!(
            s.status,
            JobStatus::Running { .. } | JobStatus::Error(_) | JobStatus::SetupRequired(_)
        )
    {
        if let Some(banner) = job_status_banner(s, p) {
            out = out.child(el().w_full().px(10.0).py(5.0).child(banner));
        }
    }
    if let Some(output) = s.transcription_audio_output() {
        let filename = output
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("FLAC");
        let prompt_copy = s.whisper_initial_prompt_text();
        let mut actions = row().gap(6.0).center_y();
        if let Some(prompt) = prompt_copy {
            actions = actions.child(
                ui::button_sm(
                    p,
                    "copy-transcription-prompt",
                    "Copy Prompt",
                    BtnVariant::Outline,
                )
                .help("Copy glossary & character names as Whisper initial_prompt")
                .on_press(move |s: &mut State, tx: &mut rune::Tx| {
                    tx.copy(prompt.clone());
                    s.toast = Some("Copied Whisper initial prompt to clipboard.".into());
                }),
            );
        }
        actions = actions.child(
            ui::button_sm(
                p,
                "reveal-transcription-audio",
                "Show Folder",
                BtnVariant::Outline,
            )
            .on_press(|s: &mut State| s.open_transcription_audio_folder()),
        );
        out = out.child(
            row()
                .key("transcription-audio-output")
                .w_full()
                .px(10.0)
                .py(6.0)
                .gap(8.0)
                .center_y()
                .fill(p.sidebar)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(
                            text("Transcription audio ready")
                                .font(p.font_label())
                                .color(p.fg),
                        )
                        .child(
                            text(truncate_middle(filename, 44))
                                .font(p.font_mono_sm())
                                .color(p.fg_muted),
                        ),
                )
                .child(actions),
        );
    }

    // In side-by-side multi-column layouts with Monitor open, use 2-line cue cards
    // so subtitle text ALWAYS gets 100% width with zero narrow-column wrapping!
    let compact_cards = s.settings.show_player && s.settings.studio_layout.uses_compact_cards();

    // Full 1.0x text_scale column widths prevent ANY overlap at 135%-150% zoom in wide table mode!
    let col_num_w = (30.0 * p.scale).round();
    let col_time_w = (156.0 * p.scale).round();
    let col_type_w = (74.0 * p.scale).round();

    let mode_switch = row()
        .padding(1.5)
        .gap(2.0)
        .radius(p.r_sm)
        .fill(p.bg)
        .border(1.0, p.border)
        .child(ui::studio_control(
            p,
            el().key("studio-vm-list")
                .px(7.0)
                .h(p.sz(19.0))
                .center()
                .radius(2.0)
                .cursor(Cursor::Pointer)
                .fill(if s.studio_view_mode == StudioViewMode::List {
                    p.accent
                } else {
                    Color::TRANSPARENT
                })
                .on_press(|s: &mut State| s.switch_studio_view_mode(StudioViewMode::List))
                .child(text("List").font(p.font_micro()).color(
                    if s.studio_view_mode == StudioViewMode::List {
                        p.accent_fg
                    } else {
                        p.fg_secondary
                    },
                )),
            "studio-vm-list",
        ))
        .child(ui::studio_control(
            p,
            el().key("studio-vm-src")
                .px(7.0)
                .h(p.sz(19.0))
                .center()
                .radius(2.0)
                .cursor(Cursor::Pointer)
                .fill(if s.studio_view_mode == StudioViewMode::Source {
                    p.accent
                } else {
                    Color::TRANSPARENT
                })
                .on_press(|s: &mut State| s.switch_studio_view_mode(StudioViewMode::Source))
                .child(text("Source").font(p.font_micro()).color(
                    if s.studio_view_mode == StudioViewMode::Source {
                        p.accent_fg
                    } else {
                        p.fg_secondary
                    },
                )),
            "studio-vm-src",
        ));

    // Subtitle Edit Feature #2: Live Raw Source View (.SRT / .ASS / .VTT)
    if s.studio_view_mode == StudioViewMode::Source {
        let line_count = s.source_editor.text.lines().count();
        let mut fmt_row = row().gap(4.0).center_y();
        for &fmt in SourceViewFormat::ALL {
            let active = s.source_format == fmt;
            fmt_row = fmt_row.child(
                ui::button_sm(
                    p,
                    format!("src-fmt-{}", fmt.label()),
                    fmt.label(),
                    if active {
                        BtnVariant::Primary
                    } else {
                        BtnVariant::Outline
                    },
                )
                .on_press(move |s: &mut State| {
                    s.source_format = fmt;
                    s.refresh_source_editor();
                }),
            );
        }

        let src_bar = col()
            .key("studio-src-bar")
            .w_full()
            .px(10.0)
            .py(6.0)
            .gap(5.0)
            .fill(p.muted)
            .child(
                row()
                    .w_full()
                    .gap(6.0)
                    .center_y()
                    .child(mode_switch)
                    .child(fmt_row)
                    .child(spacer())
                    .child(
                        text(format!("{line_count} lines"))
                            .font(p.font_mono_sm())
                            .color(p.fg_muted),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .gap(6.0)
                    .center_y()
                    .child(
                        ui::button_sm(
                            p,
                            "src-track-toggle",
                            if s.source_track == BurnTrackMode::TranslatedOnly {
                                format!("Track: {}", s.settings.target_lang.short_label())
                            } else {
                                "Track: Original".to_string()
                            },
                            BtnVariant::Outline,
                        )
                        .on_press(|s: &mut State| {
                            s.source_track = if s.source_track == BurnTrackMode::TranslatedOnly {
                                BurnTrackMode::OriginalOnly
                            } else {
                                BurnTrackMode::TranslatedOnly
                            };
                            s.refresh_source_editor();
                        }),
                    )
                    .child(spacer())
                    .child(
                        ui::button_sm(p, "src-refresh", "Refresh", BtnVariant::Outline)
                            .on_press(|s: &mut State| s.refresh_source_editor()),
                    )
                    .child(
                        ui::button_sm(p, "src-apply", "Apply → Cues", BtnVariant::Primary)
                            .on_press(|s: &mut State| s.apply_source_editor()),
                    ),
            );

        out = out.child(src_bar).child(ui::separator(p));
        if let Some(ref err) = s.source_error {
            out = out.child(
                row()
                    .w_full()
                    .px(12.0)
                    .py(6.0)
                    .fill(p.destructive_soft)
                    .child(text(err.clone()).font(p.font_small()).color(p.destructive)),
            );
        }
        return out.child(
            el().key("studio-src-editor-wrap")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .padding(10.0)
                .child(
                    text_input(&s.source_editor, p.font_mono_sm())
                        .key("studio-src-textedit")
                        .label("Raw subtitle source")
                        .placeholder(
                            "1\n00:00:01,000 --> 00:00:04,000\nSubtitle text...",
                            p.fg_muted,
                        )
                        .color(p.fg)
                        .w_full()
                        .h_full()
                        .padding(10.0)
                        .radius(p.r_sm)
                        .fill(p.input_bg)
                        .border(1.0, p.border)
                        .focus_border(p.ring)
                        .on_edit(|s: &mut State| &mut s.source_editor),
                ),
        );
    }

    let lang_code_up = s.settings.target_lang.code().to_ascii_uppercase();
    let tm = s.settings.burn_track_mode;
    let inline_tr_btn = row()
        .key("cue-track-switch")
        .gap(2.0)
        .padding(1.5)
        .radius(p.r_sm)
        .fill(p.bg)
        .border(1.0, p.border)
        .child(
            el().key("cue-trk-orig")
                .px(6.0)
                .py(1.5)
                .radius(p.r_sm)
                .cursor(Cursor::Pointer)
                .fill(if tm == BurnTrackMode::OriginalOnly {
                    p.accent
                } else {
                    Color::TRANSPARENT
                })
                .on_press(|s: &mut State| {
                    s.settings.burn_track_mode = BurnTrackMode::OriginalOnly;
                    s.ass_preview_bilingual = false;
                    s.settings_dirty = true;
                    s.mark_project_unsaved();
                })
                .child(
                    text(if s.source_lang_code() == lang_code_up {
                        "SRC"
                    } else {
                        s.source_lang_code()
                    })
                    .font(p.font_micro())
                    .color(if tm == BurnTrackMode::OriginalOnly {
                        p.accent_fg
                    } else {
                        p.fg_muted
                    }),
                ),
        )
        .child(
            el().key("cue-trk-tr")
                .px(6.0)
                .py(1.5)
                .radius(p.r_sm)
                .cursor(Cursor::Pointer)
                .fill(if tm == BurnTrackMode::TranslatedOnly {
                    p.accent
                } else {
                    Color::TRANSPARENT
                })
                .on_press(|s: &mut State| {
                    s.settings.burn_track_mode = BurnTrackMode::TranslatedOnly;
                    s.ass_preview_bilingual = false;
                    s.settings_dirty = true;
                    s.mark_project_unsaved();
                })
                .child(text(&lang_code_up).font(p.font_micro()).color(
                    if tm == BurnTrackMode::TranslatedOnly {
                        p.accent_fg
                    } else {
                        p.fg_muted
                    },
                )),
        )
        .child(
            el().key("cue-trk-both")
                .px(6.0)
                .py(1.5)
                .radius(p.r_sm)
                .cursor(Cursor::Pointer)
                .fill(if tm == BurnTrackMode::Bilingual {
                    p.accent
                } else {
                    Color::TRANSPARENT
                })
                .on_press(|s: &mut State| {
                    s.settings.burn_track_mode = BurnTrackMode::Bilingual;
                    s.ass_preview_bilingual = true;
                    s.settings_dirty = true;
                    s.mark_project_unsaved();
                })
                .child(text("Both").font(p.font_micro()).color(
                    if tm == BurnTrackMode::Bilingual {
                        p.accent_fg
                    } else {
                        p.fg_muted
                    },
                )),
        );
    let inline_tr_btn = ui::studio_control(p, inline_tr_btn, "cue-track-switch");

    let word_limit_pill = el()
        .key("cue-word-limit-pill")
        .px(6.0)
        .h(p.sz(19.0))
        .center()
        .radius(p.r_sm)
        .fill(p.bg)
        .border(1.0, p.border)
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut State| s.open_page(NavPage::AssaDesigner))
        .child(
            text(if s.settings.max_words_per_cue == 0 {
                format!("{}w/L", s.settings.max_words_per_line)
            } else {
                format!(
                    "{}w/L·{}w",
                    s.settings.max_words_per_line, s.settings.max_words_per_cue
                )
            })
            .font(p.font_micro())
            .color(p.fg_muted),
        );

    let tbl_hdr = if compact_cards {
        row()
            .key("cue-table-hdr")
            .w_full()
            .h(p.sz(26.0))
            .px(12.0)
            .gap(6.0)
            .center_y()
            .fill(p.muted)
            .child(ui::section_label(p, "TRANSCRIPT CUES"))
            .child(spacer())
            .child(word_limit_pill)
            .child(inline_tr_btn)
            .child(mode_switch)
            .child(ui::section_label(p, &format!("{total} TOTAL")))
    } else {
        let mut h = row()
            .key("cue-table-hdr")
            .w_full()
            .h(p.sz(26.0))
            .pl(10.0)
            .pr(12.0)
            .gap(6.0)
            .center_y()
            .fill(p.muted)
            .child(el().w(2.0));

        if s.settings.show_line_numbers {
            h = h.child(el().w(col_num_w).child(ui::section_label(p, "#")));
        }
        if s.settings.show_timecode_col {
            h = h.child(el().w(col_time_w).child(ui::section_label(p, "TIME")));
        }
        h = h.child(
            el().grow(1.0)
                .min_w(0.0)
                .child(ui::section_label(p, "SUBTITLE")),
        );
        h = h.child(word_limit_pill);
        h = h.child(inline_tr_btn);
        h = h.child(mode_switch);
        if s.settings.show_type_col {
            h = h.child(el().w(col_type_w).child(ui::section_label(p, "TYPE")));
        }
        h
    };

    let query = s.search_query.text.trim().to_lowercase();
    let mut rows_col = col()
        .key("cue-rows")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec {
            stick_bottom: s.is_running() && foreground_job,
        });

    if s.segments.is_empty() {
        if let JobStatus::Running {
            ref stage,
            progress,
            ref detail,
        } = s.status
            && show_center_processing
        {
            rows_col = rows_col.child(studio_processing_state(s, p, stage, progress, detail));
        } else {
            rows_col = rows_col.child(studio_empty_state(s, p));
        }
    } else {
        for seg in &s.segments {
            let filter_ok = match s.filter {
                SegmentFilter::All => true,
                SegmentFilter::Dialogue => !seg.is_music,
                SegmentFilter::Music => seg.is_music,
                SegmentFilter::Issues => qc.has_issue(seg.index),
            };
            if !filter_ok {
                continue;
            }
            if !query.is_empty() {
                let in_tr = seg.text.to_lowercase().contains(&query);
                let in_tl = seg
                    .translation
                    .as_deref()
                    .is_some_and(|t| t.to_lowercase().contains(&query));
                if !in_tr && !in_tl {
                    continue;
                }
            }
            let selected = s.selected_index == Some(seg.index);
            let row_el = if compact_cards {
                cue_card_row(s, p, seg, selected, qc)
            } else {
                cue_row(s, p, seg, selected, qc, col_num_w, col_time_w, col_type_w)
            };
            rows_col = rows_col.child(row_el).child(ui::separator(p));
        }
    }

    out.child(tbl_hdr).child(ui::separator(p)).child(rows_col)
}

/// Premiere Pro / CapCut-style full-width transcript cue row used in Side-by-Side Split mode.
/// Metadata (`#01  00:00.96 → 00:04.26   [VOICE]`) sits on top; Turkish + translation get 100% width!
fn cue_card_row(
    s: &State,
    p: &Palette,
    seg: &TranscriptSegment,
    selected: bool,
    qc: &QcReport,
) -> El {
    let idx = seg.index;
    let display_text = if seg.is_music {
        format!("♪ {} ♪", seg.text.trim_matches(|c| c == '♪' || c == ' '))
    } else {
        seg.text.clone()
    };

    let bg = if selected {
        p.selected
    } else if seg.is_music {
        p.warning_soft
    } else {
        Color::TRANSPARENT
    };

    let in_bulk = s.selected_indices.contains(&idx);
    let mut meta = row().w_full().gap(6.0).center_y();
    meta = meta.child(
        el().key(format!("cue-chk-{idx}"))
            .size(13.0, 13.0)
            .radius(3.0)
            .cursor(Cursor::Pointer)
            .fill(if in_bulk {
                p.accent
            } else {
                Color::TRANSPARENT
            })
            .border(1.0, if in_bulk { p.accent } else { p.border })
            .center()
            .help("Toggle cue in multi-selection for bulk shift / tag / delete")
            .on_press(move |s: &mut State| s.toggle_cue_in_bulk_set(idx))
            .child(if in_bulk {
                text("✓").font(p.font_micro()).color(p.accent_fg)
            } else {
                el()
            }),
    );
    if s.settings.show_line_numbers {
        meta = meta.child(
            text(format!("{idx:02}"))
                .font(p.font_mono_sm())
                .color(if selected { p.accent } else { p.fg_muted }),
        );
    }
    if s.settings.show_timecode_col {
        meta = meta.child(
            text(format!(
                "{} → {}",
                format_short_ts(seg.start_ms),
                format_short_ts(seg.end_ms)
            ))
            .font(p.font_mono_sm())
            .color(p.fg_secondary),
        );
    }
    let issues = qc.issues_for(idx);
    for &iss in issues.iter().take(2) {
        meta = meta.child(ui::badge(p, iss.label(), BadgeVariant::Destructive));
    }
    if let Some(actor) = seg
        .actor
        .as_deref()
        .map(str::trim)
        .filter(|a| !a.is_empty())
    {
        let (r, g, b) = vellum_core::speaker::speaker_palette_color(actor);
        meta = meta.child(
            row()
                .px(5.0)
                .py(1.0)
                .gap(4.0)
                .center_y()
                .radius(p.r_sm)
                .fill(ui::rgba(r, g, b, 0.14))
                .border(1.0, ui::rgba(r, g, b, 0.45))
                .child(el().size(6.0, 6.0).radius(3.0).fill(ui::rgb(r, g, b)))
                .child(text(actor).font(p.font_micro()).color(ui::rgb(r, g, b))),
        );
    }
    meta = meta.child(spacer());
    if s.settings.show_type_col {
        meta = meta.child(
            el().key(format!("cue-ctag-{idx}"))
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut State| s.toggle_music_for(idx))
                .child(ui::badge(
                    p,
                    if seg.is_music { "♪ MUSIC" } else { "VOICE" },
                    if seg.is_music {
                        BadgeVariant::Warning
                    } else {
                        BadgeVariant::Secondary
                    },
                )),
        );
    }

    let tr_opt = seg
        .translation
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty());
    let mode = s.settings.burn_track_mode;
    let show_tr_only = mode == BurnTrackMode::TranslatedOnly;
    let show_both = mode == BurnTrackMode::Bilingual;

    let mut body = col().grow(1.0).min_w(0.0).gap(4.0).child(meta);
    if show_tr_only {
        let (line, col_c) = if let Some(tr) = tr_opt {
            let decorated = if seg.is_music {
                format!("♪ {} ♪", tr.trim_matches(|c| c == '♪' || c == ' '))
            } else {
                tr.to_string()
            };
            (decorated, if seg.is_music { p.warning } else { p.fg })
        } else {
            (display_text, p.fg_muted)
        };
        let font = if tr_opt.is_some() {
            p.translation_font_for(p.font_cue(), Some(&line))
        } else {
            p.font_cue()
        };
        body = body.child(text(line).font(font).color(col_c).w_full().wrap());
    } else {
        body = body.child(
            text(display_text)
                .font(p.font_cue())
                .color(if seg.is_music { p.warning } else { p.fg })
                .w_full()
                .wrap(),
        );
        if show_both {
            if let Some(tr) = tr_opt {
                let tr_line_raw = if seg.is_music {
                    format!("♪ {} ♪", tr.trim_matches(|c| c == '♪' || c == ' '))
                } else {
                    tr.to_string()
                };
                let tr_line = vellum_core::subtitle::wrap_subtitle_words(
                    &tr_line_raw,
                    s.settings.max_wrap_chars,
                    s.settings.max_words_per_line,
                );
                let tr_font = p.translation_font_for(p.font_cue(), Some(&tr_line));
                body = body.child(
                    text(tr_line)
                        .font(tr_font)
                        .color(if seg.is_music { p.warning } else { p.info })
                        .w_full()
                        .wrap(),
                );
            }
        }
    }

    row()
        .key(format!("cue-card-{idx}"))
        .w_full()
        .pl(10.0)
        .pr(12.0)
        .py(s.settings.row_density.row_py())
        .gap(8.0)
        .cursor(Cursor::Pointer)
        .fill(bg)
        .hover_fill(if selected { p.selected } else { p.hover })
        .on_press(move |s: &mut State| s.select_cue(idx))
        .child(el().w(2.0).h_full().fill(if selected {
            p.accent
        } else {
            Color::TRANSPARENT
        }))
        .child(body)
}

#[allow(clippy::too_many_arguments)]
fn cue_row(
    s: &State,
    p: &Palette,
    seg: &TranscriptSegment,
    selected: bool,
    qc: &QcReport,
    col_num_w: f32,
    col_time_w: f32,
    col_type_w: f32,
) -> El {
    let idx = seg.index;
    let display_text = if seg.is_music {
        format!("♪ {} ♪", seg.text.trim_matches(|c| c == '♪' || c == ' '))
    } else {
        seg.text.clone()
    };

    let bg = if selected {
        p.selected
    } else if seg.is_music {
        p.warning_soft
    } else {
        Color::TRANSPARENT
    };

    let tr_opt = seg
        .translation
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty());
    let mode = s.settings.burn_track_mode;
    let mut text_col = col().grow(1.0).min_w(0.0).gap(3.0);
    if mode == BurnTrackMode::TranslatedOnly {
        let (line, col_c) = if let Some(tr) = tr_opt {
            let decorated = if seg.is_music {
                format!("♪ {} ♪", tr.trim_matches(|c| c == '♪' || c == ' '))
            } else {
                tr.to_string()
            };
            (decorated, if seg.is_music { p.warning } else { p.fg })
        } else {
            (display_text, p.fg_muted)
        };
        let font = if tr_opt.is_some() {
            p.translation_font_for(p.font_cue(), Some(&line))
        } else {
            p.font_cue()
        };
        text_col = text_col.child(text(line).font(font).color(col_c).w_full().wrap());
    } else {
        text_col = text_col.child(
            text(display_text)
                .font(p.font_cue())
                .color(if seg.is_music { p.warning } else { p.fg })
                .w_full()
                .wrap(),
        );
        if mode == BurnTrackMode::Bilingual {
            if let Some(tr) = tr_opt {
                let tr_line_raw = if seg.is_music {
                    format!("♪ {} ♪", tr.trim_matches(|c| c == '♪' || c == ' '))
                } else {
                    tr.to_string()
                };
                let tr_line = vellum_core::subtitle::wrap_subtitle_words(
                    &tr_line_raw,
                    s.settings.max_wrap_chars,
                    s.settings.max_words_per_line,
                );
                let tr_font = p.translation_font_for(p.font_cue(), Some(&tr_line));
                text_col = text_col.child(
                    text(tr_line)
                        .font(tr_font)
                        .color(if seg.is_music { p.warning } else { p.info })
                        .w_full()
                        .wrap(),
                );
            }
        }
    }

    let issues = qc.issues_for(idx);
    let actor_opt = seg
        .actor
        .as_deref()
        .map(str::trim)
        .filter(|a| !a.is_empty());
    if !issues.is_empty() || actor_opt.is_some() {
        let mut qrow = row().gap(4.0).center_y();
        if let Some(actor) = actor_opt {
            let (r, g, b) = vellum_core::speaker::speaker_palette_color(actor);
            qrow = qrow.child(
                row()
                    .px(5.0)
                    .py(1.0)
                    .gap(4.0)
                    .center_y()
                    .radius(p.r_sm)
                    .fill(ui::rgba(r, g, b, 0.14))
                    .border(1.0, ui::rgba(r, g, b, 0.45))
                    .child(el().size(6.0, 6.0).radius(3.0).fill(ui::rgb(r, g, b)))
                    .child(text(actor).font(p.font_micro()).color(ui::rgb(r, g, b))),
            );
        }
        for &iss in issues.iter().take(3) {
            qrow = qrow.child(ui::badge(p, iss.label(), BadgeVariant::Destructive));
        }
        text_col = text_col.child(qrow);
    }

    let in_bulk = s.selected_indices.contains(&idx);
    let mut r = row()
        .key(format!("cue-row-{idx}"))
        .w_full()
        .pr(14.0)
        .pl(10.0)
        .py(s.settings.row_density.row_py())
        .gap(8.0)
        .center_y()
        .cursor(Cursor::Pointer)
        .fill(bg)
        .hover_fill(if selected { p.selected } else { p.hover })
        .on_press(move |s: &mut State| s.select_cue(idx))
        // Crisp 2px Linear/VS Code selection bar
        .child(el().w(2.0).h(p.sz(24.0)).fill(if selected {
            p.accent
        } else {
            Color::TRANSPARENT
        }))
        .child(
            el().key(format!("cue-rchk-{idx}"))
                .size(13.0, 13.0)
                .radius(3.0)
                .cursor(Cursor::Pointer)
                .fill(if in_bulk {
                    p.accent
                } else {
                    Color::TRANSPARENT
                })
                .border(1.0, if in_bulk { p.accent } else { p.border })
                .center()
                .help("Toggle cue in multi-selection for bulk AI fix / shift / tag / delete")
                .on_press(move |s: &mut State| s.toggle_cue_in_bulk_set(idx))
                .child(if in_bulk {
                    text("✓").font(p.font_micro()).color(p.accent_fg)
                } else {
                    el()
                }),
        );

    if s.settings.show_line_numbers {
        r = r.child(
            el().w(col_num_w).clip_x().child(
                text(format!("{idx:02}"))
                    .font(p.font_mono_sm())
                    .color(if selected { p.accent } else { p.fg_muted }),
            ),
        );
    }

    if s.settings.show_timecode_col {
        r = r.child(
            el().w(col_time_w).clip_x().child(
                text(format!(
                    "{} → {}",
                    format_short_ts(seg.start_ms),
                    format_short_ts(seg.end_ms)
                ))
                .font(p.font_mono_sm())
                .color(p.fg_secondary),
            ),
        );
    }

    r = r.child(text_col);

    if s.settings.show_type_col {
        r = r.child(
            el().w(col_type_w).child(
                el().key(format!("cue-tag-{idx}"))
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut State| s.toggle_music_for(idx))
                    .child(ui::badge(
                        p,
                        if seg.is_music { "♪ MUSIC" } else { "VOICE" },
                        if seg.is_music {
                            BadgeVariant::Warning
                        } else {
                            BadgeVariant::Secondary
                        },
                    )),
            ),
        );
    }

    r
}

fn studio_processing_state(s: &State, p: &Palette, stage: &str, progress: f32, detail: &str) -> El {
    let pct = (progress.clamp(0.0, 1.0) * 100.0).round() as i32;
    let stage_low = stage.to_lowercase();
    let is_vocal = stage_low.contains("vocal") || stage_low.contains("stage 1");
    let is_vad = stage_low.contains("vad") || stage_low.contains("loading whisper");
    let is_whisper = stage_low.contains("stage 2") || stage_low.contains("transcrib");
    let is_other = !is_vocal && !is_vad && !is_whisper;

    let is_smart_rescue = stage_low.contains("smart auto rescue");
    let step1_state = match s.settings.vocal_mode {
        vellum_core::VocalIsolationMode::FastGpu => ("Skipped", BadgeVariant::Secondary),
        vellum_core::VocalIsolationMode::SmartAuto => {
            if is_smart_rescue {
                ("Rescuing", BadgeVariant::Accent)
            } else if is_vad || is_whisper {
                ("Auto Rescue", BadgeVariant::Info)
            } else {
                ("Smart Auto", BadgeVariant::Secondary)
            }
        }
        vellum_core::VocalIsolationMode::FullVocals => {
            if is_vocal {
                ("Running", BadgeVariant::Accent)
            } else if is_vad || is_whisper {
                ("Done ✓", BadgeVariant::Success)
            } else {
                ("Active", BadgeVariant::Accent)
            }
        }
    };
    let step2_state = if is_vad {
        ("Running", BadgeVariant::Accent)
    } else if is_whisper {
        ("Done ✓", BadgeVariant::Success)
    } else {
        ("Pending", BadgeVariant::Secondary)
    };
    let step3_state = if is_whisper {
        ("Streaming", BadgeVariant::Accent)
    } else {
        ("Waiting", BadgeVariant::Secondary)
    };

    let mut card = ui::card_padded(p, "studio-processing-card", 18.0)
        .w_full()
        .max_w(p.sz(420.0))
        .gap(12.0)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(ui::badge(p, "PROCESSING", BadgeVariant::Accent))
                .child(
                    el().grow(1.0).min_w(0.0).clip_x().child(
                        text(truncate_middle(&s.active_filename(), 30))
                            .font(p.font_mono_sm())
                            .color(p.fg_muted),
                    ),
                )
                .child(text(format!("{pct}%")).font(p.font_h2()).color(p.accent)),
        )
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(text(stage).font(p.font_label()).color(p.fg).w_full().wrap())
                .child(
                    text(if detail.is_empty() {
                        "Preparing pipeline..."
                    } else {
                        detail
                    })
                    .font(p.font_mono_sm())
                    .color(p.fg_secondary)
                    .w_full()
                    .wrap(),
                ),
        )
        .child(ui::progress_bar(p, progress, p.accent, 6.0));

    if !is_other {
        card = card.child(
            col()
                .w_full()
                .gap(5.0)
                .pt(2.0)
                .child(proc_step_row(
                    p,
                    "1. Vocal Isolation (Kim_Vocal_2 · 6-Core)",
                    step1_state.0,
                    step1_state.1,
                ))
                .child(proc_step_row(
                    p,
                    "2. Speech & Breath Chunking (Silero VAD)",
                    step2_state.0,
                    step2_state.1,
                ))
                .child(proc_step_row(
                    p,
                    &format!("3. {} Transcription (Whisper GPU)", s.source_lang_label()),
                    step3_state.0,
                    step3_state.1,
                )),
        );
    }

    card = card.child(
        text("Live subtitles will appear here automatically as each spoken segment finishes.")
            .font(p.font_small())
            .color(p.fg_muted)
            .w_full()
            .wrap(),
    );

    col()
        .key("studio-processing")
        .w_full()
        .grow(1.0)
        .padding(18.0)
        .center()
        .child(card)
}

fn proc_step_row(p: &Palette, label: &str, status: &str, variant: BadgeVariant) -> El {
    row()
        .w_full()
        .px(10.0)
        .py(6.0)
        .gap(8.0)
        .center_y()
        .justify_between()
        .radius(p.r_sm)
        .fill(p.bg)
        .border(1.0, p.border)
        .child(text(label).font(p.font_small()).color(p.fg_secondary))
        .child(ui::badge(p, status, variant))
}

fn studio_empty_state(s: &State, p: &Palette) -> El {
    col()
        .key("studio-empty")
        .w_full()
        .grow(1.0)
        .padding(18.0)
        .center()
        .child(
            ui::card_padded(p, "empty-card", 16.0)
                .w_full()
                .max_w(p.sz(360.0))
                .gap(10.0)
                .child(text("No subtitles loaded").font(p.font_h2()).color(p.fg))
                .child(
                    text("Drop a video, subtitle file, or folder to start.")
                        .font(p.font_small())
                        .color(p.fg_muted)
                        .w_full()
                        .wrap(),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(
                            ui::button(
                                p,
                                if s.input_path.text.trim().is_empty() {
                                    "empty-open-media"
                                } else {
                                    "empty-transcribe"
                                },
                                if s.input_path.text.trim().is_empty() {
                                    "Open Video"
                                } else {
                                    "▶ Transcribe"
                                },
                                BtnVariant::Primary,
                            )
                            .grow(1.0)
                            .on_press(|s: &mut State| {
                                if s.input_path.text.trim().is_empty() {
                                    s.start_file_picker(false, false);
                                } else {
                                    s.start_transcription();
                                }
                            }),
                        )
                        .child(
                            ui::button(p, "empty-open-srt", "Open SRT", BtnVariant::Outline)
                                .on_press(|s: &mut State| s.start_file_picker(true, false)),
                        ),
                ),
        )
}

fn filter_tab(p: &Palette, key: &str, label: &str, active: bool, target: SegmentFilter) -> El {
    let button = el()
        .key(key)
        .h(p.sz(25.0))
        .px(10.0)
        .radius(13.0)
        .center()
        .cursor(Cursor::Pointer)
        .fill(if active {
            p.accent_soft
        } else {
            Color::TRANSPARENT
        })
        .hover_fill(if active { p.accent_soft } else { p.hover })
        .motion(motion::SNAPPY)
        .on_press(move |s: &mut State| s.filter = target)
        .child(text(label).font(p.font_small()).color(if active {
            p.accent
        } else {
            p.fg_secondary
        }));
    ui::studio_control(p, button, key)
}
