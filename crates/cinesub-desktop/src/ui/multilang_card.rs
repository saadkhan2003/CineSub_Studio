use super::dropdown::{DropdownKind, select_trigger};
use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::State;
use cinesub_core::languages::TargetLanguage;
use rune::{El, row, spacer, text};

/// Multi-Language Batch Localization & Multi-Track MKV Muxer card (rendered inside AI Fix & Translate).
pub(super) fn multilang_export_card(s: &State, p: &Palette) -> El {
    let can_run = !s.is_running()
        && !s.multilang_running
        && !s.segments.is_empty()
        && !s.multilang_targets.is_empty();

    let sel_count = s.multilang_targets.len();
    let sel_summary = if sel_count == 0 {
        "Choose target languages...".to_string()
    } else {
        let codes: Vec<&str> = s
            .multilang_targets
            .iter()
            .take(8)
            .map(|l| l.short_code())
            .collect();
        let extra = sel_count.saturating_sub(8);
        if extra > 0 {
            format!("{} (+{extra} more)", codes.join(", "))
        } else {
            codes.join(", ")
        }
    };

    ui::card_padded(p, "tr-multilang-card", 14.0)
        .w_full()
        .gap(9.0)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    text("Multi-Language Studio & Multi-Track MKV")
                        .font(p.font_h2())
                        .color(p.fg),
                )
                .child(ui::badge(
                    p,
                    format!("{sel_count} selected"),
                    if sel_count > 0 {
                        BadgeVariant::Accent
                    } else {
                        BadgeVariant::Secondary
                    },
                ))
                .child(spacer())
                .child(
                    ui::button_sm(p, "ml-preset-top5", "Top 5 Global", BtnVariant::Outline)
                        .on_press(|s: &mut State| {
                            s.multilang_targets = vec![
                                TargetLanguage::English,
                                TargetLanguage::Spanish,
                                TargetLanguage::French,
                                TargetLanguage::Arabic,
                                TargetLanguage::Urdu,
                            ];
                        }),
                )
                .child(
                    ui::button_sm(p, "ml-preset-clear", "Clear", BtnVariant::Ghost)
                        .on_press(|s: &mut State| s.multilang_targets.clear()),
                ),
        )
        .child(
            text("Translate this episode into multiple languages in one batch — auto-saves <stem>.<lang>.srt + .ass with language-appropriate fonts and optionally muxes every track with ISO-639-2 metadata into one .mkv.")
                .font(p.font_small())
                .color(p.fg_muted)
                .w_full()
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .gap(10.0)
                .center_y()
                .child(
                    rune::el().grow(1.2).min_w(0.0).child(select_trigger(
                        p,
                        "ml-dd-targets",
                        None,
                        sel_summary,
                        Some((
                            if sel_count == 0 { "None" } else { "Multi" },
                            if sel_count > 0 {
                                BadgeVariant::Accent
                            } else {
                                BadgeVariant::Secondary
                            },
                        )),
                        DropdownKind::MultiLangTargets,
                        s.open_dropdown == Some(DropdownKind::MultiLangTargets),
                    )),
                )
                .child(
                    ui::switch_pill(p, "ml-sw-mkv", s.multilang_mux_mkv).on_press(
                        |s: &mut State| {
                            s.multilang_mux_mkv = !s.multilang_mux_mkv;
                        },
                    ),
                )
                .child(
                    text("Auto-Mux .MKV")
                        .font(p.font_small())
                        .color(p.fg_secondary),
                )
                .child(if s.multilang_running {
                    ui::button(p, "ml-cancel", "Cancel Multi-Lang", BtnVariant::Destructive)
                        .on_press(|s: &mut State| s.cancel_ai_job())
                } else {
                    ui::button(
                        p,
                        "ml-run-btn",
                        format!(
                            "Translate & Export {sel_count} Lang{}",
                            if sel_count == 1 { "" } else { "s" }
                        ),
                        if can_run {
                            BtnVariant::Primary
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .on_press(|s: &mut State| s.start_multilang_translate_and_export())
                }),
        )
}
