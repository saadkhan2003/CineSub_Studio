use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::{CompareFilter, NavPage, State};
use rune::{Color, El, ScrollSpec, col, el, row, spacer, text};
use vellum_core::edit::{DiffStatus, DiffTokenKind, MergeSubMode, word_diff};
use vellum_core::subtitle::format_short_ts;

// ─── Page G: Subtitle Edit Feature #3 — Side-by-Side Subtitle Compare & Merge ───

pub fn page_compare_merge(s: &State, p: &Palette) -> El {
    let report = s.compare_report();
    let has_cmp = !s.compare_segments.is_empty();
    let has_undo = !s.undo_stack.is_empty();
    let total_rows = report.rows.len();
    let total_diffs = report.total_diffs();

    let top_card = ui::card_padded(p, "cmp-top-card", 14.0)
        .w_full()
        .gap(10.0)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(text("Subtitle Compare & Merge by Timecode").font(p.font_h2()).color(p.fg))
                .child(ui::badge(
                    p,
                    if !has_cmp {
                        "No Compare File".to_string()
                    } else if total_diffs == 0 {
                        "100% Identical ✓".to_string()
                    } else {
                        format!("{total_diffs} diff(s) / {total_rows} rows")
                    },
                    if !has_cmp {
                        BadgeVariant::Secondary
                    } else if total_diffs == 0 {
                        BadgeVariant::Success
                    } else {
                        BadgeVariant::Warning
                    },
                ))
                .child(spacer())
                .child(
                    ui::button_sm(
                        p,
                        "cmp-save-btn",
                        if s.has_unsaved_changes() { "Save Merged •" } else { "Save Merged" },
                        if s.has_unsaved_changes() { BtnVariant::Primary } else { BtnVariant::Outline },
                    )
                    .help("Save merged subtitles & project permanently (Ctrl+S)")
                    .on_press(|s: &mut State| {
                        if !s.segments.is_empty() {
                            s.export_current(s.settings.output_format);
                        } else {
                            s.save_all_changes("Compare & Merge");
                        }
                    }),
                )
                .child(
                    ui::button_sm(p, "cmp-open-btn", "Open Compare File", BtnVariant::Primary)
                        .on_press(|s: &mut State| s.start_compare_sub_picker()),
                )
                .child(
                    ui::button_sm(
                        p,
                        "cmp-undo-btn",
                        "Compare vs Last Undo",
                        if has_undo { BtnVariant::AccentSoft } else { BtnVariant::Disabled },
                    )
                    .on_press(|s: &mut State| s.load_compare_from_undo()),
                )
                .child(
                    ui::button_sm(
                        p,
                        "cmp-adopt-all-btn",
                        format!("← Adopt All Diffs ({total_diffs})"),
                        if has_cmp && total_diffs > 0 {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .help("Apply every differing or missing cue from the right-hand file into your active track (Ctrl+Z to undo)")
                    .on_press(|s: &mut State| s.adopt_all_compare_diffs()),
                )
                .child(
                    ui::button_sm(
                        p,
                        "cmp-clear-btn",
                        "Clear",
                        if has_cmp { BtnVariant::Outline } else { BtnVariant::Disabled },
                    )
                    .on_press(|s: &mut State| {
                        s.compare_segments.clear();
                        s.compare_label.clear();
                    }),
                ),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .gap(6.0)
                .child(
                    ui::button_sm(
                        p,
                        "cmp-flt-all",
                        format!("All ({total_rows})"),
                        if s.compare_filter == CompareFilter::All {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Outline
                        },
                    )
                    .on_press(|s: &mut State| s.compare_filter = CompareFilter::All),
                )
                .child(
                    ui::button_sm(
                        p,
                        "cmp-flt-diff",
                        format!("Diffs Only ({total_diffs})"),
                        if s.compare_filter == CompareFilter::DiffsOnly {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Outline
                        },
                    )
                    .on_press(|s: &mut State| s.compare_filter = CompareFilter::DiffsOnly),
                )
                .child(
                    ui::button_sm(
                        p,
                        "cmp-flt-time",
                        format!("Timing Diffs ({})", report.timing_diff_count),
                        if s.compare_filter == CompareFilter::TimingOnly {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Outline
                        },
                    )
                    .on_press(|s: &mut State| s.compare_filter = CompareFilter::TimingOnly),
                )
                .child(spacer())
                .child(text("MERGE:").font(p.font_micro()).color(p.fg_muted))
                .child(
                    ui::button_sm(
                        p,
                        "cmp-mrg-tr",
                        "Attach as Translation",
                        if has_cmp && !s.segments.is_empty() {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .on_press(|s: &mut State| {
                        s.apply_merge_subtitles(MergeSubMode::AttachAsTranslation)
                    }),
                )
                .child(
                    ui::button_sm(
                        p,
                        "cmp-mrg-comb",
                        "Combine Both",
                        if has_cmp { BtnVariant::Outline } else { BtnVariant::Disabled },
                    )
                    .on_press(|s: &mut State| {
                        s.apply_merge_subtitles(MergeSubMode::CombineChronological)
                    }),
                )
                .child(
                    ui::button_sm(
                        p,
                        "cmp-mrg-repl",
                        "Adopt Text (Keep Timing)",
                        if has_cmp && !s.segments.is_empty() {
                            BtnVariant::Outline
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .on_press(|s: &mut State| {
                        s.apply_merge_subtitles(MergeSubMode::ReplaceTextKeepTiming)
                    }),
                ),
        );

    let right_hdr = if s.compare_label.is_empty() {
        "COMPARE FILE (RIGHT)".to_string()
    } else {
        format!("COMPARE: {}", s.compare_label)
    };

    let mut diff_list = col()
        .key("cmp-diff-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        });

    if !has_cmp {
        diff_list = diff_list.child(
            col()
                .w_full()
                .py(48.0)
                .px(24.0)
                .center()
                .gap(8.0)
                .child(
                    text("No comparison file loaded")
                        .font(p.font_h2())
                        .color(p.fg_secondary),
                )
                .child(
                    text("Open a second .SRT / .ASS / .VTT file or compare against your last Undo snapshot to inspect diffs cue-by-cue.")
                        .font(p.font_small())
                        .color(p.fg_muted),
                )
                .child(
                    row()
                        .pt(6.0)
                        .gap(8.0)
                        .child(
                            ui::button_sm(p, "cmp-empty-open", "Open Compare File", BtnVariant::Primary)
                                .on_press(|s: &mut State| s.start_compare_sub_picker()),
                        )
                        .child(
                            ui::button_sm(
                                p,
                                "cmp-empty-undo",
                                "Compare vs Last Undo",
                                if has_undo { BtnVariant::Outline } else { BtnVariant::Disabled },
                            )
                            .on_press(|s: &mut State| s.load_compare_from_undo()),
                        ),
                ),
        );
    } else {
        let mut shown = 0usize;
        for row_item in report.rows.iter().take(200) {
            let keep = match s.compare_filter {
                CompareFilter::All => true,
                CompareFilter::DiffsOnly => row_item.status.is_diff(),
                CompareFilter::TimingOnly => matches!(
                    row_item.status,
                    DiffStatus::TimingChanged | DiffStatus::BothChanged
                ),
            };
            if !keep {
                continue;
            }
            shown += 1;

            let (badge_var, row_bg) = match row_item.status {
                DiffStatus::Same => (BadgeVariant::Success, Color::TRANSPARENT),
                DiffStatus::TextChanged => (BadgeVariant::Accent, p.accent_soft),
                DiffStatus::TimingChanged => (BadgeVariant::Warning, p.warning_soft),
                DiffStatus::BothChanged => (BadgeVariant::Warning, p.warning_soft),
                DiffStatus::OnlyInLeft | DiffStatus::OnlyInRight => {
                    (BadgeVariant::Destructive, p.destructive_soft)
                }
            };

            let left_ts = row_item
                .left
                .as_ref()
                .map(|c| {
                    format!(
                        "{} → {}",
                        format_short_ts(c.start_ms),
                        format_short_ts(c.end_ms)
                    )
                })
                .unwrap_or_else(|| "—".to_string());
            let left_txt = row_item
                .left
                .as_ref()
                .map(|c| {
                    if c.is_music {
                        format!("♪ {} ♪", c.text)
                    } else {
                        c.text.clone()
                    }
                })
                .unwrap_or_else(|| "(missing)".to_string());

            let right_ts = row_item
                .right
                .as_ref()
                .map(|c| {
                    let base = format!(
                        "{} → {}",
                        format_short_ts(c.start_ms),
                        format_short_ts(c.end_ms)
                    );
                    if row_item.start_diff_ms.abs() > 40 {
                        format!("{base} ({:+}ms)", row_item.start_diff_ms)
                    } else {
                        base
                    }
                })
                .unwrap_or_else(|| "—".to_string());
            let right_txt = row_item
                .right
                .as_ref()
                .map(|c| {
                    if c.is_music {
                        format!("♪ {} ♪", c.text)
                    } else {
                        c.text.clone()
                    }
                })
                .unwrap_or_else(|| "(missing)".to_string());

            let left_idx = row_item.left.as_ref().map(|c| c.index);
            let jump_ms = row_item
                .left
                .as_ref()
                .or(row_item.right.as_ref())
                .map(|c| c.start_ms)
                .unwrap_or(0);
            let right_clone = row_item.right.clone();
            let can_adopt = row_item.status.is_diff() && right_clone.is_some();

            let is_text_diff = matches!(
                row_item.status,
                DiffStatus::TextChanged | DiffStatus::BothChanged
            );
            let (left_body, right_body) = if is_text_diff {
                let (lt, rt) = word_diff(&left_txt, &right_txt);
                let mut l_wrap = row().w_full().wrap().gap(3.0);
                for tok in lt {
                    if tok.kind == DiffTokenKind::Removed {
                        l_wrap = l_wrap.child(
                            el().px(4.0)
                                .py(1.0)
                                .radius(3.0)
                                .fill(p.destructive_soft)
                                .border(1.0, p.destructive_border)
                                .child(text(tok.text).font(p.font_body()).color(p.destructive)),
                        );
                    } else {
                        l_wrap = l_wrap.child(text(tok.text).font(p.font_body()).color(p.fg));
                    }
                }
                let mut r_wrap = row().w_full().wrap().gap(3.0);
                for tok in rt {
                    if tok.kind == DiffTokenKind::Added {
                        r_wrap = r_wrap.child(
                            el().px(4.0)
                                .py(1.0)
                                .radius(3.0)
                                .fill(p.success_soft)
                                .border(1.0, p.success)
                                .child(text(tok.text).font(p.font_body()).color(p.success)),
                        );
                    } else {
                        r_wrap = r_wrap.child(text(tok.text).font(p.font_body()).color(p.fg));
                    }
                }
                (l_wrap, r_wrap)
            } else {
                (
                    text(left_txt)
                        .font(p.font_body())
                        .color(p.fg)
                        .w_full()
                        .wrap(),
                    text(right_txt)
                        .font(p.font_body())
                        .color(p.fg)
                        .w_full()
                        .wrap(),
                )
            };

            diff_list = diff_list
                .child(
                    row()
                        .key(format!("cmp-r-{}", row_item.row_num))
                        .w_full()
                        .px(12.0)
                        .py(8.0)
                        .gap(10.0)
                        .center_y()
                        .fill(row_bg)
                        .child(
                            el().w(p.sz(30.0)).child(
                                text(format!("{:02}", row_item.row_num))
                                    .font(p.font_mono_sm())
                                    .color(p.fg_muted),
                            ),
                        )
                        .child(el().w(p.sz(78.0)).child(ui::badge(
                            p,
                            row_item.status.label(),
                            badge_var,
                        )))
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(2.0)
                                .child(text(left_ts).font(p.font_micro()).color(p.fg_muted))
                                .child(left_body),
                        )
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(2.0)
                                .child(text(right_ts).font(p.font_micro()).color(p.info))
                                .child(right_body),
                        )
                        .child(
                            row()
                                .w(p.sz(120.0))
                                .gap(4.0)
                                .center_y()
                                .child(
                                    ui::button_sm(
                                        p,
                                        format!("cmp-play-{}", row_item.row_num),
                                        "▶",
                                        BtnVariant::Ghost,
                                    )
                                    .px(5.0)
                                    .help("Jump video to this cue and audition in Studio")
                                    .on_press(
                                        move |s: &mut State| {
                                            s.seek_player_ms(jump_ms);
                                            if let Some(i) = left_idx {
                                                s.select_cue(i);
                                            }
                                            s.open_page(NavPage::Studio);
                                        },
                                    ),
                                )
                                .child(if can_adopt {
                                    let seg_r = right_clone.unwrap();
                                    ui::button_sm(
                                        p,
                                        format!("cmp-adopt-{}", row_item.row_num),
                                        "← Adopt",
                                        BtnVariant::Outline,
                                    )
                                    .on_press(
                                        move |s: &mut State| {
                                            s.adopt_compare_cue(left_idx, seg_r.clone())
                                        },
                                    )
                                } else {
                                    text("✓").font(p.font_mono_sm()).color(p.success)
                                }),
                        ),
                )
                .child(ui::separator(p));
        }

        if shown == 0 {
            diff_list = diff_list.child(
                el().w_full().padding(24.0).center().child(
                    text("No differences match this filter ✓")
                        .font(p.font_body())
                        .color(p.success),
                ),
            );
        }
    }

    let table_card = ui::card(p, "cmp-table-card")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(
            row()
                .w_full()
                .h(p.sz(30.0))
                .px(12.0)
                .gap(10.0)
                .center_y()
                .fill(p.muted)
                .child(el().w(p.sz(30.0)).child(ui::section_label(p, "#")))
                .child(el().w(p.sz(78.0)).child(ui::section_label(p, "STATUS")))
                .child(el().grow(1.0).child(ui::section_label(
                    p,
                    &format!("ACTIVE SUBTITLE ({})", s.segments.len()),
                )))
                .child(el().grow(1.0).child(ui::section_label(p, &right_hdr)))
                .child(el().w(p.sz(120.0)).child(ui::section_label(p, "ACTION"))),
        )
        .child(ui::separator(p))
        .child(diff_list);

    col()
        .key("page-compare-merge")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(16.0)
        .gap(12.0)
        .child(top_card)
        .child(table_card)
}
