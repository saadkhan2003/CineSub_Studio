use super::batch_queue::page_batch_queue;
use super::cue_ai_modal::studio_single_cue_ai_overlay;
use super::dashboard::page_dashboard;
use super::dropdown::dropdown_overlay;
use super::glossaries::page_glossaries;
use super::icons::{Icon, icon_el};
use super::notifications::{notifications_bell_button, notifications_overlay};
use super::onboarding::onboarding_overlay;
use super::sidebar::left_sidebar;
use super::studio_layouts::{page_studio, studio_layout_picker_overlay};
use super::translator::page_translator;
use super::walkthrough::walkthrough_coachmark;
use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::shortcuts::{handle_global_key, shortcuts_modal_overlay};
use crate::state::{ActiveSplitter, JobStatus, NavPage, State, WorkspaceAction};
use crate::ui_pages::{
    page_assa_designer, page_compare_merge, page_downloads, page_edit_qc, page_export_burn,
    page_sync_timing,
};
use crate::ui_settings::page_settings;
use rune::{Color, Cursor, Cx, Drag, El, Phase, Tx, WheelEvent, col, el, row, spacer, text};
use vellum_core::glossary::SeriesPreset;

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let win_size = cx.window_size();
    let mut p = Palette::from_settings(&s.settings);
    if let Some(page) = s.launcher_page() {
        return super::launcher::view(s, &p, page, win_size);
    }
    p.studio_controls = s.page == NavPage::Studio;
    p.reveal_shortcuts = s.shortcut_hints_held
        && !s.shortcuts_modal_open
        && !s.cue_ai_open
        && !s.layout_picker_open
        && !s.onboarding_open
        && !s.sidebar_notifs_open
        && s.open_dropdown.is_none();
    p.studio_key_overrides
        .clone_from(&s.settings.custom_shortcuts);

    let main_content = match s.page {
        NavPage::Dashboard => page_dashboard(s, &p),
        NavPage::Studio if s.local_media_choice.is_some() => local_media_setup(s, &p),
        NavPage::Studio => page_studio(s, &p, win_size),
        NavPage::BatchQueue => page_batch_queue(s, &p),
        NavPage::AssaDesigner => page_assa_designer(s, &p),
        NavPage::ExportBurn => page_export_burn(s, &p),
        NavPage::SyncTiming => page_sync_timing(s, &p),
        NavPage::EditQc => page_edit_qc(s, &p),
        NavPage::CompareMerge => page_compare_merge(s, &p),
        NavPage::Translator => page_translator(s, &p),
        NavPage::Glossaries => page_glossaries(s, &p),
        NavPage::Downloads => page_downloads(s, &p),
        NavPage::Settings => page_settings(s, &p),
    };

    let mut right_column = col()
        .key("saas-main")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .fill(p.bg)
        .child(top_header(s, &p, win_size.0))
        .child(ui::separator(&p))
        .child(main_content);

    if s.settings.show_status_bar {
        right_column = right_column
            .child(ui::separator(&p))
            .child(bottom_status_bar(s, &p));
    }

    let mut shell = row().key("saas-shell").w_full().h_full().fill(p.bg);
    if s.settings.show_sidebar {
        let sb_splitter = ui::v_splitter(
            &p,
            "split-sidebar",
            s.active_splitter == ActiveSplitter::Sidebar,
        )
        .on_drag(|s: &mut State, d: &mut Drag, _tx: &mut Tx| match d.phase {
            Phase::Down => {
                if d.clicks == 2 {
                    s.settings.sidebar_width = 236.0;
                    s.settings_dirty = true;
                    return;
                }
                d.data = s.settings.sidebar_width;
                s.active_splitter = ActiveSplitter::Sidebar;
            }
            Phase::Move => {
                s.settings.sidebar_width = (d.data + d.dx).clamp(164.0, 320.0);
            }
            Phase::Up => {
                if d.cancelled {
                    s.settings.sidebar_width = d.data;
                } else {
                    s.settings_dirty = true;
                }
                s.active_splitter = ActiveSplitter::None;
            }
        });
        shell = shell.child(left_sidebar(s, &p)).child(sb_splitter);
    }
    shell = shell.child(right_column);

    let mut root = el()
        .key("root")
        .on_layout(|s: &mut State, [_, _, width, height]| {
            s.number_scrub_viewport = (width, height);
        })
        .w_full()
        .h_full()
        .fill(p.bg)
        .on_wheel(|s: &mut State, ev: WheelEvent, _tx: &mut Tx| {
            if ev.mods.ctrl || ev.mods.cmd {
                if ev.dy < 0.0 {
                    s.adjust_zoom(1);
                } else if ev.dy > 0.0 {
                    s.adjust_zoom(-1);
                }
                true
            } else {
                false
            }
        })
        .key_layer(handle_global_key)
        .on_drop_hover(|s: &mut State, over, _tx| s.drop_hover = over)
        .on_drop_files(|s: &mut State, paths, _tx| s.handle_dropped_files(paths))
        .child(shell);

    if s.drop_hover {
        root = root.child(drop_overlay(&p));
    }

    if s.page == NavPage::Studio && s.layout_picker_open {
        root = root.child(studio_layout_picker_overlay(s, &p));
    }

    if s.cue_ai_open {
        root = root.child(studio_single_cue_ai_overlay(s, &p));
    }

    if s.shortcuts_modal_open {
        root = root.child(shortcuts_modal_overlay(s, &p));
    }

    if let Some(wt) = walkthrough_coachmark(s, &p) {
        root = root.child(wt);
    }

    if s.onboarding_open {
        root = root.child(onboarding_overlay(s, &p));
    }

    if let Some((scrim, menu)) = dropdown_overlay(s, &p, win_size) {
        root = root.child(scrim).child(menu);
    }

    if let Some((scrim, popover)) = notifications_overlay(s, &p) {
        root = root.child(scrim).child(popover);
    }

    if let Some(target) = &s.pending_workspace_action {
        root = root.child(unsaved_navigation_overlay(s, &p, target));
    }

    root
}

