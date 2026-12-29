use super::icons::{Icon, icon_el};
use super::shell::{short_preset_name, truncate_middle};
use crate::i18n::t;
use crate::shadcn::{self as ui, Palette};
use crate::state::{JobStatus, NavPage, QueueItemStatus, State, shorten_gpu};
use rune::tok::motion;
use rune::{Color, Cursor, El, ScrollSpec, SurfaceFit, col, el, row, spacer, text};

/// Distinct visual categories for sidebar indicators so real notifications
/// have an unmistakable elevated alert style separate from passive counts.
#[derive(Clone)]
enum SidebarBadge {
    /// Actionable notification (QC issues, missing models, failed queue items,
    /// unknown episode names, or available app update).
    Notification { label: String, urgent: bool },
    /// Live running job or active overlay/feature (Logo/Mosaic ON, downloading, burning, AI).
    Live { label: String, emerald: bool },
    /// Quiet passive metadata count (cues, shot cuts, compare cues, queued items).
    Count(String),
    /// Subtle green readiness badge (3/3 models ready).
    Ready,
    /// Unsaved settings indicator dot.
    UnsavedDot,
}

struct SidebarAlert {
    title: String,
    subtitle: String,
    target: NavPage,
    urgent: bool,
}

pub(super) fn left_sidebar(s: &State, p: &Palette) -> El {
    let alerts = collect_sidebar_alerts(s);
    let alert_count = alerts.len();
    let has_urgent = alerts.iter().any(|a| a.urgent);

    let brand = sidebar_brand_header(s, p, alert_count, has_urgent);
    let project_card = sidebar_project_card(s, p);

    // ── Semantic Badges & Notifications ──────────────────────────────────────
    let transcribing = matches!(s.status, JobStatus::Running { .. })
        && !s.ai_running
        && !s.burn_running
        && !s.download_running
        && !s
            .queue
            .iter()
            .any(|q| matches!(q.status, QueueItemStatus::Running { .. }));

    let studio_badge = if transcribing {
        Some(SidebarBadge::Live {
            label: "RUN".to_string(),
            emerald: false,
        })
    } else if !s.segments.is_empty() {
        Some(SidebarBadge::Count(format!("{}", s.segments.len())))
    } else {
        None
    };

    let q_failed = s
        .queue
        .iter()
        .filter(|q| matches!(q.status, QueueItemStatus::Failed(_)))
        .count();
    let q_running = s
        .queue
        .iter()
        .any(|q| matches!(q.status, QueueItemStatus::Running { .. }));
    let q_badge = if q_failed > 0 {
        Some(SidebarBadge::Notification {
            label: format!("!{q_failed}"),
            urgent: true,
        })
    } else if q_running {
        Some(SidebarBadge::Live {
            label: format!("{}", s.queue.len()),
            emerald: false,
        })
    } else if !s.queue.is_empty() {
        Some(SidebarBadge::Count(format!("{}", s.queue.len())))
    } else {
        None
    };

    let active_blurs = s.settings.blur_masks.iter().filter(|m| m.enabled).count();
    let logo_on = s.settings.logo.enabled && !s.settings.logo.logo_path.trim().is_empty();
    let logo_badge = if logo_on && active_blurs > 0 {
        Some(SidebarBadge::Live {
            label: format!("+{active_blurs}"),
            emerald: true,
        })
    } else if active_blurs > 0 {
        Some(SidebarBadge::Live {
            label: format!("{active_blurs}"),
            emerald: true,
        })
    } else if logo_on {
        Some(SidebarBadge::Live {
            label: "ON".to_string(),
            emerald: true,
        })
    } else {
        None
    };

    let export_badge = if s.burn_running {
        Some(SidebarBadge::Live {
            label: "LIVE".to_string(),
            emerald: false,
        })
    } else {
        None
    };

    let shot_badge = if s.shot_changes_ms.is_empty() {
        None
    } else {
        Some(SidebarBadge::Count(format!("{}", s.shot_changes_ms.len())))
    };

    let qc_issues = s.qc_report().total_issues;
    let qc_badge = if qc_issues > 0 {
        Some(SidebarBadge::Notification {
            label: format!("{qc_issues}"),
            urgent: qc_issues >= 5,
        })
    } else {
        None
    };

    let compare_badge = if s.compare_segments.is_empty() {
        None
    } else {
        Some(SidebarBadge::Count(format!("{}", s.compare_segments.len())))
    };

    let translator_badge = if s.ai_running {
        Some(SidebarBadge::Live {
            label: "AI".to_string(),
            emerald: false,
        })
    } else {
        None
    };

    let glossary_badge = if s.cast_fetch_running || s.scout_running {
        Some(SidebarBadge::Live {
            label: "…".to_string(),
            emerald: false,
        })
    } else if !s.scouted_candidates.is_empty() {
        Some(SidebarBadge::Notification {
            label: format!("{}", s.scouted_candidates.len()),
            urgent: false,
        })
    } else {
        None
    };

    let models_ready = s.deps.core_models_ready();
    let dl_badge = if s.download_running {
        Some(SidebarBadge::Live {
            label: "↓".to_string(),
            emerald: false,
        })
    } else if models_ready < 3 {
        Some(SidebarBadge::Notification {
            label: format!("{models_ready}/3"),
            urgent: true,
        })
    } else {
        Some(SidebarBadge::Ready)
    };

    let settings_badge = if s.update_available.is_some() {
        Some(SidebarBadge::Notification {
            label: "UPD".to_string(),
            urgent: false,
        })
    } else if s.settings_dirty {
        Some(SidebarBadge::UnsavedDot)
    } else {
        None
    };

    let loc = s.settings.ui_locale;
    let mut nav_items = col()
        .key("sidebar-nav")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .px(9.0)
        .py(6.0)
        .gap(2.0)
        .scroll(ScrollSpec { stick_bottom: false });

    if s.sidebar_notifs_open {
        nav_items = nav_items.child(sidebar_alerts_drawer(p, &alerts));
    }

    nav_items = nav_items
        .child(sidebar_group_label(p, t(loc, "grp.workspace"), false))
        .child(sidebar_item(
            p,
            "nav-dashboard",
            Icon::Dashboard,
            t(loc, "nav.dashboard"),
            NavPage::Dashboard,
            s.page == NavPage::Dashboard,
            None,
            "⌥1",
        ))
        .child(sidebar_item(
            p,
            "nav-studio",
            Icon::Studio,
            t(loc, "nav.studio"),
            NavPage::Studio,
            s.page == NavPage::Studio,
            studio_badge,
            "⌥2",
        ))
        .child(sidebar_item(
            p,
            "nav-queue",
            Icon::BatchQueue,
            t(loc, "nav.batch"),
            NavPage::BatchQueue,
            s.page == NavPage::BatchQueue,
            q_badge,
            "⌥3",
        ))
        .child(sidebar_group_label(p, t(loc, "grp.design"), true))
        .child(sidebar_item(
            p,
            "nav-assa",
            Icon::AssaDesigner,
            t(loc, "nav.assa"),
            NavPage::AssaDesigner,
            s.page == NavPage::AssaDesigner,
            None,
            "⌥4",
        ))
        .child(sidebar_item(
            p,
            "nav-logo",
            Icon::LogoMosaic,
            t(loc, "nav.logo"),
            NavPage::LogoStudio,
            s.page == NavPage::LogoStudio,
            logo_badge,
            "⌥5",
        ))
        .child(sidebar_item(
            p,
            "nav-export-burn",
            Icon::ExportBurn,
            t(loc, "nav.export"),
            NavPage::ExportBurn,
            s.page == NavPage::ExportBurn,
            export_badge,
            "⌥6",
        ))
        .child(sidebar_group_label(p, t(loc, "grp.tools"), true))
        .child(sidebar_item(
            p,
            "nav-sync",
            Icon::SyncTiming,
            t(loc, "nav.sync"),
            NavPage::SyncTiming,
            s.page == NavPage::SyncTiming,
            shot_badge,
            "⌥7",
        ))
        .child(sidebar_item(
            p,
            "nav-edit-qc",
            Icon::EditQc,
            t(loc, "nav.qc"),
            NavPage::EditQc,
            s.page == NavPage::EditQc,
            qc_badge,
            "⌥8",
        ))
        .child(sidebar_item(
            p,
            "nav-compare-merge",
            Icon::CompareMerge,
            t(loc, "nav.compare"),
            NavPage::CompareMerge,
            s.page == NavPage::CompareMerge,
            compare_badge,
            "⌥9",
        ))
        .child(sidebar_item(
            p,
            "nav-translator",
            Icon::AiTranslate,
            t(loc, "nav.translator"),
            NavPage::Translator,
            s.page == NavPage::Translator,
            translator_badge,
            "⌥T",
        ))
        .child(sidebar_item(
            p,
            "nav-glossaries",
            Icon::Glossaries,
            t(loc, "nav.glossaries"),
            NavPage::Glossaries,
            s.page == NavPage::Glossaries,
            glossary_badge,
            "⌥G",
        ))
        .child(sidebar_group_label(p, t(loc, "grp.system"), true))
        .child(sidebar_item(
            p,
            "nav-downloads",
            Icon::Downloads,
            t(loc, "nav.downloads"),
            NavPage::Downloads,
            s.page == NavPage::Downloads,
            dl_badge,
            "⌥D",
        ))
        .child(sidebar_item(
            p,
            "nav-settings",
            Icon::Settings,
            t(loc, "nav.settings"),
            NavPage::Settings,
            s.page == NavPage::Settings,
            settings_badge,
            "⌃,",
        ));

    let footer = sidebar_footer_card(s, p);
    let base_w = s.settings.sidebar_width.max(216.0);
    let effective_width = if p.scale > 1.0 {
        (base_w * (1.0 + (p.scale - 1.0) * 0.55)).clamp(176.0, 340.0)
    } else {
        s.settings.sidebar_width
    };

    col()
        .key("left-sidebar")
        .w(effective_width)
        .h_full()
        .fill(p.sidebar)
        .child(brand)
        .child(project_card)
        .child(nav_items)
        .child(ui::separator(p))
        .child(footer)
}

