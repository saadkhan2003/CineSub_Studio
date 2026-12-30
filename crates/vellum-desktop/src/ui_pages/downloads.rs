use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::{JobStatus, State};
use crate::ui::{download_error_banner, job_error_banner, setup_issue_banner};
use rune::{El, ScrollSpec, col, el, row, text};
use vellum_core::downloads::{DownloadableId, ItemHealth, dir_total_bytes};

// ─── Page F: In-App Downloads & Live Dependency Health Center ────────────────

pub fn page_downloads(s: &State, p: &Palette) -> El {
    let d = &s.deps;
    let core_ready = d.is_fully_ready();
    let missing_n = d.missing_core_ids().len() + usize::from(!d.font_jameel.installed);
    let busy = s.is_running() || s.download_running;

    let mut page = col()
        .key("page-downloads")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(20.0)
        .gap(16.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        });

    let setup_issue = s.transcription_setup_issue();
    let mut header_actions = row()
        .gap(8.0)
        .center_y()
        .child(ui::badge(
            p,
            if core_ready {
                "Core ready"
            } else {
                "Setup needed"
            },
            if core_ready {
                BadgeVariant::Success
            } else {
                BadgeVariant::Warning
            },
        ))
        .child(
            ui::button_sm(
                p,
                "dl-install-desk",
                "Install App Menu",
                BtnVariant::Outline,
            )
            .help("Install Vellum icon and launcher in the Linux application menu")
            .on_press(|s: &mut State| s.install_desktop_launcher()),
        )
        .child(
            ui::button_sm(p, "dl-refresh", "Verify All", BtnVariant::Outline).on_press(
                |s: &mut State| {
                    s.refresh_dependency_health();
                    s.toast = Some("Verification complete.".into());
                },
            ),
        );
    if missing_n > usize::from(setup_issue.is_some()) {
        header_actions = header_actions.child(
            ui::button_sm(
                p,
                "dl-all-missing",
                format!("Download Missing ({missing_n})"),
                if busy {
                    BtnVariant::Disabled
                } else {
                    BtnVariant::Primary
                },
            )
            .on_press(|s: &mut State| s.start_download_all_missing()),
        );
    }
    page = page.child(ui::page_header(
        p,
        "Downloads & Setup",
        "Manage local models, subtitle fonts, and media tools.",
        Some(header_actions),
    ));

    // Live Download Progress Monitor Banner
    if s.download_running {
        let (title, pct, detail) = if let Some(ref dp) = s.download_progress {
            let det = if dp.total_bytes > 0 {
                format!(
                    "{:.1} MB / {:.1} MB · {:.1} MB/s · ETA {:.0}s · {}",
                    dp.downloaded_bytes as f64 / (1024.0 * 1024.0),
                    dp.total_bytes as f64 / (1024.0 * 1024.0),
                    dp.speed_mbps,
                    dp.eta_s,
                    dp.status_text
                )
            } else {
                dp.status_text.clone()
            };
            (dp.label.clone(), dp.percent.clamp(0.01, 1.0), det)
        } else {
            (
                "Preparing download...".to_string(),
                0.03,
                "Connecting...".to_string(),
            )
        };
        let pct_i = (pct * 100.0).round() as i32;
        page = page.child(
            ui::card_padded(p, "dl-live-monitor", 16.0)
                .w_full()
                .gap(9.0)
                .border(1.5, p.accent)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(8.0)
                        .child(ui::badge(p, "DOWNLOADING", BadgeVariant::Accent))
                        .child(
                            el().grow(1.0)
                                .min_w(0.0)
                                .clip_x()
                                .child(text(title).font(p.font_label()).color(p.fg)),
                        )
                        .child(text(format!("{pct_i}%")).font(p.font_h2()).color(p.accent))
                        .child(
                            ui::button_sm(p, "dl-cancel-btn", "Cancel", BtnVariant::Destructive)
                                .on_press(|s: &mut State| s.cancel_download()),
                        ),
                )
                .child(ui::progress_bar(p, pct, p.accent, 8.0))
                .child(
                    text(detail)
                        .font(p.font_mono_sm())
                        .color(p.fg_secondary)
                        .w_full()
                        .wrap(),
                ),
        );
    } else if let JobStatus::DownloadError { id, detail } = &s.status {
        page = page.child(download_error_banner(p, *id, detail));
    } else {
        if let Some(issue) = setup_issue {
            page = page.child(setup_issue_banner(s, p, issue));
        }
        if let JobStatus::Error(err) = &s.status {
            page = page.child(job_error_banner(p, err));
        }
    }

    let active_wh_id = d
        .active_whisper
        .path
        .as_deref()
        .and_then(vellum_core::downloads::catalog_whisper_id);
    let rec_missing = d.missing_recommended_pack_ids();
    if !rec_missing.is_empty() && !s.download_running && setup_issue.is_none() {
        page = page.child(
            ui::card_padded(p, "dl-wizard-pack", 14.0)
                .w_full()
                .fill(p.accent_soft)
                .border(1.0, p.accent)
                .child(
                    row()
                        .w_full()
                        .gap(12.0)
                        .center_y()
                        .child(ui::badge(p, "FIRST-RUN SETUP", BadgeVariant::Accent))
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(2.0)
                                .child(
                                    text(format!(
                                        "{} recommended components available",
                                        rec_missing.len()
                                    ))
                                    .font(p.font_label())
                                    .color(p.fg),
                                )
                                .child(
                                    text("Download missing models, media tools, and subtitle fonts together.")
                                        .font(p.font_small())
                                        .color(p.fg_secondary),
                                ),
                        )
                        .child(
                            ui::button_sm(
                                p,
                                "dl-rec-pack-go",
                                format!("Install Recommended Pack ({})", rec_missing.len()),
                                if busy { BtnVariant::Disabled } else { BtnVariant::Primary },
                            )
                            .on_press(|s: &mut State| s.download_recommended_pack()),
                        ),
                ),
        );
    }

    let models_dir = d
        .active_whisper
        .path
        .as_deref()
        .and_then(std::path::Path::parent)
        .filter(|path| path.is_absolute())
        .map(std::path::Path::to_path_buf)
        .unwrap_or_else(vellum_core::storage::models_dir);
    let models_dir_disp = std::fs::canonicalize(&models_dir).unwrap_or_else(|_| models_dir.clone());
    let models_gb = dir_total_bytes(&models_dir_disp) as f64 / (1024.0 * 1024.0 * 1024.0);
    let models_size_lbl = if models_gb >= 1.0 {
        format!("{models_gb:.2} GB used")
    } else {
        format!("{:.0} MB used", models_gb * 1024.0)
    };
    let models_dir_open = models_dir_disp.clone();

    // 2-Column Layout: Left = Core AI Models; Right = Urdu Fonts + Offline Translator & System Tools
    let models_card = ui::card_padded(p, "dl-models-card", 16.0)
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
                            text("Core AI Transcription & Audio Models")
                                .font(p.font_h2())
                                .color(p.fg),
                        )
                        .child(
                            el().w_full().clip_x().child(
                                text(format!("{} · {models_size_lbl}", models_dir_disp.display()))
                                    .font(p.font_mono_sm())
                                    .color(p.fg_muted),
                            ),
                        ),
                )
                .child(
                    ui::button_sm(
                        p,
                        "dl-open-models-dir",
                        "Open Folder",
                        if models_dir_disp.is_dir() {
                            BtnVariant::Outline
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .help(models_dir_disp.display().to_string())
                    .on_press(move |s: &mut State| s.open_path_in_file_manager(&models_dir_open)),
                ),
        )
        .child(download_item_row(
            s,
            p,
            DownloadableId::WhisperTurbo,
            &d.whisper_turbo,
            active_wh_id == Some(DownloadableId::WhisperTurbo),
            Some(("Use Turbo", "models/ggml-large-v3-turbo-q5_0.bin")),
            busy,
        ))
        .child(ui::separator(p))
        .child(download_item_row(
            s,
            p,
            DownloadableId::SileroVad,
            &d.silero_vad,
            false,
            None,
            busy,
        ))
        .child(ui::separator(p))
        .child(download_item_row(
            s,
            p,
            DownloadableId::KimVocal2,
            &d.kim_vocal,
            false,
            None,
            busy,
        ))
        .child(ui::separator(p))
        .child(download_item_row(
            s,
            p,
            DownloadableId::WhisperLargeV3,
            &d.whisper_large_v3,
            active_wh_id == Some(DownloadableId::WhisperLargeV3),
            Some(("Use Ultra", "models/ggml-large-v3-q5_0.bin")),
            busy,
        ))
        .child(ui::separator(p))
        .child(download_item_row(
            s,
            p,
            DownloadableId::WhisperDistilEn,
            &d.whisper_distil_en,
            active_wh_id == Some(DownloadableId::WhisperDistilEn),
            Some(("Use Distil EN", "models/ggml-distil-large-v3.bin")),
            busy,
        ))
        .child(ui::separator(p))
        .child(download_item_row(
            s,
            p,
            DownloadableId::WhisperMedium,
            &d.whisper_medium,
            active_wh_id == Some(DownloadableId::WhisperMedium),
            Some(("Use Medium", "models/ggml-medium-q5_0.bin")),
            busy,
        ))
        .child(ui::separator(p))
        .child(download_item_row(
            s,
            p,
            DownloadableId::WhisperSmall,
            &d.whisper_small,
            active_wh_id == Some(DownloadableId::WhisperSmall),
            Some(("Use Small", "models/ggml-small-q5_1.bin")),
            busy,
        ));

    let fonts_card = ui::card_padded(p, "dl-fonts-card", 16.0)
        .w_full()
        .gap(10.0)
        .child(ui::card_header(
            p,
            "Broadcast & RTL Calligraphy Fonts",
            "Installed to ~/.local/share/fonts",
        ))
        .child(download_item_row(
            s,
            p,
            DownloadableId::FontJameelNastaleeq,
            &d.font_jameel,
            false,
            None,
            busy,
        ))
        .child(ui::separator(p))
        .child(download_item_row(
            s,
            p,
            DownloadableId::FontNotoNastaliq,
            &d.font_noto_nastaliq,
            false,
            None,
            busy,
        ));

    let ollama_status = if d.ollama_running && d.ollama_model_ready {
        ("Working ✓", BadgeVariant::Success)
    } else if d.ollama_running {
        ("Model Missing", BadgeVariant::Warning)
    } else if d.ollama_installed {
        ("Stopped", BadgeVariant::Warning)
    } else {
        ("Not Installed", BadgeVariant::Secondary)
    };

    let ollama_action = if !d.ollama_installed {
        ui::badge(
            p,
            "Optional (or use Gemini/OpenAI)",
            BadgeVariant::Secondary,
        )
    } else if !d.ollama_running {
        ui::button_sm(p, "dl-start-ollama", "Start Ollama", BtnVariant::Outline)
            .on_press(|s: &mut State| s.start_ollama_daemon())
    } else {
        ui::button_sm(
            p,
            "dl-pull-ollama",
            if d.ollama_model_ready {
                "Re-Pull Model"
            } else {
                "Download Model"
            },
            if busy {
                BtnVariant::Disabled
            } else if d.ollama_model_ready {
                BtnVariant::Outline
            } else {
                BtnVariant::Primary
            },
        )
        .on_press(|s: &mut State| s.start_download_item(DownloadableId::OllamaModel))
    };

    let system_card = ui::card_padded(p, "dl-sys-card", 16.0)
        .w_full()
        .gap(8.0)
        .child(ui::card_header(
            p,
            "Offline Translator & FFmpeg Suite",
            "Local Ollama daemon and portable FFmpeg/FFprobe binaries",
        ))
        .child(
            row()
                .w_full()
                .py(4.0)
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
                                    text(format!("Ollama ({})", d.ollama_model_name))
                                        .font(p.font_label())
                                        .color(p.fg),
                                )
                                .child(ui::badge(p, ollama_status.0, ollama_status.1)),
                        )
                        .child(
                            text("100% free offline AI 21-language subtitle translator & proofreader")
                                .font(p.font_small())
                                .color(p.fg_muted)
                                .w_full()
                                .wrap(),
                        ),
                )
                .child(ollama_action),
        )
        .child(ui::separator(p))
        .child(download_item_row(
            s,
            p,
            DownloadableId::FfmpegSuite,
            &d.ffmpeg,
            false,
            None,
            busy,
        ));

    let agents_card = ui::card_padded(p, "dl-agents-card", 16.0)
        .w_full()
        .gap(6.0)
        .child(ui::card_header(
            p,
            "AI Agents & Media CLI Status",
            "Official ACP / App-Server integrations and system playback tools",
        ))
        .child(sys_tool_row(p, "OpenCode (Official ACP)", &d.opencode_acp))
        .child(sys_tool_row(
            p,
            "Antigravity (Official ACP)",
            &d.antigravity_acp,
        ))
        .child(sys_tool_row(p, "Codex (Official App-Server)", &d.codex_cli))
        .child(sys_tool_row(
            p,
            "FFprobe (Resolution & Duration)",
            &d.ffprobe,
        ))
        .child(sys_tool_row(p, "mpv (External Cinema Playback)", &d.mpv));

    page.child(
        row()
            .w_full()
            .gap(16.0)
            .child(
                col()
                    .grow(1.12)
                    .min_w(0.0)
                    .gap(14.0)
                    .child(models_card)
                    .child(agents_card),
            )
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(14.0)
                    .child(fonts_card)
                    .child(system_card),
            ),
    )
    .child(el().h(20.0))
}