// ─── Top Header ───────────────────────────────────────────────────────────────

pub(super) fn local_media_setup(s: &State, p: &Palette) -> El {
    let Some(path) = &s.local_media_choice else {
        return el();
    };
    let name = path
        .file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy();
    let busy = s.extracting_local_audio;
    let mut card = ui::card_padded(p, "studio-media-choice", 22.0)
        .w_full()
        .max_w(p.sz(510.0))
        .gap(14.0)
        .child(ui::card_header(p, "Set up your project", &name))
        .child(text("Keep the video for previewing and timing subtitles, or create a lossless audio copy for an audio-only project.")
            .font(p.font_body()).color(p.fg_secondary).wrap().w_full());
    if let Some(error) = &s.local_media_error {
        card = card.child(
            text(error)
                .font(p.font_small())
                .color(p.destructive)
                .wrap()
                .w_full(),
        );
    }
    if busy {
        card = card.child(
            text("Extracting audio…")
                .font(p.font_small())
                .color(p.fg_secondary),
        );
    }
    card = card.child(
        row()
            .gap(8.0)
            .w_full()
            .center_y()
            .child(
                ui::button_sm(
                    p,
                    "studio-media-back",
                    "Back",
                    if busy {
                        BtnVariant::Disabled
                    } else {
                        BtnVariant::Ghost
                    },
                )
                .on_press(|s: &mut State| s.cancel_local_media_choice()),
            )
            .child(spacer())
            .child(
                ui::button_sm(
                    p,
                    "studio-media-extract",
                    "Extract Audio Only",
                    if busy {
                        BtnVariant::Disabled
                    } else {
                        BtnVariant::Outline
                    },
                )
                .on_press(|s: &mut State| s.extract_local_audio()),
            )
            .child(
                ui::button_sm(
                    p,
                    "studio-media-original",
                    "Use Original Video",
                    if busy {
                        BtnVariant::Disabled
                    } else {
                        BtnVariant::Primary
                    },
                )
                .on_press(|s: &mut State| s.use_original_media()),
            ),
    );
    el().w_full()
        .grow(1.0)
        .min_h(0.0)
        .center()
        .padding(20.0)
        .child(card)
}

