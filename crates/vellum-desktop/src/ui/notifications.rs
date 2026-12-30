use super::icons::{Icon, icon_el};
use crate::shadcn::{self as ui, BtnVariant, Palette};
use crate::state::{NavPage, NotifLevel, QueueItemStatus, SettingsTab, State};
use rune::tok::motion;
use rune::{Color, Cursor, El, ScrollSpec, col, el, row, spacer, text};

struct LiveAlert {
    dismiss_key: &'static str,
    icon: Icon,
    title: String,
    subtitle: String,
    target: NavPage,
    settings_tab: Option<SettingsTab>,
    severity: NotifLevel,
    action_label: Option<&'static str>,
    action_variant: BtnVariant,
    progress: Option<f32>,
}

fn collect_live_alerts(s: &State) -> Vec<LiveAlert> {
    let mut alerts = Vec::new();

    if let Some(ref rel) = s.update_available {
        if s.update_downloading || !s.dismissed_live_alerts.contains("update") {
            if s.update_downloading {
                alerts.push(LiveAlert {
                    dismiss_key: "update",
                    icon: Icon::Downloads,
                    title: format!("Downloading Vellum {}", rel.tag_name),
                    subtitle: s.update_status.clone().unwrap_or_else(|| {
                        format!(
                            "{:.0}% downloaded · {}",
                            s.update_download_pct * 100.0,
                            rel.asset_name
                        )
                    }),
                    target: NavPage::Settings,
                    settings_tab: Some(SettingsTab::Paths),
                    severity: NotifLevel::Info,
                    action_label: Some("Cancel"),
                    action_variant: BtnVariant::Destructive,
                    progress: Some(s.update_download_pct),
                });
            } else if let Some(ref path) = s.update_downloaded_path {
                alerts.push(LiveAlert {
                    dismiss_key: "update",
                    icon: Icon::Downloads,
                    title: format!("Update {} ready", rel.tag_name),
                    subtitle: format!("Installer saved to {}", path.display()),
                    target: NavPage::Settings,
                    settings_tab: Some(SettingsTab::Paths),
                    severity: NotifLevel::Success,
                    action_label: Some("Open Folder"),
                    action_variant: BtnVariant::AccentSoft,
                    progress: Some(1.0),
                });
            } else {
                alerts.push(LiveAlert {
                    dismiss_key: "update",
                    icon: Icon::Downloads,
                    title: format!("Update {} available", rel.tag_name),
                    subtitle: format!("{} · downloads to ~/Downloads", rel.asset_name),
                    target: NavPage::Settings,
                    settings_tab: Some(SettingsTab::Paths),
                    severity: NotifLevel::Info,
                    action_label: Some("Download"),
                    action_variant: BtnVariant::AccentSoft,
                    progress: None,
                });
            }
        }
    }

    if (s.dirty || s.settings_dirty) && !s.dismissed_live_alerts.contains("unsaved") {
        let what = match (s.dirty, s.settings_dirty) {
            (true, true) => "Subtitles & settings have unsaved changes",
            (true, false) => "Active subtitle project has unsaved edits",
            _ => "Studio settings have unsaved changes",
        };
        alerts.push(LiveAlert {
            dismiss_key: "unsaved",
            icon: Icon::Save,
            title: "Unsaved changes".to_string(),
            subtitle: what.to_string(),
            target: s.page,
            settings_tab: None,
            severity: NotifLevel::Warning,
            action_label: Some("Save"),
            action_variant: BtnVariant::AccentSoft,
            progress: None,
        });
    }

    let qc = s.qc_report().total_issues;
    if qc > 0 && !s.dismissed_live_alerts.contains("qc") {
        alerts.push(LiveAlert {
            dismiss_key: "qc",
            icon: Icon::EditQc,
            title: format!(
                "{qc} Broadcast QC {}",
                if qc == 1 { "issue" } else { "issues" }
            ),
            subtitle: "Overlaps, CPS, or duration violations".to_string(),
            target: NavPage::EditQc,
            settings_tab: None,
            severity: if qc >= 5 {
                NotifLevel::Error
            } else {
                NotifLevel::Warning
            },
            action_label: Some("Fix QC"),
            action_variant: BtnVariant::AccentSoft,
            progress: None,
        });
    }

    let failed_q = s
        .queue
        .iter()
        .filter(|q| matches!(q.status, QueueItemStatus::Failed(_)))
        .count();
    if failed_q > 0 && !s.dismissed_live_alerts.contains("queue_fail") {
        alerts.push(LiveAlert {
            dismiss_key: "queue_fail",
            icon: Icon::BatchQueue,
            title: format!(
                "{failed_q} failed batch {}",
                if failed_q == 1 { "job" } else { "jobs" }
            ),
            subtitle: "Inspect logs or retry in Batch Queue".to_string(),
            target: NavPage::BatchQueue,
            settings_tab: None,
            severity: NotifLevel::Error,
            action_label: None,
            action_variant: BtnVariant::AccentSoft,
            progress: None,
        });
    }

    let ready = s.deps.core_models_ready();
    let setup_issue = s.transcription_setup_issue();
    if (ready < 3 || setup_issue.is_some())
        && !s.download_running
        && !s.dismissed_live_alerts.contains("models")
    {
        alerts.push(LiveAlert {
            dismiss_key: "models",
            icon: Icon::Downloads,
            title: setup_issue.map_or_else(
                || format!("Core AI models {ready}/3 ready"),
                |issue| issue.title().into(),
            ),
            subtitle: "Review model and media tool setup".into(),
            target: NavPage::Downloads,
            settings_tab: None,
            severity: NotifLevel::Error,
            action_label: Some("Setup"),
            action_variant: BtnVariant::AccentSoft,
            progress: None,
        });
    }

    if !s.scouted_candidates.is_empty() && !s.dismissed_live_alerts.contains("scout") {
        let n = s.scouted_candidates.len();
        alerts.push(LiveAlert {
            dismiss_key: "scout",
            icon: Icon::Glossaries,
            title: format!("{n} new episode {}", if n == 1 { "name" } else { "names" }),
            subtitle: "Review & add to Living Series Memory".to_string(),
            target: NavPage::Glossaries,
            settings_tab: None,
            severity: NotifLevel::Info,
            action_label: None,
            action_variant: BtnVariant::AccentSoft,
            progress: None,
        });
    }

    alerts
}

