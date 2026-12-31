use super::dashboard::{project_library, url_import_card};
use super::shell::{drop_overlay, local_media_setup, unsaved_navigation_overlay};
use crate::shadcn::{self as ui, BtnVariant, Palette};
use crate::state::{LauncherPage, State};
use crate::ui_pages::page_downloads;
use rune::{El, Key, KeyEvent, ScrollSpec, SurfaceFit, Tx, col, el, row, spacer, text};

pub(super) fn view(s: &State, p: &Palette, page: LauncherPage) -> El {
    let choosing_media = s.local_media_choice.is_some();
    let mut header = row().w_full().px(20.0).py(12.0).gap(10.0).center_y();
    if let Some(icon) = &s.brand_icon {
        header = header.child(
            el().w(p.sz(28.0))
                .h(p.sz(28.0))
                .pixels_fit(icon, SurfaceFit::Fit),
        );
    }
    header = header
        .child(text("Vellum").font(p.font_h2()).color(p.fg))
        .child(spacer());
    if !choosing_media {
        if page == LauncherPage::Projects {
            header = header
                .child(
                    ui::button_sm(p, "launcher-link", "Import from Link", BtnVariant::Outline)
                        .on_press(|s: &mut State| s.show_launcher_page(LauncherPage::ImportLink)),
                )
                .child(
                    ui::button_sm(p, "launcher-new", "New Project", BtnVariant::Primary)
                        .on_press(|s: &mut State| s.start_file_picker(false, false)),
                );
        } else {
            header = header.child(
                ui::button_sm(
                    p,
                    "launcher-back",
                    "Back to Projects",
                    if s.is_running() {
                        BtnVariant::Disabled
                    } else {
                        BtnVariant::Outline
                    },
                )
                .on_press(|s: &mut State| s.show_launcher_page(LauncherPage::Projects)),
            );
        }
    }

    let body = if choosing_media {
        local_media_setup(s, p)
    } else if page == LauncherPage::Setup {
        page_downloads(s, p)
    } else {
        let panel = if page == LauncherPage::ImportLink {
            url_import_card(s, p)
        } else {
            project_library(s, p, true)
        };
        col()
            .key("launcher-content")
            .grow(1.0)
            .min_h(0.0)
            .w_full()
            .padding(20.0)
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(panel)
    };

    let mut root = col()
        .key("launcher")
        .w_full()
        .h_full()
        .fill(p.bg)
        .key_layer(launcher_key)
        .on_drop_hover(|s: &mut State, over, _| s.drop_hover = over)
        .on_drop_files(|s: &mut State, paths, _| s.handle_dropped_files(paths))
        .child(header)
        .child(ui::separator(p))
        .child(body);

    let message = s.launcher_issue.as_deref().or_else(|| {
        s.toast.as_deref().filter(|toast| match page {
            LauncherPage::Projects => false,
            LauncherPage::ImportLink => s.url_downloading || toast.starts_with("Import cancelled"),
            LauncherPage::Setup => true,
        })
    });
    let mut footer = row().w_full().center_y().px(20.0).py(8.0).gap(10.0);
    if page == LauncherPage::Projects && !choosing_media {
        footer = footer.child(
            ui::button_sm(p, "launcher-setup", "Downloads & Setup", BtnVariant::Ghost)
                .on_press(|s: &mut State| s.show_launcher_page(LauncherPage::Setup)),
        );
    } else if page == LauncherPage::Setup && s.download_running {
        footer = footer.child(
            ui::button_sm(
                p,
                "launcher-cancel-setup",
                "Cancel download",
                BtnVariant::Destructive,
            )
            .on_press(|s: &mut State| s.cancel_download()),
        );
    }
    if let Some(message) = message {
        footer = footer.child(
            text(message)
                .font(p.font_small())
                .color(if s.launcher_issue.is_some() {
                    p.destructive
                } else {
                    p.fg_secondary
                })
                .grow(1.0)
                .min_w(0.0)
                .wrap(),
        );
    }
    if message.is_some()
        || page == LauncherPage::Setup && s.download_running
        || page == LauncherPage::Projects && !choosing_media
    {
        root = root.child(ui::separator(p)).child(footer);
    }
    if s.drop_hover {
        root = root.child(drop_overlay(p));
    }
    if let Some(action) = &s.pending_workspace_action {
        root = root.child(unsaved_navigation_overlay(s, p, action));
    }
    root
}

fn launcher_key(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    if event.key == Key::Escape {
        if s.pending_workspace_action.is_some() {
            s.cancel_workspace_action();
        } else if s.local_media_choice.is_some() {
            s.cancel_local_media_choice();
        } else if s.url_downloading {
            s.cancel_url_download();
        } else {
            s.show_launcher_page(LauncherPage::Projects);
            tx.blur();
        }
        return true;
    }
    false
}
