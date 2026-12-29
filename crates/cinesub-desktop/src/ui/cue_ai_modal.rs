use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::State;
use cinesub_core::subtitle::format_short_ts;
use cinesub_core::translate::ProviderPreset;
use rune::{Cursor, El, col, el, row, spacer, text, text_input};

/// Modal overlay for fixing or re-translating ONE specific translated subtitle cue with AI,
/// with or without an optional extra prompt, using either the Studio's pre-default selected
/// LLM model or a quick per-cue provider/model override.
pub(super) fn studio_single_cue_ai_overlay(s: &State, p: &Palette) -> El {
    let idx = s
        .selected_index
        .unwrap_or(0)
        .min(s.segments.len().saturating_sub(1));
    let seg_opt = s.segments.get(idx);

    let (orig_text, cur_tr, ts_range, is_music) = if let Some(seg) = seg_opt {
        (
            seg.text.clone(),
            seg.translation.clone().unwrap_or_default(),
            format!(
                "{} → {}",
                format_short_ts(seg.start_ms),
                format_short_ts(seg.end_ms)
            ),
            seg.is_music,
        )
    } else {
        (String::new(), String::new(), String::new(), false)
    };

    let lang_label = s.settings.target_lang.short_label();
    let (eff_prov, eff_model, is_override) = s.effective_single_cue_ai_target();
    let default_model_str = if s.api_model.text.trim().is_empty() {
        s.settings.api_model.trim().to_string()
    } else {
        s.api_model.text.trim().to_string()
    };

    let has_extra = !s.cue_ai_prompt.text.trim().is_empty();
    let run_label = if s.cue_ai_running {
        format!("Fixing Cue #{:02}...", idx + 1)
    } else if has_extra {
        format!("Fix Cue #{:02} with Prompt", idx + 1)
    } else {
        format!("Fix Cue #{:02} (No Prompt)", idx + 1)
    };

    // Quick provider strip (Default + top providers)
    let quick_providers = [
        (None, "Default"),
        (Some(ProviderPreset::AntigravityAcp), "Antigravity"),
        (Some(ProviderPreset::OpenCodeAcp), "OpenCode"),
        (Some(ProviderPreset::CodexCli), "Codex"),
        (Some(ProviderPreset::OllamaLocal), "Ollama"),
        (Some(ProviderPreset::Gemini), "Gemini"),
        (Some(ProviderPreset::OpenAI), "OpenAI"),
        (Some(ProviderPreset::Groq), "Groq"),
    ];
    let mut prov_row = row().w_full().gap(4.0).center_y();
    for (opt_p, lbl) in quick_providers {
        let active = s.cue_ai_provider_override == opt_p;
        prov_row = prov_row.child(
            ui::button_sm(
                p,
                format!("cai-prov-{lbl}"),
                lbl,
                if active {
                    BtnVariant::Primary
                } else {
                    BtnVariant::Outline
                },
            )
            .grow(1.0)
            .on_press(move |s: &mut State| {
                s.cue_ai_provider_override = opt_p;
                if let Some(pr) = opt_p {
                    if pr != s.settings.provider {
                        s.cue_ai_model_override
                            .replace_text(pr.default_model().to_string());
                    } else {
                        s.cue_ai_model_override.replace_text(String::new());
                    }
                } else {
                    s.cue_ai_model_override.replace_text(String::new());
                }
            }),
        );
    }

    // Live discovered model chips (from the active provider's discovered models list)
    let mut model_chips = row().w_full().gap(4.0).center_y();
    let mut shown_chips = 0usize;
    for m in s.discovered_models.iter().take(5) {
        let mid = m.id.clone();
        let active = eff_model == mid;
        let short_lbl = if m.name.chars().count() > 22 {
            format!("{}…", m.name.chars().take(21).collect::<String>())
        } else {
            m.name.clone()
        };
        model_chips = model_chips.child(
            ui::button_sm(
                p,
                format!("cai-mod-{shown_chips}"),
                short_lbl,
                if active {
                    BtnVariant::Primary
                } else {
                    BtnVariant::Outline
                },
            )
            .on_press(move |s: &mut State| {
                s.cue_ai_provider_override = None;
                s.cue_ai_model_override.replace_text(mid.clone());
            }),
        );
        shown_chips += 1;
    }
    if shown_chips == 0 {
        model_chips = model_chips.child(
            text(if s.models_loading {
                "Discovering available models..."
            } else {
                "Using pre-default selected model (click Refresh to list live models)"
            })
            .font(p.font_micro())
            .color(p.fg_muted),
        );
    }

    // 5 one-click quick instruction presets (execute immediately or with your extra note)
    let quick_styles = [
        (
            "cai-q-auto",
            "Auto Fix",
            None,
            BtnVariant::Outline,
        ),
        (
            "cai-q-short",
            "Shorter (1 Line)",
            Some("Make it shorter and punchier so it fits cleanly on 1 short line (<= 7 words)"),
            BtnVariant::Outline,
        ),
        (
            "cai-q-nat",
            "More Natural",
            Some("Rewrite into completely natural, idiomatic broadcast phrasing, never literal word-for-word"),
            BtnVariant::Outline,
        ),
        (
            "cai-q-royal",
            "Poetic / Royal",
            Some("Elevate the diction into dignified, eloquent royal Ottoman historical drama dialogue"),
            BtnVariant::Outline,
        ),
        (
            "cai-q-retrans",
            "Re-translate Fresh",
            Some("Ignore the existing translation and translate completely fresh from the original dialogue"),
            BtnVariant::Outline,
        ),
    ];
    let mut quick_row = row().w_full().gap(5.0).center_y();
    for (k, lbl, instr, variant) in quick_styles {
        quick_row = quick_row.child(
            ui::button_sm(p, k, lbl, variant)
                .grow(1.0)
                .on_press(move |s: &mut State| {
                    s.start_single_cue_ai_fix(instr);
                }),
        );
    }

    let modal_card = col()
        .key("cue-ai-modal-card")
        .w(p.sz(780.0))
        .padding(18.0)
        .gap(12.0)
        .radius(p.r_md)
        .fill(p.card)
        .border(1.0, p.border_strong)
        .on_press(|_s: &mut State| {})
        // Header
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    text(format!("AI Fix Single Subtitle  #{:02}", idx + 1))
                        .font(p.font_h1())
                        .color(p.fg),
                )
                .child(ui::badge(p, &ts_range, BadgeVariant::Secondary))
                .child(ui::badge(p, lang_label, BadgeVariant::Accent))
                .child(if is_music {
                    ui::badge(p, "♪ MUSIC", BadgeVariant::Warning)
                } else {
                    el().w(0.0)
                })
                .child(spacer())
                .child(
                    ui::button_sm_kbd(p, "cai-close", "Close", "Esc", BtnVariant::Outline)
                        .on_press(|s: &mut State| s.cue_ai_open = false),
                ),
        )
        .child(ui::separator(p))
        // Body
        .child(
            col()
                .w_full()
                .gap(12.0)
                // 1. Target Cue Preview (Original + Current Translation)
                .child(
                    row()
                        .w_full()
                        .gap(10.0)
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .padding(10.0)
                                .gap(4.0)
                                .radius(p.r_sm)
                                .fill(p.muted)
                                .border(1.0, p.border)
                                .clip_x()
                                .child(ui::section_label(
                                    p,
                                    &format!("ORIGINAL ({})", s.source_lang_code()),
                                ))
                                .child(
                                    text(if orig_text.is_empty() {
                                        "(empty)"
                                    } else {
                                        orig_text.as_str()
                                    })
                                    .font(p.font_cue())
                                    .color(p.fg)
                                    .w_full()
                                    .wrap(),
                                ),
                        )
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .padding(10.0)
                                .gap(4.0)
                                .radius(p.r_sm)
                                .fill(p.muted)
                                .border(1.0, p.border)
                                .clip_x()
                                .child(ui::section_label(
                                    p,
                                    &format!("CURRENT {} TRANSLATION", lang_label.to_uppercase()),
                                ))
                                .child(
                                    text(if cur_tr.trim().is_empty() {
                                        "(not translated yet — AI will translate fresh)"
                                    } else {
                                        cur_tr.as_str()
                                    })
                                    .font(if cur_tr.trim().is_empty() {
                                        p.font_body()
                                    } else {
                                        p.translation_font_for(p.font_cue(), Some(&cur_tr))
                                    })
                                    .color(if cur_tr.trim().is_empty() {
                                        p.fg_muted
                                    } else {
                                        p.info
                                    })
                                    .w_full()
                                    .wrap(),
                                ),
                        ),
                )
                // 2. Optional Extra Prompt + 1-Click Quick Fix Pills
                .child(
                    col()
                        .w_full()
                        .gap(6.0)
                        .child(
                            row()
                                .w_full()
                                .center_y()
                                .child(ui::section_label(
                                    p,
                                    "EXTRA PROMPT (OPTIONAL — LEAVE BLANK TO AUTO-FIX)",
                                ))
                                .child(spacer())
                                .child(if has_extra {
                                    ui::button_sm(p, "cai-clr-p", "Clear", BtnVariant::Ghost)
                                        .on_press(|s: &mut State| {
                                            s.cue_ai_prompt.replace_text(String::new());
                                        })
                                } else {
                                    text("Sends ±2 neighbor cues + series glossary")
                                        .font(p.font_micro())
                                        .color(p.fg_muted)
                                }),
                        )
                        .child(
                            text_input(&s.cue_ai_prompt, p.font_body())
                                .key("cai-prompt-in")
                                .label("Optional extra instruction")
                                .placeholder(
                                    "Optional: e.g. \"use Sultan instead of Badshah\", \"make it poetic Urdu\", \"fit in 1 short line\"...",
                                    p.fg_muted,
                                )
                                .color(p.fg)
                                .w_full()
                                .h(p.sz(54.0))
                                .padding(8.0)
                                .radius(p.r_sm)
                                .fill(p.input_bg)
                                .border(1.0, p.border)
                                .focus_border(p.ring)
                                .on_edit(|s: &mut State| &mut s.cue_ai_prompt),
                        )
                        .child(quick_row),
                )
                // 3. LLM Model Picker (Pre-Selected Default + Quick Override)
                .child(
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
                                .gap(6.0)
                                .child(ui::section_label(p, "LLM MODEL"))
                                .child(ui::badge(
                                    p,
                                    &format!(
                                        "{}: {} · {}",
                                        if is_override { "Override" } else { "Default" },
                                        eff_prov.label(),
                                        if eff_model.is_empty() {
                                            "default"
                                        } else {
                                            eff_model.as_str()
                                        }
                                    ),
                                    if is_override {
                                        BadgeVariant::Accent
                                    } else {
                                        BadgeVariant::Success
                                    },
                                ))
                                .child(spacer())
                                .child(if is_override {
                                    row()
                                        .gap(4.0)
                                        .child(
                                            ui::button_sm(
                                                p,
                                                "cai-use-def",
                                                "Use Default",
                                                BtnVariant::Outline,
                                            )
                                            .on_press(|s: &mut State| {
                                                s.reset_single_cue_ai_model_to_default();
                                            }),
                                        )
                                        .child(
                                            ui::button_sm(
                                                p,
                                                "cai-save-def",
                                                "Set Default",
                                                BtnVariant::Secondary,
                                            )
                                            .on_press(|s: &mut State| {
                                                s.promote_single_cue_ai_model_as_default();
                                            }),
                                        )
                                } else {
                                    ui::button_sm(
                                        p,
                                        "cai-ref-m",
                                        if s.models_loading {
                                            "Loading..."
                                        } else {
                                            "Refresh Models"
                                        },
                                        BtnVariant::Ghost,
                                    )
                                    .on_press(|s: &mut State| s.fetch_provider_models())
                                }),
                        )
                        .child(prov_row)
                        .child(
                            text_input(&s.cue_ai_model_override, p.font_mono_sm())
                                .key("cai-model-in")
                                .label("Model override")
                                .placeholder(
                                    &format!(
                                        "Blank = Pre-default selected model ({default_model_str}) — or type/pick any model..."
                                    ),
                                    p.fg_muted,
                                )
                                .color(p.fg)
                                .w_full()
                                .h(p.sz(28.0))
                                .px(8.0)
                                .py(4.0)
                                .radius(p.r_sm)
                                .fill(p.input_bg)
                                .border(1.0, p.border)
                                .focus_border(p.ring)
                                .on_edit(|s: &mut State| &mut s.cue_ai_model_override),
                        )
                        .child(model_chips),
                ),
        )
        .child(ui::separator(p))
        // Footer
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    text("Only this single cue is updated · Ctrl+Z undoes immediately")
                        .font(p.font_micro())
                        .color(p.fg_muted),
                )
                .child(spacer())
                .child(if s.cue_ai_running {
                    ui::button_sm(p, "cai-stop", "Stop", BtnVariant::Destructive)
                        .on_press(|s: &mut State| s.cancel_ai_job())
                } else {
                    ui::button_sm(p, "cai-cancel", "Cancel", BtnVariant::Outline)
                        .on_press(|s: &mut State| s.cue_ai_open = false)
                })
                .child(
                    ui::button_sm_kbd(
                        p,
                        "cai-run",
                        run_label,
                        "^↵",
                        BtnVariant::Primary,
                    )
                    .on_press(|s: &mut State| s.start_single_cue_ai_fix(None)),
                ),
        );

    el().key("cue-ai-modal-backdrop")
        .pin_frac(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .center()
        .fill(ui::rgba(4, 5, 8, 0.72))
        .cursor(Cursor::Default)
        .on_press(|s: &mut State| {
            if !s.cue_ai_running {
                s.cue_ai_open = false;
            }
        })
        .child(modal_card)
}