fn level_colors(p: &Palette, lvl: NotifLevel) -> (Color, Color) {
    match lvl {
        NotifLevel::Error => (p.destructive_soft, p.destructive),
        NotifLevel::Warning => (p.warning_soft, p.warning),
        NotifLevel::Success => (p.success_soft, p.success),
        NotifLevel::Info => (p.accent_soft, p.accent),
    }
}

fn level_icon(lvl: NotifLevel) -> Icon {
    match lvl {
        NotifLevel::Success => Icon::Check,
        NotifLevel::Warning => Icon::EditQc,
        NotifLevel::Error => Icon::Close,
        NotifLevel::Info => Icon::Bell,
    }
}

/// Google Workspace / YouTube Studio style Top-Bar Notifications Bell icon button
/// showing total active alerts + unread activity notifications.
pub(super) fn notifications_bell_button(s: &State, p: &Palette) -> El {
    let alerts = collect_live_alerts(s);
    let unread_feed = s.notifications.iter().filter(|n| n.unread).count();
    let count = alerts.len() + unread_feed;
    let has_urgent = alerts.iter().any(|a| a.severity == NotifLevel::Error)
        || s.notifications
            .iter()
            .any(|n| n.unread && n.level == NotifLevel::Error);
    let open = s.sidebar_notifs_open;

    let mut btn = el()
        .key("hdr-notifs-bell")
        .w(p.sz(34.0))
        .h(p.sz(34.0))
        .radius(17.0)
        .center()
        .cursor(Cursor::Pointer)
        .fill(if open {
            p.accent_soft
        } else {
            Color::TRANSPARENT
        })
        .hover_fill(if open { p.accent_soft } else { p.hover })
        .motion(motion::SNAPPY)
        .help(if count > 0 {
            "Notifications & Activity Center"
        } else {
            "Notifications (all caught up)"
        })
        .on_press(|s: &mut State| {
            s.close_dropdown();
            s.sidebar_notifs_open = !s.sidebar_notifs_open;
        })
        .child(icon_el(
            Icon::Bell,
            p.sz(17.0),
            if open {
                if p.is_light {
                    ui::rgb(4, 30, 73)
                } else {
                    ui::rgb(194, 231, 255)
                }
            } else {
                p.fg_secondary
            },
        ));

    if count > 0 {
        let badge_bg = if has_urgent {
            ui::rgb(217, 48, 37)
        } else {
            p.primary
        };
        let badge_fg = if has_urgent {
            ui::rgb(255, 255, 255)
        } else {
            p.primary_fg
        };
        let badge_txt = if count > 9 {
            "9+".to_string()
        } else {
            format!("{count}")
        };
        btn = btn.child(
            el().pin(None, Some(2.0), Some(2.0), None)
                .min_w(p.sz(15.0))
                .h(p.sz(15.0))
                .px(4.0)
                .radius(7.5)
                .center()
                .fill(badge_bg)
                .border(1.5, p.bg)
                .child(
                    text(badge_txt)
                        .font(rune::tok::TextStyle::new(p.fs(8.8), 700.0).mono())
                        .color(badge_fg),
                ),
        );
    }

    btn
}