fn collect_sidebar_alerts(s: &State) -> Vec<SidebarAlert> {
    let mut alerts = Vec::new();
    let qc = s.qc_report().total_issues;
    if qc > 0 {
        alerts.push(SidebarAlert {
            title: format!("{qc} Broadcast QC {}", if qc == 1 { "issue" } else { "issues" }),
            subtitle: "Overlaps, CPS or duration violations".to_string(),
            target: NavPage::EditQc,
            urgent: qc >= 5,
        });
    }
    let failed_q = s
        .queue
        .iter()
        .filter(|q| matches!(q.status, QueueItemStatus::Failed(_)))
        .count();
    if failed_q > 0 {
        alerts.push(SidebarAlert {
            title: format!("{failed_q} failed batch {}", if failed_q == 1 { "job" } else { "jobs" }),
            subtitle: "Inspect or retry in Batch Queue".to_string(),
            target: NavPage::BatchQueue,
            urgent: true,
        });
    }
    let ready = s.deps.core_models_ready();
    if ready < 3 && !s.download_running {
        alerts.push(SidebarAlert {
            title: format!("Core AI models {ready}/3 ready"),
            subtitle: "Download missing Whisper / VAD weights".to_string(),
            target: NavPage::Downloads,
            urgent: true,
        });
    }
    if !s.scouted_candidates.is_empty() {
        let n = s.scouted_candidates.len();
        alerts.push(SidebarAlert {
            title: format!("{n} new episode {}", if n == 1 { "name" } else { "names" }),
            subtitle: "Review & add to Living Series Memory".to_string(),
            target: NavPage::Glossaries,
            urgent: false,
        });
    }
    if let Some(ref rel) = s.update_available {
        alerts.push(SidebarAlert {
            title: format!("Update {} available", rel.tag_name),
            subtitle: "1-click installer ready in Settings".to_string(),
            target: NavPage::Settings,
            urgent: false,
        });
    }
    alerts
}