fn download_item_row(
    s: &State,
    p: &Palette,
    id: DownloadableId,
    health: &ItemHealth,
    is_active_model: bool,
    switch_btn: Option<(&'static str, &'static str)>,
    busy: bool,
) -> El {
    let is_this_downloading = s
        .download_progress
        .as_ref()
        .is_some_and(|dp| dp.id == id && s.download_running);

    let (badge_lbl, badge_var) = if is_this_downloading {
        let pct = s
            .download_progress
            .as_ref()
            .map(|dp| (dp.percent * 100.0).round() as i32)
            .unwrap_or(0);
        (format!("Downloading {pct}%"), BadgeVariant::Accent)
    } else if health.installed {
        ("Installed".to_string(), BadgeVariant::Success)
    } else {
        ("Not Installed".to_string(), BadgeVariant::Warning)
    };

    let size_note = if health.installed && !health.size_display().is_empty() {
        format!("{} · {}", health.size_display(), health.detail)
    } else {
        format!("{} · {}", id.approx_size_label(), health.detail)
    };

    let mut actions = row().gap(5.0).center_y();
    if let Some((lbl, rel)) = switch_btn {
        if health.installed && !is_active_model {
            actions = actions.child(
                ui::button_sm(p, format!("dl-use-{lbl}"), lbl, BtnVariant::AccentSoft)
                    .on_press(move |s: &mut State| s.activate_whisper_model(rel)),
            );
        } else if is_active_model {
            actions = actions.child(ui::badge(p, "Selected", BadgeVariant::Accent));
        }
    }

    actions = actions.child(
        ui::button_sm(
            p,
            format!("dl-btn-{}", id.title()),
            if health.installed {
                "Re-Download"
            } else {
                "Download"
            },
            if busy {
                BtnVariant::Disabled
            } else if health.installed {
                BtnVariant::Outline
            } else {
                BtnVariant::Primary
            },
        )
        .on_press(move |s: &mut State| s.start_download_item(id)),
    );
    if health.installed && !is_active_model {
        actions = actions.child(
            ui::button_sm(
                p,
                format!("dl-del-{}", id.title()),
                "Delete",
                if busy {
                    BtnVariant::Disabled
                } else {
                    BtnVariant::Ghost
                },
            )
            .help("Delete local file to reclaim disk space")
            .on_press(move |s: &mut State| s.delete_local_model(id)),
        );
    }

    row()
        .key(format!("dl-row-{}", id.title()))
        .w_full()
        .py(4.0)
        .gap(10.0)
        .center_y()
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(3.0)
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(text(id.title()).font(p.font_label()).color(p.fg))
                        .child(ui::badge(p, badge_lbl, badge_var)),
                )
                .child(
                    text(id.description())
                        .font(p.font_small())
                        .color(p.fg_muted)
                        .w_full()
                        .wrap(),
                )
                .child(text(size_note).font(p.font_mono_sm()).color(p.fg_secondary)),
        )
        .child(actions)
}

fn sys_tool_row(p: &Palette, name: &str, health: &ItemHealth) -> El {
    col()
        .w_full()
        .child(
            row()
                .w_full()
                .py(6.0)
                .gap(8.0)
                .center_y()
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(text(name).font(p.font_small()).color(p.fg))
                        .child(
                            text(health.detail.clone())
                                .font(p.font_mono_sm())
                                .color(p.fg_muted),
                        ),
                )
                .child(ui::badge(
                    p,
                    if health.installed {
                        "Working ✓"
                    } else {
                        "Missing"
                    },
                    if health.installed {
                        BadgeVariant::Success
                    } else {
                        BadgeVariant::Warning
                    },
                )),
        )
        .child(ui::separator(p))
}
