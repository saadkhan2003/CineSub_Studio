use super::icons::{Icon, icon_el};
use crate::shadcn::{self as ui, Palette};
use crate::state::{NavPage, QueueItemStatus, State};
use rune::tok::motion;
use rune::{Color, Cursor, El, ScrollSpec, col, el, row, spacer, text};

struct StudioNotification {
    icon: Icon,
    title: String,
    subtitle: String,
    target: NavPage,
    severity: NotifSeverity,
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum NotifSeverity {
    Urgent,
    Warning,
    Info,
}

fn collect_notifications(s: &State) -> Vec<StudioNotification> {
    let mut alerts = Vec::new();
    let qc = s.qc_report().total_issues;
    if qc > 0 {
        alerts.push(StudioNotification {
            icon: Icon::EditQc,
            title: format!(
                "{qc} Broadcast QC {}",
                if qc == 1 { "issue" } else { "issues" }
            ),
            subtitle: "Overlaps, CPS, or duration violations".to_string(),
            target: NavPage::EditQc,
            severity: if qc >= 5 {
                NotifSeverity::Urgent
            } else {
                NotifSeverity::Warning
            },
        });
    }
    let failed_q = s
        .queue
        .iter()
        .filter(|q| matches!(q.status, QueueItemStatus::Failed(_)))
        .count();
    if failed_q > 0 {
        alerts.push(StudioNotification {
            icon: Icon::BatchQueue,
            title: format!(
                "{failed_q} failed batch {}",
                if failed_q == 1 { "job" } else { "jobs" }
            ),
            subtitle: "Inspect logs or retry in Batch Queue".to_string(),
            target: NavPage::BatchQueue,
            severity: NotifSeverity::Urgent,
        });
    }
    let ready = s.deps.core_models_ready();
    if ready < 3 && !s.download_running {
        alerts.push(StudioNotification {
            icon: Icon::Downloads,
            title: format!("Core AI models {ready}/3 ready"),
            subtitle: "Download missing Whisper / Silero VAD weights".to_string(),
            target: NavPage::Downloads,
            severity: NotifSeverity::Urgent,
        });
    }
    if !s.scouted_candidates.is_empty() {
        let n = s.scouted_candidates.len();
        alerts.push(StudioNotification {
            icon: Icon::Glossaries,
            title: format!("{n} new episode {}", if n == 1 { "name" } else { "names" }),
            subtitle: "Review & add to Living Series Memory".to_string(),
            target: NavPage::Glossaries,
            severity: NotifSeverity::Info,
        });
    }
    if let Some(ref rel) = s.update_available {
        alerts.push(StudioNotification {
            icon: Icon::Settings,
            title: format!("Update {} available", rel.tag_name),
            subtitle: "1-click installer ready in Settings".to_string(),
            target: NavPage::Settings,
            severity: NotifSeverity::Info,
        });
    }
    alerts
}

/// Google Workspace / YouTube Studio style Top-Bar Notifications Bell icon button
/// with a subtle Material 3 count badge in the top-right corner when alerts exist.
pub(super) fn notifications_bell_button(s: &State, p: &Palette) -> El {
    let alerts = collect_notifications(s);
    let count = alerts.len();
    let has_urgent = alerts.iter().any(|a| a.severity == NotifSeverity::Urgent);
    let open = s.sidebar_notifs_open;

    let mut btn = el()
        .key("hdr-notifs-bell")
        .w(p.sz(34.0))
        .h(p.sz(34.0))
        .radius(17.0)
        .center()
        .cursor(Cursor::Pointer)
        .fill(if open { p.accent_soft } else { Color::TRANSPARENT })
        .hover_fill(if open { p.accent_soft } else { p.hover })
        .motion(motion::SNAPPY)
        .help(if count > 0 {
            "Notifications"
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
            ui::rgb(217, 48, 37) // Google Red 600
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

/// Anchored Google Material Design 3 floating Notifications Popover
/// (drops cleanly underneath the Top-Bar Bell with zero modal dimming).
pub(super) fn notifications_overlay(s: &State, p: &Palette) -> Option<(El, El)> {
    if !s.sidebar_notifs_open {
        return None;
    }
    let alerts = collect_notifications(s);

    let header = row()
        .w_full()
        .h(p.sz(44.0))
        .px(14.0)
        .gap(8.0)
        .center_y()
        .child(
            text("Notifications")
                .font(rune::tok::TextStyle::new(p.fs(13.5), 600.0))
                .color(p.fg),
        )
        .child(if !alerts.is_empty() {
            el().h(p.sz(20.0))
                .px(7.0)
                .radius(10.0)
                .center()
                .fill(p.accent_soft)
                .child(
                    text(format!("{}", alerts.len()))
                        .font(rune::tok::TextStyle::new(p.fs(10.2), 600.0).mono())
                        .color(if p.is_light {
                            ui::rgb(4, 30, 73)
                        } else {
                            ui::rgb(194, 231, 255)
                        }),
                )
        } else {
            el().w(1.0).h(1.0)
        })
        .child(spacer())
        .child(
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
        .max_h(p.sz(340.0))
        .px(8.0)
        .py(8.0)
        .gap(3.0)
        .scroll(ScrollSpec { stick_bottom: false });

    if alerts.is_empty() {
        list = list.child(
            col()
                .w_full()
                .py(26.0)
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
                    text("No active QC issues, failed jobs, or pending updates.")
                        .font(rune::tok::TextStyle::new(p.fs(11.0), 400.0))
                        .color(p.fg_muted),
                ),
        );
    } else {
        for (idx, a) in alerts.into_iter().enumerate() {
            let (avatar_bg, avatar_fg) = match a.severity {
                NotifSeverity::Urgent => (p.destructive_soft, p.destructive),
                NotifSeverity::Warning => (p.warning_soft, p.warning),
                NotifSeverity::Info => (p.accent_soft, p.accent),
            };
            let target = a.target;
            list = list.child(
                row()
                    .key(format!("notif-row-{idx}"))
                    .w_full()
                    .px(10.0)
                    .py(9.0)
                    .gap(11.0)
                    .center_y()
                    .radius(10.0)
                    .cursor(Cursor::Pointer)
                    .fill(Color::TRANSPARENT)
                    .hover_fill(p.hover)
                    .motion(motion::SNAPPY)
                    .on_press(move |s: &mut State| {
                        s.sidebar_notifs_open = false;
                        s.open_page(target);
                    })
                    .child(
                        el().w(p.sz(32.0))
                            .h(p.sz(32.0))
                            .radius(16.0)
                            .center()
                            .fill(avatar_bg)
                            .child(icon_el(a.icon, p.sz(15.5), avatar_fg)),
                    )
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .clip_x()
                            .gap(2.0)
                            .child(
                                text(a.title)
                                    .font(rune::tok::TextStyle::new(p.fs(12.2), 600.0))
                                    .color(p.fg),
                            )
                            .child(
                                text(a.subtitle)
                                    .font(rune::tok::TextStyle::new(p.fs(10.4), 400.0))
                                    .color(p.fg_muted),
                            ),
                    )
                    .child(
                        text("›")
                            .font(rune::tok::TextStyle::new(p.fs(14.0), 600.0))
                            .color(p.fg_muted),
                    ),
            );
        }
    }

    let menu = col()
        .key("notifs-popover")
        .anchored_fit("hdr-notifs-bell", rune::Side::Bottom, rune::Align::End, 6.0)
        .anchored_round()
        .w(p.sz(364.0))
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
        .child(list);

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