fn top_header(s: &State, p: &Palette, window_width: f32) -> El {
    if s.page == NavPage::Studio && s.local_media_choice.is_some() {
        return row()
            .key("studio-setup-header")
            .w_full()
            .px(20.0)
            .py(14.0)
            .child(text("Studio").font(p.font_h2()).color(p.fg));
    }
    let running = s.is_running();
    let ready = s.models_ready();
    let has_media = !s.input_path.text.trim().is_empty();
    let file_name = s.active_filename();

    let show_media_pickers = !matches!(
        s.page,
        NavPage::Settings | NavPage::Downloads | NavPage::Dashboard
    );
    let show_pipeline_chips = matches!(s.page, NavPage::Studio | NavPage::BatchQueue);
    let add_video = s.page == NavPage::Studio && s.is_subtitle_project();
    let show_transcribe_cta = show_pipeline_chips && !add_video;

    let sidebar_width = if s.settings.show_sidebar {
        s.settings.sidebar_width.max(232.0) + 5.0
    } else {
        0.0
    };
    let compact_studio = s.page == NavPage::Studio && window_width - sidebar_width < p.sz(1030.0);
    let (file_width, filename_chars) = if compact_studio {
        (104.0, 10)
    } else if s.page == NavPage::Studio {
        (176.0, 18)
    } else {
        (230.0, 28)
    };

    let file_chip = row()
        .key("header-file-chip")
        .h(p.sz(30.0))
        .max_w(p.sz(file_width))
        .px(10.0)
        .gap(6.0)
        .center_y()
        .radius(15.0)
        .fill(p.card)
        .border(1.0, p.border)
        .cursor(Cursor::Pointer)
        .hover_fill(p.hover)
        .on_press(move |s: &mut State| {
            if s.input_path.text.trim().is_empty() {
                s.start_file_picker(false, false);
            } else {
                s.open_page(NavPage::Studio);
            }
        })
        .child(icon_el(
            Icon::Film,
            p.sz(13.5),
            if has_media { p.success } else { p.fg_muted },
        ))
        .child(
            el().grow(1.0).min_w(0.0).clip_x().child(
                text(if has_media {
                    truncate_middle(&file_name, filename_chars)
                } else {
                    "Open media…".to_string()
                })
                .font(p.font_mono_sm())
                .color(if has_media { p.fg } else { p.fg_muted }),
            ),
        );

    let loc = s.settings.ui_locale;
    let start_label = if running && background_download_page(s).is_none() {
        "Working..."
    } else if !ready {
        "No Models"
    } else {
        crate::i18n::t(loc, "btn.transcribe")
    };

    let mut bar = row()
        .key("top-header")
        .w_full()
        .h(p.sz(54.0))
        .px(12.0)
        .gap(6.0)
        .center_y()
        .fill(p.bg)
        .child(
            ui::button_sm_icon(p, "hdr-toggle-sb", Icon::Menu, "", BtnVariant::Ghost)
                .w(p.sz(32.0))
                .px(0.0)
                .on_press(|s: &mut State| {
                    s.settings.show_sidebar = !s.settings.show_sidebar;
                    s.settings_dirty = true;
                }),
        )
        .child(
            text(crate::i18n::page_title(loc, s.page))
                .font(p.font_h2())
                .color(p.fg),
        );

    if !matches!(s.page, NavPage::Settings | NavPage::Downloads) {
        bar = bar
            .child(el().w(1.0).h(16.0).fill(p.border))
            .child(file_chip);
    }

    if show_media_pickers {
        let (media_key, media_label) = if add_video {
            ("hdr-add-video", "btn.add_video")
        } else {
            ("hdr-open-vid", "btn.media")
        };
        for (key, icon, label, pick_subtitles, variant) in [
            (
                media_key,
                Icon::Film,
                media_label,
                false,
                BtnVariant::Outline,
            ),
            (
                "hdr-open-srt",
                Icon::Subtitles,
                "btn.subs",
                true,
                BtnVariant::Ghost,
            ),
        ] {
            let label = crate::i18n::t(loc, label);
            let attaches_video = add_video && !pick_subtitles;
            let icon_only = compact_studio && !attaches_video;
            let control =
                ui::button_sm_icon(p, key, icon, if icon_only { "" } else { label }, variant)
                    .on_press(move |s: &mut State| {
                        if attaches_video {
                            s.start_attach_video_picker();
                        } else {
                            s.start_file_picker(pick_subtitles, false);
                        }
                    });
            bar = bar.child(if icon_only {
                control.w(p.sz(30.0)).px(0.0).help(label)
            } else {
                control
            });
        }
    }

    if s.page == NavPage::Studio {
        bar = bar.child(
            ui::button_sm_icon(
                p,
                "hdr-open-folder",
                Icon::FolderOpen,
                "",
                BtnVariant::Ghost,
            )
            .w(p.sz(30.0))
            .px(0.0)
            .help(crate::i18n::t(loc, "btn.open_folder"))
            .on_press(|s: &mut State| s.start_folder_picker()),
        );
    }

    if show_pipeline_chips {
        bar = bar
            .child(el().w(1.0).h(16.0).fill(p.border))
            .child(
                ui::button_sm(
                    p,
                    "hdr-toggle-vocsep",
                    s.settings.vocal_mode.short_label(),
                    match s.settings.vocal_mode {
                        vellum_core::VocalIsolationMode::SmartAuto => BtnVariant::AccentSoft,
                        vellum_core::VocalIsolationMode::FullVocals => BtnVariant::Primary,
                        vellum_core::VocalIsolationMode::FastGpu => BtnVariant::Outline,
                    },
                )
                .help(s.settings.vocal_mode.description())
                .on_press(|s: &mut State| {
                    let next = s.settings.vocal_mode.next();
                    s.settings.vocal_mode = next;
                    s.settings.separate_vocals =
                        next == vellum_core::VocalIsolationMode::FullVocals;
                    s.settings_dirty = true;
                    s.toast = Some(format!("{} — {}", next.label(), next.description()));
                }),
            )
            .child(
                ui::button_sm(
                    p,
                    "hdr-series-chip",
                    short_preset_name(s.series),
                    BtnVariant::Outline,
                )
                .on_press(|s: &mut State| {
                    s.open_page(NavPage::Glossaries);
                }),
            );
    }

    bar = bar.child(spacer());

    if s.audio_export_cancel.is_some() {
        bar = bar.child(
            ui::button_sm(
                p,
                "hdr-cancel-audio-export",
                "Cancel Audio Export",
                BtnVariant::Destructive,
            )
            .on_press(|s: &mut State| s.cancel_transcription_audio_export()),
        );
    } else if s.transcription_cancel.is_some() {
        bar = bar.child(
            ui::button(
                p,
                "hdr-cancel-transcription",
                "Stop Transcription",
                BtnVariant::Destructive,
            )
            .on_press(|s: &mut State| s.cancel_transcription()),
        );
    } else if s.ai_running {
        bar = bar.child(
            ui::button(p, "hdr-cancel-ai", "Cancel AI", BtnVariant::Destructive)
                .on_press(|s: &mut State| s.cancel_ai_job()),
        );
    } else if s.ai_cancel.is_some() && matches!(s.status, JobStatus::Running { .. }) {
        bar = bar.child(
            ui::button(p, "hdr-cancel-rescue", "Stop", BtnVariant::Destructive)
                .on_press(|s: &mut State| s.cancel_ai_job()),
        );
    } else if s.burn_running && s.burn_cancel.is_some() {
        bar = bar.child(
            ui::button(p, "hdr-cancel-burn", "Cancel Burn", BtnVariant::Destructive)
                .on_press(|s: &mut State| s.cancel_burn_mp4()),
        );
    } else if show_transcribe_cta {
        let control = ui::button_icon(
            p,
            "hdr-primary-run",
            Icon::Play,
            if compact_studio { "" } else { start_label },
            if running || !ready {
                BtnVariant::Disabled
            } else {
                BtnVariant::Primary
            },
        )
        .on_press(|s: &mut State| s.start_transcription());
        bar = bar.child(if compact_studio {
            control.w(p.sz(36.0)).px(0.0).help(start_label)
        } else {
            control
        });
    }

    if s.page == NavPage::Studio {
        if has_media && !add_video && s.audio_export_cancel.is_none() {
            let export = ui::button_sm_icon(
                p,
                "hdr-export-transcription-audio",
                Icon::Downloads,
                if compact_studio { "" } else { "Export Audio" },
                if running {
                    BtnVariant::Disabled
                } else {
                    BtnVariant::Outline
                },
            )
            .help("Export Audio for Transcription · isolate and level vocals into a 16 kHz FLAC")
            .on_press(|s: &mut State| s.start_transcription_audio_export());
            bar = bar.child(if compact_studio {
                export.w(p.sz(32.0)).px(0.0)
            } else {
                export
            });
        }
        bar = bar
            .child(
                ui::button_sm_icon(
                    p,
                    "hdr-studio-layouts",
                    Icon::LayoutGrid,
                    format!("L{}/9", s.settings.studio_layout.number()),
                    if s.layout_picker_open {
                        BtnVariant::AccentSoft
                    } else {
                        BtnVariant::Outline
                    },
                )
                .on_press(|s: &mut State| {
                    s.layout_picker_open = !s.layout_picker_open;
                }),
            )
            .child(
                ui::button_sm_icon(
                    p,
                    "hdr-toggle-panel",
                    Icon::PanelRight,
                    "",
                    if s.settings.show_right_panel {
                        BtnVariant::AccentSoft
                    } else {
                        BtnVariant::Ghost
                    },
                )
                .w(p.sz(32.0))
                .px(0.0)
                .on_press(|s: &mut State| {
                    s.settings.show_right_panel = !s.settings.show_right_panel;
                    s.settings_dirty = true;
                }),
            );
    }

    if !matches!(
        s.page,
        NavPage::Settings | NavPage::Downloads | NavPage::Dashboard
    ) {
        bar = bar.child(save_status_control(s, p));
    }

    bar = bar.child(notifications_bell_button(s, p));

    bar
}