fn sidebar_brand_header(s: &State, p: &Palette, alert_count: usize, has_urgent: bool) -> El {
    let icon_box = if let Some(ref px) = s.brand_icon {
        el().w(p.sz(28.0))
            .h(p.sz(28.0))
            .radius(7.0)
            .clip_rounded(7.0)
            .fill(p.card)
            .border(1.0, p.border_strong)
            .pixels_fit(px, SurfaceFit::Fit)
    } else {
        el().w(p.sz(28.0))
            .h(p.sz(28.0))
            .radius(7.0)
            .center()
            .fill(p.primary)
            .child(text("C").font(p.font_brand()).color(p.primary_fg))
    };

    let bell_active = s.sidebar_notifs_open;
    let bell_bg = if bell_active {
        p.accent_soft
    } else if alert_count > 0 {
        if has_urgent {
            ui::rgba(239, 68, 68, 0.14)
        } else {
            ui::rgba(245, 158, 11, 0.14)
        }
    } else {
        Color::TRANSPARENT
    };
    let bell_border = if bell_active {
        p.accent_border
    } else if alert_count > 0 {
        if has_urgent {
            ui::rgba(248, 113, 113, 0.36)
        } else {
            ui::rgba(251, 191, 36, 0.36)
        }
    } else {
        Color::TRANSPARENT
    };
    let bell_fg = if bell_active {
        p.accent
    } else if alert_count > 0 {
        if has_urgent {
            ui::rgb(248, 113, 113)
        } else {
            ui::rgb(251, 191, 36)
        }
    } else {
        p.fg_muted
    };

    let mut bell_btn = row()
        .key("sb-bell")
        .h(p.sz(26.0))
        .px(if alert_count > 0 { 6.0 } else { 5.0 })
        .gap(4.0)
        .radius(6.0)
        .center_y()
        .cursor(Cursor::Pointer)
        .fill(bell_bg)
        .hover_fill(p.hover)
        .border(1.0, bell_border)
        .motion(motion::SNAPPY)
        .help(if alert_count > 0 {
            "Toggle active studio notifications"
        } else {
            "Notifications (all clear)"
        })
        .on_press(|s: &mut State| {
            s.sidebar_notifs_open = !s.sidebar_notifs_open;
        })
        .child(icon_el(Icon::Bell, p.sz(14.0), bell_fg));

    if alert_count > 0 {
        bell_btn = bell_btn.child(
            text(format!("{alert_count}"))
                .font(rune::tok::TextStyle::new(p.fs(9.8), 700.0).mono())
                .color(bell_fg),
        );
    }

    let collapse_btn = el()
        .key("sb-collapse")
        .w(p.sz(26.0))
        .h(p.sz(26.0))
        .radius(6.0)
        .center()
        .cursor(Cursor::Pointer)
        .hover_fill(p.hover)
        .motion(motion::SNAPPY)
        .help("Hide sidebar")
        .help_keys(["Ctrl+B"])
        .on_press(|s: &mut State| {
            s.settings.show_sidebar = false;
            let _ = s.settings.save();
        })
        .child(icon_el(Icon::PanelLeftClose, p.sz(15.0), p.fg_muted));

    row()
        .key("sidebar-brand")
        .w_full()
        .h(p.sz(54.0))
        .px(10.0)
        .gap(7.0)
        .center_y()
        .child(icon_box)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .clip_x()
                .gap(1.0)
                .child(text("CineSub").font(p.font_brand()).color(p.fg))
                .child(
                    row()
                        .gap(4.0)
                        .center_y()
                        .child(
                            el().px(4.0)
                                .py(0.5)
                                .radius(3.0)
                                .fill(p.accent_soft)
                                .child(
                                    text("PRO")
                                        .font(rune::tok::TextStyle::new(p.fs(8.0), 700.0).mono())
                                        .color(p.accent),
                                ),
                        )
                        .child(
                            text(format!("v{}", env!("CARGO_PKG_VERSION")))
                                .font(rune::tok::TextStyle::new(p.fs(9.0), 500.0).mono())
                                .color(p.fg_muted),
                        ),
                ),
        )
        .child(bell_btn)
        .child(collapse_btn)
}

