use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::State;
use crate::ui::dropdown::{DropdownKind, select_trigger};
use rune::{El, col, row, spacer, text, text_input};
use vellum_core::storage::format_bytes;
use vellum_core::subtitle::OutputFormat;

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
        .child(storage_cleanup_card(s, p, pad))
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
                                    s.settings_dirty = true;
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
                                "Export .vellumprofile...",
                                BtnVariant::Primary,
                            )
                            .grow(1.0)
                            .on_press(|s: &mut State| s.pick_export_profile()),
                        )
                        .child(
                            ui::button_sm(
                                p,
                                "btn-import-bundle",
                                "Import .vellumprofile...",
                                BtnVariant::Outline,
                            )
                            .grow(1.0)
                            .on_press(|s: &mut State| s.pick_import_profile()),
                        ),
                )
                .child(
                    text("Tip: Run ./scripts/install-desktop.sh to add Vellum to your app menu, or ./scripts/package-release.sh for a portable tar.gz bundle.")
                        .font(p.font_micro())
                        .color(p.fg_muted),
                ),
        )
        .child({
            let mut rel_card = ui::card_padded(p, "card-release-version", pad)
                .gap(9.0)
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
                                    row()
                                        .gap(6.0)
                                        .center_y()
                                        .child(
                                            text(format!(
                                                "Vellum v{} · Commercial Edition",
                                                env!("CARGO_PKG_VERSION")
                                            ))
                                            .font(p.font_h2())
                                            .color(p.fg),
                                        )
                                        .child(ui::badge(
                                            p,
                                            if s.update_available.is_some() {
                                                "Update Ready"
                                            } else {
                                                "GitHub Releases"
                                            },
                                            if s.update_available.is_some() {
                                                BadgeVariant::Success
                                            } else {
                                                BadgeVariant::Secondary
                                            },
                                        )),
                                )
                                .child(
                                    text(
                                        s.update_status
                                            .as_deref()
                                            .unwrap_or("Auto-checks github.com/saadkhan2003/Vellum (AppImage · .deb · Win · macOS)"),
                                    )
                                    .font(p.font_small())
                                    .color(p.fg_muted)
                                    .w_full()
                                    .wrap(),
                                ),
                        )
                        .child(
                            ui::button_sm(p, "btn-install-desk", "Install App Menu", BtnVariant::Outline)
                                .help("Install Vellum into your desktop application launcher")
                                .on_press(|s: &mut State| s.install_desktop_launcher()),
                        )
                        .child(
                            ui::button_sm(
                                p,
                                "btn-check-ver",
                                if s.update_checking { "Checking..." } else { "Check for Updates" },
                                if s.update_checking || s.update_downloading {
                                    BtnVariant::Disabled
                                } else {
                                    BtnVariant::Primary
                                },
                            )
                            .on_press(|s: &mut State| s.start_check_for_updates()),
                        ),
                );
            if s.update_downloading {
                rel_card = rel_card.child(ui::progress_bar(p, s.update_download_pct, p.accent, 6.0));
            }
            if let Some(ref rel) = s.update_available {
                rel_card = rel_card.child(
                    row()
                        .w_full()
                        .px(10.0)
                        .py(8.0)
                        .gap(8.0)
                        .center_y()
                        .radius(p.r_sm)
                        .fill(p.success_soft)
                        .border(1.0, p.success)
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(2.0)
                                .child(
                                    text(format!("New Release v{} ({})", rel.version, rel.asset_name))
                                        .font(p.font_label())
                                        .color(p.fg),
                                )
                                .child(
                                    text(if rel.notes.trim().is_empty() {
                                        "Includes verified SHA-256 checksum & native installer."
                                    } else {
                                        rel.notes.lines().next().unwrap_or("")
                                    })
                                    .font(p.font_micro())
                                    .color(p.fg_secondary),
                                ),
                        )
                        .child(if s.update_downloading {
                            ui::button_sm(
                                p,
                                "btn-cancel-update",
                                "Cancel Download",
                                BtnVariant::Destructive,
                            )
                            .on_press(|s: &mut State| s.cancel_update_download())
                        } else if s.update_downloaded_path.is_some() {
                            ui::button_sm(
                                p,
                                "btn-open-update-folder",
                                "Open Downloads Folder",
                                BtnVariant::Outline,
                            )
                            .on_press(|s: &mut State| {
                                if let Some(path) = s.update_downloaded_path.clone() {
                                    s.open_path_in_file_manager(&path);
                                }
                            })
                        } else {
                            ui::button_sm(
                                p,
                                "btn-dl-update",
                                "⬇ Download Installer",
                                BtnVariant::Primary,
                            )
                            .on_press(|s: &mut State| s.start_download_update())
                        }),
                );
            }
            rel_card.child(
                row()
                    .w_full()
                    .gap(6.0)
                    .center_y()
                    .child(text("CDN Manifest (optional)").font(p.font_micro()).color(p.fg_muted))
                    .child(
                        text_input(&s.update_manifest_input, p.font_mono_sm())
                            .key("upd-manifest-url")
                            .label("Custom CDN latest.json URL")
                            .placeholder("Leave blank for GitHub Releases (saadkhan2003/Vellum)", p.fg_muted)
                            .color(p.fg)
                            .grow(1.0)
                            .h(p.sz(26.0))
                            .px(8.0)
                            .py(4.0)
                            .radius(p.r_sm)
                            .fill(p.input_bg)
                            .border(1.0, p.border)
                            .focus_border(p.ring)
                            .on_edit(|s: &mut State| &mut s.update_manifest_input),
                    ),
            )
        })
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

