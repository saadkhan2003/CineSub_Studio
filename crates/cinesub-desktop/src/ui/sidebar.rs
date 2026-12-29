use super::icons::{Icon, icon_el};
use crate::i18n::t;
use crate::shadcn::{self as ui, Palette};
use crate::state::{JobStatus, NavPage, QueueItemStatus, State, shorten_gpu};
use rune::tok::motion;
use rune::{Color, Cursor, El, ScrollSpec, SurfaceFit, col, el, row, text};

/// Calm Google Material Design 3 navigation trailing indicators:
/// - `Live` shows a subtle active-job indicator chip (only while running or Logo ON).
/// - `Count` uses clean Gmail/Drive-style borderless tabular numerals.
#[derive(Clone)]
enum SidebarBadge {
    Live { label: String, emerald: bool },
    Count(String),
    Ready,
    UnsavedDot,
}

pub(super) fn left_sidebar(s: &State, p: &Palette) -> El {
    let brand = sidebar_brand_header(s, p);
    let fab_section = sidebar_google_fab_section(p);

    // ── Calm Status & Counts (Notifications live in the Top App Bar Bell) ────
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

    let q_running = s
        .queue
        .iter()
        .any(|q| matches!(q.status, QueueItemStatus::Running { .. }));
    let q_badge = if q_running {
        Some(SidebarBadge::Live {
            label: format!("{}", s.queue.len()),
            emerald: false,
        })
    } else if !s.queue.is_empty() {
        Some(SidebarBadge::Count(format!("{}", s.queue.len())))
    } else {
        None
    };

    let logo_on = s.settings.logo.enabled && !s.settings.logo.logo_path.trim().is_empty();
    let assa_badge = if logo_on {
        Some(SidebarBadge::Live {
            label: "LOGO".to_string(),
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
    } else {
        None
    };

    let models_ready = s.deps.core_models_ready();
    let dl_badge = if s.download_running {
        Some(SidebarBadge::Live {
            label: "↓".to_string(),
            emerald: false,
        })
    } else if models_ready == 3 {
        Some(SidebarBadge::Ready)
    } else {
        None
    };

    let settings_badge = if s.settings_dirty {
        Some(SidebarBadge::UnsavedDot)
    } else {
        None
    };

    let loc = s.settings.ui_locale;
    let nav_items = col()
        .key("sidebar-nav")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .px(12.0)
        .py(4.0)
        .gap(2.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .child(sidebar_section_header(p, "Workspace", false))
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
        .child(sidebar_section_header(p, "Mastering", true))
        .child(sidebar_item(
            p,
            "nav-assa",
            Icon::AssaDesigner,
            t(loc, "nav.assa"),
            NavPage::AssaDesigner,
            s.page == NavPage::AssaDesigner,
            assa_badge,
            "⌥4",
        ))
        .child(sidebar_item(
            p,
            "nav-export-burn",
            Icon::ExportBurn,
            t(loc, "nav.export"),
            NavPage::ExportBurn,
            s.page == NavPage::ExportBurn,
            export_badge,
            "⌥5",
        ))
        .child(sidebar_section_header(p, "Subtitle tools", true))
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
            None,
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
        .child(sidebar_section_header(p, "System", true))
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

    let footer = sidebar_google_system_footer(s, p);
    let base_w = s.settings.sidebar_width.max(232.0);
    let effective_width = if p.scale > 1.0 {
        (base_w * (1.0 + (p.scale - 1.0) * 0.45)).clamp(200.0, 340.0)
    } else {
        base_w
    };

    col()
        .key("left-sidebar")
        .w(effective_width)
        .h_full()
        .fill(p.sidebar)
        .child(brand)
        .child(fab_section)
        .child(nav_items)
        .child(footer)
}

/// Clean Google Workspace / Google AI Studio top lockup with drawer collapse button.
fn sidebar_brand_header(s: &State, p: &Palette) -> El {
    let icon_box = if let Some(ref px) = s.brand_icon {
        el().w(p.sz(26.0))
            .h(p.sz(26.0))
            .radius(7.0)
            .clip_rounded(7.0)
            .pixels_fit(px, SurfaceFit::Fit)
    } else {
        el().w(p.sz(26.0))
            .h(p.sz(26.0))
            .radius(7.0)
            .center()
            .fill(p.primary)
            .child(text("C").font(p.font_brand()).color(p.primary_fg))
    };

    let collapse_btn = el()
        .key("sb-collapse")
        .w(p.sz(30.0))
        .h(p.sz(30.0))
        .radius(15.0)
        .center()
        .cursor(Cursor::Pointer)
        .hover_fill(p.hover)
        .motion(motion::SNAPPY)
        .help("Hide navigation drawer")
        .help_keys(["Ctrl+B"])
        .on_press(|s: &mut State| {
            s.settings.show_sidebar = false;
            let _ = s.settings.save();
        })
        .child(icon_el(Icon::PanelLeftClose, p.sz(16.0), p.fg_secondary));

    row()
        .key("sidebar-brand")
        .w_full()
        .h(p.sz(54.0))
        .pl(16.0)
        .pr(10.0)
        .gap(9.0)
        .center_y()
        .child(icon_box)
        .child(
            el().grow(1.0).min_w(0.0).clip_x().child(
                text("CineSub")
                    .font(rune::tok::TextStyle::new(p.fs(15.5), 600.0))
                    .color(p.fg),
            ),
        )
        .child(collapse_btn)
}

/// Iconic Google Drive / Google AI Studio Extended FAB (`+ Open media`).
fn sidebar_google_fab_section(p: &Palette) -> El {
    let fab_fill = if p.is_light {
        ui::rgb(255, 255, 255)
    } else {
        p.popover
    };
    let fab_hover = if p.is_light {
        ui::rgb(232, 240, 254)
    } else {
        p.hover
    };
    let fab_border = if p.is_light {
        ui::rgba(11, 87, 208, 0.14)
    } else {
        ui::rgba(255, 255, 255, 0.08)
    };

    let fab = row()
        .key("sb-google-fab")
        .h(p.sz(40.0))
        .px(16.0)
        .gap(10.0)
        .center_y()
        .radius(14.0)
        .cursor(Cursor::Pointer)
        .fill(fab_fill)
        .hover_fill(fab_hover)
        .border(1.0, fab_border)
        .shadow(
            2.0,
            8.0,
            ui::rgba(0, 0, 0, if p.is_light { 0.08 } else { 0.24 }),
        )
        .press_scale(0.98)
        .motion(motion::SNAPPY)
        .help("Open a new video or audio episode (Ctrl+O)")
        .help_keys(["Ctrl+O"])
        .on_press(|s: &mut State| s.start_file_picker(false, false))
        .child(icon_el(Icon::Plus, p.sz(18.0), p.accent))
        .child(
            text("Open media")
                .font(rune::tok::TextStyle::new(p.fs(13.0), 600.0))
                .color(p.fg),
        );

    row()
        .key("sb-fab-section")
        .w_full()
        .px(12.0)
        .pt(2.0)
        .pb(10.0)
        .child(fab)
}

/// Official Material Design 3 Navigation Drawer section header (Title Small, sentence case)
/// separated by a subtle M3 `outline-variant` horizontal rule.
fn sidebar_section_header(p: &Palette, label: &str, with_divider: bool) -> El {
    let mut wrap = col().w_full().gap(4.0);
    if with_divider {
        wrap = wrap.pt(4.0).child(
            el().w_full()
                .h(1.0)
                .mx(10.0)
                .fill(if p.is_light {
                    ui::rgba(15, 23, 42, 0.08)
                } else {
                    ui::rgba(255, 255, 255, 0.08)
                }),
        );
    }
    wrap.child(
        el().w_full().px(14.0).pt(2.0).pb(1.0).child(
            text(label)
                .font(rune::tok::TextStyle::new(p.fs(10.6), 600.0))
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
    // Official Google Material Design 3 Navigation Drawer states:
    // - Active: Secondary Container full stadium pill (`#004a77`/`#c2e7ff` dark, `#c2e7ff`/`#041e49` light)
    // - Default: Transparent stadium pill with subtle M3 hover state layer
    let active_on_container = if p.is_light {
        ui::rgb(4, 30, 73)
    } else {
        ui::rgb(194, 231, 255)
    };
    let active_fill = if p.is_light {
        ui::rgb(194, 231, 255)
    } else {
        p.accent_soft
    };

    let (row_fill, row_hover, icon_color, label_color) = if active {
        (active_fill, active_fill, active_on_container, active_on_container)
    } else {
        (Color::TRANSPARENT, p.hover, p.fg_secondary, p.fg_secondary)
    };

    let mut item = row()
        .key(key)
        .w_full()
        .h(p.sz(34.0))
        .pl(13.0)
        .pr(11.0)
        .gap(11.0)
        .center_y()
        .radius(17.0)
        .cursor(Cursor::Pointer)
        .fill(row_fill)
        .hover_fill(row_hover)
        .motion(motion::SNAPPY)
        .on_press(move |s: &mut State| s.open_page(target))
        .child(icon_el(icon, p.sz(17.5), icon_color))
        .child(
            el().grow(1.0).min_w(0.0).clip_x().child(
                text(label)
                    .font(rune::tok::TextStyle::new(
                        p.fs(12.8),
                        if active { 600.0 } else { 500.0 },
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
    el().h(p.sz(19.0))
        .px(6.0)
        .radius(6.0)
        .center()
        .fill(p.popover)
        .border(1.0, p.accent_border)
        .child(
            text(shortcut)
                .font(rune::tok::TextStyle::new(p.fs(9.6), 600.0).mono())
                .color(p.fg),
        )
}

fn render_sidebar_badge(p: &Palette, badge: SidebarBadge, active: bool) -> El {
    match badge {
        SidebarBadge::Live { label, emerald } => {
            let (fill, fg) = if emerald {
                (p.success_soft, p.success)
            } else {
                (
                    if active {
                        ui::rgba(255, 255, 255, if p.is_light { 0.55 } else { 0.14 })
                    } else {
                        p.accent_soft
                    },
                    if active && p.is_light {
                        ui::rgb(4, 30, 73)
                    } else {
                        p.accent
                    },
                )
            };
            row()
                .h(p.sz(20.0))
                .px(7.0)
                .gap(4.0)
                .radius(10.0)
                .center_y()
                .fill(fill)
                .child(el().w(5.0).h(5.0).radius(2.5).fill(fg))
                .child(
                    text(label)
                        .font(rune::tok::TextStyle::new(p.fs(9.6), 700.0).mono())
                        .color(fg),
                )
        }
        SidebarBadge::Count(label) => {
            let fg = if active {
                if p.is_light {
                    ui::rgb(4, 30, 73)
                } else {
                    ui::rgb(194, 231, 255)
                }
            } else {
                p.fg_muted
            };
            text(label)
                .font(rune::tok::TextStyle::new(p.fs(11.2), 600.0).mono())
                .color(fg)
        }
        SidebarBadge::Ready => icon_el(Icon::Check, p.sz(14.5), p.success),
        SidebarBadge::UnsavedDot => el().w(8.0).h(8.0).radius(4.0).fill(p.warning),
    }
}

/// Seamless Google Drive–style System & AI Models meter footer.
fn sidebar_google_system_footer(s: &State, p: &Palette) -> El {
    let gpu_line = s
        .sys_info
        .gpus
        .first()
        .map(|g| {
            let short = shorten_gpu(&g.name)
                .replace("Radeon Vulkan", "Vulkan")
                .replace("GeForce ", "")
                .replace("NVIDIA ", "");
            format!("{} · {:.1} GB", short, g.free_mb as f32 / 1024.0)
        })
        .unwrap_or_else(|| format!("CPU · {} threads", s.sys_info.cpu_threads));
    let models_ok = s.ready_model_count();
    let models_frac = (models_ok as f32 / 3.0).clamp(0.0, 1.0);
    let models_all_ok = models_ok == 3;
    let meter_color = if models_all_ok { p.success } else { p.warning };

    let hw_block = col()
        .key("sb-footer-hw")
        .w_full()
        .px(10.0)
        .py(8.0)
        .gap(6.0)
        .radius(12.0)
        .cursor(Cursor::Pointer)
        .hover_fill(p.hover)
        .motion(motion::SNAPPY)
        .help("Hardware acceleration & local AI model status")
        .on_press(|s: &mut State| s.open_page(NavPage::Downloads))
        .child(
            row()
                .w_full()
                .gap(7.0)
                .center_y()
                .child(icon_el(Icon::Cpu, p.sz(14.5), meter_color))
                .child(
                    el().grow(1.0).min_w(0.0).clip_x().child(
                        text(gpu_line)
                            .font(rune::tok::TextStyle::new(p.fs(11.0), 500.0))
                            .color(p.fg_secondary),
                    ),
                )
                .child(
                    text(format!("{models_ok}/3"))
                        .font(rune::tok::TextStyle::new(p.fs(10.5), 600.0).mono())
                        .color(meter_color),
                ),
        )
        .child(ui::progress_bar(p, models_frac, meter_color, 4.0));

    col()
        .key("sidebar-footer")
        .w_full()
        .px(10.0)
        .pt(6.0)
        .pb(10.0)
        .gap(6.0)
        .child(
            el().w_full()
                .h(1.0)
                .mx(6.0)
                .fill(if p.is_light {
                    ui::rgba(15, 23, 42, 0.08)
                } else {
                    ui::rgba(255, 255, 255, 0.08)
                }),
        )
        .child(hw_block)
}