/// Dynamic, interactive Notifications Center anchored underneath the Top-Bar Bell:
/// - **Live Attention Alerts** with 1-click inline actions (Fix QC, Save, Download Update) + dismiss (`×`)
/// - **Recent Activity Feed** with timestamps, unread indicators, click-to-jump, and Mark Read / Clear All
/// - **Footer Quick Bar** with 1-click "Check Updates"
pub(super) fn notifications_overlay(s: &State, p: &Palette) -> Option<(El, El)> {
    if !s.sidebar_notifs_open {
        return None;
    }
    let alerts = collect_live_alerts(s);
    let unread_n = s.notifications.iter().filter(|n| n.unread).count();
    let total_n = alerts.len() + s.notifications.len();

    let mut header = row()
        .w_full()
        .h(p.sz(44.0))
        .px(14.0)
        .gap(6.0)
        .center_y()
        .child(
            text("Notifications")
                .font(rune::tok::TextStyle::new(p.fs(13.5), 600.0))
                .color(p.fg),
        );

    if total_n > 0 {
        header = header.child(
            el().h(p.sz(20.0))
                .px(7.0)
                .radius(10.0)
                .center()
                .fill(p.accent_soft)
                .child(
                    text(format!("{total_n}"))
                        .font(rune::tok::TextStyle::new(p.fs(10.2), 600.0).mono())
                        .color(if p.is_light {
                            ui::rgb(4, 30, 73)
                        } else {
                            ui::rgb(194, 231, 255)
                        }),
                ),
        );
    }

    header = header.child(spacer());

    if unread_n > 0 {
        header = header.child(
            ui::button_sm(p, "notifs-mark-read", "Mark read", BtnVariant::Ghost)
                .h(p.sz(24.0))
                .px(7.0)
                .on_press(|s: &mut State| s.mark_all_notifications_read()),
        );
    }
    if total_n > 0 {
        header = header.child(
            ui::button_sm(p, "notifs-clear-all", "Clear all", BtnVariant::Ghost)
                .h(p.sz(24.0))
                .px(7.0)
                .on_press(|s: &mut State| s.clear_all_notifications()),
        );
    }
    header = header.child(
        el().key("notifs-close")
            .w(p.sz(26.0))
            .h(p.sz(26.0))
            .radius(13.0)
            .center()
            .cursor(Cursor::Pointer)
            .hover_fill(p.hover)
            .on_press(|s: &mut State| s.sidebar_notifs_open = false)
            .child(icon_el(Icon::Close, p.sz(13.0), p.fg_muted)),
    );

    let mut list = col()
        .key("notifs-list")
        .w_full()
        .max_h(p.sz(390.0))
        .px(8.0)
        .py(8.0)
        .gap(4.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        });

    if alerts.is_empty() && s.notifications.is_empty() {
        list = list.child(
            col()
                .w_full()
                .py(28.0)
                .px(16.0)
                .gap(8.0)
                .center()
                .child(
                    el().w(p.sz(36.0))
                        .h(p.sz(36.0))
                        .radius(18.0)
                        .center()
                        .fill(p.success_soft)
                        .child(icon_el(Icon::Check, p.sz(18.0), p.success)),
                )
                .child(
                    text("You're all caught up")
                        .font(rune::tok::TextStyle::new(p.fs(13.0), 600.0))
                        .color(p.fg),
                )
                .child(
                    text("Live alerts, completed renders, AI jobs, and app updates will appear here.")
                        .font(rune::tok::TextStyle::new(p.fs(11.0), 400.0))
                        .color(p.fg_muted),
                ),
        );
    } else {
        if !alerts.is_empty() {
            list = list.child(
                el().px(8.0).pt(2.0).pb(2.0).child(
                    text("ACTION REQUIRED")
                        .font(rune::tok::TextStyle::new(p.fs(9.6), 700.0).mono())
                        .color(p.fg_muted),
                ),
            );
            for (idx, a) in alerts.into_iter().enumerate() {
                let (avatar_bg, avatar_fg) = level_colors(p, a.severity);
                let target = a.target;
                let stab = a.settings_tab;
                let dkey = a.dismiss_key;
                let action_variant = a.action_variant;
                let progress = a.progress;
                let mut text_col = col()
                    .grow(1.0)
                    .min_w(0.0)
                    .clip_x()
                    .gap(2.0)
                    .child(
                        text(a.title)
                            .font(rune::tok::TextStyle::new(p.fs(12.0), 600.0))
                            .color(p.fg),
                    )
                    .child(
                        text(a.subtitle)
                            .font(rune::tok::TextStyle::new(p.fs(10.3), 400.0))
                            .color(p.fg_muted)
                            .w_full()
                            .wrap(),
                    );
                if let Some(pct) = progress {
                    text_col = text_col.child(ui::progress_bar(p, pct, p.accent, 5.0));
                }
                let mut r = row()
                    .key(format!("notif-live-{dkey}-{idx}"))
                    .w_full()
                    .px(9.0)
                    .py(8.0)
                    .gap(10.0)
                    .center_y()
                    .radius(10.0)
                    .cursor(Cursor::Pointer)
                    .fill(Color::TRANSPARENT)
                    .hover_fill(p.hover)
                    .motion(motion::SNAPPY)
                    .on_press(move |s: &mut State| {
                        if dkey == "update" {
                            return;
                        }
                        s.sidebar_notifs_open = false;
                        if let Some(t) = stab {
                            s.settings_tab = t;
                        }
                        s.open_page(target);
                    })
                    .child(
                        el().w(p.sz(30.0))
                            .h(p.sz(30.0))
                            .radius(15.0)
                            .center()
                            .fill(avatar_bg)
                            .child(icon_el(a.icon, p.sz(14.5), avatar_fg)),
                    )
                    .child(text_col);

                if let Some(act_lbl) = a.action_label {
                    r = r.child(
                        ui::button_sm(p, format!("notif-act-{dkey}"), act_lbl, action_variant)
                            .h(p.sz(24.0))
                            .px(8.0)
                            .on_press(move |s: &mut State| {
                                if dkey == "update" {
                                    if s.update_downloading {
                                        s.cancel_update_download();
                                    } else if let Some(path) = s.update_downloaded_path.clone() {
                                        s.open_path_in_file_manager(&path);
                                    } else {
                                        s.start_download_update();
                                    }
                                    return;
                                }
                                s.sidebar_notifs_open = false;
                                match dkey {
                                    "qc" => {
                                        s.apply_fix_netflix_errors();
                                    }
                                    "unsaved" => {
                                        s.save_all_changes("workspace");
                                    }
                                    "models" => {
                                        s.open_page(NavPage::Downloads);
                                    }
                                    _ => {
                                        s.open_page(target);
                                    }
                                }
                            }),
                    );
                }

                r = r.child(
                    el().key(format!("notif-live-dis-{dkey}"))
                        .w(p.sz(22.0))
                        .h(p.sz(22.0))
                        .radius(11.0)
                        .center()
                        .cursor(Cursor::Pointer)
                        .hover_fill(p.border)
                        .help("Dismiss alert")
                        .on_press(move |s: &mut State| {
                            s.dismiss_live_alert(dkey.to_string());
                        })
                        .child(icon_el(Icon::Close, p.sz(11.0), p.fg_muted)),
                );

                list = list.child(r);
            }
        }

        if !s.notifications.is_empty() {
            list = list.child(
                el().px(8.0).pt(6.0).pb(2.0).child(
                    text("RECENT ACTIVITY")
                        .font(rune::tok::TextStyle::new(p.fs(9.6), 700.0).mono())
                        .color(p.fg_muted),
                ),
            );
            for item in &s.notifications {
                let (avatar_bg, avatar_fg) = level_colors(p, item.level);
                let id = item.id;
                let target = item.target;
                let stab = item.settings_tab;
                let unread = item.unread;
                list = list.child(
                    row()
                        .key(format!("notif-feed-{id}"))
                        .w_full()
                        .px(9.0)
                        .py(8.0)
                        .gap(10.0)
                        .center_y()
                        .radius(10.0)
                        .cursor(Cursor::Pointer)
                        .fill(if unread {
                            ui::rgba(96, 165, 250, if p.is_light { 0.08 } else { 0.09 })
                        } else {
                            Color::TRANSPARENT
                        })
                        .hover_fill(p.hover)
                        .motion(motion::SNAPPY)
                        .on_press(move |s: &mut State| {
                            if let Some(n) = s.notifications.iter_mut().find(|n| n.id == id) {
                                n.unread = false;
                            }
                            s.sidebar_notifs_open = false;
                            if let Some(t) = stab {
                                s.settings_tab = t;
                            }
                            s.open_page(target);
                        })
                        .child(
                            el().w(p.sz(28.0))
                                .h(p.sz(28.0))
                                .radius(14.0)
                                .center()
                                .fill(avatar_bg)
                                .child(icon_el(level_icon(item.level), p.sz(13.5), avatar_fg)),
                        )
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .clip_x()
                                .gap(2.0)
                                .child(
                                    row()
                                        .w_full()
                                        .gap(6.0)
                                        .center_y()
                                        .child(
                                            text(item.title.clone())
                                                .font(rune::tok::TextStyle::new(p.fs(11.8), 600.0))
                                                .color(p.fg)
                                                .grow(1.0),
                                        )
                                        .child(
                                            text(item.time_label.clone())
                                                .font(
                                                    rune::tok::TextStyle::new(p.fs(9.4), 500.0)
                                                        .mono(),
                                                )
                                                .color(p.fg_muted),
                                        ),
                                )
                                .child(
                                    text(item.detail.clone())
                                        .font(rune::tok::TextStyle::new(p.fs(10.3), 400.0))
                                        .color(p.fg_secondary)
                                        .w_full()
                                        .wrap(),
                                ),
                        )
                        .child(
                            el().key(format!("notif-feed-dis-{id}"))
                                .w(p.sz(22.0))
                                .h(p.sz(22.0))
                                .radius(11.0)
                                .center()
                                .cursor(Cursor::Pointer)
                                .hover_fill(p.border)
                                .help("Dismiss notification")
                                .on_press(move |s: &mut State| s.dismiss_notification(id))
                                .child(icon_el(Icon::Close, p.sz(11.0), p.fg_muted)),
                        ),
                );
            }
        }
    }

    let footer = row()
        .w_full()
        .px(12.0)
        .py(8.0)
        .gap(8.0)
        .center_y()
        .child(
            text(format!("v{}", env!("CARGO_PKG_VERSION")))
                .font(p.font_mono_sm())
                .color(p.fg_muted),
        )
        .child(spacer())
        .child(if !s.dismissed_live_alerts.is_empty() {
            ui::button_sm(
                p,
                "notifs-restore-alerts",
                "Show dismissed",
                BtnVariant::Ghost,
            )
            .h(p.sz(24.0))
            .px(7.0)
            .on_press(|s: &mut State| s.dismissed_live_alerts.clear())
        } else {
            el().w(1.0)
        })
        .child(
            ui::button_sm(
                p,
                "notifs-check-upd",
                if s.update_checking {
                    "Checking..."
                } else {
                    "Check Updates"
                },
                BtnVariant::Outline,
            )
            .h(p.sz(24.0))
            .px(8.0)
            .on_press(|s: &mut State| {
                s.dismissed_live_alerts.remove("update");
                s.start_check_for_updates();
            }),
        );

    let menu = col()
        .key("notifs-popover")
        .anchored_fit("hdr-notifs-bell", rune::Side::Bottom, rune::Align::End, 6.0)
        .anchored_round()
        .w(p.sz(396.0))
        .radius(14.0)
        .fill(p.popover)
        .border(1.0, p.border)
        .shadow(
            8.0,
            24.0,
            ui::rgba(0, 0, 0, if p.is_light { 0.18 } else { 0.52 }),
        )
        .on_press(|_s: &mut State| {})
        .child(header)
        .child(ui::separator(p))
        .child(list)
        .child(ui::separator(p))
        .child(footer);

    let scrim = el()
        .key("notifs-backdrop")
        .w_full()
        .h_full()
        .anchored_backdrop("hdr-notifs-bell")
        .fill(Color::TRANSPARENT)
        .hover_passes_below()
        .press_on_down()
        .on_press(|s: &mut State| s.sidebar_notifs_open = false);

    Some((scrim, menu))
}