/// The one place to save project and settings edits. Every page edits the same project and
/// settings, so a per-page Save button would only repeat this one.
fn save_status_control(s: &State, p: &Palette) -> El {
    if s.has_unsaved_changes() {
        ui::button_sm(p, "hdr-save", "Save •", BtnVariant::Primary)
            .help("Save the project and settings permanently (Ctrl+S)")
            .on_press(|s: &mut State| s.save_all_changes(s.page.title()))
    } else {
        text("Saved ✓")
            .key("hdr-saved")
            .font(p.font_small())
            .color(p.fg_muted)
    }
}

// ─── Shared Helpers ───────────────────────────────────────────────────────────

/// The page that owns the active download controls, when it is in the background.
pub(super) fn background_download_page(s: &State) -> Option<NavPage> {
    let current = if s.launcher_page() == Some(crate::state::LauncherPage::Setup) {
        NavPage::Downloads
    } else {
        s.page
    };
    let page = if s.url_downloading {
        NavPage::Dashboard
    } else if s.download_running {
        if current == NavPage::Dashboard
            && s.download_current == Some(vellum_core::downloads::DownloadableId::YtDlp)
        {
            return None;
        }
        NavPage::Downloads
    } else {
        return None;
    };
    (current != page).then_some(page)
}

pub(crate) fn job_status_banner(s: &State, p: &Palette) -> Option<El> {
    if background_download_page(s).is_some() {
        return None;
    }
    match &s.status {
        JobStatus::Idle => None,
        JobStatus::Running {
            stage,
            progress,
            detail,
        } => Some(
            ui::card_padded(p, "status-running", 10.0)
                .gap(6.0)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .justify_between()
                        .child(text(stage).font(p.font_label()).color(p.fg))
                        .child(
                            text(format!("{:.0}%", progress * 100.0))
                                .font(p.font_mono_sm())
                                .color(p.accent),
                        ),
                )
                .child(ui::progress_bar(p, *progress, p.accent, 4.0))
                .child(
                    text(detail)
                        .font(p.font_mono_sm())
                        .color(p.fg_muted)
                        .w_full()
                        .wrap(),
                ),
        ),
        JobStatus::Done { summary } => Some(ui::alert(
            p,
            "status-done",
            "",
            summary.as_str(),
            BadgeVariant::Success,
        )),
        JobStatus::Error(err) => Some(super::job_error_banner(p, err)),
        JobStatus::SetupRequired(issue) => Some(super::setup_issue_banner(s, p, *issue)),
        JobStatus::DownloadError { id, detail } => {
            Some(super::download_error_banner(p, *id, detail))
        }
    }
}

