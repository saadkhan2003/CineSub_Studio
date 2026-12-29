use super::dropdown::{DropdownKind, select_trigger};
use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::{NavPage, State};
use rune::{El, col, el, row, spacer, text};

/// 3-Step First-Run Onboarding Wizard modal (also reopenable anytime via Settings → Run Setup Wizard).
pub(super) fn onboarding_overlay(s: &State, p: &Palette) -> El {
    let step = s.onboarding_step.min(2);

    let step_pills = row()
        .w_full()
        .gap(6.0)
        .center_y()
        .child(step_pill(p, 0, "1. Source & UI", step))
        .child(step_pill(p, 1, "2. Target & Genre", step))
        .child(step_pill(p, 2, "3. Hardware & Ready", step));

    let body = match step {
        0 => step_one_source_and_ui(s, p),
        1 => step_two_target_and_genre(s, p),
        _ => step_three_hardware_ready(s, p),
    };

    let footer = row()
        .w_full()
        .pt(6.0)
        .gap(8.0)
        .center_y()
        .child(
            ui::button_sm(p, "onb-skip", "Skip Setup", BtnVariant::Ghost)
                .on_press(|s: &mut State| s.complete_onboarding()),
        )
        .child(spacer())
        .child(if step > 0 {
            ui::button_sm(p, "onb-back", "← Back", BtnVariant::Outline)
                .on_press(|s: &mut State| s.onboarding_step = s.onboarding_step.saturating_sub(1))
        } else {
            el()
        })
        .child(if step < 2 {
            ui::button(p, "onb-next", "Continue →", BtnVariant::Primary)
                .on_press(|s: &mut State| s.onboarding_step = (s.onboarding_step + 1).min(2))
        } else {
            row()
                .gap(6.0)
                .child(
                    ui::button_sm(p, "onb-go-dl", "Download Models", BtnVariant::AccentSoft)
                        .on_press(|s: &mut State| {
                            s.complete_onboarding();
                            s.page = NavPage::Downloads;
                        }),
                )
                .child(
                    ui::button(p, "onb-finish", "Launch Studio ✓", BtnVariant::Primary)
                        .on_press(|s: &mut State| s.complete_onboarding()),
                )
        });

    let card = col()
        .key("onboarding-modal-card")
        .w(p.sz(620.0))
        .padding(22.0)
        .gap(14.0)
        .radius(p.r_md)
        .fill(p.card)
        .border(1.0, p.border_strong)
        .on_press(|_s: &mut State| {})
        .child(
            row()
                .w_full()
                .center_y()
                .gap(10.0)
                .child(
                    col()
                        .grow(1.0)
                        .gap(2.0)
                        .child(
                            text("Welcome to CineSub Studio")
                                .font(p.font_h1())
                                .color(p.fg),
                        )
                        .child(
                            text("Global 99-language GPU subtitle, AI localization & broadcast mastering studio.")
                                .font(p.font_small())
                                .color(p.fg_muted),
                        ),
                )
                .child(ui::badge(
                    p,
                    format!("Step {}/3", step + 1),
                    BadgeVariant::Accent,
                )),
        )
        .child(step_pills)
        .child(ui::separator(p))
        .child(body)
        .child(ui::separator(p))
        .child(footer);

    el().key("onboarding-backdrop")
        .pin_frac(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .center()
        .fill(ui::rgba(4, 5, 10, 0.78))
        .child(card)
}

fn step_pill(p: &Palette, idx: usize, label: &str, active_step: usize) -> El {
    let active = idx == active_step;
    let done = idx < active_step;
    ui::button_sm(
        p,
        format!("onb-step-{idx}"),
        if done {
            format!("✓ {label}")
        } else {
            label.to_string()
        },
        if active {
            BtnVariant::Primary
        } else if done {
            BtnVariant::AccentSoft
        } else {
            BtnVariant::Outline
        },
    )
    .grow(1.0)
    .on_press(move |s: &mut State| s.onboarding_step = idx)
}

fn step_one_source_and_ui(s: &State, p: &Palette) -> El {
    col()
        .w_full()
        .gap(14.0)
        .child(select_trigger(
            p,
            "onb-dd-locale",
            Some("APP INTERFACE LANGUAGE"),
            s.settings.ui_locale.label(),
            Some((s.settings.ui_locale.short_code(), BadgeVariant::Accent)),
            DropdownKind::UiLocale,
            s.open_dropdown == Some(DropdownKind::UiLocale),
        ))
        .child(
            col()
                .w_full()
                .gap(5.0)
                .child(select_trigger(
                    p,
                    "onb-dd-src",
                    Some("PRIMARY VIDEO / AUDIO SOURCE LANGUAGE (WHISPER 99-LANG)"),
                    s.settings.source_lang.label(),
                    Some((s.settings.source_lang.short_code(), BadgeVariant::Secondary)),
                    DropdownKind::SourceLanguage,
                    s.open_dropdown == Some(DropdownKind::SourceLanguage),
                ))
                .child(
                    text("Choose Auto-Detect to transcribe movies, anime, K-dramas, podcasts, or Turkish series without switching settings.")
                        .font(p.font_small())
                        .color(p.fg_muted)
                        .w_full()
                        .wrap(),
                ),
        )
}

fn step_two_target_and_genre(s: &State, p: &Palette) -> El {
    col()
        .w_full()
        .gap(14.0)
        .child(select_trigger(
            p,
            "onb-dd-tgt",
            Some("PRIMARY TARGET SUBTITLE LANGUAGE (21 GLOBAL)"),
            s.settings.target_lang.display_name(),
            Some((s.settings.target_lang.short_code(), BadgeVariant::Accent)),
            DropdownKind::TargetLanguage,
            s.open_dropdown == Some(DropdownKind::TargetLanguage),
        ))
        .child(
            col()
                .w_full()
                .gap(5.0)
                .child(select_trigger(
                    p,
                    "onb-dd-genre",
                    Some("CONTENT GENRE & TRANSLATION TONE"),
                    s.settings.genre_tone.label(),
                    None,
                    DropdownKind::GenreTone,
                    s.open_dropdown == Some(DropdownKind::GenreTone),
                ))
                .child(
                    text(format!(
                        "Active Netflix QC Profile ({}): max {:.0} CPS · {} chars/line · default font {}.",
                        s.settings.target_lang.short_label(),
                        s.settings.target_lang.netflix_max_cps(),
                        s.settings.target_lang.netflix_max_chars_per_line(),
                        s.settings.target_lang.default_font()
                    ))
                    .font(p.font_small())
                    .color(p.fg_muted)
                    .w_full()
                    .wrap(),
                ),
        )
}

fn step_three_hardware_ready(s: &State, p: &Palette) -> El {
    let gpu_name = s
        .sys_info
        .gpus
        .first()
        .map(|g| g.name.clone())
        .unwrap_or_else(|| format!("CPU Fallback ({} threads)", s.sys_info.cpu_threads));
    let hw_encs = if s.hw_encoders_detected.is_empty() {
        "CPU x264".to_string()
    } else {
        s.hw_encoders_detected
            .iter()
            .map(|e| e.label())
            .collect::<Vec<_>>()
            .join(", ")
    };

    col()
        .w_full()
        .gap(10.0)
        .child(
            col()
                .w_full()
                .padding(12.0)
                .gap(6.0)
                .radius(p.r_sm)
                .fill(p.muted)
                .border(1.0, p.border)
                .child(ui::section_label(p, "DETECTED WORKSTATION HARDWARE"))
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .child(text("GPU Compute").font(p.font_small()).color(p.fg_muted))
                        .child(text(gpu_name).font(p.font_mono_sm()).color(p.fg)),
                )
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .child(text("Video Encoders").font(p.font_small()).color(p.fg_muted))
                        .child(text(hw_encs).font(p.font_mono_sm()).color(p.success)),
                )
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .child(text("Core AI Models").font(p.font_small()).color(p.fg_muted))
                        .child(ui::badge(
                            p,
                            format!("{}/3 Ready", s.deps.core_models_ready()),
                            if s.deps.core_models_ready() == 3 {
                                BadgeVariant::Success
                            } else {
                                BadgeVariant::Warning
                            },
                        )),
                ),
        )
        .child(
            col()
                .w_full()
                .padding(12.0)
                .gap(4.0)
                .radius(p.r_sm)
                .fill(p.input_bg)
                .border(1.0, p.border)
                .child(ui::section_label(p, "YOUR GLOBAL CONFIGURATION"))
                .child(
                    text(format!(
                        "{}  →  {}   ·   {}   ·   UI: {}",
                        s.settings.source_lang.label(),
                        s.settings.target_lang.label(),
                        s.settings.genre_tone.label(),
                        s.settings.ui_locale.label(),
                    ))
                    .font(p.font_label())
                    .color(p.fg),
                )
                .child(
                    text("You can re-open this wizard anytime from Settings → Appearance → Run Setup Wizard.")
                        .font(p.font_small())
                        .color(p.fg_muted),
                ),
        )
}
