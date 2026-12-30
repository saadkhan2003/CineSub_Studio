use super::dropdown::{DropdownKind, select_trigger};
use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::State;
use rune::tok::motion;
use rune::{Cursor, El, SurfaceFit, col, el, row, spacer, text, text_input};
use vellum_core::downloads::DownloadableId;

/// Full 5-Step Commercial First-Run Setup Wizard modal.
/// Automatically opens on fresh installations and can be reopened anytime from Settings or Status Bar.
pub(super) fn onboarding_overlay(s: &State, p: &Palette) -> El {
    let step = s.onboarding_step.min(4);

    let step_pills = row()
        .w_full()
        .gap(5.0)
        .center_y()
        .child(step_pill(p, 0, "1. Profile", step))
        .child(step_pill(p, 1, "2. Languages", step))
        .child(step_pill(p, 2, "3. Models", step))
        .child(step_pill(p, 3, "4. AI Setup", step))
        .child(step_pill(p, 4, "5. Ready", step));

    let body = match step {
        0 => step_one_welcome_profile(s, p),
        1 => step_two_languages_tone(s, p),
        2 => step_three_models_install(s, p),
        3 => step_four_ai_provider(s, p),
        _ => step_five_ready_launch(s, p),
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
        .child(if step < 4 {
            ui::button(p, "onb-next", "Continue →", BtnVariant::Primary)
                .on_press(|s: &mut State| s.onboarding_step = (s.onboarding_step + 1).min(4))
        } else {
            row()
                .gap(8.0)
                .child(
                    ui::button(p, "onb-finish", "Skip Tour & Launch", BtnVariant::Outline)
                        .on_press(|s: &mut State| s.complete_onboarding()),
                )
                .child(
                    ui::button(
                        p,
                        "onb-start-tour",
                        "Start Interactive Tour →",
                        BtnVariant::Primary,
                    )
                    .on_press(|s: &mut State| s.start_walkthrough_tour()),
                )
        });

    let brand_badge = if let Some(ref px) = s.brand_icon {
        el().w(p.sz(34.0))
            .h(p.sz(34.0))
            .radius(p.r_sm)
            .clip_rounded(p.r_sm)
            .pixels_fit(px, SurfaceFit::Fit)
    } else {
        el().w(p.sz(34.0))
            .h(p.sz(34.0))
            .radius(p.r_sm)
            .center()
            .fill(p.accent)
            .child(text("CS").font(p.font_h2()).color(p.accent_fg))
    };

    let card = col()
        .key("onboarding-modal-card")
        .w(p.sz(760.0))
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
                .gap(12.0)
                .child(brand_badge)
                .child(
                    col()
                        .grow(1.0)
                        .gap(2.0)
                        .child(
                            text("Welcome to Vellum")
                                .font(p.font_h1())
                                .color(p.fg),
                        )
                        .child(
                            text("Global 99-language GPU transcription, 21-language AI localization & broadcast mastering.")
                                .font(p.font_small())
                                .color(p.fg_muted),
                        ),
                )
                .child(ui::badge(
                    p,
                    format!("Step {}/5", step + 1),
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
        .fill(ui::rgba(4, 5, 10, 0.80))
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

// ─── Step 1: Welcome & Creator Workflow Profile ──────────────────────────────

fn step_one_welcome_profile(s: &State, p: &Palette) -> El {
    let profiles: &[(u8, &str, &str, &str)] = &[
        (
            0,
            "Hollywood & Global Cinema",
            "Auto 99-lang ASR · Netflix 7/14 wrap · 16:9 Cinema",
            "AUTO",
        ),
        (
            1,
            "Turkish Historical Series",
            "Turkish → Urdu Nastaleeq · Ottoman Bible & Honorifics",
            "TR→UR",
        ),
        (
            2,
            "Anime & K-Drama",
            "CJK-aware wrapping · Preserves -san/-sama/-nim",
            "JP/KO",
        ),
        (
            3,
            "Shorts, TikTok & Reels (9:16)",
            "Vertical 9:16 + Hormozi word-pop karaoke · 5/10 wrap",
            "9:16",
        ),
        (
            4,
            "Documentary, YouTube & Podcast",
            "Clear factual tone · 99-lang Auto · Clean subtitles",
            "DOC",
        ),
    ];

    let mut grid = col().w_full().gap(6.0);
    for pair in profiles.chunks(2) {
        let mut r = row().w_full().gap(8.0);
        for &(id, title, desc, tag) in pair {
            let active = s.onboarding_profile == id;
            r = r.child(
                col()
                    .key(format!("onb-prof-{id}"))
                    .grow(1.0)
                    .min_w(0.0)
                    .padding(11.0)
                    .gap(4.0)
                    .radius(p.r_sm)
                    .cursor(Cursor::Pointer)
                    .fill(if active { p.accent_soft } else { p.input_bg })
                    .hover_fill(if active { p.accent_soft } else { p.hover })
                    .border(1.0, if active { p.accent } else { p.border })
                    .motion(motion::SNAPPY)
                    .on_press(move |s: &mut State| s.apply_onboarding_profile(id))
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .gap(6.0)
                            .child(text(title).font(p.font_label()).color(p.fg).grow(1.0))
                            .child(ui::badge(
                                p,
                                tag,
                                if active {
                                    BadgeVariant::Accent
                                } else {
                                    BadgeVariant::Secondary
                                },
                            )),
                    )
                    .child(
                        text(desc)
                            .font(p.font_micro())
                            .color(p.fg_muted)
                            .w_full()
                            .wrap(),
                    ),
            );
        }
        if pair.len() == 1 {
            r = r.child(el().grow(1.0));
        }
        grid = grid.child(r);
    }

    col()
        .w_full()
        .gap(12.0)
        .child(
            col()
                .w_full()
                .gap(5.0)
                .child(ui::section_label(
                    p,
                    "WHAT ARE YOU SUBTITLING? (1-CLICK PRESET)",
                ))
                .child(grid),
        )
        .child(select_trigger(
            p,
            "onb-dd-locale",
            Some("APP INTERFACE LANGUAGE"),
            s.settings.ui_locale.label(),
            Some((s.settings.ui_locale.short_code(), BadgeVariant::Accent)),
            DropdownKind::UiLocale,
            s.open_dropdown == Some(DropdownKind::UiLocale),
        ))
}

// ─── Step 2: Languages, Genre & Broadcast Rules ──────────────────────────────

fn step_two_languages_tone(s: &State, p: &Palette) -> El {
    let src_dd = select_trigger(
        p,
        "onb-dd-src",
        Some("SOURCE AUDIO LANGUAGE (WHISPER 99-LANG)"),
        s.settings.source_lang.label(),
        Some((s.settings.source_lang.short_code(), BadgeVariant::Secondary)),
        DropdownKind::SourceLanguage,
        s.open_dropdown == Some(DropdownKind::SourceLanguage),
    );
    let tgt_dd = select_trigger(
        p,
        "onb-dd-tgt",
        Some("TARGET SUBTITLE LANGUAGE (21 GLOBAL)"),
        s.settings.target_lang.display_name(),
        Some((s.settings.target_lang.short_code(), BadgeVariant::Accent)),
        DropdownKind::TargetLanguage,
        s.open_dropdown == Some(DropdownKind::TargetLanguage),
    );
    let genre_dd = select_trigger(
        p,
        "onb-dd-genre",
        Some("CONTENT GENRE & TRANSLATION TONE"),
        s.settings.genre_tone.label(),
        None,
        DropdownKind::GenreTone,
        s.open_dropdown == Some(DropdownKind::GenreTone),
    );
    let series_dd = select_trigger(
        p,
        "onb-dd-series",
        Some("SERIES GLOSSARY & CHARACTER BIBLE"),
        s.series.display_name(),
        None,
        DropdownKind::SeriesPreset,
        s.open_dropdown == Some(DropdownKind::SeriesPreset),
    );

    col()
        .w_full()
        .gap(12.0)
        .child(row().w_full().gap(10.0).child(src_dd.grow(1.0)).child(tgt_dd.grow(1.0)))
        .child(row().w_full().gap(10.0).child(genre_dd.grow(1.0)).child(series_dd.grow(1.0)))
        .child(
            col()
                .w_full()
                .padding(11.0)
                .gap(4.0)
                .radius(p.r_sm)
                .fill(p.muted)
                .border(1.0, p.border)
                .child(ui::section_label(p, "AUTO-CONFIGURED NETFLIX & TYPOGRAPHY PROFILE"))
                .child(
                    text(format!(
                        "{}  →  {}   ·   Max {:.0} CPS   ·   {} chars/line   ·   Default font: {}",
                        s.settings.source_lang.short_code(),
                        s.settings.target_lang.short_code(),
                        s.settings.target_lang.netflix_max_cps(),
                        s.settings.target_lang.netflix_max_chars_per_line(),
                        s.settings.target_lang.default_font(),
                    ))
                    .font(p.font_mono_sm())
                    .color(p.fg),
                )
                .child(
                    text("You can change any language, genre, or series dictionary anytime inside Studio or AI Fix & Translate.")
                        .font(p.font_micro())
                        .color(p.fg_muted),
                ),
        )
}

// ─── Step 3: 1-Click Local AI Engine & Models ────────────────────────────────

fn step_three_models_install(s: &State, p: &Palette) -> El {
    let d = &s.deps;
    let missing_n = d.missing_recommended_pack_ids().len();
    let busy = s.download_running;

    let mut rows = col().w_full().gap(6.0);
    let items: &[(&str, &str, bool, DownloadableId)] = &[
        (
            "Whisper Large-v3-Turbo (99 Languages · 5× GPU)",
            "Fast studio-grade speech & lyrics transcription (~548 MB)",
            d.whisper_turbo.installed,
            DownloadableId::WhisperTurbo,
        ),
        (
            "Silero VAD v5.1.2 + Kim_Vocal_2 Vocal Isolation",
            "Clean speech chunking & music/dialogue separation (~65 MB)",
            d.silero_vad.installed && d.kim_vocal.installed,
            DownloadableId::KimVocal2,
        ),
        (
            "Portable FFmpeg + FFprobe Suite",
            "Audio extraction, waveforms, soft-sub MKV & MP4 burn-in",
            d.ffmpeg.installed,
            DownloadableId::FfmpegSuite,
        ),
        (
            "Broadcast Urdu Nastaleeq Fonts (Jameel Noori)",
            "Authentic RTL calligraphy for Urdu & Arabic .ASS rendering",
            d.font_jameel.installed || d.font_noto_nastaliq.installed,
            DownloadableId::FontJameelNastaleeq,
        ),
    ];

    for (idx, &(title, desc, ready, id)) in items.iter().enumerate() {
        rows = rows.child(
            row()
                .key(format!("onb-mod-{idx}"))
                .w_full()
                .px(10.0)
                .py(7.0)
                .gap(8.0)
                .center_y()
                .radius(p.r_sm)
                .fill(p.input_bg)
                .border(1.0, p.border)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(text(title).font(p.font_label()).color(p.fg))
                        .child(text(desc).font(p.font_micro()).color(p.fg_muted)),
                )
                .child(if ready {
                    ui::badge(p, "Ready ✓", BadgeVariant::Success)
                } else {
                    ui::button_sm(
                        p,
                        format!("onb-dl-{idx}"),
                        "Install",
                        if busy {
                            BtnVariant::Disabled
                        } else {
                            BtnVariant::Outline
                        },
                    )
                    .on_press(move |s: &mut State| s.start_download_item(id))
                }),
        );
    }

    let mut out = col()
        .w_full()
        .gap(10.0)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    col()
                        .grow(1.0)
                        .gap(2.0)
                        .child(ui::section_label(p, "LOCAL AI ENGINE & CORE PACK"))
                        .child(
                            text("Everything runs 100% locally on your GPU/CPU with zero subscription fees.")
                                .font(p.font_small())
                                .color(p.fg_muted),
                        ),
                )
                .child(if busy {
                    ui::button_sm(p, "onb-dl-cancel", "Cancel Download", BtnVariant::Destructive)
                        .on_press(|s: &mut State| s.cancel_download())
                } else if missing_n > 0 {
                    ui::button(
                        p,
                        "onb-dl-all",
                        format!("Install Missing Pack ({missing_n})"),
                        BtnVariant::Primary,
                    )
                    .on_press(|s: &mut State| s.download_recommended_pack())
                } else {
                    ui::badge(p, "All Core Models Ready ✓", BadgeVariant::Success)
                }),
        )
        .child(rows);

    if let Some(ref prog) = s.download_progress {
        let pct = if prog.total_bytes > 0 {
            (prog.downloaded_bytes as f32 / prog.total_bytes as f32).clamp(0.0, 1.0)
        } else {
            0.25
        };
        out = out.child(
            col()
                .w_full()
                .padding(9.0)
                .gap(5.0)
                .radius(p.r_sm)
                .fill(p.muted)
                .border(1.0, p.accent_border)
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .child(text(&prog.label).font(p.font_small()).color(p.fg))
                        .child(
                            text(format!("{:.0}% · {:.1} MB/s", pct * 100.0, prog.speed_mbps))
                                .font(p.font_mono_sm())
                                .color(p.accent),
                        ),
                )
                .child(ui::progress_bar(p, pct, p.accent, 5.0)),
        );
    }

    out
}

