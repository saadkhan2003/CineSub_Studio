use super::glossary_scout::living_series_memory_section;
use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::{NavPage, State};
use rune::tok::motion;
use rune::{Color, Cursor, El, ScrollSpec, col, el, row, spacer, text, text_input};
use vellum_core::glossary::SeriesPreset;

// ─── Page 5: Glossaries & Custom Series Bibles ───────────────────────────────

pub(super) fn page_glossaries(s: &State, p: &Palette) -> El {
    let mut series_list = col().w_full().gap(4.0);
    for (group_label, group_presets) in [
        ("GLOBAL CINEMA & MEDIA", SeriesPreset::GLOBAL),
        ("TURKISH HISTORICAL", SeriesPreset::TURKISH_HISTORICAL),
    ] {
        series_list = series_list.child(
            el().pt(4.0)
                .pb(2.0)
                .px(4.0)
                .child(ui::section_label(p, group_label)),
        );
        for &preset in group_presets {
            let active = s.active_custom_bible.is_none() && s.series == preset;
            let active_fill = if p.is_light {
                ui::rgb(194, 231, 255)
            } else {
                p.accent_soft
            };
            let active_fg = if p.is_light {
                ui::rgb(4, 30, 73)
            } else {
                ui::rgb(194, 231, 255)
            };
            let mut item = row()
                .key(format!("gl-ser-{}", preset.cli_slug()))
                .w_full()
                .h(p.sz(34.0))
                .px(12.0)
                .gap(8.0)
                .center_y()
                .radius(17.0)
                .cursor(Cursor::Pointer)
                .fill(if active {
                    active_fill
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if active { active_fill } else { p.hover })
                .motion(motion::SNAPPY)
                .on_press(move |s: &mut State| {
                    s.select_custom_bible(None);
                    s.series = preset;
                    s.settings.default_series = preset;
                    s.settings.genre_tone = preset.default_genre();
                    s.settings.source_lang = preset.default_source_lang();
                    s.reload_series_memory();
                    s.settings_dirty = true;
                })
                .child(
                    text(preset.display_name())
                        .font(rune::tok::TextStyle::new(
                            p.fs(12.6),
                            if active { 600.0 } else { 500.0 },
                        ))
                        .color(if active { active_fg } else { p.fg_secondary })
                        .grow(1.0),
                );
            if active {
                item = item.child(crate::ui::icons::icon_el(
                    crate::ui::icons::Icon::Check,
                    p.sz(14.5),
                    active_fg,
                ));
            }
            series_list = series_list.child(item);
        }
    }

    let mut custom_series_list = col().w_full().gap(4.0);
    for cb in &s.custom_bibles {
        let active = s.active_custom_bible.as_deref() == Some(cb.id.as_str());
        let active_fill = if p.is_light {
            ui::rgb(194, 231, 255)
        } else {
            p.accent_soft
        };
        let active_fg = if p.is_light {
            ui::rgb(4, 30, 73)
        } else {
            ui::rgb(194, 231, 255)
        };
        let cid = cb.id.clone();
        let mut item = row()
            .key(format!("gl-cb-{}", cb.id))
            .w_full()
            .h(p.sz(34.0))
            .px(12.0)
            .gap(8.0)
            .center_y()
            .radius(17.0)
            .cursor(Cursor::Pointer)
            .fill(if active {
                active_fill
            } else {
                Color::TRANSPARENT
            })
            .hover_fill(if active { active_fill } else { p.hover })
            .motion(motion::SNAPPY)
            .on_press(move |s: &mut State| s.select_custom_bible(Some(cid.clone())))
            .child(
                text(&cb.name)
                    .font(rune::tok::TextStyle::new(
                        p.fs(12.6),
                        if active { 600.0 } else { 500.0 },
                    ))
                    .color(if active { active_fg } else { p.fg_secondary })
                    .grow(1.0),
            );
        if active {
            item = item.child(ui::badge(p, "Custom", BadgeVariant::Success));
        }
        custom_series_list = custom_series_list.child(item);
    }

    let editing_custom = s.active_custom_bible.is_some();
    let effective_prompt = s.whisper_initial_prompt_text();
    let prompt_preview = effective_prompt
        .as_deref()
        .unwrap_or("None (General 99-Language Whisper ASR)");
    let copy_prompt_builtin = effective_prompt.clone();
    let copy_prompt_custom = effective_prompt.clone();
    let bible_preview = s.series.llm_context_bible(s.settings.target_lang.code());
    let custom_count = s
        .custom_glossary
        .text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .count();

    let mut cand_chips = row().w_full().wrap().gap(5.0);
    for (ci, (cname, freq)) in s.extracted_names.iter().enumerate() {
        let nm_add = cname.clone();
        cand_chips = cand_chips.child(
            ui::button_sm(
                p,
                format!("gl-cand-{ci}"),
                format!("+ {cname} (×{freq})"),
                BtnVariant::AccentSoft,
            )
            .on_press(move |s: &mut State| s.add_candidate_name_to_custom(&nm_add)),
        );
    }

    let bible_card = if editing_custom {
        ui::card_padded(p, "gl-bible-custom", 15.0)
            .gap(10.0)
            .child(
                row()
                    .w_full()
                    .gap(6.0)
                    .center_y()
                    .child(
                        text("Edit Custom Series Bible")
                            .font(p.font_h2())
                            .color(p.fg),
                    )
                    .child(spacer())
                    .child(
                        ui::button_sm(p, "gl-cb-save", "Save Bible", BtnVariant::Primary)
                            .on_press(|s: &mut State| s.save_active_custom_bible()),
                    )
                    .child(
                        ui::button_sm(p, "gl-cb-del", "Delete", BtnVariant::Destructive)
                            .on_press(|s: &mut State| s.delete_active_custom_bible()),
                    ),
            )
            .child(
                text_input(&s.bible_name_input, p.font_body())
                    .key("gl-cb-name")
                    .label("Series name")
                    .placeholder("Series or Film Title (e.g. Arcane Season 2)", p.fg_muted)
                    .color(p.fg)
                    .w_full()
                    .h(p.sz(30.0))
                    .px(10.0)
                    .py(5.0)
                    .radius(p.r_sm)
                    .fill(p.input_bg)
                    .border(1.0, p.border)
                    .focus_border(p.ring)
                    .on_edit(|s: &mut State| &mut s.bible_name_input),
            )
            .child(ui::section_label(p, "AI CHARACTER BIBLE & SPELLING RULES"))
            .child(
                text_input(&s.bible_body_input, p.font_body())
                    .key("gl-cb-body")
                    .label("Character bible")
                    .placeholder(
                        "Source term => Exact target canonical spelling...",
                        p.fg_muted,
                    )
                    .color(p.fg)
                    .w_full()
                    .h(p.sz(160.0))
                    .padding(10.0)
                    .radius(p.r_sm)
                    .fill(p.input_bg)
                    .border(1.0, p.border)
                    .focus_border(p.ring)
                    .on_edit(|s: &mut State| &mut s.bible_body_input),
            )
            .child(
                row()
                    .w_full()
                    .center_y()
                    .gap(6.0)
                    .child(ui::section_label(p, "WHISPER ASR INITIAL PROMPT"))
                    .child(spacer())
                    .child(
                        ui::button_sm(
                            p,
                            "gl-copy-cb-prompt",
                            "Copy Prompt",
                            if copy_prompt_custom.is_some() {
                                BtnVariant::Outline
                            } else {
                                BtnVariant::Disabled
                            },
                        )
                        .help("Copy combined Whisper initial_prompt for Kaggle or external transcribers")
                        .on_press(move |s: &mut State, tx: &mut rune::Tx| {
                            if let Some(ref prompt) = copy_prompt_custom {
                                tx.copy(prompt.clone());
                                s.toast = Some("Copied Whisper initial prompt to clipboard.".into());
                            }
                        }),
                    ),
            )
            .child(
                text_input(&s.bible_prompt_input, p.font_mono_sm())
                    .key("gl-cb-prompt")
                    .label("Whisper prompt")
                    .placeholder(
                        "Comma-separated character names, locations & domain terms for Whisper...",
                        p.fg_muted,
                    )
                    .color(p.fg)
                    .w_full()
                    .h(p.sz(62.0))
                    .padding(10.0)
                    .radius(p.r_sm)
                    .fill(p.input_bg)
                    .border(1.0, p.border)
                    .focus_border(p.ring)
                    .on_edit(|s: &mut State| &mut s.bible_prompt_input),
            )
    } else {
        col()
            .w_full()
            .gap(14.0)
            .child(
                ui::card_padded(p, "gl-bible", 15.0)
                    .gap(10.0)
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .justify_between()
                            .child(
                                col()
                                    .gap(2.0)
                                    .child(
                                        text(format!("{} — AI Character Bible", s.series.display_name()))
                                            .font(p.font_h2())
                                            .color(p.fg),
                                    )
                                    .child(
                                        text("Injected into AI Proofread & Translate prompts for exact spellings & honorifics.")
                                            .font(p.font_small())
                                            .color(p.fg_muted),
                                    ),
                            )
                            .child(
                                row()
                                    .gap(6.0)
                                    .center_y()
                                    .child(
                                        ui::button_sm(p, "gl-dup-bible", "Duplicate to Edit", BtnVariant::Outline)
                                            .on_press(|s: &mut State| s.create_custom_bible(true)),
                                    )
                                    .child(ui::badge(
                                        p,
                                        s.settings.target_lang.short_label(),
                                        BadgeVariant::Success,
                                    )),
                            ),
                    )
                    .child(
                        el().w_full()
                            .padding(12.0)
                            .radius(p.r_sm)
                            .fill(p.input_bg)
                            .border(1.0, p.border)
                            .child(
                                text(bible_preview)
                                    .font(p.font_body())
                                    .color(p.fg_secondary)
                                    .w_full()
                                    .wrap(),
                            ),
                    ),
            )
            .child(
                ui::card_padded(p, "gl-preview", 15.0)
                    .gap(8.0)
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .gap(8.0)
                            .child(
                                col()
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .gap(2.0)
                                    .child(
                                        text("Whisper ASR Initial Prompt")
                                            .font(p.font_h2())
                                            .color(p.fg),
                                    )
                                    .child(
                                        text("Includes preset, custom glossary source terms, and Living Series Memory.")
                                            .font(p.font_small())
                                            .color(p.fg_muted),
                                    ),
                            )
                            .child(
                                ui::button_sm(
                                    p,
                                    "gl-copy-prompt",
                                    "Copy Prompt",
                                    if copy_prompt_builtin.is_some() {
                                        BtnVariant::Outline
                                    } else {
                                        BtnVariant::Disabled
                                    },
                                )
                                .help("Copy combined Whisper initial_prompt for Kaggle or external transcribers")
                                .on_press(move |s: &mut State, tx: &mut rune::Tx| {
                                    if let Some(ref prompt) = copy_prompt_builtin {
                                        tx.copy(prompt.clone());
                                        s.toast = Some("Copied Whisper initial prompt to clipboard.".into());
                                    }
                                }),
                            ),
                    )
                    .child(
                        el().w_full()
                            .padding(10.0)
                            .radius(p.r_sm)
                            .fill(p.input_bg)
                            .border(1.0, p.border)
                            .child(
                                text(prompt_preview)
                                    .font(p.font_mono_sm())
                                    .color(p.fg_secondary)
                                    .w_full()
                                    .wrap(),
                            ),
                    ),
            )
    };

    col()
        .key("page-glossaries")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(20.0)
        .gap(16.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .child(ui::page_header(
            p,
            "Series Bibles & Glossaries",
            "Character names, locations, titles, and domain terminology sent automatically to Whisper and the AI Translator.",
            Some(
                row()
                    .gap(6.0)
                    .child(
                        ui::button_sm(p, "gl-new-cb", "+ New Series", BtnVariant::Outline)
                            .on_press(|s: &mut State| s.create_custom_bible(false)),
                    )
                    .child(
                        ui::button_sm(p, "gl-imp-json", "Import JSON", BtnVariant::Outline)
                            .on_press(|s: &mut State| s.pick_import_bible()),
                    )
                    .child(
                        ui::button_sm(p, "gl-exp-json", "Export JSON", BtnVariant::Outline)
                            .on_press(|s: &mut State| s.pick_export_bible()),
                    )
                    .child(
                        ui::button_sm(p, "gl-open-tr", "AI Fix & Translate →", BtnVariant::AccentSoft)
                            .on_press(|s: &mut State| s.open_page(NavPage::Translator)),
                    ),
            ),
        ))
        .child(
            row()
                .w_full()
                .gap(16.0)
                .child(
                    ui::card_padded(p, "gl-left", 14.0)
                        .w(p.sz(295.0))
                        .gap(8.0)
                        .child(ui::card_header(
                            p,
                            "Historical Series",
                            "Built-in & custom series bibles",
                        ))
                        .child(ui::separator(p))
                        .child(series_list)
                        .child(if !s.custom_bibles.is_empty() {
                            col()
                                .w_full()
                                .gap(6.0)
                                .pt(6.0)
                                .child(ui::separator(p))
                                .child(ui::section_label(p, "MY CUSTOM BIBLES"))
                                .child(custom_series_list)
                        } else {
                            el()
                        }),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(14.0)
                        .child(living_series_memory_section(s, p))
                        .child(bible_card)
                        .child(
                            ui::card_padded(p, "gl-custom", 15.0)
                                .gap(8.0)
                                .child(
                                    row()
                                        .w_full()
                                        .center_y()
                                        .gap(8.0)
                                        .child(
                                            col()
                                                .gap(2.0)
                                                .child(text("Custom Terms & Episode Name Extractor").font(p.font_h2()).color(p.fg))
                                                .child(
                                                    text("One entry per line — use Source => Target (e.g. Aragorn => آراگورن or Bali Bey => بالی بے).")
                                                        .font(p.font_small())
                                                        .color(p.fg_muted),
                                                ),
                                        )
                                        .child(spacer())
                                        .child(
                                            ui::button_sm_icon(
                                                p,
                                                "gl-extract-names",
                                                crate::ui::icons::Icon::AiTranslate,
                                                "Auto-Extract Names",
                                                if s.segments.is_empty() {
                                                    BtnVariant::Disabled
                                                } else {
                                                    BtnVariant::AccentSoft
                                                },
                                            )
                                            .help("Scan the active episode transcript for new character & place names not yet in the bible")
                                            .on_press(|s: &mut State| s.extract_episode_candidate_names()),
                                        )
                                        .child(ui::badge(
                                            p,
                                            format!("{custom_count} terms"),
                                            BadgeVariant::Secondary,
                                        )),
                                )
                                .child(if !s.extracted_names.is_empty() {
                                    col()
                                        .w_full()
                                        .gap(5.0)
                                        .child(ui::section_label(p, "NEW NAMES DETECTED IN EPISODE (CLICK TO ADD)"))
                                        .child(cand_chips)
                                } else {
                                    el()
                                })
                                .child(
                                    text_input(&s.custom_glossary, p.font_body())
                                        .key("gl-custom-input")
                                        .label("Custom glossary terms")
                                        .placeholder("Captain Vance => Captain Vance\nValeria => Valeria\nPort Meridian => Port Meridian", p.fg_muted)
                                        .color(p.fg)
                                        .w_full()
                                        .h(p.sz(130.0))
                                        .padding(10.0)
                                        .radius(p.r_sm)
                                        .fill(p.input_bg)
                                        .border(1.0, p.border)
                                        .focus_border(p.ring)
                                        .on_edit(|s: &mut State| &mut s.custom_glossary),
                                ),
                        )
                        .child(el().h(8.0)),
                ),
        )
}
