use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::State;
use rune::{El, col, el, row, spacer, text, text_input};
use vellum_core::series_memory::EntityKind;

/// Commercial Living Series Memory & 2-Stage AI Unknown Entity Scout UI Panel.
/// Solves new characters, places, forts, and Whisper ASR misspellings in brand-new episodes
/// permanently across Whisper `initial_prompt`, LLM Series Bible, and Episode Consistency Auditor.
pub(super) fn living_series_memory_section(s: &State, p: &Palette) -> El {
    let mem = &s.series_memory;
    let learned_n = mem.entities.len();
    let cand_n = s.scouted_candidates.len();
    let resolved_n = s.scouted_entities.len();
    let can_scout = !s.is_running() && !s.scout_running;

    // 1. Episode Cast / Synopsis Importer + 2-Stage AI Entity Scout Card
    let mut scout_card = ui::card_padded(p, "gl-entity-scout", 15.0)
        .w_full()
        .gap(10.0)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .child(
                            row()
                                .gap(6.0)
                                .center_y()
                                .child(
                                    text("New Episode Name & Place Scout (AI + Fuzzy ASR)")
                                        .font(p.font_h2())
                                        .color(p.fg),
                                )
                                .child(ui::badge(
                                    p,
                                    format!("{learned_n} learned"),
                                    if learned_n > 0 {
                                        BadgeVariant::Success
                                    } else {
                                        BadgeVariant::Secondary
                                    },
                                )),
                        )
                        .child(
                            text("Discovers unknown characters, locations, organizations & Whisper misspellings in any language — learns exact canonical spellings permanently for Whisper & LLM.")
                                .font(p.font_small())
                                .color(p.fg_muted)
                                .w_full()
                                .wrap(),
                        ),
                )
                .child(
                    row()
                        .gap(5.0)
                        .center_y()
                        .child(
                            ui::button_sm(
                                p,
                                "gl-scout-web-toggle",
                                if s.scout_web_grounding {
                                    "Web Grounding ON"
                                } else {
                                    "Web Grounding OFF"
                                },
                                if s.scout_web_grounding {
                                    BtnVariant::AccentSoft
                                } else {
                                    BtnVariant::Outline
                                },
                            )
                            .help("Verify unknown names & places against live TR/EN Wikipedia & Web snippets before AI resolution (zero API key)")
                            .on_press(|s: &mut State| {
                                s.scout_web_grounding = !s.scout_web_grounding;
                            }),
                        )
                        .child(
                            ui::button_sm(p, "gl-scout-local", "Scan Episode", BtnVariant::Outline)
                                .help("Zero-token local scan + Levenshtein fuzzy Whisper ASR typo check")
                                .on_press(|s: &mut State| {
                                    let _ = s.run_local_entity_scout();
                                }),
                        )
                        .child(if s.scout_running {
                            ui::button_sm(p, "gl-scout-cancel", "Cancel Scout", BtnVariant::Destructive)
                                .on_press(|s: &mut State| s.cancel_ai_job())
                        } else {
                            ui::button_sm_icon(
                                p,
                                "gl-scout-ai",
                                crate::ui::icons::Icon::AiTranslate,
                                "AI Scout New Names",
                                if can_scout {
                                    BtnVariant::Primary
                                } else {
                                    BtnVariant::Disabled
                                },
                            )
                            .help("1-shot low-token AI pass (~300 tok) with optional live Web Grounding to resolve unknown names, places & ASR typos into exact canonical spellings")
                            .on_press(|s: &mut State| s.start_ai_entity_scout())
                        }),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(
                    text_input(&s.cast_query_input, p.font_small())
                        .key("gl-cast-query-in")
                        .label("Movie or series title for official cast lookup")
                        .placeholder(
                            format!(
                                "Type any series or Hollywood movie title (default: {})...",
                                s.series.display_name()
                            ),
                            p.fg_muted,
                        )
                        .color(p.fg)
                        .grow(1.0)
                        .min_w(0.0)
                        .h(p.sz(30.0))
                        .px(8.0)
                        .radius(p.r_sm)
                        .fill(p.input_bg)
                        .border(1.0, p.border)
                        .focus_border(p.ring)
                        .on_edit(|s: &mut State| &mut s.cast_query_input),
                )
                .child(if s.cast_fetch_running {
                    ui::button_sm(p, "gl-fetch-cancel", "Cancel Fetch", BtnVariant::Destructive)
                        .help("Cancel official cast lookup immediately")
                        .on_press(|s: &mut State| s.cancel_online_cast_fetch())
                } else {
                    ui::button_sm_icon(
                        p,
                        "gl-fetch-cast",
                        crate::ui::icons::Icon::Search,
                        "Fetch Official Cast",
                        BtnVariant::Outline,
                    )
                    .help("Free zero-API-key lookup from TVmaze + English & Source-Language Wikipedia — runs in parallel (~1s, 5s max)")
                    .on_press(|s: &mut State| s.start_online_cast_fetch())
                })
                .child(
                    ui::button_sm_icon(
                        p,
                        "gl-read-desc",
                        crate::ui::icons::Icon::Subtitles,
                        "Video Desc",
                        BtnVariant::Outline,
                    )
                        .help("Load .description sidecar or embedded MP4/MKV metadata synopsis from the active video")
                        .on_press(|s: &mut State| s.load_video_description_hint()),
                ),
        )
        .child(
            text_input(&s.synopsis_input, p.font_small())
                .key("gl-synopsis-in")
                .label("Optional episode synopsis or cast")
                .placeholder(
                    "Optional: Paste episode synopsis, IMDb/TMDB summary, or cast list here (e.g. 'Detective Mara Vance returns to Port Meridian...')",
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
                .on_edit(|s: &mut State| &mut s.synopsis_input),
        );

    // Stage 1 local scan preview chips (before AI resolution)
    if cand_n > 0 && resolved_n == 0 {
        let mut chip_row = row().w_full().wrap().gap(5.0);
        for (ci, cand) in s.scouted_candidates.iter().take(16).enumerate() {
            let label = if let Some(ref known) = cand.fuzzy_match_known {
                format!("{} → {}? (×{})", cand.raw_term, known, cand.occurrences)
            } else {
                format!(
                    "{} · {} (×{})",
                    cand.raw_term,
                    cand.likely_kind.label(),
                    cand.occurrences
                )
            };
            let var = if cand.fuzzy_match_known.is_some() {
                BadgeVariant::Warning
            } else if cand.likely_kind == EntityKind::Place {
                BadgeVariant::Info
            } else {
                BadgeVariant::Accent
            };
            chip_row = chip_row.child(
                el().key(format!("gl-sc-cand-{ci}"))
                    .child(ui::badge(p, label, var)),
            );
        }
        scout_card = scout_card
            .child(ui::section_label(
                p,
                &format!("DETECTED UNKNOWN NAMES & POSSIBLE ASR TYPOS ({cand_n}) — CLICK 'AI SCOUT NEW NAMES' TO RESOLVE SPELLINGS"),
            ))
            .child(chip_row);
    }

    // Stage 2 AI-resolved review table with 1-click Approve All & Fix Episode
    if resolved_n > 0 {
        let mut rev_rows = col().w_full().gap(5.0);
        for (ei, ent) in s.scouted_entities.iter().enumerate() {
            let kind_var = match ent.kind {
                EntityKind::Person => BadgeVariant::Accent,
                EntityKind::Place => BadgeVariant::Info,
                EntityKind::AsrTypo => BadgeVariant::Warning,
                EntityKind::Title | EntityKind::Term => BadgeVariant::Secondary,
            };
            let alias_lbl = if ent.aliases_tr.is_empty() {
                String::new()
            } else {
                format!(" (ASR: {})", ent.aliases_tr.join(", "))
            };
            rev_rows = rev_rows.child(
                row()
                    .key(format!("gl-sc-res-{ei}"))
                    .w_full()
                    .px(10.0)
                    .py(7.0)
                    .gap(8.0)
                    .center_y()
                    .radius(p.r_sm)
                    .fill(p.input_bg)
                    .border(1.0, p.border)
                    .child(ui::badge(p, ent.kind.label(), kind_var))
                    .child(
                        col()
                            .grow(1.1)
                            .min_w(0.0)
                            .gap(1.0)
                            .child(
                                text(format!("{}{alias_lbl}", ent.canonical_tr))
                                    .font(p.font_label())
                                    .color(p.fg),
                            )
                            .child(
                                text(if ent.note.is_empty() {
                                    ent.english.clone()
                                } else {
                                    format!("{} · {}", ent.english, ent.note)
                                })
                                .font(p.font_micro())
                                .color(p.fg_muted),
                            ),
                    )
                    .child(el().grow(0.9).min_w(0.0).child({
                        let target_sp = ent.target_spelling(s.settings.target_lang.code());
                        text(if target_sp.is_empty() {
                            "—"
                        } else {
                            target_sp
                        })
                        .font(p.translation_font_for(p.font_body(), Some(target_sp)))
                        .color(p.info)
                    }))
                    .child(if ent.needs_review {
                        ui::badge(p, "Verify?", BadgeVariant::Warning)
                    } else if !ent.source_note.is_empty() {
                        ui::badge(p, &ent.source_note, BadgeVariant::Success)
                    } else {
                        el()
                    })
                    .child(if !ent.gender.is_empty() {
                        ui::badge(p, &ent.gender, BadgeVariant::Secondary)
                    } else {
                        el()
                    })
                    .child(
                        ui::button_sm(
                            p,
                            format!("gl-sc-ok-{ei}"),
                            "✓ Learn",
                            BtnVariant::AccentSoft,
                        )
                        .on_press(move |s: &mut State| s.approve_scouted_entity(ei, true)),
                    )
                    .child(
                        ui::button_sm(p, format!("gl-sc-no-{ei}"), "×", BtnVariant::Ghost)
                            .px(5.0)
                            .on_press(move |s: &mut State| s.dismiss_scouted_entity(ei)),
                    ),
            );
        }

        scout_card = scout_card
            .child(ui::separator(p))
            .child(
                row()
                    .w_full()
                    .center_y()
                    .gap(8.0)
                    .child(ui::section_label(
                        p,
                        &format!("AI-RESOLVED NEW ENTITIES ({resolved_n}) — APPROVE TO TEACH WHISPER & LLM"),
                    ))
                    .child(spacer())
                    .child(
                        ui::button_sm(
                            p,
                            "gl-sc-approve-all",
                            format!("✓ Approve All ({resolved_n}) & Fix Episode"),
                            BtnVariant::Primary,
                        )
                        .on_press(|s: &mut State| s.approve_all_scouted_entities(true)),
                    ),
            )
            .child(rev_rows);
    }

    // 2. Permanently Learned Living Series Memory Card
    let mut mem_card = ui::card_padded(p, "gl-living-memory", 15.0)
        .w_full()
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
                            text("Living Series Memory (Auto-Loaded for Future Episodes)")
                                .font(p.font_h2())
                                .color(p.fg),
                        )
                        .child(
                            text("Automatically injected into Whisper ASR prompt, AI Translation Bible, and Episode Consistency Auditor.")
                                .font(p.font_small())
                                .color(p.fg_muted),
                        ),
                )
                .child(
                    ui::button_sm(
                        p,
                        "gl-mem-fix-asr",
                        "Fix ASR Typos Now",
                        if learned_n > 0 && !s.segments.is_empty() {
                            BtnVariant::Outline
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .help("Apply all learned Whisper ASR alias fixes across the current episode")
                    .on_press(|s: &mut State| s.apply_learned_asr_fixes_now()),
                ),
        );

    if mem.entities.is_empty() {
        mem_card = mem_card.child(
            text("No new episode entities learned yet — run 'AI Scout New Names' on any new episode to build persistent memory for this series.")
                .font(p.font_small())
                .color(p.fg_muted),
        );
    } else {
        let mut list = col().w_full().gap(4.0);
        for (mi, ent) in mem.entities.iter().take(40).enumerate() {
            let rm_key = ent.canonical_tr.clone();
            let verify_key = ent.canonical_tr.clone();
            let alias_txt = if ent.aliases_tr.is_empty() {
                String::new()
            } else {
                format!(" · aliases: {}", ent.aliases_tr.join(", "))
            };
            list = list.child(
                row()
                    .key(format!("gl-mem-row-{mi}"))
                    .w_full()
                    .px(10.0)
                    .py(6.0)
                    .gap(8.0)
                    .center_y()
                    .radius(p.r_sm)
                    .fill(p.input_bg)
                    .border(1.0, p.border)
                    .child(ui::badge(p, ent.kind.label(), BadgeVariant::Secondary))
                    .child(
                        text(format!("{}{alias_txt}", ent.canonical_tr))
                            .font(p.font_label())
                            .color(p.fg)
                            .grow(1.0)
                            .min_w(0.0),
                    )
                    .child(
                        text(ent.target_spelling(s.settings.target_lang.code()))
                            .font(p.translation_font_for(
                                p.font_body(),
                                Some(ent.target_spelling(s.settings.target_lang.code())),
                            ))
                            .color(p.info)
                            .grow(0.9)
                            .min_w(0.0),
                    )
                    .child(if ent.needs_review {
                        ui::button_sm(p, format!("gl-mem-ver-{mi}"), "Verify? ✓", BtnVariant::Outline)
                            .help("Unverified low-occurrence name — click once you confirm its spelling to lock it")
                            .on_press(move |s: &mut State| s.verify_learned_entity(&verify_key))
                    } else if !ent.source_note.is_empty() {
                        ui::badge(p, &ent.source_note, BadgeVariant::Success)
                    } else {
                        el()
                    })
                    .child(
                        ui::button_sm(p, format!("gl-mem-rm-{mi}"), "×", BtnVariant::Ghost)
                            .px(5.0)
                            .on_press(move |s: &mut State| s.remove_learned_entity(&rm_key)),
                    ),
            );
        }
        mem_card = mem_card.child(list);
    }

    col().w_full().gap(14.0).child(scout_card).child(mem_card)
}