fn sidebar_project_card(s: &State, p: &Palette) -> El {
    let has_media = !s.input_path.text.trim().is_empty();
    let media_title = if has_media {
        truncate_middle(&s.active_filename(), 19)
    } else {
        "Open Video / Episode…".to_string()
    };
    let series_name = short_preset_name(s.series);
    let src_code = s.settings.source_lang.short_code();
    let tgt_code = s.settings.target_lang.code().to_uppercase();

    el().key("sb-project-wrap")
        .w_full()
        .px(9.0)
        .pb(6.0)
        .child(
            row()
                .key("sb-project-card")
                .w_full()
                .px(9.0)
                .py(7.0)
                .gap(8.0)
                .center_y()
                .radius(8.0)
                .cursor(Cursor::Pointer)
                .fill(p.card)
                .hover_fill(p.hover)
                .border(1.0, p.border)
                .motion(motion::SNAPPY)
                .help("Active episode · click to open Studio or load media")
                .on_press(|s: &mut State| {
                    if s.input_path.text.trim().is_empty() {
                        s.start_file_picker(false, false);
                    } else {
                        s.open_page(NavPage::Studio);
                    }
                })
                .child(
                    el().w(p.sz(26.0))
                        .h(p.sz(26.0))
                        .radius(6.0)
                        .center()
                        .fill(if has_media { p.accent_soft } else { p.muted })
                        .border(1.0, if has_media { p.accent_border } else { p.border })
                        .child(icon_el(
                            Icon::Film,
                            p.sz(14.0),
                            if has_media { p.accent } else { p.fg_muted },
                        )),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .clip_x()
                        .gap(2.0)
                        .child(
                            text(media_title)
                                .font(rune::tok::TextStyle::new(p.fs(11.0), 600.0))
                                .color(if has_media { p.fg } else { p.fg_secondary }),
                        )
                        .child(
                            row()
                                .gap(5.0)
                                .center_y()
                                .child(
                                    el().w(5.0)
                                        .h(5.0)
                                        .radius(2.5)
                                        .fill(if has_media { p.success } else { p.fg_muted }),
                                )
                                .child(
                                    text(format!("{series_name} · {src_code}→{tgt_code}"))
                                        .font(rune::tok::TextStyle::new(p.fs(9.3), 500.0))
                                        .color(p.fg_muted),
                                ),
                        ),
                ),
        )
}

