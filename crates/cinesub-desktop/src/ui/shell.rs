use super::batch_queue::page_batch_queue;
use super::cue_ai_modal::studio_single_cue_ai_overlay;
use super::dashboard::page_dashboard;
use super::dropdown::dropdown_overlay;
use super::glossaries::page_glossaries;
use super::onboarding::onboarding_overlay;
use super::studio_layouts::{page_studio, studio_layout_picker_overlay};
use super::translator::page_translator;
use super::walkthrough::walkthrough_coachmark;
use crate::i18n::t;
use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::shortcuts::{handle_global_key, shortcuts_modal_overlay};
use crate::state::{ActiveSplitter, JobStatus, NavPage, State, shorten_gpu};
use crate::ui_pages::{
    page_assa_designer, page_compare_merge, page_downloads, page_edit_qc, page_export_burn,
    page_logo_studio, page_sync_timing,
};
use crate::ui_settings::page_settings;
use cinesub_core::glossary::SeriesPreset;
use rune::tok::motion;
use rune::{
    Color, Cursor, Cx, Drag, El, Phase, ScrollSpec, SurfaceFit, Tx, WheelEvent, col, el, row,
    spacer, text,
};

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let win_size = cx.window_size();
    let mut p = Palette::from_settings(&s.settings);
    p.studio_controls = s.page == NavPage::Studio;
    p.reveal_shortcuts = p.studio_controls && s.shortcut_hints_held
        && !s.shortcuts_modal_open && !s.cue_ai_open && !s.layout_picker_open;
    if p.studio_controls {
        p.studio_key_overrides.clone_from(&s.settings.custom_shortcuts);
    }


    let main_content = match s.page {
        NavPage::Dashboard => page_dashboard(s, &p),
        NavPage::Studio => page_studio(s, &p, win_size),
        NavPage::BatchQueue => page_batch_queue(s, &p),
        NavPage::AssaDesigner => page_assa_designer(s, &p),
        NavPage::LogoStudio => page_logo_studio(s, &p),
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
                    s.settings.sidebar_width = 196.0;
                    let _ = s.settings.save();
                    return;
                }
                d.data = s.settings.sidebar_width;
                s.active_splitter = ActiveSplitter::Sidebar;
            }
            Phase::Move => {
                s.settings.sidebar_width = (d.data + d.dx).clamp(148.0, 320.0);
            }
            Phase::Up => {
                if d.cancelled {
                    s.settings.sidebar_width = d.data;
                } else {
                    let _ = s.settings.save();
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

    if let Some(dd) = dropdown_overlay(s, &p) {
        root = root.child(dd);
    }

    root
}

// ─── Left Sidebar ─────────────────────────────────────────────────────────────

fn left_sidebar(s: &State, p: &Palette) -> El {
    let icon_box = if let Some(ref px) = s.brand_icon {
        el().w(p.sz(24.0))
            .h(p.sz(24.0))
            .radius(p.r_sm)
            .clip_rounded(p.r_sm)
            .pixels_fit(px, SurfaceFit::Fit)
    } else {
        el().w(p.sz(24.0))
            .h(p.sz(24.0))
            .radius(p.r_sm)
            .center()
            .fill(p.primary)
            .child(text("D").font(p.font_label()).color(p.primary_fg))
    };

    let brand = row()
        .key("sidebar-brand")
        .w_full()
        .h(p.sz(48.0))
        .px(12.0)
        .gap(9.0)
        .center_y()
        .child(icon_box)
        .child(text("CineSub Studio").font(p.font_brand()).color(p.fg));

    let cue_badge = if s.segments.is_empty() {
        None
    } else {
        Some(format!("{}", s.segments.len()))
    };
    let q_badge = if s.queue.is_empty() {
        None
    } else {
        Some(format!("{}", s.queue.len()))
    };
    let active_blurs = s.settings.blur_masks.iter().filter(|m| m.enabled).count();
    let logo_on = s.settings.logo.enabled && !s.settings.logo.logo_path.trim().is_empty();
    let logo_badge = if logo_on && active_blurs > 0 {
        Some(format!("+{active_blurs}"))
    } else if active_blurs > 0 {
        Some(format!("{active_blurs}"))
    } else if logo_on {
        Some("ON".to_string())
    } else {
        None
    };
    let qc_issues = s.qc_report().total_issues;
    let qc_badge = if qc_issues > 0 {
        Some(format!("{qc_issues}"))
    } else {
        None
    };
    let shot_badge = if s.shot_changes_ms.is_empty() {
        None
    } else {
        Some(format!("{}", s.shot_changes_ms.len()))
    };
    let dl_badge = if s.download_running {
        Some("↓".to_string())
    } else if s.deps.core_models_ready() < 3 {
        Some(format!("{}/3", s.deps.core_models_ready()))
    } else {
        Some("✓".to_string())
    };
    let settings_badge = if s.settings_dirty {
        Some("•".to_string())
    } else {
        None
    };

    let loc = s.settings.ui_locale;
    let nav_items = col()
        .key("sidebar-nav")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(8.0)
        .gap(2.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .child(sidebar_group_label(p, t(loc, "grp.workspace")))
        .child(sidebar_item(
            p,
            "nav-dashboard",
            t(loc, "nav.dashboard"),
            NavPage::Dashboard,
            s.page == NavPage::Dashboard,
            None,
            "⌥1",
        ))
        .child(sidebar_item(
            p,
            "nav-studio",
            t(loc, "nav.studio"),
            NavPage::Studio,
            s.page == NavPage::Studio,
            cue_badge,
            "⌥2",
        ))
        .child(sidebar_item(
            p,
            "nav-queue",
            t(loc, "nav.batch"),
            NavPage::BatchQueue,
            s.page == NavPage::BatchQueue,
            q_badge,
            "⌥3",
        ))
        .child(el().pt(8.0).pb(2.0).child(sidebar_group_label(p, t(loc, "grp.design"))))
        .child(sidebar_item(
            p,
            "nav-assa",
            t(loc, "nav.assa"),
            NavPage::AssaDesigner,
            s.page == NavPage::AssaDesigner,
            None,
            "⌥4",
        ))
        .child(sidebar_item(
            p,
            "nav-logo",
            t(loc, "nav.logo"),
            NavPage::LogoStudio,
            s.page == NavPage::LogoStudio,
            logo_badge,
            "⌥5",
        ))
        .child(sidebar_item(
            p,
            "nav-export-burn",
            t(loc, "nav.export"),
            NavPage::ExportBurn,
            s.page == NavPage::ExportBurn,
            None,
            "⌥6",
        ))
        .child(el().pt(8.0).pb(2.0).child(sidebar_group_label(p, t(loc, "grp.tools"))))
        .child(sidebar_item(
            p,
            "nav-sync",
            t(loc, "nav.sync"),
            NavPage::SyncTiming,
            s.page == NavPage::SyncTiming,
            shot_badge,
            "⌥7",
        ))
        .child(sidebar_item(
            p,
            "nav-edit-qc",
            t(loc, "nav.qc"),
            NavPage::EditQc,
            s.page == NavPage::EditQc,
            qc_badge,
            "⌥8",
        ))
        .child(sidebar_item(
            p,
            "nav-compare-merge",
            t(loc, "nav.compare"),
            NavPage::CompareMerge,
            s.page == NavPage::CompareMerge,
            if s.compare_segments.is_empty() {
                None
            } else {
                Some(format!("{}", s.compare_segments.len()))
            },
            "⌥9",
        ))
        .child(sidebar_item(
            p,
            "nav-translator",
            t(loc, "nav.translator"),
            NavPage::Translator,
            s.page == NavPage::Translator,
            None,
            "⌥T",
        ))
        .child(sidebar_item(
            p,
            "nav-glossaries",
            t(loc, "nav.glossaries"),
            NavPage::Glossaries,
            s.page == NavPage::Glossaries,
            None,
            "⌥G",
        ))
        .child(el().pt(8.0).pb(2.0).child(sidebar_group_label(p, t(loc, "grp.system"))))
        .child(sidebar_item(
            p,
            "nav-downloads",
            t(loc, "nav.downloads"),
            NavPage::Downloads,
            s.page == NavPage::Downloads,
            dl_badge,
            "⌥D",
        ))
        .child(sidebar_item(
            p,
            "nav-settings",
            t(loc, "nav.settings"),
            NavPage::Settings,
            s.page == NavPage::Settings,
            settings_badge,
            "⌃,",
        ));

    let gpu_line = s
        .sys_info
        .gpus
        .first()
        .map(|g| {
            let short = shorten_gpu(&g.name)
                .replace("Radeon Vulkan", "Vulkan")
                .replace("GeForce ", "")
                .replace("NVIDIA ", "");
            format!("{} · {:.1}G", short, g.free_mb as f32 / 1024.0)
        })
        .unwrap_or_else(|| format!("CPU · {}T", s.sys_info.cpu_threads));
    let models_ok = s.ready_model_count();

    let footer = row()
        .key("sidebar-footer")
        .w_full()
        .px(12.0)
        .py(9.0)
        .gap(8.0)
        .center_y()
        .justify_between()
        .clip_x()
        .child(
            el().grow(1.0).min_w(0.0).clip_x().child(
                text(gpu_line).font(p.font_mono_sm()).color(p.fg_secondary),
            ),
        )
        .child(
            text(format!("{models_ok}/3"))
                .font(p.font_mono_sm())
                .color(if models_ok == 3 {
                    p.success
                } else {
                    p.warning
                }),
        );

    col()
        .key("left-sidebar")
        .w(s.settings.sidebar_width)
        .h_full()
        .fill(p.sidebar)
        .child(brand)
        .child(ui::separator(p))
        .child(nav_items)
        .child(ui::separator(p))
        .child(footer)
}

fn sidebar_group_label(p: &Palette, label: &str) -> El {
    el().w_full()
        .px(10.0)
        .py(3.0)
        .child(text(label).font(p.font_micro()).color(p.fg_muted))
}

fn sidebar_item(
    p: &Palette,
    key: &str,
    label: &str,
    target: NavPage,
    active: bool,
    count_text: Option<String>,
    shortcut: &str,
) -> El {
    let mut item = row()
        .key(key)
        .w_full()
        .h(p.sz(31.0))
        .px(9.0)
        .gap(6.0)
        .center_y()
        .radius(p.r_sm)
        .cursor(Cursor::Pointer)
        .fill(if active {
            p.selected
        } else {
            Color::TRANSPARENT
        })
        .hover_fill(if active { p.selected } else { p.hover })
        .border(1.0, if active { p.border } else { Color::TRANSPARENT })
        .motion(motion::SNAPPY)
        .on_press(move |s: &mut State| s.open_page(target))
        .child(
            el().w(2.0)
                .h(p.sz(14.0))
                .fill(if active { p.accent } else { Color::TRANSPARENT }),
        )
        .child(
            el().grow(1.0).min_w(0.0).clip_x().child(
                text(label)
                    .font(p.font_label())
                    .color(if active { p.fg } else { p.fg_secondary }),
            ),
        );

    if let Some(c) = count_text {
        item = item.child(
            text(c)
                .font(p.font_mono_sm())
                .color(if active { p.accent } else { p.fg_muted }),
        );
    } else if !p.studio_controls && !shortcut.is_empty() && p.scale < 1.25 {
        item = item.child(
            text(shortcut)
                .font(p.font_micro())
                .color(ui::rgba(113, 122, 140, if p.is_light { 0.65 } else { 0.55 })),
        );
    }
    if p.studio_controls && !shortcut.is_empty() {
        let chord = shortcut.replace('⌥', "Alt+").replace('⌃', "Ctrl+");
        if p.reveal_shortcuts {
            item = item.child(ui::kbd_sm(p, shortcut));
        }
        item = item.help(label).help_keys([chord]);
    }
    item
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
        .h(p.sz(28.0))
        .px(10.0)
        .gap(6.0)
        .center_y()
        .radius(p.r_sm)
        .fill(p.card)
        .border(1.0, p.border)
        .cursor(Cursor::Pointer)
        .hover_fill(p.hover)
        .on_press(move |s: &mut State| {
            if s.input_path.text.trim().is_empty() {
                s.start_file_picker(false, false);
            } else {
                s.page = NavPage::Studio;
            }
        })
        .child(
            el().w(6.0)
                .h(6.0)
                .radius(3.0)
                .fill(if has_media { p.success } else { p.fg_muted }),
        )
        .child(
            text(if has_media {
                truncate_middle(&file_name, 30)
            } else {
                "Open media…".to_string()
            })
            .font(p.font_mono_sm())
            .color(if has_media { p.fg } else { p.fg_muted }),
        );

    let save_label = if s.dirty { "Save •" } else { "Save" };
    let start_label = if running {
        "Working..."
    } else if !ready {
        "No Models"
    } else {
        "▶ Transcribe"
    };

    let mut bar = row()
        .key("top-header")
        .w_full()
        .h(p.sz(48.0))
        .px(14.0)
        .gap(8.0)
        .center_y()
        .fill(p.bg)
        .child(
            ui::button_sm(p, "hdr-toggle-sb", "☰", BtnVariant::Ghost).on_press(|s: &mut State| {
                s.settings.show_sidebar = !s.settings.show_sidebar;
                let _ = s.settings.save();
            }),
        )
        .child(text(s.page.title()).font(p.font_h2()).color(p.fg));

    if !matches!(s.page, NavPage::Settings | NavPage::Downloads) {
        bar = bar
            .child(el().w(1.0).h(16.0).fill(p.border))
            .child(file_chip);
    }

    if show_media_pickers {
        bar = bar
            .child(
                ui::button_sm_kbd(p, "hdr-open-vid", "Media", "⌃O", BtnVariant::Outline)
                    .on_press(|s: &mut State| s.start_file_picker(false, false)),
            )
            .child(
                ui::button_sm(p, "hdr-open-srt", "Subs", BtnVariant::Ghost)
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
                    if s.settings.separate_vocals {
                        "Vocal-Sep ON"
                    } else {
                        "Fast (GPU)"
                    },
                    if s.settings.separate_vocals {
                        BtnVariant::AccentSoft
                    } else {
                        BtnVariant::Outline
                    },
                )
                .on_press(|s: &mut State| {
                    s.settings.separate_vocals = !s.settings.separate_vocals;
                    let _ = s.settings.save();
                    s.toast = Some(if s.settings.separate_vocals {
                        "Vocal-Sep ON — isolates singing & ♪ lyrics (6-core fast mode)".to_string()
                    } else {
                        "Fast GPU Mode — skips Stage 1 Kim_Vocal_2 (4–8× realtime on Vulkan)"
                            .to_string()
                    });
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
                    s.page = NavPage::Glossaries;
                }),
            );
    }

    bar = bar.child(spacer());

    if show_save_actions {
        bar = bar.child(
            ui::button_sm_kbd(p, "hdr-save-tr", save_label, "⌃S", BtnVariant::Outline)
                .on_press(|s: &mut State| s.export_current(s.settings.output_format)),
        );
        if s.has_translations() {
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
            ui::button_kbd(
                p,
                "hdr-primary-run",
                start_label,
                "F5",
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
                ui::button_sm_kbd(
                    p,
                    "hdr-studio-layouts",
                    format!("⊞ L{}/9", s.settings.studio_layout.number()),
                    "⌃L",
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
                ui::button_sm(
                    p,
                    "hdr-toggle-panel",
                    if s.settings.show_right_panel {
                        "Inspector"
                    } else {
                        "+ Inspector"
                    },
                    if s.settings.show_right_panel {
                        BtnVariant::Ghost
                    } else {
                        BtnVariant::Outline
                    },
                )
                .on_press(|s: &mut State| {
                    s.settings.show_right_panel = !s.settings.show_right_panel;
                    let _ = s.settings.save();
                }),
            );
    }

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
        JobStatus::Error(err) => Some(ui::alert(
            p,
            "status-err",
            "Error",
            err.as_str(),
            BadgeVariant::Destructive,
        )),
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
                JobStatus::Error(e) => Some(e.clone()),
            })
            .unwrap_or_default(),
    };

    let dot_color = match &s.status {
        JobStatus::Idle => p.fg_muted,
        JobStatus::Running { .. } => p.accent,
        JobStatus::Done { .. } => p.success,
        JobStatus::Error(_) => p.destructive,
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
        .child(
            ui::studio_control(p, el().key("st-zm-out")
                .px(5.0)
                .py(2.0)
                .radius(2.0)
                .cursor(Cursor::Pointer)
                .hover_fill(p.hover)
                .on_press(|s: &mut State| s.adjust_zoom(-1))
                .child(text("−").font(p.font_mono_sm()).color(p.fg_muted)), "st-zm-out"),
        )
        .child(
            ui::studio_control(p, el().key("st-zm-rst")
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
                ), "st-zm-rst"),
        )
        .child(
            ui::studio_control(p, el().key("st-zm-in")
                .px(5.0)
                .py(2.0)
                .radius(2.0)
                .cursor(Cursor::Pointer)
                .hover_fill(p.hover)
                .on_press(|s: &mut State| s.adjust_zoom(1))
                .child(text("+").font(p.font_mono_sm()).color(p.fg_muted)), "st-zm-in"),
        );

    let theme_ctrl = ui::studio_control(p, el()
        .key("st-theme")
        .px(6.0)
        .py(2.0)
        .radius(2.0)
        .cursor(Cursor::Pointer)
        .hover_fill(p.hover)
        .on_press(|s: &mut State| s.toggle_theme())
        .child(
            text(if p.is_light { "Dark" } else { "Light" })
                .font(p.font_mono_sm())
                .color(p.fg_secondary),
        ), "st-theme");

    let tour_ctrl = ui::studio_control(p, row()
        .key("st-tour")
        .px(6.0)
        .py(2.0)
        .gap(4.0)
        .center_y()
        .radius(2.0)
        .cursor(Cursor::Pointer)
        .hover_fill(p.hover)
        .on_press(|s: &mut State| {
            if s.walkthrough_active {
                s.finish_walkthrough_tour();
            } else {
                s.start_walkthrough_tour();
            }
        })
        .child(
            text(if s.walkthrough_active { "End Tour" } else { "Tour" })
                .font(p.font_mono_sm())
                .color(if s.walkthrough_active { p.accent } else { p.fg_secondary }),
        ), "st-tour");

    let shortcuts_ctrl = ui::studio_control(p, row()
        .key("st-shortcuts")
        .px(6.0)
        .py(2.0)
        .gap(4.0)
        .center_y()
        .radius(2.0)
        .cursor(Cursor::Pointer)
        .hover_fill(p.hover)
        .on_press(|s: &mut State| s.shortcuts_modal_open = !s.shortcuts_modal_open)
        .child(text("Shortcuts").font(p.font_mono_sm()).color(p.fg_secondary))
        .child(ui::kbd_sm(p, "?")), "st-shortcuts");

    row()
        .key("bottom-bar")
        .w_full()
        .h(p.sz(28.0))
        .px(14.0)
        .gap(8.0)
        .center_y()
        .fill(p.sidebar)
        .child(el().w(6.0).h(6.0).radius(1.0).fill(dot_color))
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
                .child(text("Drop Video, Audio, Subtitles, or Logo").font(p.font_h1()).color(p.fg)),
        )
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