fn bottom_status_bar(s: &State, p: &Palette) -> El {
    let download_page = background_download_page(s);
    let msg = if download_page.is_some() {
        if s.download_cancel_requested() {
            "Cancelling download…".to_string()
        } else if let JobStatus::Running { stage, .. } = &s.status {
            format!("{stage} · in background")
        } else {
            "Download in background".to_string()
        }
    } else {
        match &s.status {
            JobStatus::Running { stage, detail, .. } => {
                if detail.is_empty() {
                    stage.clone()
                } else {
                    format!("{stage} — {detail}")
                }
            }
            _ => s
                .toast
                .clone()
                .or_else(|| match &s.status {
                    JobStatus::Idle => Some("Ready".to_string()),
                    JobStatus::Running { stage, .. } => Some(stage.clone()),
                    JobStatus::Done { summary } => Some(summary.clone()),
                    JobStatus::Error(e) => e.lines().next().map(str::to_owned),
                    JobStatus::SetupRequired(issue) => Some(issue.title().into()),
                    JobStatus::DownloadError { .. } => Some("Download failed".into()),
                })
                .unwrap_or_default(),
        }
    };

    let mut status_text = text(truncate_middle(&msg, 90))
        .font(p.font_small())
        .color(p.fg_secondary);
    if let Some(page) = download_page {
        status_text = status_text
            .key("status-background-download")
            .cursor(Cursor::Pointer)
            .help(format!("Show download in {}", page.title()))
            .on_press(move |s: &mut State| s.open_page(page));
    }

    let dot_color = match &s.status {
        JobStatus::Idle => p.fg_muted,
        JobStatus::Running { .. } => p.accent,
        JobStatus::Done { .. } => p.success,
        JobStatus::Error(_) | JobStatus::DownloadError { .. } => p.destructive,
        JobStatus::SetupRequired(_) => p.warning,
    };

    // VS Code / Figma-style utility controls in the bottom status bar (Theme + Mouse-Wheel Zoom)
    let zoom_ctrl = row()
        .key("status-zoom")
        .gap(2.0)
        .center_y()
        .on_wheel(|s: &mut State, ev: WheelEvent, _tx: &mut Tx| {
            if ev.dy < 0.0 {
                s.adjust_zoom(1);
            } else if ev.dy > 0.0 {
                s.adjust_zoom(-1);
            }
            true
        })
        .child(ui::studio_control(
            p,
            el().key("st-zm-out")
                .px(5.0)
                .py(2.0)
                .radius(2.0)
                .cursor(Cursor::Pointer)
                .hover_fill(p.hover)
                .on_press(|s: &mut State| s.adjust_zoom(-1))
                .child(text("−").font(p.font_mono_sm()).color(p.fg_muted)),
            "st-zm-out",
        ))
        .child(ui::studio_control(
            p,
            el().key("st-zm-rst")
                .px(5.0)
                .py(2.0)
                .radius(2.0)
                .cursor(Cursor::Pointer)
                .hover_fill(p.hover)
                .on_press(|s: &mut State| s.set_zoom(1.0))
                .child(
                    text(format!("{}%", s.zoom_percent()))
                        .font(p.font_mono_sm())
                        .color(p.fg_secondary),
                ),
            "st-zm-rst",
        ))
        .child(ui::studio_control(
            p,
            el().key("st-zm-in")
                .px(5.0)
                .py(2.0)
                .radius(2.0)
                .cursor(Cursor::Pointer)
                .hover_fill(p.hover)
                .on_press(|s: &mut State| s.adjust_zoom(1))
                .child(text("+").font(p.font_mono_sm()).color(p.fg_muted)),
            "st-zm-in",
        ));

    let theme_ctrl = ui::studio_control(
        p,
        row()
            .key("st-theme")
            .px(7.0)
            .py(2.0)
            .gap(4.0)
            .center_y()
            .radius(10.0)
            .cursor(Cursor::Pointer)
            .hover_fill(p.hover)
            .on_press(|s: &mut State| s.toggle_theme())
            .child(icon_el(
                if p.is_light { Icon::Moon } else { Icon::Sun },
                p.sz(12.5),
                p.fg_secondary,
            ))
            .child(
                text(if p.is_light { "Dark" } else { "Light" })
                    .font(p.font_mono_sm())
                    .color(p.fg_secondary),
            ),
        "st-theme",
    );

    let tour_ctrl = ui::studio_control(
        p,
        row()
            .key("st-tour")
            .px(7.0)
            .py(2.0)
            .gap(4.0)
            .center_y()
            .radius(10.0)
            .cursor(Cursor::Pointer)
            .hover_fill(p.hover)
            .on_press(|s: &mut State| {
                if s.walkthrough_active {
                    s.finish_walkthrough_tour();
                } else {
                    s.start_walkthrough_tour();
                }
            })
            .child(icon_el(
                Icon::HelpCircle,
                p.sz(12.5),
                if s.walkthrough_active {
                    p.accent
                } else {
                    p.fg_secondary
                },
            ))
            .child(
                text(if s.walkthrough_active {
                    "End Tour"
                } else {
                    "Tour"
                })
                .font(p.font_mono_sm())
                .color(if s.walkthrough_active {
                    p.accent
                } else {
                    p.fg_secondary
                }),
            ),
        "st-tour",
    );

    let shortcuts_ctrl = ui::studio_control(
        p,
        row()
            .key("st-shortcuts")
            .px(7.0)
            .py(2.0)
            .gap(4.0)
            .center_y()
            .radius(10.0)
            .cursor(Cursor::Pointer)
            .hover_fill(p.hover)
            .on_press(|s: &mut State| s.shortcuts_modal_open = !s.shortcuts_modal_open)
            .child(icon_el(Icon::Keyboard, p.sz(12.5), p.fg_secondary))
            .child(
                text(crate::i18n::t(s.settings.ui_locale, "status.shortcuts"))
                    .font(p.font_mono_sm())
                    .color(p.fg_secondary),
            ),
        "st-shortcuts",
    );

    row()
        .key("bottom-bar")
        .w_full()
        .h(p.sz(30.0))
        .px(14.0)
        .gap(8.0)
        .center_y()
        .fill(p.sidebar)
        .child(el().w(7.0).h(7.0).radius(3.5).fill(dot_color))
        .child(status_text)
        .child(spacer())
        .child(tour_ctrl)
        .child(el().w(1.0).h(12.0).fill(p.border))
        .child(shortcuts_ctrl)
        .child(el().w(1.0).h(12.0).fill(p.border))
        .child(theme_ctrl)
        .child(el().w(1.0).h(12.0).fill(p.border))
        .child(zoom_ctrl)
}

