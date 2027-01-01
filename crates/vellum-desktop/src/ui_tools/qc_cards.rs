use super::controls::qc_stat_row;
use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::{NavPage, State};
use rune::{Cursor, El, ScrollSpec, col, row, text};
use vellum_core::edit::{AuditIssue, AuditIssueKind, SortCriteria};
use vellum_core::subtitle::format_short_ts;
use vellum_core::subtitle::quran::AyahMatch;
use vellum_core::translate::ProofreadScope;

pub(crate) struct QcCardSet {
    pub missing_speech: El,
    pub broadcast_qc: El,
    pub audit_voices: El,
    pub ai_proofreader: El,
    pub sort_backup: El,
}

pub(crate) fn build_qc_card_set(s: &State, p: &Palette) -> QcCardSet {
    let qc = s.qc_report();
    let st = s.stats();
    let has_cues = !s.segments.is_empty();
    let v_act = if has_cues {
        BtnVariant::Outline
    } else {
        BtnVariant::Disabled
    };
    let pass_frac = (st.netflix_pass_pct / 100.0).clamp(0.0, 1.0) as f32;

    // ── Missing Speech Gap Scanner & High-Sensitivity Whisper Region Rescue ──
    let gaps = s.missing_speech_gaps();
    let has_media = !s.input_path.text.trim().is_empty() && !s.waveform_peaks.is_empty();
    let idle = !s.is_running();
    let mut gaps_col = col()
        .key("eqc-gaps-scroll")
        .w_full()
        .max_h(p.sz(168.0))
        .gap(4.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        });
    if !has_media {
        gaps_col = gaps_col.child(
            text("Load a video or audio file (with decoded waveform peaks) to scan for missing speech.")
                .font(p.font_small())
                .color(p.fg_muted),
        );
    } else if gaps.is_empty() {
        gaps_col = gaps_col.child(
            text("No uncovered speech gaps detected ✓")
                .font(p.font_small())
                .color(p.success),
        );
    } else {
        let shown = gaps.len().min(12);
        for (gi, g) in gaps.iter().take(shown).enumerate() {
            let gs = g.start_ms;
            let ge = g.end_ms;
            let gdur = g.duration_s();
            let gpeak = g.peak_energy;
            let gavg = g.avg_energy;
            gaps_col = gaps_col.child(
                row()
                    .key(format!("eqc-gap-{gi}"))
                    .w_full()
                    .px(7.0)
                    .py(5.0)
                    .gap(6.0)
                    .center_y()
                    .radius(p.r_sm)
                    .fill(p.muted)
                    .border(1.0, p.border)
                    .child(
                        col()
                            .gap(1.0)
                            .grow(1.0)
                            .min_w(0.0)
                            .child(
                                text(format!(
                                    "{} → {} · {:.1}s",
                                    format_short_ts(gs),
                                    format_short_ts(ge),
                                    gdur
                                ))
                                .font(p.font_mono_sm())
                                .color(p.fg),
                            )
                            .child(
                                text(format!(
                                    "Energy peak {:.0}% · avg {:.0}% · no subtitle",
                                    gpeak * 100.0,
                                    gavg * 100.0
                                ))
                                .font(p.font_micro())
                                .color(p.fg_muted),
                            ),
                    )
                    .child(
                        ui::button_sm(
                            p,
                            format!("eqc-gap-listen-{gi}"),
                            "Listen",
                            BtnVariant::Outline,
                        )
                        .px(6.0)
                        .on_press(move |s: &mut State| s.focus_missing_gap_in_studio(gs, ge)),
                    )
                    .child(
                        ui::button_sm(
                            p,
                            format!("eqc-gap-rescue-{gi}"),
                            "Rescue",
                            if idle {
                                BtnVariant::AccentSoft
                            } else {
                                BtnVariant::Disabled
                            },
                        )
                        .px(6.0)
                        .on_press(move |s: &mut State| {
                            s.start_rescue_transcribe_regions(
                                vec![(gs, ge)],
                                &format!("Gap {gdur:.1}s"),
                            )
                        }),
                    ),
            );
        }
        if gaps.len() > shown {
            gaps_col = gaps_col.child(
                text(format!(
                    "+ {} more uncovered gap(s) — use Rescue All Gaps to fill the whole episode",
                    gaps.len() - shown
                ))
                .font(p.font_micro())
                .color(p.fg_muted),
            );
        }
    }

    let mut missing_desc = col()
        .w_full()
        .gap(2.0)
        .child(
            text("Scans uncovered audio ≥1.8s with speech/music energy (no subtitle).")
                .font(p.font_small())
                .color(p.fg_muted),
        )
        .child(
            text("Rescues only those slices — Whisper VAD OFF, beam ≥5, up to 4.5× quiet boost.")
                .font(p.font_small())
                .color(p.fg_muted),
        );
    if s.rescue_vocal_split {
        missing_desc = missing_desc.child(
            text("Vocal Split ON: Kim_Vocal_2 isolates speech from music/drums before Whisper.")
                .font(p.font_small())
                .color(p.info),
        );
    }

    let missing_speech_card = ui::card_padded(p, "eqc-card-missing-speech", 15.0)
        .min_w(0.0)
        .gap(8.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    text("Missing Speech Gap Scanner")
                        .font(p.font_h2())
                        .color(p.fg),
                )
                .child(
                    row()
                        .center_y()
                        .gap(6.0)
                        .child(ui::badge(
                            p,
                            if gaps.len() == 1 {
                                "1 gap".to_string()
                            } else {
                                format!("{} gaps", gaps.len())
                            },
                            if gaps.is_empty() {
                                BadgeVariant::Success
                            } else {
                                BadgeVariant::Warning
                            },
                        ))
                        .child(
                            ui::button_sm(
                                p,
                                "eqc-gap-vocal-split",
                                if s.rescue_vocal_split {
                                    "Vocal Split: ON"
                                } else {
                                    "Vocal Split: OFF"
                                },
                                if s.rescue_vocal_split {
                                    BtnVariant::Primary
                                } else {
                                    BtnVariant::Outline
                                },
                            )
                            .px(7.0)
                            .on_press(|s: &mut State| s.toggle_rescue_vocal_split()),
                        ),
                ),
        )
        .child(missing_desc)
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(
                    ui::button_sm(
                        p,
                        "eqc-gap-scan",
                        "Find Missing Speech",
                        if has_media {
                            BtnVariant::Outline
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .on_press(|s: &mut State| s.scan_missing_speech_gaps()),
                )
                .child(
                    ui::button_sm(
                        p,
                        "eqc-gap-rescue-sel",
                        "⇧T Transcribe Sel",
                        if has_media && idle {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .on_press(|s: &mut State| s.start_rescue_transcribe_selection()),
                )
                .child(if !idle && s.ai_cancel.is_some() && !s.ai_running {
                    ui::button_sm(
                        p,
                        "eqc-gap-rescue-stop",
                        "Stop Rescue",
                        BtnVariant::Destructive,
                    )
                    .grow(1.0)
                    .on_press(|s: &mut State| s.cancel_ai_job())
                } else {
                    ui::button_sm(
                        p,
                        "eqc-gap-rescue-all",
                        if gaps.is_empty() {
                            "Rescue All Gaps".to_string()
                        } else {
                            format!("Rescue All Gaps ({})", gaps.len())
                        },
                        if has_media && !gaps.is_empty() && idle {
                            BtnVariant::Primary
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .grow(1.0)
                    .on_press(|s: &mut State| s.start_rescue_all_missing_gaps())
                }),
        )
        .child(ui::separator(p))
        .child(gaps_col);

    let qc_card = ui::card_padded(p, "eqc-card-qc", 15.0)
        .min_w(0.0)
        .gap(8.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(text("Netflix & Broadcast QC").font(p.font_h2()).color(p.fg))
                .child(ui::badge(
                    p,
                    format!("{:.0}% pass", st.netflix_pass_pct),
                    if qc.total_issues == 0 {
                        BadgeVariant::Success
                    } else {
                        BadgeVariant::Warning
                    },
                )),
        )
        .child(ui::progress_bar(
            p,
            pass_frac,
            if qc.total_issues == 0 {
                p.success
            } else {
                p.warning
            },
            5.0,
        ))
        .child(
            col()
                .w_full()
                .child(
                    qc_stat_row(p, "Overlaps", qc.overlaps)
                        .cursor(Cursor::Pointer)
                        .hover_fill(p.hover)
                        .on_press(|s: &mut State| s.jump_to_qc_category("overlap")),
                )
                .child(
                    qc_stat_row(
                        p,
                        &format!(
                            "Fast Reading (>{:.0} CPS · {})",
                            s.settings.target_lang.netflix_max_cps(),
                            s.settings.target_lang.short_code()
                        ),
                        qc.high_cps,
                    )
                    .cursor(Cursor::Pointer)
                    .hover_fill(p.hover)
                    .on_press(|s: &mut State| s.jump_to_qc_category("cps")),
                )
                .child(
                    qc_stat_row(p, "Too Short (<0.83s)", qc.too_short)
                        .cursor(Cursor::Pointer)
                        .hover_fill(p.hover)
                        .on_press(|s: &mut State| s.jump_to_qc_category("short")),
                )
                .child(
                    qc_stat_row(p, "Too Long (>7.0s)", qc.too_long)
                        .cursor(Cursor::Pointer)
                        .hover_fill(p.hover)
                        .on_press(|s: &mut State| s.jump_to_qc_category("long")),
                )
                .child(
                    qc_stat_row(p, "Wide Lines (>2×Wrap)", qc.wide_lines)
                        .cursor(Cursor::Pointer)
                        .hover_fill(p.hover)
                        .on_press(|s: &mut State| s.jump_to_qc_category("wide")),
                ),
        )
        .child(
            row()
                .w_full()
                .pt(2.0)
                .gap(6.0)
                .child(
                    ui::button_sm(
                        p,
                        "tl-fix-common",
                        "Fix Common Errors",
                        if has_cues {
                            BtnVariant::Primary
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .grow(1.0)
                    .on_press(|s: &mut State| s.apply_fix_common_errors()),
                )
                .child(
                    ui::button_sm(
                        p,
                        "tl-fix-nf",
                        "Fix Netflix QC",
                        if has_cues {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .grow(1.0)
                    .on_press(|s: &mut State| s.apply_fix_netflix_errors()),
                ),
        );

    let ai_card = ui::card_padded(p, "eqc-card-ai", 15.0)
        .min_w(0.0)
        .gap(9.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(text("AI Episode Proofreader").font(p.font_h2()).color(p.fg))
                .child(ui::badge(p, s.settings.provider.label(), BadgeVariant::Accent)),
        )
        .child(
            text(format!(
                "Fixes ASR errors, character & place names ({}), leaked ♪ lyrics & grammar across all {} cues with sliding context.",
                s.series.display_name(),
                s.segments.len()
            ))
            .font(p.font_small())
            .color(p.fg_muted)
            .w_full()
            .wrap(),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(
                    ui::button_sm(
                        p,
                        "tl-ai-fix-orig",
                        format!("AI Fix Original ({})", s.source_lang_code()),
                        if has_cues && !s.is_running() {
                            BtnVariant::Primary
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .grow(1.0)
                    .on_press(|s: &mut State| s.start_ai_proofread(ProofreadScope::Original)),
                )
                .child(
                    ui::button_sm(
                        p,
                        "tl-ai-polish-tr",
                        format!("AI Polish {}", s.settings.target_lang.short_label()),
                        if s.has_translations() && !s.is_running() {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .grow(1.0)
                    .on_press(|s: &mut State| s.start_ai_proofread(ProofreadScope::Translation)),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(
                    ui::button_sm(
                        p,
                        "tl-ai-fix-and-tr",
                        format!(
                            "Fix Original + Translate → {}",
                            s.settings.target_lang.short_label()
                        ),
                        if has_cues && !s.is_running() {
                            BtnVariant::Outline
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .grow(1.0)
                    .on_press(|s: &mut State| {
                        s.start_ai_proofread(ProofreadScope::OriginalAndTranslate)
                    }),
                )
                .child(if s.ai_running {
                    ui::button_sm(p, "tl-ai-cancel", "Cancel", BtnVariant::Destructive)
                        .on_press(|s: &mut State| s.cancel_ai_job())
                } else {
                    ui::button_sm(p, "tl-ai-cfg", "Provider →", BtnVariant::Ghost)
                        .on_press(|s: &mut State| s.open_page(NavPage::Translator))
                }),
        );

    let sort_backup_card = ui::card_padded(p, "eqc-card-sort", 15.0)
        .min_w(0.0)
        .gap(9.0)
        .child(ui::card_header(
            p,
            "Sort, Renumber & Local Backup",
            "Re-order subtitle cues or snapshot/restore a local recovery point.",
        ))
        .child(
            row()
                .w_full()
                .gap(5.0)
                .child(
                    ui::button_sm(p, "tl-s-time", "Time", v_act)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.apply_sort(SortCriteria::StartTime)),
                )
                .child(
                    ui::button_sm(p, "tl-s-dur", "Duration", v_act)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.apply_sort(SortCriteria::Duration)),
                )
                .child(
                    ui::button_sm(p, "tl-s-cps", "CPS", v_act)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.apply_sort(SortCriteria::Cps)),
                )
                .child(
                    ui::button_sm(p, "tl-s-len", "Length", v_act)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.apply_sort(SortCriteria::CharLength)),
                ),
        )
        .child(ui::separator(p))
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(
                    ui::button_sm(p, "tl-bk-save", "Save Backup", v_act)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.save_backup_now()),
                )
                .child(
                    ui::button_sm(p, "tl-bk-rest", "Restore Latest", BtnVariant::Outline)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.restore_backup_now()),
                ),
        );

    let audit = s.consistency_audit();
    let audit_pct = audit.health_pct();
    let audit_fixable = audit.auto_fixable_count();
    let male_tagged = s
        .segments
        .iter()
        .filter(|seg| {
            seg.actor
                .as_deref()
                .is_some_and(|a| a.trim().ends_with("(M)"))
        })
        .count();
    let female_tagged = s
        .segments
        .iter()
        .filter(|seg| {
            seg.actor
                .as_deref()
                .is_some_and(|a| a.trim().ends_with("(F)"))
        })
        .count();

    let (recitation_issues, general_issues): (Vec<_>, Vec<_>) =
        audit.issues.iter().partition(|issue| {
            matches!(
                issue.kind,
                AuditIssueKind::RecitationTag | AuditIssueKind::AyahReview
            )
        });
    let audit_issues_col = if general_issues.is_empty() {
        text("No general consistency issues found")
            .font(p.font_small())
            .color(p.success)
    } else {
        audit_issue_rows(p, "general", &general_issues)
    };

    let mut recitation_section = col().w_full().gap(4.0);
    if !audit.ayah_matches.is_empty() || !recitation_issues.is_empty() {
        recitation_section = recitation_section
            .child(ui::separator(p))
            .child(ui::section_label(p, "AYAH & RECITATION"))
            .child(audit_issue_rows(p, "recitation", &recitation_issues));
        for &(index, detected) in audit
            .ayah_matches
            .iter()
            .filter(|(_, detected)| matches!(detected, AyahMatch::ArabicText(_)))
            .take(5)
        {
            recitation_section = recitation_section.child(
                ui::button_sm(
                    p,
                    format!("audit-ayah-{index}"),
                    format!("#{index:02} · {}", detected.label()),
                    BtnVariant::Outline,
                )
                .on_press(move |s: &mut State| s.jump_to_audit_cue(index)),
            );
        }
    }

    let audit_voice_card = ui::card_padded(p, "eqc-card-audit", 15.0)
        .min_w(0.0)
        .gap(9.0)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    text("Episode Consistency Auditor & ♂/♀ Voices")
                        .font(p.font_h2())
                        .color(p.fg),
                )
                .child(rune::spacer())
                .child(ui::badge(
                    p,
                    if audit.total_issues() == 0 {
                        "100% Clean ✓".to_string()
                    } else {
                        format!("{} issues · {audit_pct}%", audit.total_issues())
                    },
                    if audit.total_issues() == 0 {
                        BadgeVariant::Success
                    } else {
                        BadgeVariant::Warning
                    },
                )),
        )
        .child(
            row()
                .w_full()
                .gap(4.0)
                .center_y()
                .child(ui::badge(
                    p,
                    format!("Script: {}", audit.urdu_script_count),
                    if audit.urdu_script_count > 0 {
                        BadgeVariant::Warning
                    } else {
                        BadgeVariant::Secondary
                    },
                ))
                .child(ui::badge(
                    p,
                    format!("Leaks: {}", audit.foreign_leak_count),
                    if audit.foreign_leak_count > 0 {
                        BadgeVariant::Destructive
                    } else {
                        BadgeVariant::Secondary
                    },
                ))
                .child(ui::badge(
                    p,
                    format!("Music: {}", audit.music_issue_count),
                    if audit.music_issue_count > 0 {
                        BadgeVariant::Warning
                    } else {
                        BadgeVariant::Secondary
                    },
                ))
                .child(ui::badge(
                    p,
                    format!("Glossary: {}", audit.glossary_drift_count),
                    if audit.glossary_drift_count > 0 {
                        BadgeVariant::Warning
                    } else {
                        BadgeVariant::Secondary
                    },
                ))
                .child(ui::badge(
                    p,
                    format!("Missing: {}", audit.missing_translation_count),
                    if audit.missing_translation_count > 0 {
                        BadgeVariant::Destructive
                    } else {
                        BadgeVariant::Secondary
                    },
                )),
        )
        .child(audit_issues_col)
        .child(recitation_section)
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(
                    ui::button_sm(
                        p,
                        "aud-fix-all",
                        if audit_fixable > 0 {
                            format!("Auto-Fix Safe ({audit_fixable})")
                        } else {
                            "Auto-Fix All".to_string()
                        },
                        if has_cues && audit_fixable > 0 {
                            BtnVariant::Primary
                        } else {
                            v_act
                        },
                    )
                    .grow(1.0)
                    .on_press(|s: &mut State| s.apply_consistency_autofix()),
                )
                .child(
                    ui::button_sm(
                        p,
                        "aud-voice-dsp",
                        format!("Auto-Detect ♂/♀ ({male_tagged}♂ · {female_tagged}♀)"),
                        if has_cues && !s.is_running() {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .grow(1.0)
                    .on_press(|s: &mut State| s.start_voice_gender_detection(false)),
                ),
        );

    QcCardSet {
        missing_speech: missing_speech_card,
        broadcast_qc: qc_card,
        audit_voices: audit_voice_card,
        ai_proofreader: ai_card,
        sort_backup: sort_backup_card,
    }
}

fn audit_issue_rows(p: &Palette, section: &str, issues: &[&AuditIssue]) -> El {
    let mut rows = col().w_full().gap(4.0);
    for (i, issue) in issues.iter().take(5).enumerate() {
        let index = issue.cue_index;
        rows = rows.child(
            row()
                .key(format!("audit-{section}-{i}-{index}"))
                .w_full()
                .px(8.0)
                .py(4.0)
                .gap(6.0)
                .center_y()
                .radius(p.r_sm)
                .fill(p.muted)
                .border(1.0, p.border)
                .child(
                    text(format!("#{index:02}"))
                        .font(p.font_mono_sm())
                        .color(p.fg),
                )
                .child(ui::badge(
                    p,
                    issue.kind.badge(),
                    if issue.auto_fixable {
                        BadgeVariant::Warning
                    } else {
                        BadgeVariant::Destructive
                    },
                ))
                .child(
                    text(issue.message.as_str())
                        .font(p.font_small())
                        .color(p.fg_secondary)
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(
                    ui::button_sm(
                        p,
                        format!("audit-review-{section}-{i}"),
                        "Review →",
                        BtnVariant::Ghost,
                    )
                    .px(6.0)
                    .on_press(move |s: &mut State| s.jump_to_audit_cue(index)),
                ),
        );
    }
    if issues.len() > 5 {
        rows = rows.child(
            text(format!(
                "+ {} more issue(s) across episode",
                issues.len() - 5
            ))
            .font(p.font_micro())
            .color(p.fg_muted),
        );
    }
    rows
}
