use super::shell::job_status_banner;
use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::{NavPage, State};
use cinesub_core::languages::{GenreTone, SourceLanguage};
use cinesub_core::translate::{ProofreadScope, ProviderPreset, TargetLanguage};
use rune::{Color, Cursor, El, ScrollSpec, col, el, row, spacer, text, text_input};

// ─── Page 4: Translator ───────────────────────────────────────────────────────

pub(super) fn page_translator(s: &State, p: &Palette) -> El {
    let can_run = !s.is_running() && !s.segments.is_empty();

    let src_choices = [
        SourceLanguage::Auto,
        SourceLanguage::English,
        SourceLanguage::Turkish,
        SourceLanguage::Spanish,
        SourceLanguage::Japanese,
        SourceLanguage::Korean,
        SourceLanguage::Arabic,
        SourceLanguage::Hindi,
        SourceLanguage::French,
        SourceLanguage::German,
        SourceLanguage::Chinese,
        SourceLanguage::Russian,
    ];
    let mut src_grid = col().w_full().gap(4.0);
    for chunk in src_choices.chunks(6) {
        let mut r = row().w_full().gap(4.0);
        for &src in chunk {
            let active = s.settings.source_lang == src;
            r = r.child(
                ui::button_sm(
                    p,
                    format!("tr-src-{}", src.short_code()),
                    if src == SourceLanguage::Auto {
                        "Auto (99)".to_string()
                    } else {
                        src.short_code().to_string()
                    },
                    if active { BtnVariant::Primary } else { BtnVariant::Outline },
                )
                .grow(1.0)
                .help(src.label())
                .on_press(move |s: &mut State| s.select_source_language(src)),
            );
        }
        src_grid = src_grid.child(r);
    }

    let mut lang_grid = col().w_full().gap(4.0);
    for chunk in TargetLanguage::ALL.chunks(7) {
        let mut r = row().w_full().gap(4.0);
        for &lang in chunk {
            let active = s.settings.target_lang == lang;
            r = r.child(
                ui::button_sm(
                    p,
                    format!("tr-lang-{}", lang.code()),
                    lang.short_label(),
                    if active {
                        BtnVariant::AccentSoft
                    } else {
                        BtnVariant::Outline
                    },
                )
                .grow(1.0)
                .on_press(move |s: &mut State| {
                    s.settings.target_lang = lang;
                    s.settings.ass_style.font_name = lang.default_font().to_string();
                    let _ = s.settings.save();
                }),
            );
        }
        lang_grid = lang_grid.child(r);
    }

    let mut genre_grid = col().w_full().gap(4.0);
    for chunk in GenreTone::ALL.chunks(4) {
        let mut r = row().w_full().gap(4.0);
        for &g in chunk {
            let active = s.settings.genre_tone == g;
            r = r.child(
                ui::button_sm(
                    p,
                    format!("tr-gen-{}", g.short_label()),
                    g.label(),
                    if active {
                        BtnVariant::AccentSoft
                    } else {
                        BtnVariant::Outline
                    },
                )
                .grow(1.0)
                .on_press(move |s: &mut State| s.select_genre_tone(g)),
            );
        }
        genre_grid = genre_grid.child(r);
    }

    let mut prov_grid = col().w_full().gap(5.0);
    for chunk in ProviderPreset::ALL.chunks(3) {
        let mut r = row().w_full().gap(5.0);
        for &prov in chunk {
            let active = s.settings.provider == prov;
            r = r.child(
                ui::button_sm(
                    p,
                    format!("tr-prov-{}", prov.label()),
                    prov.label(),
                    if active {
                        BtnVariant::Primary
                    } else {
                        BtnVariant::Outline
                    },
                )
                .grow(1.0)
                .on_press(move |s: &mut State| s.set_provider(prov)),
            );
        }
        prov_grid = prov_grid.child(r);
    }

    let is_agent_proto = s.settings.provider.protocol_kind().is_some();
    let (proto_ready, proto_badge_ok, proto_badge_miss, ep_label, ep_ph) =
        match s.settings.provider {
            ProviderPreset::OpenCodeAcp => (
                s.deps.opencode_acp.installed,
                "Official ACP ✓",
                "OpenCode Missing",
                "OpenCode Binary / Protocol",
                "opencode-acp (auto-finds ~/.local/bin/opencode)",
            ),
            ProviderPreset::AntigravityAcp => (
                s.deps.antigravity_acp.installed,
                "Official ACP ✓",
                "Antigravity Missing",
                "Antigravity Binary / Protocol",
                "antigravity-acp (auto-finds ~/.local/bin/agy)",
            ),
            ProviderPreset::CodexCli => (
                s.deps.codex_cli.installed,
                "App-Server ✓",
                "Codex Missing",
                "Codex Binary / Protocol",
                "codex-app-server (auto-finds ~/.local/bin/codex)",
            ),
            _ => (false, "", "", "Endpoint", "Endpoint URL"),
        };
    let can_polish = can_run && s.has_translations();
    let translated_n = s
        .segments
        .iter()
        .filter(|seg| seg.translation.as_deref().is_some_and(|t| !t.trim().is_empty()))
        .count();

    let left_cfg = ui::card_padded(p, "tr-card-lang", 14.0)
        .grow(1.05)
        .min_w(0.0)
        .child(ui::card_header(
            p,
            "AI Proofread & Translate",
            &format!(
                "{} → {} · {} · {} cues",
                s.source_lang_code(),
                s.target_lang_code(),
                s.series.display_name(),
                s.segments.len()
            ),
        ))
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(ui::section_label(p, "SOURCE LANGUAGE (WHISPER 99-LANG)"))
                .child(src_grid),
        )
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(ui::section_label(p, "TARGET SUBTITLE LANGUAGE (21 GLOBAL)"))
                .child(lang_grid),
        )
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(ui::section_label(p, "GENRE & TONE PRESET"))
                .child(genre_grid),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(
                    ui::button_kbd(
                        p,
                        "tr-fix-and-run-btn",
                        format!(
                            "AI Fix + Translate ({}) → {}",
                            s.segments.len(),
                            s.settings.target_lang.short_label()
                        ),
                        "⌃↵",
                        if can_run {
                            BtnVariant::Primary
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
                    ui::button(p, "tr-cancel-ai", "Cancel", BtnVariant::Destructive)
                        .on_press(|s: &mut State| s.cancel_ai_job())
                } else {
                    ui::button(
                        p,
                        "tr-export-btn",
                        format!("Export .{}", s.settings.target_lang.code()),
                        if s.has_translations() {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .on_press(|s: &mut State| s.export_translated_srt())
                }),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(
                    ui::button_sm(
                        p,
                        "tr-fix-orig-btn",
                        format!("AI Fix Original ({})", s.segments.len()),
                        if can_run {
                            BtnVariant::AccentSoft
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
                        "tr-run-missing-btn",
                        {
                            let miss = s.missing_translation_count();
                            format!("Missing ({miss})")
                        },
                        if can_run && s.missing_translation_count() > 0 {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .grow(1.0)
                    .help("Translate ONLY untranslated / newly rescued cues — saves tokens & resumes after interruptions")
                    .on_press(|s: &mut State| s.start_translate_missing_only()),
                )
                .child(
                    ui::button_sm(
                        p,
                        "tr-run-btn",
                        "Translate All",
                        if can_run {
                            BtnVariant::Outline
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .grow(1.0)
                    .on_press(|s: &mut State| s.start_translation()),
                )
                .child(
                    ui::button_sm(
                        p,
                        "tr-polish-btn",
                        format!("AI Polish {}", s.settings.target_lang.short_label()),
                        if can_polish {
                            BtnVariant::Outline
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .grow(1.0)
                    .on_press(|s: &mut State| s.start_ai_proofread(ProofreadScope::Translation)),
                ),
        )
        .child(if s.settings.ass_style.single_line {
            text(format!("One Line · AI aims for about {} characters when the meaning fits.", s.settings.max_wrap_chars))
                .font(p.font_micro()).color(p.fg_muted).w_full().wrap()
        } else {
            el()
        })
        .child(ui::setting_row(
            p,
            "tr-sw-biling",
            "Bilingual SRT",
            "Scene-Batched · Pruned Series Bible · Auto Entities · '=' Delta · TM Cache",
            ui::switch_pill(p, "tr-biling-pill", s.settings.bilingual_export)
                .on_press(|s: &mut State| {
                    s.settings.bilingual_export = !s.settings.bilingual_export;
                    let _ = s.settings.save();
                }),
        ))
        .child(ui::separator(p))
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .center_y()
                        .child(ui::section_label(p, "AI CONTEXT"))
                        .child(ui::badge(
                            p,
                            &format!("{} Bible", s.series.display_name()),
                            BadgeVariant::Success,
                        ))
                        .child(ui::badge(
                            p,
                            format!("Memory: {}", s.series_memory.entities.len()),
                            if s.series_memory.entities.is_empty() {
                                BadgeVariant::Secondary
                            } else {
                                BadgeVariant::Accent
                            },
                        ))
                        .child(spacer())
                        .child(
                            ui::button_sm(p, "tr-open-gloss", "Glossaries →", BtnVariant::Ghost)
                                .on_press(|s: &mut State| s.open_page(NavPage::Glossaries)),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .center_y()
                        .child(
                            ui::button_sm(
                                p,
                                "tr-scout-entities",
                                "✨ Scout New Names & Places",
                                if (!s.segments.is_empty() || !s.synopsis_input.text.trim().is_empty())
                                    && !s.is_running()
                                {
                                    BtnVariant::AccentSoft
                                } else {
                                    BtnVariant::Disabled
                                },
                            )
                            .grow(1.0)
                            .help("Scan episode for unknown character names, forts, cities & ASR typos and resolve them into Living Series Memory")
                            .on_press(|s: &mut State| {
                                s.start_ai_entity_scout();
                                s.open_page(NavPage::Glossaries);
                            }),
                        )
                        .child({
                            let m_cnt = s
                                .segments
                                .iter()
                                .filter(|c| c.actor.as_deref().is_some_and(|a| a.trim().ends_with("(M)")))
                                .count();
                            let f_cnt = s
                                .segments
                                .iter()
                                .filter(|c| c.actor.as_deref().is_some_and(|a| a.trim().ends_with("(F)")))
                                .count();
                            let lbl = if m_cnt + f_cnt > 0 {
                                format!("♂/♀ Voices ({m_cnt}♂/{f_cnt}♀)")
                            } else {
                                "Auto-Tag ♂/♀ Voices".to_string()
                            };
                            ui::button_sm(
                                p,
                                "tr-voice-dsp",
                                lbl,
                                if !s.segments.is_empty() && !s.is_running() {
                                    BtnVariant::Outline
                                } else {
                                    BtnVariant::Disabled
                                },
                            )
                            .grow(1.0)
                            .on_press(|s: &mut State| s.start_voice_gender_detection(false))
                        }),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(3.0)
                        .child(ui::section_label(p, "EPISODE PLOT / SPEAKERS"))
                        .child(
                            text_input(&s.episode_notes, p.font_small())
                                .key("tr-episode-notes")
                                .label("Episode plot & speaker context")
                                .placeholder(
                                    "e.g. Ep 96: Sultan Mehmed vs Pope & Ferdinand...",
                                    p.fg_muted,
                                )
                                .color(p.fg)
                                .w_full()
                                .h(p.sz(56.0))
                                .padding(7.0)
                                .radius(p.r_sm)
                                .fill(p.input_bg)
                                .border(1.0, p.border)
                                .focus_border(p.ring)
                                .on_edit(|s: &mut State| &mut s.episode_notes),
                        ),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(3.0)
                        .child(ui::section_label(
                            p,
                            &format!("CUSTOM NAMES ({} => {})", s.source_lang_code(), s.target_lang_code()),
                        ))
                        .child(
                            text_input(&s.custom_glossary, p.font_small())
                                .key("tr-custom-glossary")
                                .label("Custom character names & glossary")
                                .placeholder(
                                    "e.g. Bali Bey => بالی بے",
                                    p.fg_muted,
                                )
                                .color(p.fg)
                                .w_full()
                                .h(p.sz(56.0))
                                .padding(7.0)
                                .radius(p.r_sm)
                                .fill(p.input_bg)
                                .border(1.0, p.border)
                                .focus_border(p.ring)
                                .on_edit(|s: &mut State| &mut s.custom_glossary),
                        ),
                ),
        )
        .child({
            let est_cfg = cinesub_core::translate::TranslateConfig {
                endpoint: s.api_endpoint.text.trim().to_string(),
                api_key: String::new(),
                model: s.api_model.text.trim().to_string(),
                source_lang: s.settings.source_lang,
                target: s.settings.target_lang,
                genre: s.settings.genre_tone,
                series: s.series,
                batch_size: s.settings.translate_batch_size,
                single_line_chars: s.settings.ass_style.single_line.then_some(s.settings.max_wrap_chars),
                custom_glossary: s.custom_glossary.text.clone(),
                episode_title: s.active_filename(),
                episode_notes: s.episode_notes.text.clone(),
            };
            let est = cinesub_core::translate::estimate_ai_job_tokens(
                &s.segments,
                &est_cfg,
                ProofreadScope::OriginalAndTranslate,
            );
            let texts: Vec<&str> = s.segments.iter().map(|c| c.text.as_str()).collect();
            let actors: Vec<Option<&str>> = s.segments.iter().map(|c| c.actor.as_deref()).collect();
            let entities = cinesub_core::glossary::extract_episode_entities(&texts, &actors);
            let cost_line = if is_agent_proto {
                format!(
                    "ACP/CLI: $0 API · est {} in / {} out ({} tok) · equiv nano: ${:.4}",
                    est.est_input_tokens,
                    est.est_output_tokens,
                    est.total_tokens(),
                    est.usd_gpt41_nano
                )
            } else {
                format!(
                    "{} in / {} out ({} tok) · nano ${:.4} · mini ${:.4}",
                    est.est_input_tokens,
                    est.est_output_tokens,
                    est.total_tokens(),
                    est.usd_gpt41_nano,
                    est.usd_gpt41_mini
                )
            };
            let saved_n = est.tm_cache_hits + est.deduped_cues;
            let mut box_el = col()
                .key("tr-token-est-card")
                .w_full()
                .padding(8.0)
                .gap(4.0)
                .radius(p.r_sm)
                .fill(p.input_bg)
                .border(1.0, p.border)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .justify_between()
                        .child(
                            text(format!(
                                "TOKEN BUDGET · {} scene batch{} · {} cached/deduped",
                                est.scene_batches,
                                if est.scene_batches == 1 { "" } else { "es" },
                                saved_n
                            ))
                            .font(p.font_micro())
                            .color(p.fg_muted),
                        )
                        .child(ui::badge(
                            p,
                            format!("~{} tok", est.total_tokens()),
                            BadgeVariant::Info,
                        )),
                )
                .child(
                    text(cost_line)
                        .font(p.font_mono_sm())
                        .color(p.fg_secondary)
                        .w_full()
                        .wrap(),
                );
            if !entities.is_empty() {
                box_el = box_el.child(
                    text(format!("Auto-detected names: {}", entities.join(", ")))
                        .font(p.font_micro())
                        .color(p.accent)
                        .w_full()
                        .wrap(),
                );
            }
            box_el
        });

    let total_models = s.discovered_models.len();
    let search_raw = s.model_search.text.trim();
    let search_tokens: Vec<String> = search_raw
        .split_whitespace()
        .map(|t| t.to_ascii_lowercase())
        .collect();
    let mut filtered_models: Vec<&cinesub_core::acp::DiscoveredModel> = s
        .discovered_models
        .iter()
        .filter(|dm| {
            if search_tokens.is_empty() {
                return true;
            }
            let id_l = dm.id.to_ascii_lowercase();
            let name_l = dm.name.to_ascii_lowercase();
            search_tokens
                .iter()
                .all(|tok| id_l.contains(tok) || name_l.contains(tok))
        })
        .collect();
    if !search_tokens.is_empty() {
        let q_lower = search_raw.to_ascii_lowercase();
        filtered_models.sort_by_key(|dm| {
            let id_l = dm.id.to_ascii_lowercase();
            let name_l = dm.name.to_ascii_lowercase();
            if id_l == q_lower || name_l == q_lower {
                0u8
            } else if id_l.starts_with(&q_lower) || name_l.starts_with(&q_lower) {
                1u8
            } else {
                2u8
            }
        });
    }
    let matched_count = filtered_models.len();

    let mut right_cfg = ui::card_padded(p, "tr-card-prov", 14.0)
        .grow(1.25)
        .min_w(0.0)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(text("Provider & Model").font(p.font_h2()).color(p.fg))
                .child(if total_models > 0 {
                    ui::badge(p, &format!("{total_models} live"), BadgeVariant::Secondary)
                } else {
                    el()
                })
                .child(spacer())
                .child(
                    ui::button_sm(
                        p,
                        "tr-fetch-models",
                        if s.models_loading {
                            "Loading..."
                        } else if total_models > 0 {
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
        )
        .child(prov_grid)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(
                    text_input(&s.api_model, p.font_mono_sm())
                        .key("tr-page-model")
                        .label("Active Model ID")
                        .placeholder("Search & select below, or type any model ID", p.fg_muted)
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
                .child(if is_agent_proto {
                    row()
                        .grow(1.0)
                        .h(p.sz(31.0))
                        .px(10.0)
                        .gap(6.0)
                        .center_y()
                        .radius(p.r_sm)
                        .fill(p.bg)
                        .border(1.0, if proto_ready { p.success } else { p.warning })
                        .child(ui::badge(
                            p,
                            if proto_ready { proto_badge_ok } else { proto_badge_miss },
                            if proto_ready { BadgeVariant::Success } else { BadgeVariant::Warning },
                        ))
                        .child(
                            text(if proto_ready {
                                "Official · No API Key"
                            } else {
                                "Check binary path"
                            })
                            .font(p.font_small())
                            .color(p.fg_secondary),
                        )
                } else {
                    text_input(&s.api_key, p.font_mono_sm())
                        .key("tr-page-key")
                        .label("API Key")
                        .placeholder("API Key (optional for Ollama / OpenRouter list)", p.fg_muted)
                        .color(p.fg)
                        .grow(1.0)
                        .h(p.sz(31.0))
                        .px(10.0)
                        .py(6.0)
                        .radius(p.r_sm)
                        .fill(p.input_bg)
                        .border(1.0, p.border)
                        .focus_border(p.ring)
                        .on_edit(|s: &mut State| &mut s.api_key)
                }),
        )
        .child(
            text_input(&s.api_endpoint, p.font_mono_sm())
                .key("tr-page-ep")
                .label(ep_label)
                .placeholder(ep_ph, p.fg_muted)
                .color(p.fg)
                .w_full()
                .h(p.sz(31.0))
                .px(10.0)
                .py(6.0)
                .radius(p.r_sm)
                .fill(p.input_bg)
                .border(1.0, p.border)
                .focus_border(p.ring)
                .on_edit(|s: &mut State| &mut s.api_endpoint),
        );

    // Searchable LLM Model Browser (works for ALL 9 providers)
    let search_ph = if total_models > 0 {
        format!("Search {total_models} models (e.g. gpt, claude, gemini, deepseek, qwen, free)...")
    } else {
        "Search models by name, family, or provider...".to_string()
    };
    let mut search_bar = row()
        .w_full()
        .gap(6.0)
        .center_y()
        .child(
            text_input(&s.model_search, p.font_body())
                .key("tr-model-search")
                .label("Search LLM models")
                .placeholder(&search_ph, p.fg_muted)
                .color(p.fg)
                .grow(1.0)
                .h(p.sz(31.0))
                .px(10.0)
                .py(6.0)
                .radius(p.r_sm)
                .fill(p.input_bg)
                .border(1.0, p.border)
                .focus_border(p.ring)
                .on_edit(|s: &mut State| &mut s.model_search),
        );
    if total_models > 0 {
        let count_lbl = if search_raw.is_empty() {
            format!("{total_models} models")
        } else {
            format!("{matched_count} / {total_models}")
        };
        search_bar = search_bar.child(
            text(count_lbl)
                .font(p.font_mono_sm())
                .color(if matched_count == 0 {
                    p.warning
                } else {
                    p.fg_muted
                }),
        );
    }
    if !search_raw.is_empty() {
        search_bar = search_bar.child(
            ui::button_sm(p, "tr-model-search-clear", "Clear", BtnVariant::Ghost)
                .on_press(|s: &mut State| s.model_search.replace_text("")),
        );
    }

    let mut picker = col()
        .key("tr-model-picker-list")
        .w_full()
        .h(p.sz(162.0))
        .gap(2.0)
        .padding(5.0)
        .radius(p.r_sm)
        .fill(p.input_bg)
        .border(1.0, p.border)
        .scroll(ScrollSpec { stick_bottom: false });

    if s.models_loading {
        picker = picker.child(
            el().w_full().py(14.0).px(8.0).child(
                text(format!(
                    "Fetching live models from {}...",
                    s.settings.provider.label()
                ))
                .font(p.font_small())
                .color(p.accent),
            ),
        );
    } else if let Some(ref err) = s.model_discovery_error {
        picker = picker.child(
            col()
                .w_full()
                .gap(6.0)
                .padding(8.0)
                .child(
                    text(err.as_str())
                        .font(p.font_small())
                        .color(p.warning)
                        .w_full()
                        .wrap(),
                )
                .child(
                    row().child(
                        ui::button_sm(p, "tr-retry-models", "Retry Fetch", BtnVariant::Outline)
                            .on_press(|s: &mut State| s.fetch_provider_models()),
                    ),
                ),
        );
    } else if s.discovered_models.is_empty() {
        picker = picker.child(
            el().w_full().py(12.0).px(8.0).child(
                text(format!(
                    "Click 'Fetch Models' to load every live model from {}, then search and select any model here.",
                    s.settings.provider.label()
                ))
                .font(p.font_small())
                .color(p.fg_muted)
                .w_full()
                .wrap(),
            ),
        );
    } else if filtered_models.is_empty() {
        picker = picker.child(
            el().w_full().py(14.0).px(8.0).child(
                text(format!(
                    "No models matching \"{}\" in {} ({total_models} total). Try a broader keyword or clear search.",
                    search_raw,
                    s.settings.provider.label()
                ))
                .font(p.font_small())
                .color(p.fg_muted)
                .w_full()
                .wrap(),
            ),
        );
    } else {
        let active_m = s.api_model.text.trim();
        let max_render = 150usize;
        for dm in filtered_models.iter().take(max_render) {
            let is_sel = active_m == dm.id;
            let mid = dm.id.clone();
            let (vendor_tag, short_id) = match dm.id.split_once('/') {
                Some((v, rest)) if !v.is_empty() && !rest.is_empty() => (Some(v), rest),
                _ => (None, dm.id.as_str()),
            };
            let show_display_name = !dm.name.is_empty()
                && !dm.name.eq_ignore_ascii_case(&dm.id)
                && !dm.name.eq_ignore_ascii_case(short_id);

            let mut item = row()
                .key(format!("tr-dm-{}", dm.id))
                .w_full()
                .min_h(p.sz(30.0))
                .px(8.0)
                .py(5.0)
                .gap(8.0)
                .center_y()
                .radius(p.r_sm)
                .cursor(Cursor::Pointer)
                .fill(if is_sel {
                    p.accent_soft
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if is_sel { p.accent_soft } else { p.hover })
                .border(1.0, if is_sel { p.accent } else { Color::TRANSPARENT })
                .on_press(move |s: &mut State| s.select_discovered_model(&mid));

            if let Some(v) = vendor_tag {
                item = item.child(ui::badge(
                    p,
                    v,
                    if is_sel {
                        BadgeVariant::Accent
                    } else {
                        BadgeVariant::Outline
                    },
                ));
            }

            if show_display_name {
                item = item
                    .child(
                        text(&dm.name)
                            .font(p.font_label())
                            .color(if is_sel { p.fg } else { p.fg }),
                    )
                    .child(
                        el().grow(1.0).min_w(0.0).clip_x().child(
                            text(short_id)
                                .font(p.font_mono_sm())
                                .color(p.fg_muted),
                        ),
                    );
            } else {
                item = item.child(
                    el().grow(1.0).min_w(0.0).clip_x().child(
                        text(short_id)
                            .font(p.font_mono_sm())
                            .color(if is_sel { p.accent } else { p.fg }),
                    ),
                );
            }

            let id_low = dm.id.to_ascii_lowercase();
            let speed_tag = if id_low.contains("-low")
                || id_low.contains("flash")
                || id_low.contains("-mini")
                || id_low.contains("_mini")
                || id_low.contains("haiku")
                || id_low.contains("nano")
                || id_low.contains("lite")
                || id_low.ends_with("-free")
            {
                Some(("Fast", BadgeVariant::Success))
            } else if id_low.contains("-xhigh")
                || id_low.contains("-high")
                || id_low.contains("thinking")
                || id_low.contains("reasoner")
            {
                Some(("Slow · Thinking", BadgeVariant::Warning))
            } else {
                None
            };

            if let Some((tag_lbl, tag_var)) = speed_tag {
                item = item.child(ui::badge(p, tag_lbl, tag_var));
            }
            if is_sel {
                item = item.child(ui::badge(p, "Active ✓", BadgeVariant::Success));
            }
            picker = picker.child(item);
        }
        if matched_count > max_render {
            picker = picker.child(
                el().w_full().py(6.0).px(8.0).child(
                    text(format!(
                        "Showing {max_render} of {matched_count} matching models — type more in the search box to filter."
                    ))
                    .font(p.font_micro())
                    .color(p.fg_muted),
                ),
            );
        }
    }

    right_cfg = right_cfg.child(search_bar).child(picker);

    let mut preview = ui::card(p, "tr-preview-table").w_full();
    preview = preview
        .child(
            row()
                .w_full()
                .h(p.sz(30.0))
                .px(14.0)
                .gap(12.0)
                .center_y()
                .fill(p.muted)
                .child(el().w(p.sz(32.0)).child(ui::section_label(p, "#")))
                .child(
                    el().grow(1.0).child(ui::section_label(
                        p,
                        &format!("ORIGINAL {} ({})", s.source_lang_code(), s.segments.len()),
                    )),
                )
                .child(
                    el().grow(1.0).child(ui::section_label(
                        p,
                        &format!(
                            "{} ({}/{})",
                            s.settings.target_lang.short_label().to_uppercase(),
                            translated_n,
                            s.segments.len()
                        ),
                    )),
                )
                .child(el().w(p.sz(106.0)).child(ui::section_label(p, "ACTIONS"))),
        )
        .child(ui::separator(p));

    if s.segments.is_empty() {
        preview = preview.child(
            el().w_full()
                .padding(24.0)
                .center()
                .child(
                    text("Load an .srt or transcribe a video first.")
                        .font(p.font_small())
                        .color(p.fg_muted),
                ),
        );
    } else {
        for seg in s.segments.iter().take(120) {
            let tr = seg
                .translation
                .as_deref()
                .filter(|t| !t.trim().is_empty())
                .unwrap_or("—");
            preview = preview
                .child(
                    row()
                        .w_full()
                        .px(14.0)
                        .py(8.0)
                        .gap(12.0)
                        .center_y()
                        .child(
                            el().w(p.sz(32.0)).child(
                                text(format!("{:02}", seg.index))
                                    .font(p.font_mono_sm())
                                    .color(p.fg_muted),
                            ),
                        )
                        .child(
                            text(if seg.is_music {
                                format!("♪ {} ♪", seg.text)
                            } else {
                                seg.text.clone()
                            })
                            .font(p.font_cue())
                            .color(if seg.is_music { p.warning } else { p.fg })
                            .grow(1.0)
                            .min_w(0.0)
                            .wrap(),
                        )
                        .child(
                            text(if seg.is_music && seg.translation.is_some() {
                                format!("♪ {} ♪", tr.trim_matches(|c| c == '♪' || c == ' '))
                            } else {
                                tr.to_string()
                            })
                            .font(if seg.translation.is_some() {
                                p.translation_font_for(p.font_cue(), Some(tr))
                            } else {
                                p.font_body()
                            })
                            .color(if seg.translation.is_some() {
                                if seg.is_music { p.warning } else { p.info }
                            } else {
                                p.fg_muted
                            })
                            .grow(1.0)
                            .min_w(0.0)
                            .wrap(),
                        )
                        .child({
                            let seg_idx = seg.index;
                            row()
                                .w(p.sz(106.0))
                                .gap(4.0)
                                .center_y()
                                .child(
                                    ui::button_sm(p, format!("tr-row-reai-{seg_idx}"), "Re-AI", BtnVariant::Outline)
                                        .px(6.0)
                                        .on_press(move |s: &mut State| {
                                            s.select_cue(seg_idx);
                                            s.open_single_cue_ai_modal();
                                        }),
                                )
                                .child(
                                    ui::button_sm(p, format!("tr-row-ed-{seg_idx}"), "Edit", BtnVariant::Ghost)
                                        .px(5.0)
                                        .on_press(move |s: &mut State| {
                                            s.select_cue(seg_idx);
                                            s.page = NavPage::Studio;
                                        }),
                                )
                        }),
                )
                .child(ui::separator(p));
        }
    }

    let mut page = col()
        .key("page-translator")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(18.0)
        .gap(14.0)
        .scroll(ScrollSpec { stick_bottom: false });

    if let Some(banner) = job_status_banner(s, p) {
        page = page.child(banner);
    }

    let mut tm_card = ui::card_padded(p, "tr-tm-card", 14.0)
        .w_full()
        .gap(8.0)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(text("Translation Memory (TM Cache)").font(p.font_h2()).color(p.fg))
                .child(ui::badge(
                    p,
                    format!("{} phrases", s.tm_total_count),
                    BadgeVariant::Accent,
                ))
                .child(spacer())
                .child(
                    ui::button_sm(
                        p,
                        "tr-tm-toggle",
                        if s.tm_drawer_open { "Hide Cache" } else { "Inspect TM" },
                        BtnVariant::Outline,
                    )
                    .on_press(|s: &mut State| {
                        s.tm_drawer_open = !s.tm_drawer_open;
                        if s.tm_drawer_open {
                            s.refresh_tm_inspector();
                        }
                    }),
                )
                .child(
                    ui::button_sm(
                        p,
                        "tr-tm-clear",
                        "Clear All",
                        if s.tm_total_count > 0 { BtnVariant::Ghost } else { BtnVariant::Disabled },
                    )
                    .on_press(|s: &mut State| s.clear_tm_cache()),
                ),
        );
    if s.tm_drawer_open {
        let mut tm_rows = col().w_full().gap(4.0);
        if s.tm_entries.is_empty() {
            tm_rows = tm_rows.child(
                text("No cached phrases match this filter yet.")
                    .font(p.font_small())
                    .color(p.fg_muted),
            );
        } else {
            for (ti, (k, src, dst)) in s.tm_entries.iter().take(25).enumerate() {
                let k_del = k.clone();
                tm_rows = tm_rows.child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(text(src).font(p.font_small()).color(p.fg_secondary).grow(1.0).min_w(0.0).wrap())
                        .child(text(dst).font(p.translation_font_for(p.font_small(), Some(dst))).color(p.info).grow(1.0).min_w(0.0).wrap())
                        .child(
                            ui::button_sm(p, format!("tm-rm-{ti}"), "×", BtnVariant::Ghost)
                                .px(5.0)
                                .on_press(move |s: &mut State| s.remove_tm_entry(&k_del)),
                        ),
                );
            }
        }
        tm_card = tm_card
            .child(
                row()
                    .w_full()
                    .gap(6.0)
                    .child(
                        text_input(&s.tm_search, p.font_small())
                            .key("tr-tm-search")
                            .label("Search TM cache")
                            .placeholder("Search cached source or target phrases...", p.fg_muted)
                            .color(p.fg)
                            .grow(1.0)
                            .h(p.sz(26.0))
                            .px(8.0)
                            .py(4.0)
                            .radius(p.r_sm)
                            .fill(p.input_bg)
                            .border(1.0, p.border)
                            .focus_border(p.ring)
                            .on_edit(|s: &mut State| &mut s.tm_search),
                    )
                    .child(
                        ui::button_sm(p, "tr-tm-ref", "Filter", BtnVariant::Outline)
                            .on_press(|s: &mut State| s.refresh_tm_inspector()),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .gap(6.0)
                    .center_y()
                    .child(
                        text_input(&s.tm_add_src, p.font_small())
                            .key("tr-tm-add-src")
                            .label("Lock source phrase")
                            .placeholder("Lock source phrase...", p.fg_muted)
                            .color(p.fg)
                            .grow(1.0)
                            .h(p.sz(26.0))
                            .px(8.0)
                            .py(4.0)
                            .radius(p.r_sm)
                            .fill(p.input_bg)
                            .border(1.0, p.border)
                            .focus_border(p.ring)
                            .on_edit(|s: &mut State| &mut s.tm_add_src),
                    )
                    .child(
                        text_input(&s.tm_add_dst, p.font_small())
                            .key("tr-tm-add-dst")
                            .label("Locked translation")
                            .placeholder("Locked translation (e.g. جی بہتر ہنکار)...", p.fg_muted)
                            .color(p.fg)
                            .grow(1.0)
                            .h(p.sz(26.0))
                            .px(8.0)
                            .py(4.0)
                            .radius(p.r_sm)
                            .fill(p.input_bg)
                            .border(1.0, p.border)
                            .focus_border(p.ring)
                            .on_edit(|s: &mut State| &mut s.tm_add_dst),
                    )
                    .child(
                        ui::button_sm(p, "tr-tm-lock", "Lock Phrase", BtnVariant::AccentSoft)
                            .help("Persist this exact Source → Target translation in TM cache across all future episodes")
                            .on_press(|s: &mut State| s.add_locked_tm_entry()),
                    ),
            )
            .child(tm_rows);
    }

    page.child(
        row()
            .w_full()
            .gap(14.0)
            .child(left_cfg)
            .child(right_cfg),
    )
    .child(super::multilang_card::multilang_export_card(s, p))
    .child(super::speaker_cast::speaker_cast_card(s, p))
    .child(tm_card)
    .child(preview)
}

