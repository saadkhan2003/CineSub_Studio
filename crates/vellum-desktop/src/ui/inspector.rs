use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::{NavPage, State};
use rune::{El, ScrollSpec, col, el, row, text, text_input};
use vellum_core::subtitle::{BurnTrackMode, format_segment_text, format_ts};

pub(super) fn studio_right_dock(s: &State, p: &Palette) -> El {
    let hdr = row()
        .key("studio-dock-hdr")
        .w_full()
        .h(p.sz(36.0))
        .px(12.0)
        .center_y()
        .justify_between()
        .child(ui::section_label(p, "CUE INSPECTOR"))
        .child(
            text(if let Some(sel) = s.selected_index {
                format!("#{sel:02} / {}", s.segments.len())
            } else {
                format!("{} cues", s.segments.len())
            })
            .font(p.font_mono_sm())
            .color(p.fg_muted),
        );

    col()
        .key("studio-right-dock")
        .w(s.settings.right_panel_width)
        .h_full()
        .fill(p.sidebar)
        .child(hdr)
        .child(ui::separator(p))
        .child(
            col()
                .key("studio-dock-body")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .padding(12.0)
                .child(studio_cue_inspector(s, p)),
        )
}

fn studio_cue_inspector(s: &State, p: &Palette) -> El {
    let mut panel = col()
        .key("studio-inspector")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(10.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        });

    let Some(seg) = s.selected_segment().cloned() else {
        return panel.child(
            col()
                .w_full()
                .grow(1.0)
                .center()
                .padding(16.0)
                .gap(6.0)
                .child(
                    text("No cue selected")
                        .font(p.font_label())
                        .color(p.fg_secondary),
                )
                .child(
                    text("Click any subtitle row to edit its timecode, speaker, text, or translation.")
                        .font(p.font_small())
                        .color(p.fg_muted)
                        .w_full()
                        .wrap(),
                ),
        );
    };

    let dur_s = (seg.end_ms - seg.start_ms) as f64 / 1000.0;
    let cps = if dur_s > 0.05 {
        seg.review_text(
            s.settings.burn_track_mode == vellum_core::subtitle::BurnTrackMode::TranslatedOnly,
        )
        .chars()
        .count() as f64
            / dur_s
    } else {
        0.0
    };
    let idx = seg.index;

    let mut header = row()
        .w_full()
        .center_y()
        .justify_between()
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(text(format!("#{idx:02}")).font(p.font_h2()).color(p.fg))
                .child(
                    text(format!("{dur_s:.2}s · {cps:.0} cps"))
                        .font(p.font_mono_sm())
                        .color(if cps > 22.0 { p.warning } else { p.fg_muted }),
                ),
        )
        .child(
            row()
                .gap(4.0)
                .child(
                    ui::button_sm(p, "insp-prev", "↑", BtnVariant::Outline)
                        .on_press(|s: &mut State| s.select_adjacent(-1)),
                )
                .child(
                    ui::button_sm(p, "insp-next", "↓", BtnVariant::Outline)
                        .on_press(|s: &mut State| s.select_adjacent(1)),
                ),
        );

    if s.settings.show_confidence_badges && seg.no_speech_prob > 0.35 {
        header = header.child(ui::badge(
            p,
            format!("{:.0}%", seg.no_speech_prob * 100.0),
            BadgeVariant::Warning,
        ));
    }

    let ayah_review = ayah_review_card(s, p, &seg);
    let timing_sec = col()
        .w_full()
        .gap(5.0)
        .child(ui::inspector_header(p, "TIMECODE", None))
        .child(time_nudge_row(
            p,
            "Start",
            &format_ts(seg.start_ms, ','),
            true,
        ))
        .child(time_nudge_row(p, "End", &format_ts(seg.end_ms, ','), false));

    let type_row = row()
        .w_full()
        .gap(6.0)
        .child(
            ui::button_sm(
                p,
                "insp-type-voice",
                "Voice",
                if !seg.is_music {
                    BtnVariant::Primary
                } else {
                    BtnVariant::Outline
                },
            )
            .grow(1.0)
            .on_press(move |s: &mut State| {
                if let Some(x) = s.segments.iter_mut().find(|x| x.index == idx) {
                    x.is_music = false;
                    s.dirty = true;
                }
            }),
        )
        .child(
            ui::button_sm_kbd(
                p,
                "insp-type-music",
                "♪ Music",
                "T",
                if seg.is_music {
                    BtnVariant::AccentSoft
                } else {
                    BtnVariant::Outline
                },
            )
            .grow(1.0)
            .on_press(move |s: &mut State| {
                if let Some(x) = s.segments.iter_mut().find(|x| x.index == idx) {
                    x.is_music = true;
                    s.dirty = true;
                }
            }),
        );

    let inline_fmt_row = row()
        .w_full()
        .gap(3.0)
        .child(
            ui::button_sm(p, "insp-tag-i", "I", BtnVariant::Outline)
                .grow(1.0)
                .on_press(|s: &mut State| s.apply_inline_cue_tag("i")),
        )
        .child(
            ui::button_sm(p, "insp-tag-b", "B", BtnVariant::Outline)
                .grow(1.0)
                .on_press(|s: &mut State| s.apply_inline_cue_tag("b")),
        )
        .child(
            ui::button_sm(p, "insp-tag-u", "U", BtnVariant::Outline)
                .grow(1.0)
                .on_press(|s: &mut State| s.apply_inline_cue_tag("u")),
        )
        .child(
            ui::button_sm(p, "insp-tag-top", "Top", BtnVariant::Outline)
                .grow(1.0)
                .on_press(|s: &mut State| s.apply_inline_cue_tag("top")),
        )
        .child(
            ui::button_sm(p, "insp-tag-clr", "Clear", BtnVariant::Ghost)
                .on_press(|s: &mut State| s.apply_inline_cue_tag("clear")),
        );

    let tr_sec = col()
        .w_full()
        .gap(5.0)
        .child(ui::inspector_header(
            p,
            &format!("ORIGINAL ({})", s.source_lang_code()),
            Some(
                text(format!("{}", seg.text.chars().count()))
                    .font(p.font_mono_sm())
                    .color(p.fg_muted),
            ),
        ))
        .child(inline_fmt_row)
        .child(
            text_input(&s.cue_editor, p.font_cue())
                .key("insp-cue-edit")
                .label("Original subtitle text")
                .placeholder("Original subtitle...", p.fg_muted)
                .color(p.fg)
                .w_full()
                .h(p.sz(76.0))
                .padding(8.0)
                .radius(p.r_sm)
                .fill(p.input_bg)
                .border(1.0, p.border)
                .focus_border(p.ring)
                .on_edit(|s: &mut State| &mut s.cue_editor),
        );

    let tl_sec = col()
        .w_full()
        .gap(5.0)
        .child(ui::inspector_header(
            p,
            &s.settings.target_lang.short_label().to_uppercase(),
            Some(
                row()
                    .gap(4.0)
                    .center_y()
                    .child(
                        ui::button_sm(
                            p,
                            "insp-ai-fix-cue",
                            if s.cue_ai_running {
                                "Fixing..."
                            } else {
                                "AI Fix"
                            },
                            BtnVariant::Secondary,
                        )
                        .px(6.0)
                        .on_press(|s: &mut State| s.open_single_cue_ai_modal()),
                    )
                    .child(
                        ui::button_sm(p, "insp-ai-quick", "↻", BtnVariant::Outline)
                            .px(5.0)
                            .on_press(|s: &mut State| s.start_single_cue_ai_fix(None)),
                    )
                    .child(
                        ui::button_sm(p, "insp-go-tr", "All →", BtnVariant::Ghost)
                            .px(5.0)
                            .on_press(|s: &mut State| s.open_page(NavPage::Translator)),
                    ),
            ),
        ))
        .child(
            text_input(
                &s.translation_editor,
                p.translation_font_for(p.font_cue(), Some(&s.translation_editor.text)),
            )
            .key("insp-tl-edit")
            .label("Translated text")
            .placeholder("Translation...", p.fg_muted)
            .color(p.info)
            .w_full()
            .h(p.sz(72.0))
            .padding(8.0)
            .radius(p.r_sm)
            .fill(p.input_bg)
            .border(1.0, p.border)
            .focus_border(p.ring)
            .on_edit(|s: &mut State| &mut s.translation_editor),
        );

    let actions = col()
        .w_full()
        .gap(5.0)
        .child(
            row()
                .w_full()
                .gap(4.0)
                .child(
                    ui::button_sm_kbd(p, "insp-ins-b", "+ Before", "⇧N", BtnVariant::Outline)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.insert_cue(false)),
                )
                .child(
                    ui::button_sm_kbd(p, "insp-ins-a", "+ After", "N", BtnVariant::Outline)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.insert_cue(true)),
                )
                .child(
                    ui::button_sm_kbd(p, "insp-dup", "Dup", "D", BtnVariant::Outline)
                        .on_press(|s: &mut State| s.duplicate_selected_cue()),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(4.0)
                .child(
                    ui::button_sm_kbd(p, "insp-split", "Split", "S", BtnVariant::Outline)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.split_selected_cue_at_playhead()),
                )
                .child(
                    ui::button_sm_kbd(p, "insp-merge", "Merge", "G", BtnVariant::Outline)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.merge_selected_with_next()),
                )
                .child(
                    ui::button_sm_kbd(p, "insp-del", "Delete", "Del", BtnVariant::Destructive)
                        .on_press(|s: &mut State| s.delete_selected_cue()),
                ),
        );

    let cur_actor = seg.actor.as_deref().unwrap_or("").trim();
    let quick_speakers: [&'static str; 3] = if s.series.is_turkish_historical() {
        ["Sultan (M)", "Hatun (F)", "Bey (M)"]
    } else {
        ["Lead (M)", "Lead (F)", "Narrator"]
    };
    let speaker_chips = row()
        .w_full()
        .gap(3.0)
        .center_y()
        .child(
            ui::button_sm(
                p,
                "insp-sp-1",
                quick_speakers[0],
                if cur_actor == quick_speakers[0] {
                    BtnVariant::AccentSoft
                } else {
                    BtnVariant::Outline
                },
            )
            .px(5.0)
            .on_press(move |s: &mut State| s.set_selected_speaker_tag(quick_speakers[0])),
        )
        .child(
            ui::button_sm(
                p,
                "insp-sp-2",
                quick_speakers[1],
                if cur_actor == quick_speakers[1] {
                    BtnVariant::AccentSoft
                } else {
                    BtnVariant::Outline
                },
            )
            .px(5.0)
            .on_press(move |s: &mut State| s.set_selected_speaker_tag(quick_speakers[1])),
        )
        .child(
            ui::button_sm(
                p,
                "insp-sp-3",
                quick_speakers[2],
                if cur_actor == quick_speakers[2] {
                    BtnVariant::AccentSoft
                } else {
                    BtnVariant::Outline
                },
            )
            .px(5.0)
            .on_press(move |s: &mut State| s.set_selected_speaker_tag(quick_speakers[2])),
        )
        .child(
            ui::button_sm(
                p,
                "insp-sp-m",
                "(M)",
                if cur_actor.ends_with("(M)") {
                    BtnVariant::Primary
                } else {
                    BtnVariant::Ghost
                },
            )
            .px(5.0)
            .on_press(|s: &mut State| s.set_selected_speaker_gender('M')),
        )
        .child(
            ui::button_sm(
                p,
                "insp-sp-f",
                "(F)",
                if cur_actor.ends_with("(F)") {
                    BtnVariant::Primary
                } else {
                    BtnVariant::Ghost
                },
            )
            .px(5.0)
            .on_press(|s: &mut State| s.set_selected_speaker_gender('F')),
        );

    let actor_row = col()
        .w_full()
        .gap(4.0)
        .child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(text("Speaker").font(p.font_small()).color(p.fg_muted))
                .child(
                    text_input(&s.actor_editor, p.font_small())
                        .key("insp-actor-edit")
                        .label("Speaker / Gender")
                        .placeholder("e.g. Lead (M), Narrator, Dr. Chen...", p.fg_muted)
                        .color(p.fg)
                        .grow(1.0)
                        .h(p.sz(26.0))
                        .px(8.0)
                        .py(4.0)
                        .radius(p.r_sm)
                        .fill(p.input_bg)
                        .border(1.0, p.border)
                        .focus_border(p.ring)
                        .on_edit(|s: &mut State| &mut s.actor_editor),
                ),
        )
        .child(speaker_chips);

    panel = panel
        .child(header)
        .child(ayah_review)
        .child(ui::separator(p))
        .child(timing_sec)
        .child(type_row)
        .child(actor_row)
        .child(ui::separator(p))
        .child(tr_sec)
        .child(tl_sec)
        .child(actions);

    if s.settings.show_srt_preview {
        let srt_body = match s.settings.burn_track_mode {
            BurnTrackMode::TranslatedOnly => {
                if let Some(ref tr) = seg.translation {
                    if !tr.trim().is_empty() {
                        if seg.is_music {
                            format!("♪ {} ♪", tr.trim_matches(|c| c == '♪' || c == ' '))
                        } else {
                            tr.clone()
                        }
                    } else {
                        format_segment_text(&seg, s.settings.max_wrap_chars)
                    }
                } else {
                    format_segment_text(&seg, s.settings.max_wrap_chars)
                }
            }
            BurnTrackMode::Bilingual => {
                let orig = format_segment_text(&seg, s.settings.max_wrap_chars);
                if let Some(ref tr) = seg.translation {
                    if !tr.trim().is_empty() {
                        let tr_f = if seg.is_music {
                            format!("♪ {} ♪", tr.trim_matches(|c| c == '♪' || c == ' '))
                        } else {
                            tr.clone()
                        };
                        format!("{orig}\n{tr_f}")
                    } else {
                        orig
                    }
                } else {
                    orig
                }
            }
            _ => format_segment_text(&seg, s.settings.max_wrap_chars),
        };
        panel = panel.child(ui::separator(p)).child(
            col()
                .w_full()
                .gap(4.0)
                .child(ui::inspector_header(p, "SRT PREVIEW", None))
                .child(
                    text(format!(
                        "{}\n{} --> {}\n{}",
                        seg.index,
                        format_ts(seg.start_ms, ','),
                        format_ts(seg.end_ms, ','),
                        srt_body
                    ))
                    .font(p.font_mono_sm())
                    .color(p.fg_secondary)
                    .w_full()
                    .wrap(),
                ),
        );
    }

    panel
}

