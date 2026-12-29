use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::State;
use cinesub_core::subtitle::OutputFormat;
use rune::{El, col, row, spacer, text, text_input};

pub(super) fn tab_paths(s: &State, p: &Palette, compact: bool) -> El {
    let pad = if compact { 10.0 } else { 14.0 };
    let fmt_ui = if compact {
        let mut g = col().w_full().gap(4.0);
        for chunk in OutputFormat::ALL.chunks(2) {
            let mut r = row().w_full().gap(4.0);
            for &fmt in chunk {
                let active = s.settings.output_format == fmt;
                r = r.child(
                    ui::button_sm(
                        p,
                        format!("fmt-{}", fmt.label()),
                        fmt.label(),
                        if active {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Outline
                        },
                    )
                    .grow(1.0)
                    .on_press(move |s: &mut State| {
                        s.settings.output_format = fmt;
                        s.settings_dirty = true;
                    }),
                );
            }
            g = g.child(r);
        }
        g
    } else {
        let mut r = row().w_full().gap(6.0);
        for &fmt in OutputFormat::ALL {
            let active = s.settings.output_format == fmt;
            r = r.child(
                ui::button_sm(
                    p,
                    format!("fmt-{}", fmt.label()),
                    fmt.label(),
                    if active {
                        BtnVariant::AccentSoft
                    } else {
                        BtnVariant::Outline
                    },
                )
                .grow(1.0)
                .on_press(move |s: &mut State| {
                    s.settings.output_format = fmt;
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
            ui::card_padded(p, "card-output-fmt", pad)
                .child(ui::card_header(p, "Output Format", ""))
                .child(fmt_ui),
        )
        .child(
            ui::card_padded(p, "card-model-paths", pad)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .justify_between()
                        .child(text("Models").font(p.font_h2()).color(p.fg))
                        .child(
                            ui::button_sm(p, "btn-rescan-models", "Re-scan", BtnVariant::Outline)
                                .on_press(|s: &mut State| {
                                    s.refresh_sys_info();
                                    s.toast = Some(format!(
                                        "{}/3 models ready",
                                        s.ready_model_count()
                                    ));
                                }),
                        ),
                )
                .child(model_path_row(
                    p,
                    "path-whisper",
                    "Whisper (.bin)",
                    &s.whisper_model_input,
                    s.sys_info.whisper_model_ready,
                    |s| &mut s.whisper_model_input,
                ))
                .child(model_path_row(
                    p,
                    "path-vad",
                    "Silero VAD (.bin)",
                    &s.vad_model_input,
                    s.sys_info.vad_model_ready,
                    |s| &mut s.vad_model_input,
                ))
                .child(model_path_row(
                    p,
                    "path-vocal",
                    "Kim_Vocal_2 (.onnx)",
                    &s.vocal_model_input,
                    s.sys_info.vocal_model_ready,
                    |s| &mut s.vocal_model_input,
                ))
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(6.0)
                        .child(spacer())
                        .child(
                            ui::button_sm(p, "btn-open-root", "Open Folder", BtnVariant::Outline)
                                .on_press(|s: &mut State| s.open_output_folder()),
                        ),
                ),
        )
        .child({
            let mut sc_list = col().w_full().gap(5.0);
            for &(act_id, label, default_key) in crate::shortcuts::REBINDABLE_ACTIONS {
                let is_cap = s.shortcut_capturing_action.as_deref() == Some(act_id);
                let bound = s
                    .settings
                    .custom_shortcuts
                    .get(act_id)
                    .map(String::as_str)
                    .unwrap_or(default_key);
                let is_custom = s.settings.custom_shortcuts.contains_key(act_id);
                let act_owned = act_id.to_string();
                sc_list = sc_list.child(
                    row()
                        .key(format!("sc-row-{act_id}"))
                        .w_full()
                        .center_y()
                        .gap(8.0)
                        .child(text(label).font(p.font_small()).color(p.fg))
                        .child(spacer())
                        .child(ui::badge(
                            p,
                            if is_cap { "Press any key..." } else { bound },
                            if is_cap {
                                BadgeVariant::Warning
                            } else if is_custom {
                                BadgeVariant::Accent
                            } else {
                                BadgeVariant::Secondary
                            },
                        ))
                        .child(
                            ui::button_sm(
                                p,
                                format!("sc-rebind-{act_id}"),
                                if is_cap { "Cancel" } else { "Rebind" },
                                if is_cap {
                                    BtnVariant::Destructive
                                } else {
                                    BtnVariant::Outline
                                },
                            )
                            .on_press(move |s: &mut State| {
                                if s.shortcut_capturing_action.as_deref() == Some(act_owned.as_str()) {
                                    s.shortcut_capturing_action = None;
                                } else {
                                    s.shortcut_capturing_action = Some(act_owned.clone());
                                    s.toast = Some(
                                        "Press your desired shortcut key/chord (Esc to cancel)..."
                                            .to_string(),
                                    );
                                }
                            }),
                        ),
                );
            }
            ui::card_padded(p, "card-custom-shortcuts", pad)
                .gap(8.0)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .child(
                            col()
                                .gap(1.0)
                                .child(
                                    text("Custom Keyboard Shortcuts")
                                        .font(p.font_h2())
                                        .color(p.fg),
                                )
                                .child(
                                    text("Click Rebind and press any chord to customize Studio shortcuts.")
                                        .font(p.font_micro())
                                        .color(p.fg_muted),
                                ),
                        )
                        .child(spacer())
                        .child(
                            ui::button_sm(p, "sc-reset-all", "Reset Defaults", BtnVariant::Outline)
                                .on_press(|s: &mut State| {
                                    s.settings.custom_shortcuts.clear();
                                    s.shortcut_capturing_action = None;
                                    let _ = s.settings.save();
                                    s.toast = Some("Reset all shortcuts to defaults.".to_string());
                                }),
                        ),
                )
                .child(sc_list)
        })
        .child(
            ui::card_padded(p, "card-profile-bundle", pad)
                .gap(8.0)
                .child(ui::card_header(
                    p,
                    "Portable Studio Profile Bundle (New PC Migration)",
                    "Export or import all settings, custom .ASS styles, glossaries & shortcut bindings in one JSON file.",
                ))
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(
                            ui::button_sm(
                                p,
                                "btn-export-bundle",
                                "Export .cinesubprofile...",
                                BtnVariant::Primary,
                            )
                            .grow(1.0)
                            .on_press(|s: &mut State| s.pick_export_profile()),
                        )
                        .child(
                            ui::button_sm(
                                p,
                                "btn-import-bundle",
                                "Import .cinesubprofile...",
                                BtnVariant::Outline,
                            )
                            .grow(1.0)
                            .on_press(|s: &mut State| s.pick_import_profile()),
                        ),
                )
                .child(
                    text("Tip: Run ./scripts/install-desktop.sh to add CineSub Studio to your app menu, or ./scripts/package-release.sh for a portable tar.gz bundle.")
                        .font(p.font_micro())
                        .color(p.fg_muted),
                ),
        )
        .child(
            ui::card_padded(p, "card-release-version", pad)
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
                                    text(format!("CineSub Studio v{} · Commercial Edition", env!("CARGO_PKG_VERSION")))
                                        .font(p.font_h2())
                                        .color(p.fg),
                                )
                                .child(
                                    text(
                                        s.update_status
                                            .as_deref()
                                            .unwrap_or("Native Rust + Rune GPU UI · Vulkan Whisper · libass · VAAPI Hardware Encode"),
                                    )
                                    .font(p.font_small())
                                    .color(p.fg_muted),
                                ),
                        )
                        .child(
                            ui::button_sm(p, "btn-install-desk", "Install App Menu", BtnVariant::Outline)
                                .help("Install CineSub Studio into your desktop application launcher")
                                .on_press(|s: &mut State| s.install_desktop_launcher()),
                        )
                        .child(
                            ui::button_sm(p, "btn-check-ver", "Verify Release", BtnVariant::Outline)
                                .on_press(|s: &mut State| s.check_studio_version_info()),
                        ),
                ),
        )
}

fn model_path_row(
    p: &Palette,
    key: &str,
    label: &str,
    edit: &rune::TextEdit,
    ready: bool,
    accessor: fn(&mut State) -> &mut rune::TextEdit,
) -> El {
    col()
        .w_full()
        .gap(4.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(text(label).font(p.font_small()).color(p.fg_secondary))
                .child(
                    text(if ready { "READY" } else { "MISSING" })
                        .font(p.font_mono_sm())
                        .color(if ready { p.success } else { p.destructive }),
                ),
        )
        .child(
            text_input(edit, p.font_mono_sm())
                .key(key)
                .label(label)
                .placeholder("models/...", p.fg_muted)
                .color(p.fg)
                .w_full()
                .h(p.sz(30.0))
                .px(9.0)
                .py(6.0)
                .radius(p.r_sm)
                .fill(p.input_bg)
                .border(1.0, p.border)
                .focus_border(p.ring)
                .on_edit(accessor),
        )
}

