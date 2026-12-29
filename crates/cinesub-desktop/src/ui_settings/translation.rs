use super::stepper;
use crate::shadcn::{self as ui, BadgeVariant, Palette};
use crate::state::State;
use crate::ui::dropdown::{DropdownKind, select_trigger};
use rune::{El, col, row, text_input};

pub(super) fn tab_translation(s: &State, p: &Palette, compact: bool) -> El {
    let pad = if compact { 10.0 } else { 14.0 };
    let lang_dd = select_trigger(
        p,
        "set-dd-tr-lang",
        Some("TARGET LANGUAGE"),
        s.settings.target_lang.display_name(),
        Some((s.settings.target_lang.short_code(), BadgeVariant::Accent)),
        DropdownKind::TargetLanguage,
        s.open_dropdown == Some(DropdownKind::TargetLanguage),
    );
    let prov_dd = select_trigger(
        p,
        "set-dd-tr-prov",
        Some("AI PROVIDER"),
        s.settings.provider.label(),
        None,
        DropdownKind::Provider,
        s.open_dropdown == Some(DropdownKind::Provider),
    );
    let top_pickers = if compact {
        col().w_full().gap(8.0).child(lang_dd).child(prov_dd)
    } else {
        row().w_full().gap(8.0).child(lang_dd.grow(1.0)).child(prov_dd.grow(1.0))
    };

    col()
        .w_full()
        .gap(10.0)
        .child(
            ui::card_padded(p, "card-tr-settings", pad)
                .child(ui::card_header(p, "Translation", ""))
                .child(top_pickers)
                .child(
                    text_input(&s.api_model, p.font_mono_sm())
                        .key("set-api-model")
                        .label("Model name")
                        .placeholder("Model (e.g. qwen2.5:7b)", p.fg_muted)
                        .color(p.fg)
                        .w_full()
                        .h(p.sz(30.0))
                        .px(9.0)
                        .py(6.0)
                        .radius(p.r_sm)
                        .fill(p.input_bg)
                        .border(1.0, p.border)
                        .focus_border(p.ring)
                        .on_edit(|s: &mut State| &mut s.api_model),
                )
                .child(
                    text_input(&s.api_key, p.font_mono_sm())
                        .key("set-api-key")
                        .label("API key")
                        .placeholder("API Key (optional for Ollama)", p.fg_muted)
                        .color(p.fg)
                        .w_full()
                        .h(p.sz(30.0))
                        .px(9.0)
                        .py(6.0)
                        .radius(p.r_sm)
                        .fill(p.input_bg)
                        .border(1.0, p.border)
                        .focus_border(p.ring)
                        .on_edit(|s: &mut State| &mut s.api_key),
                )
                .child(
                    text_input(&s.api_endpoint, p.font_mono_sm())
                        .key("set-api-ep")
                        .label("API endpoint")
                        .placeholder("Endpoint URL", p.fg_muted)
                        .color(p.fg)
                        .w_full()
                        .h(p.sz(30.0))
                        .px(9.0)
                        .py(6.0)
                        .radius(p.r_sm)
                        .fill(p.input_bg)
                        .border(1.0, p.border)
                        .focus_border(p.ring)
                        .on_edit(|s: &mut State| &mut s.api_endpoint),
                )
                .child(ui::setting_row(
                    p,
                    "row-tr-batch",
                    "Batch Size",
                    "",
                    stepper(
                        p,
                        "tr-batch",
                        &format!("{}", s.settings.translate_batch_size),
                        |s| {
                            s.settings.translate_batch_size =
                                s.settings.translate_batch_size.saturating_sub(4).max(4);
                            s.settings_dirty = true;
                        },
                        |s| {
                            s.settings.translate_batch_size =
                                (s.settings.translate_batch_size + 4).min(60);
                            s.settings_dirty = true;
                        },
                    ),
                ))
                .child(ui::setting_row(
                    p,
                    "row-tr-bilingual",
                    "Bilingual SRT",
                    "",
                    ui::switch_pill(p, "sw-set-biling", s.settings.bilingual_export)
                        .on_press(|s: &mut State| {
                            s.settings.bilingual_export = !s.settings.bilingual_export;
                            s.settings_dirty = true;
                        }),
                ))
                .child(ui::setting_row(
                    p,
                    "row-tr-auto",
                    "Auto-Translate",
                    "",
                    ui::switch_pill(p, "sw-set-auto-tr", s.settings.auto_translate_after)
                        .on_press(|s: &mut State| {
                            s.settings.auto_translate_after = !s.settings.auto_translate_after;
                            s.settings_dirty = true;
                        }),
                )),
        )
}