pub(super) fn time_nudge_row(p: &Palette, label: &str, ts: &str, is_start: bool) -> El {
    let k = if is_start { "st" } else { "en" };
    row()
        .w_full()
        .center_y()
        .justify_between()
        .gap(3.0)
        .child(text(label).font(p.font_small()).color(p.fg_muted))
        .child(text(ts).font(p.font_mono_sm()).color(p.fg))
        .child(
            row()
                .gap(2.0)
                .child(
                    ui::button_sm(p, format!("nudge-{k}-m5"), "−.5", BtnVariant::Ghost)
                        .px(5.0)
                        .on_press(move |s: &mut State| s.nudge_selected_time(is_start, -500)),
                )
                .child(
                    ui::button_sm(p, format!("nudge-{k}-m1"), "−.1", BtnVariant::Outline)
                        .px(6.0)
                        .on_press(move |s: &mut State| s.nudge_selected_time(is_start, -100)),
                )
                .child(
                    ui::button_sm(p, format!("nudge-{k}-p1"), "+.1", BtnVariant::Outline)
                        .px(6.0)
                        .on_press(move |s: &mut State| s.nudge_selected_time(is_start, 100)),
                )
                .child(
                    ui::button_sm(p, format!("nudge-{k}-p5"), "+.5", BtnVariant::Ghost)
                        .px(5.0)
                        .on_press(move |s: &mut State| s.nudge_selected_time(is_start, 500)),
                ),
        )
}