fn sidebar_alerts_drawer(p: &Palette, alerts: &[SidebarAlert]) -> El {
    let mut box_col = col()
        .key("sb-alerts-drawer")
        .w_full()
        .mb(8.0)
        .padding(8.0)
        .gap(5.0)
        .radius(8.0)
        .fill(if p.is_light {
            ui::rgb(255, 251, 235)
        } else {
            ui::rgba(245, 158, 11, 0.08)
        })
        .border(
            1.0,
            if p.is_light {
                ui::rgba(217, 119, 6, 0.30)
            } else {
                ui::rgba(251, 191, 36, 0.28)
            },
        )
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    row()
                        .gap(5.0)
                        .center_y()
                        .child(icon_el(Icon::Bell, p.sz(12.0), p.warning))
                        .child(
                            text(if alerts.is_empty() {
                                "NOTIFICATIONS".to_string()
                            } else {
                                format!("NOTIFICATIONS ({})", alerts.len())
                            })
                            .font(rune::tok::TextStyle::new(p.fs(9.2), 700.0).mono())
                            .color(p.warning),
                        ),
                )
                .child(
                    el().key("sb-alerts-close")
                        .px(4.0)
                        .py(1.0)
                        .radius(3.0)
                        .cursor(Cursor::Pointer)
                        .hover_fill(p.hover)
                        .on_press(|s: &mut State| s.sidebar_notifs_open = false)
                        .child(
                            text("×")
                                .font(rune::tok::TextStyle::new(p.fs(11.0), 700.0))
                                .color(p.fg_muted),
                        ),
                ),
        );

    if alerts.is_empty() {
        box_col = box_col.child(
            text("All clear — no active warnings or updates.")
                .font(rune::tok::TextStyle::new(p.fs(10.5), 500.0))
                .color(p.fg_muted),
        );
        return box_col;
    }

    for (idx, a) in alerts.iter().enumerate() {
        let dot_col = if a.urgent {
            ui::rgb(239, 68, 68)
        } else {
            ui::rgb(245, 158, 11)
        };
        let target = a.target;
        box_col = box_col.child(
            row()
                .key(format!("sb-alert-row-{idx}"))
                .w_full()
                .px(7.0)
                .py(5.0)
                .gap(7.0)
                .center_y()
                .radius(6.0)
                .cursor(Cursor::Pointer)
                .fill(p.card)
                .hover_fill(p.hover)
                .border(1.0, p.border)
                .motion(motion::SNAPPY)
                .on_press(move |s: &mut State| {
                    s.sidebar_notifs_open = false;
                    s.open_page(target);
                })
                .child(el().w(6.0).h(6.0).radius(3.0).fill(dot_col))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .clip_x()
                        .gap(1.0)
                        .child(
                            text(a.title.clone())
                                .font(rune::tok::TextStyle::new(p.fs(10.5), 600.0))
                                .color(p.fg),
                        )
                        .child(
                            text(a.subtitle.clone())
                                .font(rune::tok::TextStyle::new(p.fs(9.2), 400.0))
                                .color(p.fg_muted),
                        ),
                )
                .child(
                    text("›")
                        .font(rune::tok::TextStyle::new(p.fs(12.0), 700.0))
                        .color(p.fg_muted),
                ),
        );
    }

    box_col
}

