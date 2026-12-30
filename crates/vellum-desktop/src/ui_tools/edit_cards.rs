use super::controls::stepper;
use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::State;
use rune::{Cursor, El, col, el, row, text, text_input};
use vellum_core::edit::CasingMode;

pub(crate) struct EditCardSet {
    pub find_replace: El,
    pub cleanup: El,
    pub files_history: El,
}

pub(crate) fn build_edit_card_set(s: &State, p: &Palette) -> EditCardSet {
    let has_cues = !s.segments.is_empty();
    let v_act = if has_cues {
        BtnVariant::Outline
    } else {
        BtnVariant::Disabled
    };

    let find_matches_n = s.find_match_indices().len();
    let find_has_q = !s.find_input.text.trim().is_empty();
    let find_card = ui::card_padded(p, "eqc-card-find", 15.0)
        .min_w(0.0)
        .gap(9.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(ui::card_header(
                    p,
                    "Find & Replace (Regex)",
                    "Search and bulk-replace across original cues or translations.",
                ))
                .child(if find_has_q {
                    ui::badge(
                        p,
                        format!(
                            "{find_matches_n} match{}",
                            if find_matches_n == 1 { "" } else { "es" }
                        ),
                        if find_matches_n > 0 {
                            BadgeVariant::Accent
                        } else {
                            BadgeVariant::Warning
                        },
                    )
                } else {
                    el()
                }),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(
                    text_input(&s.find_input, p.font_small())
                        .key("tl-find-in")
                        .label("Find pattern")
                        .placeholder(
                            if s.find_regex { "Regex..." } else { "Find..." },
                            p.fg_muted,
                        )
                        .color(p.fg)
                        .grow(1.0)
                        .h(p.sz(29.0))
                        .px(8.0)
                        .py(5.0)
                        .radius(p.r_sm)
                        .fill(p.input_bg)
                        .border(1.0, p.border)
                        .focus_border(p.ring)
                        .on_edit(|s: &mut State| &mut s.find_input),
                )
                .child(
                    text_input(&s.replace_input, p.font_small())
                        .key("tl-repl-in")
                        .label("Replace with")
                        .placeholder("Replace...", p.fg_muted)
                        .color(p.fg)
                        .grow(1.0)
                        .h(p.sz(29.0))
                        .px(8.0)
                        .py(5.0)
                        .radius(p.r_sm)
                        .fill(p.input_bg)
                        .border(1.0, p.border)
                        .focus_border(p.ring)
                        .on_edit(|s: &mut State| &mut s.replace_input),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(5.0)
                .child(
                    ui::button_sm(
                        p,
                        "tl-find-re",
                        ".*",
                        if s.find_regex {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Outline
                        },
                    )
                    .on_press(|s: &mut State| s.find_regex = !s.find_regex),
                )
                .child(
                    ui::button_sm(
                        p,
                        "tl-find-case",
                        "Aa",
                        if s.find_case_sensitive {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Outline
                        },
                    )
                    .on_press(|s: &mut State| s.find_case_sensitive = !s.find_case_sensitive),
                )
                .child(
                    ui::button_sm(
                        p,
                        "tl-find-tr",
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
                    ui::button_sm(
                        p,
                        "tl-replace-all",
                        "Replace All",
                        if has_cues {
                            BtnVariant::Primary
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .grow(1.0)
                    .on_press(|s: &mut State| s.apply_find_replace()),
                ),
        )
        .child(ui::separator(p))
        .child(ui::inspector_header(
            p,
            "BATCH REPLACE RULES",
            Some(
                row()
                    .gap(4.0)
                    .child(
                        ui::button_sm(p, "tl-load-rules", "Load", BtnVariant::Outline)
                            .help("Load saved batch-replace rules for the active series")
                            .on_press(|s: &mut State| s.load_series_replace_rules()),
                    )
                    .child(
                        ui::button_sm(p, "tl-save-rules", "Save", BtnVariant::Outline)
                            .help("Save these batch-replace rules for the active series")
                            .on_press(|s: &mut State| s.save_series_replace_rules()),
                    )
                    .child(
                        ui::button_sm(
                            p,
                            "tl-run-multi",
                            "Run Batch",
                            if has_cues {
                                BtnVariant::AccentSoft
                            } else {
                                BtnVariant::Disabled
                            },
                        )
                        .on_press(|s: &mut State| s.apply_multiple_replace()),
                    ),
            ),
        ))
        .child(
            text_input(&s.multi_replace_input, p.font_mono_sm())
                .key("tl-multi-in")
                .label("Multiple replace rules")
                .placeholder("old => new (or re:regex => new)", p.fg_muted)
                .color(p.fg)
                .w_full()
                .h(p.sz(58.0))
                .padding(8.0)
                .radius(p.r_sm)
                .fill(p.input_bg)
                .border(1.0, p.border)
                .focus_border(p.ring)
                .on_edit(|s: &mut State| &mut s.multi_replace_input),
        );

    let cleanup_card = ui::card_padded(p, "eqc-card-clean", 15.0)
        .min_w(0.0)
        .gap(9.0)
        .child(ui::card_header(
            p,
            "Casing, Cleanup & Script Normalization",
            "Language-aware casing, line wrapping, punctuation cleanup, HI/tag stripping, and RTL/Urdu script normalization.",
        ))
        .child(
            row()
                .w_full()
                .gap(5.0)
                .child(
                    ui::button_sm(p, "tl-cs-sent", "Sentence", v_act)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.apply_casing(CasingMode::Sentence)),
                )
                .child(
                    ui::button_sm(p, "tl-cs-tit", "Title", v_act)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.apply_casing(CasingMode::Title)),
                )
                .child(
                    ui::button_sm(p, "tl-cs-up", "UPPER", v_act)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.apply_casing(CasingMode::Upper)),
                )
                .child(
                    ui::button_sm(p, "tl-cs-lo", "lower", v_act)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.apply_casing(CasingMode::Lower)),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(5.0)
                .child(
                    ui::button_sm(p, "tl-rm-hi", "Remove HI", v_act)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.apply_remove_hi()),
                )
                .child(
                    ui::button_sm(p, "tl-rm-tags", "Strip Tags", v_act)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.apply_remove_tags()),
                )
                .child(
                    ui::button_sm(p, "tl-sp-long", "Split Long", v_act)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.apply_split_long()),
                )
                .child(
                    ui::button_sm(
                        p,
                        "tl-sp-words",
                        format!(
                            "Split >{}w",
                            if s.settings.max_words_per_cue >= 4 {
                                s.settings.max_words_per_cue
                            } else {
                                vellum_core::subtitle::DEFAULT_MAX_WORDS_PER_CUE
                            }
                        ),
                        v_act,
                    )
                    .grow(1.0)
                    .on_press(|s: &mut State| s.apply_split_by_max_words()),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(
                    text("Sentence Limit")
                        .font(p.font_micro())
                        .color(p.fg_muted),
                )
                .child(stepper(
                    p,
                    "tl-wpc-step",
                    if s.settings.max_words_per_cue == 0 {
                        "Off".to_string()
                    } else {
                        format!("{} w", s.settings.max_words_per_cue)
                    }
                    .as_str(),
                    |s| {
                        let next = if s.settings.max_words_per_cue <= 4 {
                            0
                        } else {
                            s.settings.max_words_per_cue - 1
                        };
                        s.set_max_words_per_cue(next);
                    },
                    |s| {
                        let next = if s.settings.max_words_per_cue == 0 {
                            4
                        } else {
                            s.settings.max_words_per_cue + 1
                        };
                        s.set_max_words_per_cue(next);
                    },
                ))
                .child(
                    text("Line")
                        .font(p.font_micro())
                        .color(p.fg_muted),
                )
                .child(stepper(
                    p,
                    "tl-wpl-step",
                    &format!("{} w", s.settings.max_words_per_line),
                    |s| {
                        let v = s.settings.max_words_per_line.saturating_sub(1);
                        s.set_max_words_per_line(v);
                    },
                    |s| {
                        let v = s.settings.max_words_per_line + 1;
                        s.set_max_words_per_line(v);
                    },
                ))
                .child(rune::spacer())
                .child(
                    ui::button_sm(p, "tl-wl-std", "Netflix 7/14", BtnVariant::Ghost)
                        .on_press(|s: &mut State| {
                            s.apply_word_limit_preset(7, 14, 42, "Netflix / BBC Standard");
                        }),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(5.0)
                .child(
                    ui::button_sm(p, "tl-unbrk", "Unbreak", v_act)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.apply_unbreak()),
                )
                .child(
                    ui::button_sm(p, "tl-mg-sh", "Merge Short", v_act)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.apply_merge_short()),
                )
                .child(
                    ui::button_sm(p, "tl-mg-sm", "Merge Same", v_act)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.apply_merge_same()),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(5.0)
                .child(
                    ui::button_sm(p, "tl-clean-punct", "Clean Punctuation (, / Spacing)", v_act)
                        .grow(1.0)
                        .help("Strips dangling trailing commas/semicolons, fixes orphaned split punctuation, spacing & sentence casing across all cues")
                        .on_press(|s: &mut State| s.apply_clean_punctuation()),
                )
                .child(
                    ui::button_sm(p, "tl-fix-ur", "Normalize RTL / Urdu Script (ک / ی / ۔)", v_act)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.apply_fix_urdu_script()),
                ),
        );

    let mut hist_col = col().w_full();
    if s.undo_stack.is_empty() {
        hist_col = hist_col.child(
            text("No edits recorded yet.")
                .font(p.font_small())
                .color(p.fg_muted),
        );
    } else {
        let start_i = s.undo_stack.len().saturating_sub(5);
        for i in (start_i..s.undo_stack.len()).rev() {
            let entry = &s.undo_stack[i];
            hist_col = hist_col
                .child(
                    row()
                        .key(format!("hist-row-{i}"))
                        .w_full()
                        .px(4.0)
                        .py(6.0)
                        .center_y()
                        .justify_between()
                        .radius(p.r_sm)
                        .cursor(Cursor::Pointer)
                        .hover_fill(p.hover)
                        .on_press(move |s: &mut State| s.restore_history_step(i))
                        .child(
                            text(format!("#{} {}", i + 1, entry.label))
                                .font(p.font_small())
                                .color(p.fg),
                        )
                        .child(text("Restore").font(p.font_micro()).color(p.accent)),
                )
                .child(ui::separator(p));
        }
    }

    let files_hist_card = ui::card_padded(p, "eqc-card-hist", 15.0)
        .min_w(0.0)
        .gap(9.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    text("File Join / Split & Undo History")
                        .font(p.font_h2())
                        .color(p.fg),
                )
                .child(ui::badge(
                    p,
                    format!("{} steps", s.undo_stack.len()),
                    BadgeVariant::Secondary,
                )),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(
                    ui::button_sm(
                        p,
                        "tl-append",
                        "+ Append Subtitle File",
                        BtnVariant::Outline,
                    )
                    .grow(1.0)
                    .on_press(|s: &mut State| s.start_append_subtitle_picker()),
                )
                .child(
                    ui::button_sm(p, "tl-split-file", "Split File @ Cue", v_act)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.split_subtitle_files()),
                ),
        )
        .child(ui::separator(p))
        .child(hist_col);

    EditCardSet {
        find_replace: find_card,
        cleanup: cleanup_card,
        files_history: files_hist_card,
    }
}