fn ayah_review_card(s: &State, p: &Palette, cue: &vellum_core::subtitle::TranscriptSegment) -> El {
    use vellum_core::subtitle::quran::{AyahMatch, inspect_ayah, strip_ayah_citation};

    let translation = cue.translation.as_deref().unwrap_or("");
    let Some(detected) = inspect_ayah(&cue.text, translation) else {
        return el();
    };
    let mut card = col().key("insp-ayah").w_full().gap(4.0).child(
        text(detected.label())
            .font(p.font_small())
            .color(p.warning)
            .wrap(),
    );
    if let Some(reference) = detected.reference() {
        let body = cue.review_text(
            s.settings.burn_track_mode != vellum_core::subtitle::BurnTrackMode::OriginalOnly,
        );
        let has_citation = strip_ayah_citation(body) != body;
        let source = if matches!(detected, AyahMatch::ArabicText(_)) {
            "Tanzil"
        } else {
            "Check verse"
        };
        let mut actions = row().w_full().gap(4.0).child(
            ui::button_sm(p, "insp-ayah-source", source, BtnVariant::Outline)
                .help("Open the reference text in your browser")
                .on_press(move |_: &mut State| {
                    let url = if matches!(detected, AyahMatch::ArabicText(_)) {
                        reference.tanzil_url()
                    } else {
                        reference.translation_url()
                    };
                    vellum_core::platform::open_path(std::path::Path::new(&url));
                }),
        );
        if !has_citation {
            actions = actions.child(
                ui::button_sm(
                    p,
                    "insp-ayah-add",
                    "Add citation",
                    if s.is_running() {
                        BtnVariant::Disabled
                    } else {
                        BtnVariant::Secondary
                    },
                )
                .help("After checking the wording, add this reference to the subtitle")
                .on_press(|s: &mut State| s.add_selected_ayah_reference()),
            );
        }
        card = card.child(actions);
    }
    card
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Runtime};

    fn inspector(s: &State, _: &mut Cx<State>) -> El {
        studio_cue_inspector(s, &Palette::from_settings(&s.settings))
    }

    #[test]
    fn possible_ayah_citation_is_added_only_by_the_editor_action() {
        let mut state = State::new();
        crate::scene_studio(&mut state);
        state.settings.burn_track_mode = BurnTrackMode::TranslatedOnly;
        let translation =
            "اور انہوں نے تدبیر کی اور اللہ نے بھی تدبیر کی اور اللہ سب سے بہتر تدبیر کرنے والا ہے۔";
        state.segments[0].text.clear();
        state.segments[0].translation = Some(translation.into());
        state.select_cue_no_seek(1);
        let audit = state.consistency_audit();
        assert_eq!(audit.ayah_matches.len(), 1);
        assert_eq!(
            audit.ayah_matches[0].1.reference().unwrap().to_string(),
            "3:54"
        );
        assert!(audit.issues.iter().any(|i| i.kind == vellum_core::edit::AuditIssueKind::AyahReview && !i.auto_fixable));

        let mut runtime = Runtime::new(state, inspector, (420.0, 900.0), Env::new(true, 1.0));
        runtime.frame(0.0);
        assert_eq!(
            runtime.state.segments[0].translation.as_deref(),
            Some(translation)
        );
        assert!(runtime.find("insp-ayah-source").is_some());
        runtime.click("insp-ayah-add");
        runtime.frame(0.016);
        let updated = runtime.state.segments[0].translation.as_deref().unwrap();
        assert!(updated.ends_with(" [Qur’an 3:54]"));
        assert!(runtime.state.segments[0].text.is_empty());
        assert!(runtime.find("insp-ayah-add").is_none());
        runtime.state.undo();
        assert_eq!(
            runtime.state.segments[0].translation.as_deref(),
            Some(translation)
        );
    }
}