fn sidebar_group_label(p: &Palette, label: &str, with_divider: bool) -> El {
    let mut wrap = col().w_full().gap(6.0);
    if with_divider {
        wrap = wrap.pt(7.0).child(
            el().w_full()
                .h(1.0)
                .mx(6.0)
                .fill(if p.is_light {
                    ui::rgba(15, 23, 42, 0.07)
                } else {
                    ui::rgba(255, 255, 255, 0.06)
                }),
        );
    }
    wrap.child(
        el().w_full().px(8.0).pt(2.0).pb(2.0).child(
            text(label)
                .font(rune::tok::TextStyle::new(p.fs(9.3), 700.0))
                .color(p.fg_muted),
        ),
    )
}

#[allow(clippy::too_many_arguments)]
fn sidebar_item(
    p: &Palette,
    key: &str,
    icon: Icon,
    label: &str,
    target: NavPage,
    active: bool,
    badge: Option<SidebarBadge>,
    shortcut: &str,
) -> El {
    let notif_meta = match &badge {
        Some(SidebarBadge::Notification { urgent, .. }) => Some(*urgent),
        _ => None,
    };

    // Distinct row surface:
    // 1. Active item -> crisp elevated card fill + glowing accent left bar
    // 2. Notification item (when inactive) -> subtle warm amber/rose tinted alert row
    // 3. Regular item -> transparent with smooth hover fill
    let (row_fill, row_hover, row_border, bar_color, icon_color, label_color) = if active {
        (
            if p.is_light {
                p.card
            } else {
                ui::rgba(99, 102, 241, 0.14)
            },
            if p.is_light {
                p.card
            } else {
                ui::rgba(99, 102, 241, 0.18)
            },
            if p.is_light {
                p.border_strong
            } else {
                ui::rgba(129, 140, 248, 0.34)
            },
            p.accent,
            p.accent,
            p.fg,
        )
    } else if let Some(urgent) = notif_meta {
        if urgent {
            (
                if p.is_light {
                    ui::rgba(239, 68, 68, 0.08)
                } else {
                    ui::rgba(239, 68, 68, 0.09)
                },
                ui::rgba(239, 68, 68, 0.15),
                ui::rgba(248, 113, 113, 0.24),
                ui::rgb(239, 68, 68),
                ui::rgb(248, 113, 113),
                p.fg,
            )
        } else {
            (
                if p.is_light {
                    ui::rgba(245, 158, 11, 0.10)
                } else {
                    ui::rgba(245, 158, 11, 0.08)
                },
                ui::rgba(245, 158, 11, 0.15),
                ui::rgba(251, 191, 36, 0.24),
                ui::rgb(245, 158, 11),
                if p.is_light {
                    ui::rgb(180, 83, 9)
                } else {
                    ui::rgb(251, 191, 36)
                },
                p.fg,
            )
        }
    } else {
        (
            Color::TRANSPARENT,
            p.hover,
            Color::TRANSPARENT,
            Color::TRANSPARENT,
            p.fg_muted,
            p.fg_secondary,
        )
    };

    let mut item = row()
        .key(key)
        .w_full()
        .h(p.sz(33.0))
        .pl(5.0)
        .pr(8.0)
        .gap(8.0)
        .center_y()
        .radius(7.0)
        .cursor(Cursor::Pointer)
        .fill(row_fill)
        .hover_fill(row_hover)
        .border(1.0, row_border)
        .motion(motion::SNAPPY)
        .on_press(move |s: &mut State| s.open_page(target))
        .child(
            el().w(3.0)
                .h(if active {
                    p.sz(17.0)
                } else if notif_meta.is_some() {
                    p.sz(10.0)
                } else {
                    p.sz(14.0)
                })
                .radius(1.5)
                .fill(bar_color),
        )
        .child(icon_el(icon, p.sz(15.5), icon_color))
        .child(
            el().grow(1.0).min_w(0.0).clip_x().child(
                text(label)
                    .font(rune::tok::TextStyle::new(
                        p.fs(12.2),
                        if active || notif_meta.is_some() {
                            600.0
                        } else {
                            500.0
                        },
                    ))
                    .color(label_color),
            ),
        );

    // Shortcuts appear ONLY while holding Ctrl (`p.reveal_shortcuts`).
    if p.reveal_shortcuts && !shortcut.is_empty() {
        item = item.child(shortcut_keycap_pill(p, shortcut));
    } else if let Some(b) = badge {
        item = item.child(render_sidebar_badge(p, b, active));
    }

    if !shortcut.is_empty() {
        let chord = shortcut.replace('⌥', "Alt+").replace('⌃', "Ctrl+");
        item = item.help(label).help_keys([chord]);
    }
    item
}

