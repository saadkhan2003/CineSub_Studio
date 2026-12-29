use super::{short_series, stepper};
use crate::shadcn::{self as ui, BtnVariant, Palette};
use crate::state::State;
use cinesub_core::glossary::SeriesPreset;
use rune::{El, col, row};

pub(super) fn tab_whisper_music(s: &State, p: &Palette, compact: bool) -> El {
    let pad = if compact { 10.0 } else { 14.0 };
    let presets = [
        SeriesPreset::Mehmed,
        SeriesPreset::KurulusOsman,
        SeriesPreset::DirilisErtugrul,
        SeriesPreset::Selahaddin,
        SeriesPreset::Ottoman,
        SeriesPreset::None,
    ];
    let series_ui = if compact {
        let mut g = col().w_full().gap(4.0);
        for chunk in presets.chunks(2) {
            let mut r = row().w_full().gap(4.0);
            for &preset in chunk {
                let active = s.series == preset;
                r = r.child(
                    ui::button_sm(
                        p,
                        format!("def-series-{}", preset.cli_slug()),
                        short_series(preset),
                        if active {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Outline
                        },
                    )
                    .grow(1.0)
                    .on_press(move |s: &mut State| {
                        s.settings.default_series = preset;
                        s.series = preset;
                        s.settings_dirty = true;
                    }),
                );
            }
            g = g.child(r);
        }
        g
    } else {
        let mut r = row().w_full().gap(6.0);
        for &preset in &presets[..5] {
            let active = s.series == preset;
            r = r.child(
                ui::button_sm(
                    p,
                    format!("def-series-{}", preset.cli_slug()),
                    short_series(preset),
                    if active {
                        BtnVariant::AccentSoft
                    } else {
                        BtnVariant::Outline
                    },
                )
                .grow(1.0)
                .on_press(move |s: &mut State| {
                    s.settings.default_series = preset;
                    s.series = preset;
                    s.settings_dirty = true;
                }),
            );
        }
        r
    };

    col()
        .w_full()
        .gap(10.0)
        .child(
            ui::card_padded(p, "card-whisper-dec", pad)
                .child(ui::card_header(p, "Whisper & Glossary", ""))
                .child(series_ui)
                .child(ui::setting_row(
                    p,
                    "row-beam",
                    "Beam",
                    "",
                    row()
                        .gap(4.0)
                        .center_y()
                        .child(beam_chip(p, "B1", 1, s.settings.beam_size))
                        .child(beam_chip(p, "B3", 3, s.settings.beam_size))
                        .child(beam_chip(p, "B5", 5, s.settings.beam_size)),
                ))
                .child(ui::setting_row(
                    p,
                    "row-no-speech",
                    "No-Speech",
                    "",
                    stepper(
                        p,
                        "no-sp",
                        &format!("{:.2}", s.settings.no_speech_thold),
                        |s| {
                            s.settings.no_speech_thold =
                                ((s.settings.no_speech_thold * 100.0).round() - 5.0).max(30.0)
                                    / 100.0;
                            s.settings_dirty = true;
                        },
                        |s| {
                            s.settings.no_speech_thold =
                                ((s.settings.no_speech_thold * 100.0).round() + 5.0).min(95.0)
                                    / 100.0;
                            s.settings_dirty = true;
                        },
                    ),
                ))
                .child(ui::setting_row(
                    p,
                    "row-no-ctx",
                    "Isolate Context",
                    "",
                    ui::switch_pill(p, "sw-no-ctx", s.settings.no_context)
                        .on_press(|s: &mut State| {
                            s.settings.no_context = !s.settings.no_context;
                            s.settings_dirty = true;
                        }),
                ))
                .child(
                    row()
                        .w_full()
                        .py(4.0)
                        .gap(5.0)
                        .center_y()
                        .child(
                            ui::button_sm(
                                p,
                                "st-wl-reels",
                                "Reels 5/10",
                                if s.settings.max_words_per_line == 5
                                    && s.settings.max_words_per_cue == 10
                                {
                                    BtnVariant::Primary
                                } else {
                                    BtnVariant::Outline
                                },
                            )
                            .grow(1.0)
                            .on_press(|s: &mut State| {
                                s.apply_word_limit_preset(5, 10, 32, "Reels / Shorts");
                            }),
                        )
                        .child(
                            ui::button_sm(
                                p,
                                "st-wl-netflix",
                                "Netflix ★ 7/14",
                                if s.settings.max_words_per_line == 7
                                    && s.settings.max_words_per_cue == 14
                                {
                                    BtnVariant::Primary
                                } else {
                                    BtnVariant::Outline
                                },
                            )
                            .grow(1.0)
                            .on_press(|s: &mut State| {
                                s.apply_word_limit_preset(7, 14, 42, "Netflix / BBC Standard");
                            }),
                        )
                        .child(
                            ui::button_sm(
                                p,
                                "st-wl-drama",
                                "Drama 8/16",
                                if s.settings.max_words_per_line == 8
                                    && s.settings.max_words_per_cue == 16
                                {
                                    BtnVariant::Primary
                                } else {
                                    BtnVariant::Outline
                                },
                            )
                            .grow(1.0)
                            .on_press(|s: &mut State| {
                                s.apply_word_limit_preset(8, 16, 46, "Historical Drama");
                            }),
                        )
                        .child(
                            ui::button_sm(
                                p,
                                "st-wl-cinema",
                                "Cinema 10/20",
                                if s.settings.max_words_per_line == 10
                                    && s.settings.max_words_per_cue == 20
                                {
                                    BtnVariant::Primary
                                } else {
                                    BtnVariant::Outline
                                },
                            )
                            .grow(1.0)
                            .on_press(|s: &mut State| {
                                s.apply_word_limit_preset(10, 20, 54, "Cinema Wide");
                            }),
                        ),
                )
                .child(ui::setting_row(
                    p,
                    "row-wrap-chars",
                    "Max Chars / Line (CPL)",
                    "Industry standard: 42 chars/line (Netflix / BBC / EBU broadcast spec)",
                    stepper(
                        p,
                        "wrap-ch",
                        &format!("{}", s.settings.max_wrap_chars),
                        |s| {
                            let v = s.settings.max_wrap_chars.saturating_sub(2);
                            s.set_max_wrap_chars(v);
                        },
                        |s| {
                            let v = s.settings.max_wrap_chars + 2;
                            s.set_max_wrap_chars(v);
                        },
                    ),
                ))
                .child(ui::setting_row(
                    p,
                    "row-wrap-words",
                    "Max Words / Line",
                    "Balanced line wrap across preview & exports (Industry default: 7 w/line · range 3–20)",
                    stepper(
                        p,
                        "wrap-wd",
                        &format!("{} w", s.settings.max_words_per_line),
                        |s| {
                            let v = s.settings.max_words_per_line.saturating_sub(1);
                            s.set_max_words_per_line(v);
                        },
                        |s| {
                            let v = s.settings.max_words_per_line + 1;
                            s.set_max_words_per_line(v);
                        },
                    ),
                ))
                .child(ui::setting_row(
                    p,
                    "row-cue-words",
                    "Max Words / Sentence (Cue)",
                    "Auto-split long sentences during transcription & Split tool (Industry default: 14 w = 2 lines · 0 = Off)",
                    stepper(
                        p,
                        "cue-wd",
                        if s.settings.max_words_per_cue == 0 {
                            "Off".to_string()
                        } else {
                            format!("{} w", s.settings.max_words_per_cue)
                        }
                        .as_str(),
                        |s| {
                            let next = if s.settings.max_words_per_cue <= 4 {
                                0
                            } else {
                                s.settings.max_words_per_cue - 1
                            };
                            s.set_max_words_per_cue(next);
                        },
                        |s| {
                            let next = if s.settings.max_words_per_cue == 0 {
                                4
                            } else {
                                s.settings.max_words_per_cue + 1
                            };
                            s.set_max_words_per_cue(next);
                        },
                    ),
                )),
        )
        .child(
            ui::card_padded(p, "card-music-dsp", pad)
                .child(ui::card_header(p, "♪ Music DSP", ""))
                .child(ui::setting_row(
                    p,
                    "row-music-on",
                    "Auto ♪ Tagging",
                    "",
                    ui::switch_pill(
                        p,
                        "sw-music-on",
                        s.settings.music_config.enable_music_tagging,
                    )
                    .on_press(|s: &mut State| {
                        s.settings.music_config.enable_music_tagging =
                            !s.settings.music_config.enable_music_tagging;
                        s.settings_dirty = true;
                    }),
                ))
                .child(ui::setting_row(
                    p,
                    "row-music-harm",
                    "Harmonicity",
                    "",
                    stepper(
                        p,
                        "m-harm",
                        &format!("{:.2}", s.settings.music_config.harm_threshold),
                        |s| {
                            s.settings.music_config.harm_threshold =
                                ((s.settings.music_config.harm_threshold * 100.0).round() - 2.0)
                                    .max(72.0)
                                    / 100.0;
                            s.settings_dirty = true;
                        },
                        |s| {
                            s.settings.music_config.harm_threshold =
                                ((s.settings.music_config.harm_threshold * 100.0).round() + 2.0)
                                    .min(95.0)
                                    / 100.0;
                            s.settings_dirty = true;
                        },
                    ),
                ))
                .child(ui::setting_row(
                    p,
                    "row-music-steady",
                    "Min Pitch",
                    "",
                    stepper(
                        p,
                        "m-steady",
                        &format!("{:.0} ms", s.settings.music_config.min_steady_ms),
                        |s| {
                            s.settings.music_config.min_steady_ms =
                                (s.settings.music_config.min_steady_ms - 50.0).max(250.0);
                            s.settings_dirty = true;
                        },
                        |s| {
                            s.settings.music_config.min_steady_ms =
                                (s.settings.music_config.min_steady_ms + 50.0).min(1400.0);
                            s.settings_dirty = true;
                        },
                    ),
                )),
        )
}


fn beam_chip(p: &Palette, label: &str, size: i32, current: i32) -> El {
    let active = current == size;
    ui::button_sm(
        p,
        format!("set-beam-{size}"),
        label,
        if active {
            BtnVariant::Primary
        } else {
            BtnVariant::Outline
        },
    )
    .on_press(move |s: &mut State| {
        s.settings.beam_size = size;
        s.settings_dirty = true;
    })
}

