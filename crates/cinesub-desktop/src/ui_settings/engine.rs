use super::stepper;
use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::{State, shorten_gpu};
use rune::{El, col, row, text};

pub(super) fn tab_engine(s: &State, p: &Palette, compact: bool) -> El {
    let pad = if compact { 10.0 } else { 14.0 };
    let gpu_desc = match s.sys_info.gpus.first() {
        Some(g) => format!(
            "{} · {:.1}/{:.1} GB VRAM",
            shorten_gpu(&g.name),
            g.free_mb as f32 / 1024.0,
            g.total_mb as f32 / 1024.0
        ),
        None => "CPU AVX2".to_string(),
    };
    let max_threads = s.sys_info.cpu_threads.max(1) as i32;

    let is_smooth = s.settings.use_gpu && s.settings.gpu_yield_ms >= 100;
    let is_fast_gpu = s.settings.use_gpu && s.settings.gpu_yield_ms < 100;
    let is_cpu_only = !s.settings.use_gpu;

    let profiles = row()
        .w_full()
        .gap(5.0)
        .child(
            ui::button_sm(
                p,
                "prof-smooth",
                "Smooth",
                if is_smooth {
                    BtnVariant::Primary
                } else {
                    BtnVariant::Outline
                },
            )
            .grow(1.0)
            .on_press(|s: &mut State| {
                s.settings.use_gpu = true;
                s.settings.vocal_use_gpu = false;
                s.settings.threads = 3;
                s.settings.gpu_yield_ms = 180;
                s.settings_dirty = true;
                let _ = s.settings.save();
            }),
        )
        .child(
            ui::button_sm(
                p,
                "prof-fast",
                "Fast GPU",
                if is_fast_gpu {
                    BtnVariant::Primary
                } else {
                    BtnVariant::Outline
                },
            )
            .grow(1.0)
            .on_press(|s: &mut State| {
                s.settings.use_gpu = true;
                s.settings.vocal_use_gpu = false;
                s.settings.threads = 4;
                s.settings.gpu_yield_ms = 40;
                s.settings_dirty = true;
                let _ = s.settings.save();
            }),
        )
        .child(
            ui::button_sm(
                p,
                "prof-cpu",
                "CPU Only",
                if is_cpu_only {
                    BtnVariant::Primary
                } else {
                    BtnVariant::Outline
                },
            )
            .grow(1.0)
            .on_press(|s: &mut State| {
                s.settings.use_gpu = false;
                s.settings.vocal_use_gpu = false;
                s.settings.threads = 4;
                s.settings.gpu_yield_ms = 0;
                s.settings_dirty = true;
                let _ = s.settings.save();
            }),
        );

    col()
        .w_full()
        .gap(10.0)
        .child(ui::alert(
            p,
            "alert-hw",
            "GPU",
            gpu_desc,
            if s.sys_info.gpus.is_empty() {
                BadgeVariant::Warning
            } else {
                BadgeVariant::Success
            },
        ))
        .child(
            ui::card_padded(p, "card-engine-gpu", pad)
                .child(ui::card_header(p, "GPU / CPU Balance", ""))
                .child(profiles)
                .child(ui::setting_row(
                    p,
                    "row-use-gpu",
                    "Whisper on GPU",
                    "Vulkan FP16 · Kim_Vocal_2 runs on capped CPU so screen never freezes",
                    ui::switch_pill(p, "sw-set-gpu", s.settings.use_gpu)
                        .on_press(|s: &mut State| {
                            s.settings.use_gpu = !s.settings.use_gpu;
                            s.settings_dirty = true;
                        }),
                ))
                .child(ui::setting_row(
                    p,
                    "row-gpu-yield",
                    "GPU Display Yield",
                    "Pause between GPU chunks for Wayland desktop",
                    stepper(
                        p,
                        "gpu-yield",
                        &format!("{} ms", s.settings.gpu_yield_ms),
                        |s| {
                            s.settings.gpu_yield_ms = s.settings.gpu_yield_ms.saturating_sub(50);
                            s.settings_dirty = true;
                        },
                        |s| {
                            s.settings.gpu_yield_ms = (s.settings.gpu_yield_ms + 50).min(1000);
                            s.settings_dirty = true;
                        },
                    ),
                ))
                .child(ui::setting_row(
                    p,
                    "row-cpu-threads",
                    "CPU Thread Cap",
                    &format!("1–{max_threads} cores"),
                    stepper(
                        p,
                        "cpu-thr",
                        &format!("{}", s.settings.threads),
                        |s| {
                            s.settings.threads = (s.settings.threads - 1).max(1);
                            s.settings_dirty = true;
                        },
                        move |s| {
                            s.settings.threads = (s.settings.threads + 1).min(max_threads);
                            s.settings_dirty = true;
                        },
                    ),
                ))
                .child(ui::setting_row(
                    p,
                    "row-gpu-dev",
                    "GPU Device ID",
                    "",
                    stepper(
                        p,
                        "gpu-dev",
                        &format!("{}", s.settings.gpu_device),
                        |s| {
                            s.settings.gpu_device = (s.settings.gpu_device - 1).max(0);
                            s.settings_dirty = true;
                        },
                        |s| {
                            let max_id = (s.sys_info.gpus.len().saturating_sub(1)) as i32;
                            s.settings.gpu_device = (s.settings.gpu_device + 1).min(max_id);
                            s.settings_dirty = true;
                        },
                    ),
                ))
                .child(ui::setting_row(
                    p,
                    "row-dtw",
                    "DTW Alignment",
                    "",
                    ui::switch_pill(p, "sw-dtw", s.settings.enable_dtw).on_press(|s: &mut State| {
                        s.settings.enable_dtw = !s.settings.enable_dtw;
                        s.settings_dirty = true;
                    }),
                ))
                .child(ui::setting_row(
                    p,
                    "row-quiet-logs",
                    "Quiet Logs",
                    "",
                    ui::switch_pill(p, "sw-quiet", s.settings.quiet_logs)
                        .on_press(|s: &mut State| {
                            s.settings.quiet_logs = !s.settings.quiet_logs;
                            s.settings_dirty = true;
                        }),
                )),
        )
}