// ─── Step 4: AI Translator & Provider Setup ──────────────────────────────────

fn step_four_ai_provider(s: &State, p: &Palette) -> El {
    let prov = s.settings.provider;
    let needs_key = prov.requires_api_key();
    let mut detected = Vec::new();
    if s.deps.antigravity_acp.installed {
        detected.push("Antigravity ACP ✓");
    }
    if s.deps.opencode_acp.installed {
        detected.push("OpenCode ACP ✓");
    }
    if s.deps.codex_cli.installed {
        detected.push("Codex CLI ✓");
    }
    if s.deps.ollama_installed {
        detected.push("Ollama Local ✓");
    }
    let detected_str = if detected.is_empty() {
        "No local CLI agents detected — select Gemini, OpenAI, Groq, OpenRouter, or install Ollama."
            .to_string()
    } else {
        format!(
            "Auto-detected zero-key agents on this PC: {}",
            detected.join(" · ")
        )
    };

    let mut out = col()
        .w_full()
        .gap(11.0)
        .child(select_trigger(
            p,
            "onb-dd-prov",
            Some("AI TRANSLATION & PROOFREADING PROVIDER"),
            prov.label(),
            Some((
                if needs_key {
                    "API Key"
                } else {
                    "Free / No Key"
                },
                if needs_key {
                    BadgeVariant::Secondary
                } else {
                    BadgeVariant::Success
                },
            )),
            DropdownKind::Provider,
            s.open_dropdown == Some(DropdownKind::Provider),
        ))
        .child(
            text(detected_str)
                .font(p.font_small())
                .color(if detected.is_empty() {
                    p.fg_muted
                } else {
                    p.success
                })
                .w_full()
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    text_input(&s.api_model, p.font_mono_sm())
                        .key("onb-api-model")
                        .label("Active LLM model")
                        .placeholder(
                            "Model ID (e.g. gemini-2.5-flash, gpt-4.1-mini, qwen2.5:7b)...",
                            p.fg_muted,
                        )
                        .color(p.fg)
                        .grow(1.0)
                        .h(p.sz(31.0))
                        .px(10.0)
                        .py(6.0)
                        .radius(p.r_sm)
                        .fill(p.input_bg)
                        .border(1.0, p.border)
                        .focus_border(p.ring)
                        .on_edit(|s: &mut State| &mut s.api_model),
                )
                .child(
                    ui::button_sm(
                        p,
                        "onb-fetch-models",
                        if s.models_loading {
                            "Loading..."
                        } else if !s.discovered_models.is_empty() {
                            "Refresh Models"
                        } else {
                            "Fetch Models"
                        },
                        if s.models_loading {
                            BtnVariant::Disabled
                        } else {
                            BtnVariant::AccentSoft
                        },
                    )
                    .on_press(|s: &mut State| s.fetch_provider_models()),
                ),
        );

    if needs_key {
        out = out.child(
            text_input(&s.api_key, p.font_mono_sm())
                .key("onb-api-key")
                .label("Provider API key")
                .placeholder(
                    "Paste API key (stored in your OS secret store, never in settings.json)...",
                    p.fg_muted,
                )
                .color(p.fg)
                .w_full()
                .h(p.sz(31.0))
                .px(10.0)
                .py(6.0)
                .radius(p.r_sm)
                .fill(p.input_bg)
                .border(1.0, p.border)
                .focus_border(p.ring)
                .on_edit(|s: &mut State| &mut s.api_key),
        );
    }

    if !s.discovered_models.is_empty() {
        let mut quick = row().w_full().gap(5.0);
        for dm in s.discovered_models.iter().take(4) {
            let id = dm.id.clone();
            let active = s.api_model.text.trim() == id;
            quick = quick.child(
                ui::button_sm(
                    p,
                    format!("onb-qm-{id}"),
                    dm.name.clone(),
                    if active {
                        BtnVariant::Primary
                    } else {
                        BtnVariant::Outline
                    },
                )
                .grow(1.0)
                .on_press(move |s: &mut State| {
                    s.api_model.replace_text(id.clone());
                    s.settings.api_model = id.clone();
                    s.settings_dirty = true;
                }),
            );
        }
        out = out.child(quick);
    }

    out.child(
        text("Optional: you can skip AI setup now and still transcribe, edit waveforms, design .ASS styles, and burn MP4s offline.")
            .font(p.font_micro())
            .color(p.fg_muted),
    )
}

