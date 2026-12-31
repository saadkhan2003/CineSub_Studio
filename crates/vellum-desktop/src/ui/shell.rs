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
use crate::state::{ActiveSplitter, JobStatus, NavPage, State};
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
        .child(top_header(s, &p))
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

    if s.close_confirm_open {
        root = root.child(unsaved_close_confirm_overlay(s, &p));
    }

    if let Some(target) = s.pending_navigation {
        root = root.child(unsaved_settings_navigation_overlay(s, &p, target));
    }

    if let Some((scrim, popover)) = notifications_overlay(s, &p) {
        root = root.child(scrim).child(popover);
    }

    root
}

// ─── Top Header ───────────────────────────────────────────────────────────────

fn top_header(s: &State, p: &Palette) -> El {
    let running = s.is_running();
    let ready = s.models_ready();
    let has_media = !s.input_path.text.trim().is_empty();
    let file_name = s.active_filename();

    let show_media_pickers = !matches!(
        s.page,
        NavPage::Settings | NavPage::Downloads | NavPage::Dashboard
    );
    let show_pipeline_chips = matches!(s.page, NavPage::Studio | NavPage::BatchQueue);
    let show_save_actions = matches!(
        s.page,
        NavPage::Studio
            | NavPage::SyncTiming
            | NavPage::EditQc
            | NavPage::CompareMerge
            | NavPage::Translator
            | NavPage::AssaDesigner
            | NavPage::ExportBurn
    ) && (!s.segments.is_empty() || s.dirty);
    let show_transcribe_cta = matches!(s.page, NavPage::Studio | NavPage::BatchQueue);

    let file_chip = row()
        .key("header-file-chip")
        .h(p.sz(30.0))
        .max_w(p.sz(if s.page == NavPage::Studio {
            176.0
        } else {
            230.0
        }))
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
                    truncate_middle(&file_name, if s.page == NavPage::Studio { 18 } else { 28 })
                } else {
                    "Open media…".to_string()
                })
                .font(p.font_mono_sm())
                .color(if has_media { p.fg } else { p.fg_muted }),
            ),
        );

    let loc = s.settings.ui_locale;
    let unsaved = s.has_unsaved_changes();
    let save_word = crate::i18n::t(loc, "btn.save");
    let save_label = if unsaved {
        format!("{save_word} •")
    } else {
        save_word.to_string()
    };
    let show_global_save =
        unsaved || show_save_actions || !matches!(s.page, NavPage::Dashboard | NavPage::Downloads);
    let start_label = if running {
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
        bar = bar
            .child(
                ui::button_sm_icon(
                    p,
                    "hdr-open-vid",
                    Icon::FolderOpen,
                    crate::i18n::t(loc, "btn.media"),
                    BtnVariant::Outline,
                )
                .on_press(|s: &mut State| s.start_file_picker(false, false)),
            )
            .child(
                ui::button_sm_icon(
                    p,
                    "hdr-open-srt",
                    Icon::Subtitles,
                    crate::i18n::t(loc, "btn.subs"),
                    BtnVariant::Ghost,
                )
                .on_press(|s: &mut State| s.start_file_picker(true, false)),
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

    if unsaved {
        bar = bar.child(ui::badge(
            p,
            crate::i18n::t(loc, "badge.unsaved"),
            BadgeVariant::Warning,
        ));
    }

    if show_global_save {
        let is_sub_page = matches!(
            s.page,
            NavPage::Studio | NavPage::SyncTiming | NavPage::EditQc | NavPage::CompareMerge
        );
        let has_segs = !s.segments.is_empty();
        let page_title = s.page.title();
        bar = bar.child(
            ui::button_sm_icon(
                p,
                "hdr-save-tr",
                Icon::Save,
                save_label,
                if unsaved {
                    BtnVariant::Primary
                } else {
                    BtnVariant::Outline
                },
            )
            .help("Save changes permanently (Ctrl+S)")
            .on_press(move |s: &mut State| {
                if is_sub_page && has_segs {
                    s.export_current(s.settings.output_format);
                } else {
                    s.save_all_changes(page_title);
                }
            }),
        );
        if show_save_actions && s.has_translations() {
            bar = bar.child(
                ui::button_sm(
                    p,
                    "hdr-save-lang",
                    format!("Save {}", s.settings.target_lang.code().to_uppercase()),
                    BtnVariant::AccentSoft,
                )
                .on_press(|s: &mut State| s.export_translated_srt()),
            );
        }
    }

    if s.ai_running {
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
    } else if s.download_running {
        bar = bar.child(
            ui::button(p, "hdr-cancel-dl", "Cancel DL", BtnVariant::Destructive)
                .on_press(|s: &mut State| s.cancel_download()),
        );
    } else if show_transcribe_cta {
        bar = bar.child(
            ui::button_icon(
                p,
                "hdr-primary-run",
                Icon::Play,
                start_label,
                if running || !ready {
                    BtnVariant::Disabled
                } else {
                    BtnVariant::Primary
                },
            )
            .on_press(|s: &mut State| s.start_transcription()),
        );
    }

    if s.page == NavPage::Studio {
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

    bar = bar.child(notifications_bell_button(s, p));

    bar
}

// ─── Shared Helpers ───────────────────────────────────────────────────────────

pub(super) fn job_status_banner(s: &State, p: &Palette) -> Option<El> {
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
                .child(text(detail).font(p.font_mono_sm()).color(p.fg_muted)),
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
    let msg = match &s.status {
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
    };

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
        .child(
            text(truncate_middle(&msg, 90))
                .font(p.font_small())
                .color(p.fg_secondary),
        )
        .child(spacer())
        .child(tour_ctrl)
        .child(el().w(1.0).h(12.0).fill(p.border))
        .child(shortcuts_ctrl)
        .child(el().w(1.0).h(12.0).fill(p.border))
        .child(theme_ctrl)
        .child(el().w(1.0).h(12.0).fill(p.border))
        .child(zoom_ctrl)
}

fn drop_overlay(p: &Palette) -> El {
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
                    text("Drop Video, Audio, Subtitles, or Logo")
                        .font(p.font_h1())
                        .color(p.fg),
                ),
        )
}

