use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::State;
use cinesub_core::languages::TargetLanguage;
use rune::{El, col, row, spacer, text};

/// Multi-Language Batch Localization & Multi-Track MKV Muxer card (rendered inside AI Fix & Translate).
pub(super) fn multilang_export_card(s: &State, p: &Palette) -> El {
    let can_run = !s.is_running()
        && !s.multilang_running
        && !s.segments.is_empty()
        && !s.multilang_targets.is_empty();

    let mut chips = col().w_full().gap(5.0);
    for chunk in TargetLanguage::ALL.chunks(7) {
        let mut r = row().w_full().gap(5.0);
        for &lang in chunk {
            let selected = s.multilang_targets.contains(&lang);
            r = r.child(
                ui::button_sm(
                    p,
                    format!("ml-lang-{}", lang.code()),
                    format!(
                        "{}{}",
                        if selected { "✓ " } else { "" },
                        lang.short_label()
                    ),
                    if selected {
                        BtnVariant::Primary
                    } else {
                        BtnVariant::Outline
                    },
                )
                .grow(1.0)
                .on_press(move |s: &mut State| s.toggle_multilang_target(lang)),
            );
        }
        chips = chips.child(r);
    }

    let sel_count = s.multilang_targets.len();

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
        .child(chips)
        .child(
            row()
                .w_full()
                .pt(2.0)
                .gap(10.0)
                .center_y()
                .child(
                    ui::switch_pill(p, "ml-sw-mkv", s.multilang_mux_mkv).on_press(
                        |s: &mut State| {
                            s.multilang_mux_mkv = !s.multilang_mux_mkv;
                        },
                    ),
                )
                .child(
                    text("Auto-Mux Multi-Track .MKV (Lossless Stream Copy)")
                        .font(p.font_small())
                        .color(p.fg_secondary),
                )
                .child(spacer())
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