fn storage_cleanup_card(s: &State, p: &Palette, pad: f32) -> El {
    let r = &s.storage_report;
    let cleanable_str = format_bytes(r.cleanable_bytes());
    let total_str = format_bytes(r.total_bytes());

    let stat_row =
        |key: &str, title: &str, sub: &str, files: usize, bytes: u64, accent_badge: bool| -> El {
            row()
                .key(key)
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(text(title).font(p.font_small()).color(p.fg))
                        .child(text(sub).font(p.font_micro()).color(p.fg_muted)),
                )
                .child(ui::badge(
                    p,
                    format!(
                        "{files} file{} · {}",
                        if files == 1 { "" } else { "s" },
                        format_bytes(bytes)
                    ),
                    if accent_badge {
                        BadgeVariant::Success
                    } else if bytes > 0 {
                        BadgeVariant::Secondary
                    } else {
                        BadgeVariant::Secondary
                    },
                ))
        };

    ui::card_padded(p, "card-storage-cleanup", pad)
        .gap(10.0)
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
                        .child(text("Storage & Auto-Cleanup Policy").font(p.font_h2()).color(p.fg))
                        .child(
                            text("Permanent user-saved projects & config are never auto-deleted. Only temporary previews, caches & unsaved drafts expire.")
                                .font(p.font_small())
                                .color(p.fg_muted)
                                .wrap(),
                        ),
                )
                .child(ui::badge(
                    p,
                    format!("{cleanable_str} cleanable · {total_str} total"),
                    BadgeVariant::Accent,
                ))
                .child(
                    ui::button_sm(p, "st-refresh-btn", "Refresh", BtnVariant::Outline)
                        .on_press(|s: &mut State| s.refresh_storage_report()),
                ),
        )
        .child(select_trigger(
            p,
            "st-dd-retention",
            Some("AUTO-DELETE UNSAVED DRAFTS, THUMBS & BACKUPS AFTER"),
            s.settings.retention_days.label(),
            Some((s.settings.retention_days.short_label(), BadgeVariant::Accent)),
            DropdownKind::RetentionDays,
            s.open_dropdown == Some(DropdownKind::RetentionDays),
        ))
        .child(ui::setting_row(
            p,
            "st-sw-missing",
            "Auto-remove unsaved drafts for deleted videos",
            "Cleans cached drafts & thumbnails when the source MP4 is removed from disk (never touches permanently Saved projects)",
            ui::switch_pill(p, "st-sw-missing-pill", s.settings.prune_missing_video_drafts)
                .on_press(|s: &mut State| {
                    s.settings.prune_missing_video_drafts = !s.settings.prune_missing_video_drafts;
                    s.settings_dirty = true;
                }),
        ))
        .child(ui::setting_row(
            p,
            "st-sw-previews",
            "Auto-wipe 10s test clips & live temp files on startup/exit",
            "Keeps cache/previews and /tmp/vellum clean automatically",
            ui::switch_pill(p, "st-sw-previews-pill", s.settings.clean_previews_on_startup)
                .on_press(|s: &mut State| {
                    s.settings.clean_previews_on_startup = !s.settings.clean_previews_on_startup;
                    s.settings_dirty = true;
                }),
        ))
        .child(ui::separator(p))
        .child(stat_row(
            "st-row-temp",
            "Temp Scratch & 10s Preview Clips",
            "Auto-wiped on startup/exit · Tier 3/4",
            r.temp_and_previews.files,
            r.temp_and_previews.bytes,
            false,
        ))
        .child(stat_row(
            "st-row-thumbs",
            "Video Thumbnails Cache",
            "Regenerated automatically · Auto-expires",
            r.thumbs.files,
            r.thumbs.bytes,
            false,
        ))
        .child(stat_row(
            "st-row-backups",
            "Rolling Auto-Backups",
            "Auto-expires by retention policy (max 20)",
            r.backups.files,
            r.backups.bytes,
            false,
        ))
        .child(stat_row(
            "st-row-drafts",
            "Unsaved Working Drafts",
            "Auto-expires unless you click Save",
            r.unsaved_drafts.files,
            r.unsaved_drafts.bytes,
            false,
        ))
        .child(stat_row(
            "st-row-saved",
            "Saved Projects (Permanent)",
            "Protected — deleted only when you click Delete",
            r.saved_projects.files,
            r.saved_projects.bytes,
            true,
        ))
        .child(stat_row(
            "st-row-tm",
            "Translation Memory (LRU Cache)",
            "Tier 2 App Data · speeds up repeat phrases",
            r.tm_cache.files,
            r.tm_cache.bytes,
            true,
        ))
        .child(stat_row(
            "st-row-models",
            "AI Models & Managed FFmpeg",
            "Whisper · Silero VAD · Kim_Vocal_2 · FFmpeg",
            r.models_and_tools.files,
            r.models_and_tools.bytes,
            true,
        ))
        .child(
            row()
                .w_full()
                .pt(4.0)
                .gap(6.0)
                .child(
                    ui::button_sm(p, "st-clean-temp", "Clean Temp & Caches", BtnVariant::Outline)
                        .on_press(|s: &mut State| s.clean_temp_storage()),
                )
                .child(
                    ui::button_sm(p, "st-clear-drafts", "Clear Unsaved Drafts", BtnVariant::Outline)
                        .on_press(|s: &mut State| s.clear_unsaved_drafts_now()),
                )
                .child(
                    ui::button_sm(p, "st-run-policy", "Run Auto-Cleanup Now", BtnVariant::AccentSoft)
                        .on_press(|s: &mut State| s.run_retention_cleanup_now()),
                )
                .child(spacer())
                .child(
                    ui::button_sm(p, "st-copy-diag", "Copy Diagnostics", BtnVariant::Outline)
                        .help("Copy OS, GPU, storage & crash-log summary to clipboard for support")
                        .on_press(|s: &mut State, tx: &mut rune::Tx| {
                            let gpu = s
                                .sys_info
                                .gpus
                                .first()
                                .map(|g| g.name.as_str())
                                .unwrap_or("CPU");
                            let report = vellum_core::storage::build_diagnostics_summary(
                                env!("CARGO_PKG_VERSION"),
                                gpu,
                                Some(&s.project_root.join("models")),
                            );
                            tx.copy(report);
                            s.toast = Some("Copied diagnostics report to clipboard.".to_string());
                        }),
                )
                .child(
                    ui::button_sm(p, "st-open-data", "Open Data Folder", BtnVariant::Ghost)
                        .on_press(|s: &mut State| {
                            let d = vellum_core::platform::data_dir();
                            let _ = std::fs::create_dir_all(&d);
                            s.open_path_in_file_manager(&d);
                        }),
                ),
        )
}