fn shortcut_keycap_pill(p: &Palette, shortcut: &str) -> El {
    el().h(p.sz(18.0))
        .px(5.0)
        .radius(4.0)
        .center()
        .fill(p.popover)
        .border(1.0, p.accent_border)
        .child(
            text(shortcut)
                .font(rune::tok::TextStyle::new(p.fs(9.5), 600.0).mono())
                .color(p.fg),
        )
}

fn render_sidebar_badge(p: &Palette, badge: SidebarBadge, active: bool) -> El {
    match badge {
        SidebarBadge::Notification { label, urgent } => {
            let (fill, border, fg, dot) = if urgent {
                (
                    ui::rgb(220, 38, 38),
                    ui::rgba(252, 165, 165, 0.55),
                    ui::rgb(255, 255, 255),
                    ui::rgb(254, 226, 226),
                )
            } else {
                (
                    ui::rgb(245, 158, 11),
                    ui::rgba(253, 224, 71, 0.55),
                    ui::rgb(20, 16, 10),
                    ui::rgb(20, 16, 10),
                )
            };
            row()
                .h(p.sz(19.0))
                .px(6.0)
                .gap(4.0)
                .radius(9.5)
                .center_y()
                .fill(fill)
                .border(1.0, border)
                .child(el().w(4.5).h(4.5).radius(2.25).fill(dot))
                .child(
                    text(label)
                        .font(rune::tok::TextStyle::new(p.fs(9.8), 700.0).mono())
                        .color(fg),
                )
        }
        SidebarBadge::Live { label, emerald } => {
            let (fill, border, fg, dot) = if emerald {
                (p.success_soft, p.success_border, p.success, p.success)
            } else {
                (p.accent_soft, p.accent_border, p.accent, p.accent)
            };
            row()
                .h(p.sz(18.0))
                .px(6.0)
                .gap(4.0)
                .radius(9.0)
                .center_y()
                .fill(fill)
                .border(1.0, border)
                .child(el().w(5.0).h(5.0).radius(2.5).fill(dot))
                .child(
                    text(label)
                        .font(rune::tok::TextStyle::new(p.fs(9.5), 700.0).mono())
                        .color(fg),
                )
        }
        SidebarBadge::Count(label) => {
            let fill = if active {
                p.accent_soft
            } else {
                p.muted
            };
            el().h(p.sz(18.0))
                .px(6.0)
                .radius(9.0)
                .center()
                .fill(fill)
                .border(1.0, if active { p.accent_border } else { p.border })
                .child(
                    text(label)
                        .font(rune::tok::TextStyle::new(p.fs(9.6), 600.0).mono())
                        .color(if active { p.accent } else { p.fg_muted }),
                )
        }
        SidebarBadge::Ready => el()
            .w(p.sz(18.0))
            .h(p.sz(18.0))
            .radius(9.0)
            .center()
            .fill(p.success_soft)
            .border(1.0, p.success_border)
            .child(
                text("✓")
                    .font(rune::tok::TextStyle::new(p.fs(10.0), 700.0))
                    .color(p.success),
            ),
        SidebarBadge::UnsavedDot => el()
            .w(p.sz(14.0))
            .h(p.sz(14.0))
            .radius(7.0)
            .center()
            .fill(p.warning_soft)
            .border(1.0, p.warning_border)
            .child(el().w(6.0).h(6.0).radius(3.0).fill(p.warning)),
    }
}

