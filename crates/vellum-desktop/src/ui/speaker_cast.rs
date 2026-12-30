use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::State;
use rune::{Cursor, El, col, el, row, spacer, text, text_input};
use vellum_core::speaker::summarize_speakers;

/// Modular Speaker Diarization & Named Character Cast Mapper card.
/// Clusters voices using acoustic embeddings, maps `Speaker 1 (M)` -> `Sultan Mehmed (M)`,
/// and enables optional per-speaker color-coding in Studio & `.ASS` burn-in!
pub(super) fn speaker_cast_card(s: &State, p: &Palette) -> El {
    let clusters = summarize_speakers(&s.segments);
    let can_diarize =
        !s.segments.is_empty() && !s.input_path.text.trim().is_empty() && !s.is_running();
    let cast_chips = s.suggested_cast_names();

    let mut card = ui::card_padded(p, "tr-speaker-diarize-card", 14.0)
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
                                    text("Speaker Diarization & Named Characters")
                                        .font(p.font_h2())
                                        .color(p.fg),
                                )
                                .child(ui::badge(
                                    p,
                                    format!("{} speaker{}", clusters.len(), if clusters.len() == 1 { "" } else { "s" }),
                                    if clusters.is_empty() {
                                        BadgeVariant::Secondary
                                    } else {
                                        BadgeVariant::Accent
                                    },
                                )),
                        )
                        .child(
                            text("Clusters acoustic voice embeddings into named characters (e.g. Detective Vance, Dr. Chen) with optional color-coded subtitles.")
                                .font(p.font_small())
                                .color(p.fg_muted),
                        ),
                )
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(
                            ui::switch_pill(p, "spk-color-pill", s.settings.ass_style.color_code_speakers)
                                .help("Color-code each speaker with a distinct broadcast color in Studio & .ASS burn-in")
                                .on_press(|s: &mut State| s.toggle_color_code_speakers()),
                        )
                        .child(
                            text("Color-Code .ASS")
                                .font(p.font_small())
                                .color(p.fg_secondary),
                        ),
                )
                .child(
                    ui::button_sm(
                        p,
                        "spk-run-diarize",
                        "🎙 Diarize Voices",
                        if can_diarize { BtnVariant::Primary } else { BtnVariant::Disabled },
                    )
                    .help("Extract vocal formant embeddings across all dialogue cues and cluster distinct speakers")
                    .on_press(|s: &mut State| s.start_speaker_diarization()),
                ),
        );

    if clusters.is_empty() {
        return card.child(
            text("Click '🎙 Diarize Voices' to cluster voices by timbre + pitch, then assign real character names across the whole episode in 1 click.")
                .font(p.font_small())
                .color(p.fg_muted)
                .w_full()
                .wrap(),
        );
    }

    let empty_edit = rune::TextEdit::default();
    let mut rows = col().w_full().gap(6.0);
    for (ci, cl) in clusters.iter().take(10).enumerate() {
        let (r, g, b) = cl.rgb;
        let old_label = cl.label.clone();
        let old_for_edit = old_label.clone();
        let old_for_apply = old_label.clone();
        let first_cue = cl.cue_indices.first().copied();
        let edit_ref = s
            .speaker_rename_inputs
            .get(&old_label)
            .unwrap_or(&empty_edit);

        let mut spk_row = row()
            .key(format!("spk-cl-{ci}"))
            .w_full()
            .px(10.0)
            .py(6.0)
            .gap(8.0)
            .center_y()
            .radius(p.r_sm)
            .fill(p.bg)
            .border(1.0, p.border)
            .child(el().size(10.0, 10.0).radius(5.0).fill(ui::rgb(r, g, b)))
            .child(
                el().w(p.sz(160.0))
                    .clip_x()
                    .cursor(Cursor::Pointer)
                    .help("Click to jump to first cue spoken by this speaker")
                    .on_press(move |s: &mut State| {
                        if let Some(idx) = first_cue {
                            s.select_cue(idx);
                        }
                    })
                    .child(text(&cl.label).font(p.font_label()).color(ui::rgb(r, g, b))),
            )
            .child(ui::badge(
                p,
                format!(
                    "{} cue{}",
                    cl.cue_indices.len(),
                    if cl.cue_indices.len() == 1 { "" } else { "s" }
                ),
                BadgeVariant::Secondary,
            ))
            .child(
                text_input(edit_ref, p.font_small())
                    .key(format!("spk-in-{ci}"))
                    .label(format!("Character name for {}", cl.label))
                    .placeholder("Assign character name (e.g. Elena Vance)...", p.fg_muted)
                    .color(p.fg)
                    .grow(1.0)
                    .h(p.sz(26.0))
                    .px(8.0)
                    .py(4.0)
                    .radius(p.r_sm)
                    .fill(p.input_bg)
                    .border(1.0, p.border)
                    .focus_border(p.ring)
                    .on_edit(move |s: &mut State| {
                        s.speaker_rename_inputs
                            .entry(old_for_edit.clone())
                            .or_default()
                    }),
            )
            .child(
                ui::button_sm(p, format!("spk-ap-{ci}"), "Assign", BtnVariant::AccentSoft)
                    .on_press(move |s: &mut State| s.apply_speaker_rename_input(&old_for_apply)),
            );

        // Quick 1-click cast chips for the first 3 unnamed ("Speaker N") clusters
        if cl.label.starts_with("Speaker ") && !cast_chips.is_empty() && ci < 3 {
            let mut chip_row = row().w_full().gap(4.0).pl(18.0).wrap();
            chip_row = chip_row.child(text("Quick assign:").font(p.font_micro()).color(p.fg_muted));
            for (ni, name) in cast_chips.iter().take(6).enumerate() {
                let old_c = old_label.clone();
                let nm_c = name.clone();
                chip_row = chip_row.child(
                    ui::button_sm(
                        p,
                        format!("spk-chip-{ci}-{ni}"),
                        name.clone(),
                        BtnVariant::Ghost,
                    )
                    .px(6.0)
                    .on_press(move |s: &mut State| s.rename_speaker_with_name(&old_c, &nm_c)),
                );
            }
            rows = rows.child(col().w_full().gap(4.0).child(spk_row).child(chip_row));
        } else {
            spk_row = spk_row.child(spacer().w(0.0));
            rows = rows.child(spk_row);
        }
    }

    card = card.child(rows);
    card
}
