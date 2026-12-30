use super::stepper;
use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::State;
use crate::ui::dropdown::{DropdownKind, select_trigger};
use rune::{El, col, row};

pub(super) fn tab_whisper_music(s: &State, p: &Palette, compact: bool) -> El {
    let pad = if compact { 10.0 } else { 14.0 };
    let series_dd = select_trigger(
        p,
        "set-dd-series",
        Some("SERIES GLOSSARY & BIBLE"),
        s.series.display_name(),
        None,
        DropdownKind::SeriesPreset,
        s.open_dropdown == Some(DropdownKind::SeriesPreset),
    );
    let src_dd = select_trigger(
        p,
        "set-dd-wh-src",
        Some("SOURCE AUDIO LANGUAGE"),
        s.settings.source_lang.label(),
        Some((s.settings.source_lang.short_code(), BadgeVariant::Secondary)),
        DropdownKind::SourceLanguage,
        s.open_dropdown == Some(DropdownKind::SourceLanguage),
    );
    let series_ui = if compact {
        col().w_full().gap(8.0).child(series_dd).child(src_dd)
    } else {
        row().w_full().gap(8.0).child(series_dd.grow(1.0)).child(src_dd.grow(1.0))
    };

    let active_wh_id =
        cinesub_core::downloads::DownloadableId::active_whisper_id(&s.settings.whisper_model_path);
    let active_wh_label = active_wh_id
        .map(|id| id.whisper_short_label().to_string())
        .unwrap_or_else(|| {
            std::path::Path::new(&s.settings.whisper_model_path)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("Custom GGML Model")
                .to_string()
        });
    let active_wh_ready = active_wh_id
        .map(|id| s.deps.whisper_health(id).installed)
        .unwrap_or_else(|| {
            std::path::Path::new(&s.settings.whisper_model_path).is_file()
                || s.project_root.join(&s.settings.whisper_model_path).is_file()
        });
    let model_dd = select_trigger(
        p,
        "set-dd-wh-model",
        Some("ACTIVE WHISPER MODEL (SPEED VS ACCURACY)"),
        &active_wh_label,
        Some((
            if active_wh_ready { "Ready ✓" } else { "Download" },
            if active_wh_ready { BadgeVariant::Success } else { BadgeVariant::Warning },
        )),
        DropdownKind::WhisperModel,
        s.open_dropdown == Some(DropdownKind::WhisperModel),
    );

    col()
        .w_full()
        .gap(10.0)
        .child(
            ui::card_padded(p, "card-whisper-dec", pad)
                .child(ui::card_header(p, "Whisper & Glossary", ""))
                .child(model_dd)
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
                ))
                .child(ui::setting_row(
                    p,
                    "row-strip-commas",
                    "Strip Trailing Commas on Cues",
                    "Automatically removes dangling trailing commas/semicolons (, ، ; ؛) at cue ends & after splits (Broadcast default: ON)",
                    ui::switch_pill(p, "sw-strip-commas", s.settings.strip_trailing_commas)
                        .on_press(|s: &mut State| {
                            s.settings.strip_trailing_commas = !s.settings.strip_trailing_commas;
                            cinesub_core::subtitle::set_strip_trailing_commas(
                                s.settings.strip_trailing_commas,
                            );
                            s.settings_dirty = true;
                        }),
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