pub(super) fn drop_overlay(p: &Palette) -> El {
    el().key("drop-overlay")
        .w_full()
        .h_full()
        .center()
        .fill(Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.65,
        })
        .child(
            col()
                .padding(24.0)
                .gap(6.0)
                .center()
                .radius(p.r_md)
                .fill(p.card)
                .border(1.5, p.accent)
                .child(
                    text("Drop Video, Audio, Subtitles, Logo, or a Folder")
                        .font(p.font_h1())
                        .color(p.fg),
                ),
        )
}

pub(super) fn unsaved_navigation_overlay(s: &State, p: &Palette, target: &WorkspaceAction) -> El {
    let change_scope = match (s.has_unsaved_project(), s.has_unsaved_settings()) {
        (true, true) => "project and settings",
        (true, false) => "project",
        (false, true) => "settings",
        (false, false) => "workspace",
    };
    let card = col()
        .key("navigation-confirm-card")
        .w(p.sz(420.0))
        .padding(22.0)
        .gap(14.0)
        .radius(18.0)
        .fill(p.popover)
        .border(1.0, p.border)
        .shadow(
            10.0,
            28.0,
            ui::rgba(0, 0, 0, if p.is_light { 0.22 } else { 0.62 }),
        )
        .on_press(|_s: &mut State| {})
        .child(
            row()
                .w_full()
                .center_y()
                .gap(10.0)
                .child(icon_el(Icon::Save, p.sz(20.0), p.warning))
                .child(text("Unsaved changes").font(p.font_h2()).color(p.fg)),
        )
        .child(
            text(format!(
                "You have unsaved {change_scope} changes. Save or discard them before {}?",
                target.description()
            ))
            .font(p.font_body())
            .color(p.fg_secondary)
            .w_full()
            .wrap(),
        )
        .child(if let Some(error) = &s.workspace_action_error {
            text(error)
                .font(p.font_small())
                .color(p.destructive)
                .w_full()
                .wrap()
        } else {
            el()
        })
        .child(
            if s.workspace_action_error.is_some() && s.recovery_conflicts_with_workspace() {
                ui::button_sm(
                    p,
                    "page-nav-discard-older-draft",
                    "Discard Previous Recovery Draft",
                    BtnVariant::Outline,
                )
                .on_press(|s: &mut State| {
                    s.discard_recovery_draft();
                    s.workspace_action_error = if s.recovery_conflicts_with_workspace() {
                        s.toast.clone()
                    } else {
                        None
                    };
                })
            } else {
                el()
            },
        )
        .child(
            row()
                .w_full()
                .pt(4.0)
                .gap(8.0)
                .center_y()
                .child(
                    ui::button_sm(p, "page-nav-discard", "Discard", BtnVariant::Destructive)
                        .on_press(|s: &mut State, tx: &mut Tx| {
                            if s.resolve_workspace_action(false) {
                                tx.close_window();
                            }
                        }),
                )
                .child(spacer())
                .child(
                    ui::button_sm(p, "page-nav-stay", "Stay", BtnVariant::Outline)
                        .on_press(|s: &mut State| s.cancel_workspace_action()),
                )
                .child(
                    ui::button_sm(p, "page-nav-save", "Save & Continue", BtnVariant::Primary)
                        .on_press(|s: &mut State, tx: &mut Tx| {
                            if s.resolve_workspace_action(true) {
                                tx.close_window();
                            }
                        }),
                ),
        );

    el().key("navigation-confirm-backdrop")
        .pin_frac(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .center()
        .fill(Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.58,
        })
        .on_press(|s: &mut State| s.cancel_workspace_action())
        .child(card)
}