fn sidebar_footer_card(s: &State, p: &Palette) -> El {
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
    let models_all_ok = models_ok == 3;
    let src_code = s.settings.source_lang.short_code();
    let tgt_code = s.settings.target_lang.code().to_uppercase();
    let watch_on = s.settings.watch_config.enabled;

    let hardware_row = row()
        .key("sb-footer-hw")
        .w_full()
        .gap(6.0)
        .center_y()
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut State| s.open_page(NavPage::Downloads))
        .child(icon_el(
            Icon::Cpu,
            p.sz(13.5),
            if models_all_ok { p.success } else { p.warning },
        ))
        .child(
            el().grow(1.0).min_w(0.0).clip_x().child(
                text(gpu_line)
                    .font(rune::tok::TextStyle::new(p.fs(10.4), 600.0).mono())
                    .color(p.fg_secondary),
            ),
        )
        .child(
            el().h(p.sz(17.0))
                .px(5.0)
                .radius(8.0)
                .center()
                .fill(if models_all_ok {
                    p.success_soft
                } else {
                    p.warning_soft
                })
                .border(
                    1.0,
                    if models_all_ok {
                        p.success_border
                    } else {
                        p.warning_border
                    },
                )
                .child(
                    text(format!("{models_ok}/3"))
                        .font(rune::tok::TextStyle::new(p.fs(9.4), 700.0).mono())
                        .color(if models_all_ok { p.success } else { p.warning }),
                ),
        );

    let right_pill = if watch_on {
        row()
            .key("sb-footer-watch")
            .h(p.sz(17.0))
            .px(5.0)
            .gap(4.0)
            .radius(8.0)
            .center_y()
            .cursor(Cursor::Pointer)
            .fill(p.success_soft)
            .border(1.0, p.success_border)
            .on_press(|s: &mut State| s.open_page(NavPage::BatchQueue))
            .child(el().w(5.0).h(5.0).radius(2.5).fill(p.success))
            .child(
                text("Watch")
                    .font(rune::tok::TextStyle::new(p.fs(9.2), 600.0))
                    .color(p.success),
            )
    } else {
        row()
            .key("sb-footer-ctrl")
            .h(p.sz(17.0))
            .px(5.0)
            .radius(4.0)
            .center_y()
            .cursor(Cursor::Pointer)
            .hover_fill(p.hover)
            .on_press(|s: &mut State| s.shortcuts_modal_open = !s.shortcuts_modal_open)
            .child(
                text(if p.reveal_shortcuts { "Ctrl ON" } else { "Hold Ctrl" })
                    .font(rune::tok::TextStyle::new(p.fs(9.2), 600.0).mono())
                    .color(if p.reveal_shortcuts { p.accent } else { p.fg_muted }),
            )
    };

    let lang_row = row()
        .w_full()
        .gap(6.0)
        .center_y()
        .child(
            el().key("sb-footer-lang")
                .h(p.sz(17.0))
                .px(6.0)
                .radius(4.0)
                .center()
                .cursor(Cursor::Pointer)
                .fill(p.accent_soft)
                .border(1.0, p.accent_border)
                .hover_fill(p.hover)
                .on_press(|s: &mut State| s.open_page(NavPage::Translator))
                .child(
                    text(format!("{src_code} → {tgt_code}"))
                        .font(rune::tok::TextStyle::new(p.fs(9.3), 700.0).mono())
                        .color(p.accent),
                ),
        )
        .child(spacer())
        .child(right_pill);

    el().key("sidebar-footer")
        .w_full()
        .px(9.0)
        .py(8.0)
        .child(
            col()
                .w_full()
                .px(9.0)
                .py(7.0)
                .gap(6.0)
                .radius(8.0)
                .fill(p.card)
                .border(1.0, p.border)
                .child(hardware_row)
                .child(lang_row),
        )
}