pub(super) fn tab_audio_vad(s: &State, p: &Palette, compact: bool) -> El {
    let pad = if compact { 10.0 } else { 14.0 };
    col()
        .w_full()
        .gap(10.0)
        .child(
            ui::card_padded(p, "card-vocal-sep", pad)
                .child(ui::card_header(
                    p,
                    "Vocal Isolation Mode",
                    "Choose how Kim_Vocal_2 handles background music & singing during transcription.",
                ))
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .children(cinesub_core::VocalIsolationMode::ALL.iter().map(|&mode| {
                            let active = s.settings.vocal_mode == mode;
                            ui::button_sm(
                                p,
                                format!("sw-vmode-{}", mode.short_label()),
                                mode.label(),
                                if active {
                                    BtnVariant::Primary
                                } else {
                                    BtnVariant::Outline
                                },
                            )
                            .grow(1.0)
                            .help(mode.description())
                            .on_press(move |s: &mut State| {
                                s.settings.vocal_mode = mode;
                                s.settings.separate_vocals =
                                    mode == cinesub_core::VocalIsolationMode::FullVocals;
                                s.settings_dirty = true;
                                let _ = s.settings.save();
                            })
                        })),
                )
                .child(
                    text(s.settings.vocal_mode.description())
                        .font(p.font_small())
                        .color(p.fg_muted)
                        .w_full()
                        .wrap(),
                )
                .child(ui::setting_row(
                    p,
                    "row-save-stems",
                    "Save WAV Stems",
                    "",
                    ui::switch_pill(p, "sw-save-stems", s.settings.save_stems)
                        .on_press(|s: &mut State| {
                            s.settings.save_stems = !s.settings.save_stems;
                            s.settings_dirty = true;
                        }),
                ))
                .child(ui::setting_row(
                    p,
                    "row-dialogue-filter",
                    "Dialogue Bandpass",
                    "",
                    ui::switch_pill(p, "sw-dlg-filter", s.settings.dialogue_filter)
                        .on_press(|s: &mut State| {
                            s.settings.dialogue_filter = !s.settings.dialogue_filter;
                            s.settings_dirty = true;
                        }),
                )),
        )
        .child(
            ui::card_padded(p, "card-vad", pad)
                .child(ui::card_header(p, "Silero VAD", ""))
                .child(ui::setting_row(
                    p,
                    "row-use-vad",
                    "VAD Chunking",
                    "",
                    ui::switch_pill(p, "sw-set-vad", s.settings.use_vad)
                        .on_press(|s: &mut State| {
                            s.settings.use_vad = !s.settings.use_vad;
                            s.settings_dirty = true;
                        }),
                ))
                .child(ui::setting_row(
                    p,
                    "row-vad-thold",
                    "Threshold",
                    "",
                    stepper(
                        p,
                        "vad-thold",
                        &format!("{:.2}", s.settings.vad_threshold),
                        |s| {
                            s.settings.vad_threshold =
                                ((s.settings.vad_threshold * 100.0).round() - 2.0).max(8.0) / 100.0;
                            s.settings_dirty = true;
                        },
                        |s| {
                            s.settings.vad_threshold =
                                ((s.settings.vad_threshold * 100.0).round() + 2.0).min(80.0) / 100.0;
                            s.settings_dirty = true;
                        },
                    ),
                ))
                .child(ui::setting_row(
                    p,
                    "row-vad-min-speech",
                    "Min Speech",
                    "",
                    stepper(
                        p,
                        "vad-sp",
                        &format!("{} ms", s.settings.vad_min_speech_ms),
                        |s| {
                            s.settings.vad_min_speech_ms =
                                (s.settings.vad_min_speech_ms - 20).max(60);
                            s.settings_dirty = true;
                        },
                        |s| {
                            s.settings.vad_min_speech_ms =
                                (s.settings.vad_min_speech_ms + 20).min(1000);
                            s.settings_dirty = true;
                        },
                    ),
                ))
                .child(ui::setting_row(
                    p,
                    "row-vad-min-sil",
                    "Min Silence",
                    "",
                    stepper(
                        p,
                        "vad-sil",
                        &format!("{} ms", s.settings.vad_min_silence_ms),
                        |s| {
                            s.settings.vad_min_silence_ms =
                                (s.settings.vad_min_silence_ms - 50).max(100);
                            s.settings_dirty = true;
                        },
                        |s| {
                            s.settings.vad_min_silence_ms =
                                (s.settings.vad_min_silence_ms + 50).min(1500);
                            s.settings_dirty = true;
                        },
                    ),
                ))
                .child(ui::setting_row(
                    p,
                    "row-vad-pad",
                    "Padding",
                    "",
                    stepper(
                        p,
                        "vad-pad",
                        &format!("{} ms", s.settings.vad_speech_pad_ms),
                        |s| {
                            s.settings.vad_speech_pad_ms =
                                (s.settings.vad_speech_pad_ms - 20).max(0);
                            s.settings_dirty = true;
                        },
                        |s| {
                            s.settings.vad_speech_pad_ms =
                                (s.settings.vad_speech_pad_ms + 20).min(500);
                            s.settings_dirty = true;
                        },
                    ),
                )),
        )
}