pub(super) fn short_preset_name(p: SeriesPreset) -> &'static str {
    match p {
        SeriesPreset::HollywoodCinema => "Hollywood / Film",
        SeriesPreset::AnimeJapanese => "Anime / JP",
        SeriesPreset::KDramaKorean => "K-Drama / KO",
        SeriesPreset::DocumentaryYouTube => "Doc / YouTube",
        SeriesPreset::KurulusOsman => "Kuruluş Osman",
        SeriesPreset::Mehmed => "Mehmed Fatih",
        SeriesPreset::DirilisErtugrul => "Diriliş Ertuğrul",
        SeriesPreset::Selahaddin => "Selahaddin",
        SeriesPreset::Alparslan => "Alparslan",
        SeriesPreset::MuhtesemYuzyil => "Muhteşem Yüzyıl",
        SeriesPreset::Ottoman => "General Ottoman",
        SeriesPreset::None => "None",
    }
}

pub(super) fn truncate_middle(s: &str, max_chars: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max_chars || max_chars < 6 {
        return s.to_string();
    }
    let head = (max_chars - 3) / 2;
    let tail = max_chars - 3 - head;
    let left: String = chars[..head].iter().collect();
    let right: String = chars[chars.len() - tail..].iter().collect();
    format!("{left}...{right}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{LAUNCHER_SIZE, LauncherPage};
    use rune::{Env, Runtime};
    use std::sync::{Arc, atomic::AtomicBool};
    use vellum_core::downloads::DownloadableId;

    fn mark_ytdlp_download_active(s: &mut State) {
        s.download_running = true;
        s.download_current = Some(DownloadableId::YtDlp);
        s.download_cancel = Some(Arc::new(AtomicBool::new(false)));
        s.status = JobStatus::Running {
            stage: "Downloading yt-dlp · 34%".into(),
            progress: 0.34,
            detail: "ETA 2m 47s".into(),
        };
    }

    #[test]
    fn task_continues_while_download_controls_stay_off_the_studio_page() {
        let mut init = State::new();
        init.page = NavPage::Dashboard;
        init.onboarding_open = false;
        init.settings.show_sidebar = true;
        init.settings.show_status_bar = true;
        init.input_path.replace_text("example.mp4");
        mark_ytdlp_download_active(&mut init);

        let mut rt = Runtime::new(init, view, (1440.0, 900.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("dash-url-install").is_some());
        assert!(rt.find("status-running").is_some());

        rt.click("nav-studio");
        rt.frame(0.016);
        assert_eq!(rt.state.page, NavPage::Studio);
        assert!(rt.state.download_running);
        assert!(!rt.state.download_cancel_requested());
        assert!(rt.find("hdr-cancel-dl").is_none());
        assert!(rt.find("dl-cancel").is_none());
        assert!(rt.find("status-running").is_none());
        assert!(rt.find("studio-processing").is_none());

        rt.click("status-background-download");
        rt.frame(0.016);
        assert_eq!(rt.state.page, NavPage::Downloads);
        assert!(rt.find("status-running").is_some());
        rt.click("dl-cancel");
        assert!(rt.state.download_cancel_requested());
    }

    #[test]
    fn compact_setup_keeps_its_download_controls() {
        let mut init = State::new_launcher();
        init.show_launcher_page(LauncherPage::Setup);
        mark_ytdlp_download_active(&mut init);
        init.download_current = Some(DownloadableId::WhisperTurbo);

        let mut rt = Runtime::new(init, view, LAUNCHER_SIZE, Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("dl-cancel").is_some());
        assert!(rt.find("status-running").is_some());
    }
}