fn unsaved_close_confirm_overlay(s: &State, p: &Palette) -> El {
    let mut summary_parts = Vec::new();
    if s.dirty {
        summary_parts.push("active project / subtitles");
    }
    if s.settings_dirty {
        summary_parts.push("studio settings");
    }
    let what = if summary_parts.is_empty() {
        "unsaved changes".to_string()
    } else {
        summary_parts.join(" and ")
    };

    let card = col()
        .key("close-confirm-card")
        .w(p.sz(440.0))
        .padding(22.0)
        .gap(14.0)
        .radius(20.0)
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
                .child(
                    text(crate::i18n::t(s.settings.ui_locale, "dlg.unsaved.title"))
                        .font(p.font_h2())
                        .color(p.fg),
                ),
        )
        .child(
            text(format!(
                "You have unsaved changes in {what}. Save permanently before closing Vellum?"
            ))
            .font(p.font_body())
            .color(p.fg_secondary)
            .w_full()
            .wrap(),
        )
        .child(
            row()
                .w_full()
                .pt(4.0)
                .gap(8.0)
                .center_y()
                .child(
                    ui::button_sm(
                        p,
                        "close-cfm-discard",
                        crate::i18n::t(s.settings.ui_locale, "btn.discard_close"),
                        BtnVariant::Destructive,
                    )
                    .on_press(|s: &mut State, tx: &mut Tx| {
                        s.dirty = false;
                        s.settings_dirty = false;
                        s.close_confirm_open = false;
                        tx.close_window();
                    }),
                )
                .child(spacer())
                .child(
                    ui::button_sm(
                        p,
                        "close-cfm-cancel",
                        crate::i18n::t(s.settings.ui_locale, "btn.cancel"),
                        BtnVariant::Outline,
                    )
                    .on_press(|s: &mut State| {
                        s.close_confirm_open = false;
                    }),
                )
                .child(
                    ui::button_sm(
                        p,
                        "close-cfm-save",
                        crate::i18n::t(s.settings.ui_locale, "btn.save_close"),
                        BtnVariant::Primary,
                    )
                    .on_press(|s: &mut State, tx: &mut Tx| {
                        if !s.segments.is_empty()
                            && matches!(
                                s.page,
                                NavPage::Studio
                                    | NavPage::SyncTiming
                                    | NavPage::EditQc
                                    | NavPage::CompareMerge
                            )
                        {
                            s.export_current(s.settings.output_format);
                        } else {
                            s.save_all_changes("workspace");
                        }
                        s.close_confirm_open = false;
                        tx.close_window();
                    }),
                ),
        );

    el().key("close-confirm-backdrop")
        .w_full()
        .h_full()
        .fill(ui::rgba(0, 0, 0, if p.is_light { 0.28 } else { 0.56 }))
        .center()
        .on_press(|s: &mut State| {
            s.close_confirm_open = false;
        })
        .child(card)
}

fn unsaved_settings_navigation_overlay(_s: &State, p: &Palette, target: NavPage) -> El {
    let card = col()
        .key("settings-navigation-confirm-card")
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
                .child(text("Unsaved settings").font(p.font_h2()).color(p.fg)),
        )
        .child(
            text(format!(
                "Save your changes before opening {}?",
                target.title()
            ))
            .font(p.font_body())
            .color(p.fg_secondary)
            .w_full()
            .wrap(),
        )
        .child(
            row()
                .w_full()
                .pt(4.0)
                .gap(8.0)
                .center_y()
                .child(
                    ui::button_sm(
                        p,
                        "settings-nav-discard",
                        "Discard",
                        BtnVariant::Destructive,
                    )
                    .on_press(|s: &mut State| s.resolve_settings_navigation(false)),
                )
                .child(spacer())
                .child(
                    ui::button_sm(p, "settings-nav-stay", "Stay", BtnVariant::Outline)
                        .on_press(|s: &mut State| s.cancel_settings_navigation()),
                )
                .child(
                    ui::button_sm(
                        p,
                        "settings-nav-save",
                        "Save & Continue",
                        BtnVariant::Primary,
                    )
                    .on_press(|s: &mut State| s.resolve_settings_navigation(true)),
                ),
        );

    el().key("settings-navigation-confirm-backdrop")
        .w_full()
        .h_full()
        .center()
        .fill(Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.58,
        })
        .on_press(|s: &mut State| s.cancel_settings_navigation())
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
