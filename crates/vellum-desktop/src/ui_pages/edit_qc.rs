use crate::shadcn::{self as ui, BtnVariant, Palette};
use crate::state::State;
use crate::ui_tools::{build_edit_card_set, build_qc_card_set};
use rune::{El, ScrollSpec, col, el, row, text};

// ─── Page E: Structured Edit, Cleanup & Broadcast QC Studio ──────────────────

fn kpi_tile(
    p: &Palette,
    key: &str,
    label: &str,
    value: String,
    sub: String,
    accent: rune::Color,
) -> El {
    ui::card_padded(p, key, 12.0)
        .grow(1.0)
        .min_w(0.0)
        .gap(3.0)
        .child(
            text(label)
                .font(rune::tok::TextStyle::new(p.fs(10.0), 700.0).mono())
                .color(p.fg_muted),
        )
        .child(
            text(value)
                .font(rune::tok::TextStyle::new(p.fs(19.0), 700.0))
                .color(accent),
        )
        .child(text(sub).font(p.font_micro()).color(p.fg_secondary))
}

fn section_heading(p: &Palette, title: &str, subtitle: &str) -> El {
    row()
        .w_full()
        .pt(4.0)
        .gap(8.0)
        .center_y()
        .child(
            text(title)
                .font(rune::tok::TextStyle::new(p.fs(10.5), 700.0).mono())
                .color(p.fg_muted),
        )
        .child(text(subtitle).font(p.font_micro()).color(p.fg_muted))
        .child(el().grow(1.0).h(1.0).fill(p.border))
}

pub fn page_edit_qc(s: &State, p: &Palette) -> El {
    let unsaved = s.has_unsaved_changes();
    let has_cues = !s.segments.is_empty();
    let qc = s.qc_report();
    let st = s.stats();
    let audit = s.consistency_audit();
    let gaps_n = s.missing_speech_gaps().len();
    let fixable_total = qc.total_issues + audit.auto_fixable_count();

    let edit = build_edit_card_set(s, p);
    let qcc = build_qc_card_set(s, p);

    let header = ui::page_header(
        p,
        "Edit, Cleanup & Broadcast QC",
        "Inspect broadcast timing, audit episode consistency, rescue missed speech, and bulk-edit subtitles.",
        Some(
            row()
                .gap(8.0)
                .center_y()
                .child(
                    ui::button_sm(
                        p,
                        "eqc-quick-fix-all",
                        if fixable_total > 0 {
                            format!("Auto-Fix Safe ({fixable_total})")
                        } else {
                            "All QC Clean ✓".to_string()
                        },
                        if has_cues && fixable_total > 0 {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Outline
                        },
                    )
                    .help("Run deterministic timing, punctuation, script, and music-tag repairs in 1 click")
                    .on_press(|s: &mut State| {
                        s.apply_fix_common_errors();
                        s.apply_consistency_autofix();
                    }),
                )
                .child(
                    ui::button_sm(
                        p,
                        "eqc-save-btn",
                        if unsaved { "Save Changes •" } else { "Save Changes" },
                        if unsaved { BtnVariant::Primary } else { BtnVariant::Outline },
                    )
                    .help("Save edited subtitles & project permanently (Ctrl+S)")
                    .on_press(|s: &mut State| {
                        if !s.segments.is_empty() {
                            s.export_current(s.settings.output_format);
                        } else {
                            s.save_all_changes("Edit & QC");
                        }
                    }),
                ),
        ),
    );

    let kpi_strip = row()
        .key("eqc-kpi-strip")
        .w_full()
        .gap(12.0)
        .child(kpi_tile(
            p,
            "eqc-kpi-qc",
            "BROADCAST QC",
            format!("{:.0}%", st.netflix_pass_pct),
            if qc.total_issues == 0 {
                "Netflix / BBC compliant ✓".to_string()
            } else {
                format!(
                    "{} timing / CPS {}",
                    qc.total_issues,
                    if qc.total_issues == 1 {
                        "issue"
                    } else {
                        "issues"
                    }
                )
            },
            if qc.total_issues == 0 {
                p.success
            } else {
                p.warning
            },
        ))
        .child(kpi_tile(
            p,
            "eqc-kpi-aud",
            "CONSISTENCY AUDIT",
            format!("{}%", audit.health_pct()),
            if audit.total_issues() == 0 {
                "Script, ♪ & glossary clean ✓".to_string()
            } else {
                format!("{} issue(s) across episode", audit.total_issues())
            },
            if audit.total_issues() == 0 {
                p.success
            } else {
                p.warning
            },
        ))
        .child(kpi_tile(
            p,
            "eqc-kpi-gaps",
            "AUDIO SPEECH GAPS",
            if s.waveform_peaks.is_empty() {
                "—".to_string()
            } else if gaps_n == 0 {
                "0 gaps".to_string()
            } else {
                format!("{gaps_n} {}", if gaps_n == 1 { "gap" } else { "gaps" })
            },
            if s.waveform_peaks.is_empty() {
                "Open media to scan audio".to_string()
            } else if gaps_n == 0 {
                "Full audio covered ✓".to_string()
            } else {
                "Uncovered speech ≥1.8s".to_string()
            },
            if s.waveform_peaks.is_empty() {
                p.fg_muted
            } else if gaps_n == 0 {
                p.success
            } else {
                p.warning
            },
        ))
        .child(kpi_tile(
            p,
            "eqc-kpi-hist",
            "SUBTITLE CUES",
            format!("{}", s.segments.len()),
            format!(
                "{} undo step{} · avg {:.1} CPS",
                s.undo_stack.len(),
                if s.undo_stack.len() == 1 { "" } else { "s" },
                st.avg_cps
            ),
            p.accent,
        ));

    col()
        .key("page-edit-qc")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(20.0)
        .gap(14.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(header)
        .child(kpi_strip)
        // Row 1: Primary Broadcast QC & Episode Consistency Audit
        .child(section_heading(
            p,
            "QUALITY ASSURANCE & AUDIT",
            "Broadcast compliance, reading speed, script rules & speaker gender",
        ))
        .child(
            row()
                .w_full()
                .gap(14.0)
                .child(qcc.broadcast_qc.grow(1.0).min_w(0.0))
                .child(qcc.audit_voices.grow(1.15).min_w(0.0)),
        )
        // Row 2: Audio Rescue & AI Episode Proofreading
        .child(section_heading(
            p,
            "AUDIO RESCUE & AI PROOFREADING",
            "Recover missed speech slices and run context-aware AI repair",
        ))
        .child(
            row()
                .w_full()
                .gap(14.0)
                .child(qcc.missing_speech.grow(1.1).min_w(0.0))
                .child(qcc.ai_proofreader.grow(1.0).min_w(0.0)),
        )
        // Row 3: Bulk Text Editing & Normalization
        .child(section_heading(
            p,
            "TEXT EDITING & NORMALIZATION",
            "Regex search/replace, casing, line wrapping & punctuation cleanup",
        ))
        .child(
            row()
                .w_full()
                .gap(14.0)
                .child(edit.find_replace.grow(1.0).min_w(0.0))
                .child(edit.cleanup.grow(1.0).min_w(0.0)),
        )
        // Row 4: Project Utilities & Recovery
        .child(section_heading(
            p,
            "PROJECT UTILITIES & RECOVERY",
            "Join/split subtitle files, undo snapshots, sorting & local backups",
        ))
        .child(
            row()
                .w_full()
                .gap(14.0)
                .child(edit.files_history.grow(1.0).min_w(0.0))
                .child(qcc.sort_backup.grow(1.0).min_w(0.0)),
        )
        .child(el().h(12.0))
}