// ─── Step 5: Hardware Summary & Guided Tour Launch ───────────────────────────

fn step_five_ready_launch(s: &State, p: &Palette) -> El {
    let gpu_name = s
        .sys_info
        .gpus
        .first()
        .map(|g| g.name.clone())
        .unwrap_or_else(|| format!("CPU Fallback ({} threads)", s.sys_info.cpu_threads));
    let hw_encs = if s.hw_encoders_detected.is_empty() {
        "CPU x264 (Universal)".to_string()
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
                .child(ui::section_label(p, "WORKSTATION HARDWARE & READINESS"))
                .child(summary_line(p, "GPU Compute", &gpu_name, p.fg))
                .child(summary_line(p, "Video Encoders", &hw_encs, p.success))
                .child(summary_line(
                    p,
                    "AI Provider",
                    &format!("{} · {}", s.settings.provider.label(), s.api_model.text.trim()),
                    p.fg,
                ))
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
                .fill(p.accent_soft)
                .border(1.0, p.accent_border)
                .child(ui::section_label(p, "YOUR GLOBAL WORKSPACE CONFIGURATION"))
                .child(
                    text(format!(
                        "{}  →  {}   ·   {}   ·   {}   ·   UI: {}",
                        s.settings.source_lang.label(),
                        s.settings.target_lang.short_label(),
                        s.settings.genre_tone.label(),
                        s.series.display_name(),
                        s.settings.ui_locale.label(),
                    ))
                    .font(p.font_label())
                    .color(p.fg),
                )
                .child(
                    text("Click 'Start Interactive Tour →' for a quick 6-step live walkthrough across Dashboard, Studio, AI Translate, Glossaries, .ASS Designer & Export!")
                        .font(p.font_small())
                        .color(p.fg_secondary)
                        .w_full()
                        .wrap(),
                ),
        )
}

fn summary_line(p: &Palette, k: &str, v: &str, vc: rune::Color) -> El {
    row()
        .w_full()
        .justify_between()
        .gap(12.0)
        .child(text(k).font(p.font_small()).color(p.fg_muted))
        .child(text(v).font(p.font_mono_sm()).color(vc))
}
