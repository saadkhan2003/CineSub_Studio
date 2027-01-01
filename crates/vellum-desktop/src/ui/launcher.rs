use super::dashboard::{project_library, url_import_card};
use super::dropdown::{dropdown_handle_nav_key, dropdown_overlay};
use super::shell::{drop_overlay, local_media_setup, unsaved_navigation_overlay};
use crate::shadcn::{self as ui, BtnVariant, Palette};
use crate::state::{LauncherPage, ProjectFilter, State};
use crate::ui_pages::page_downloads;
use rune::{El, Key, KeyEvent, ScrollSpec, SurfaceFit, Tx, col, el, row, spacer, text, text_input};

pub(super) fn view(s: &State, p: &Palette, page: LauncherPage, win_size: (f32, f32)) -> El {
    let choosing_media = s.local_media_choice.is_some();
    let failed_to_save = s.launcher_save_error.as_deref();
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
    if !choosing_media && failed_to_save.is_none() {
        if page == LauncherPage::Projects {
            header = header
                .child(
                    ui::button_sm(p, "launcher-open", "Open Project", BtnVariant::Ghost)
                        .help("Choose the source file for a saved Vellum project")
                        .on_press(|s: &mut State| s.browse_saved_project()),
                )
                .child(
                    ui::button_sm(p, "launcher-link", "Import from Link", BtnVariant::Outline)
                        .on_press(|s: &mut State| s.show_launcher_page(LauncherPage::ImportLink)),
                )
                .child(
                    ui::button_sm(p, "launcher-new", "New Project", BtnVariant::Primary)
                        .on_press(begin_new_project),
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

    let body = if let Some(error) = failed_to_save {
        first_save_error(p, error)
    } else if choosing_media {
        local_media_setup(s, p)
    } else if page == LauncherPage::Setup {
        page_downloads(s, p)
    } else {
        let panel = match page {
            LauncherPage::Projects => col()
                .w_full()
                .gap(12.0)
                .child(library_toolbar(s, p))
                .child(project_library(s, p, true)),
            LauncherPage::NewProject => new_project_form(s, p),
            LauncherPage::ImportLink => url_import_card(s, p),
            LauncherPage::Setup => unreachable!("setup has its own scroll area"),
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
            LauncherPage::Projects | LauncherPage::NewProject => false,
            LauncherPage::ImportLink => s.url_downloading || toast.starts_with("Import cancelled"),
            LauncherPage::Setup => true,
        })
    });
    let mut footer = row().w_full().center_y().px(20.0).py(8.0).gap(10.0);
    if page == LauncherPage::Projects && !choosing_media && failed_to_save.is_none() {
        footer = footer.child(
            ui::button_sm(p, "launcher-setup", "Downloads & Setup", BtnVariant::Ghost)
                .on_press(|s: &mut State| s.show_launcher_page(LauncherPage::Setup)),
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
        || page == LauncherPage::Projects && !choosing_media && failed_to_save.is_none()
    {
        root = root.child(ui::separator(p)).child(footer);
    }
    if s.drop_hover {
        root = root.child(drop_overlay(p));
    }
    if let Some(action) = &s.pending_workspace_action {
        root = root.child(unsaved_navigation_overlay(s, p, action));
    } else if let Some((scrim, menu)) = dropdown_overlay(s, p, win_size) {
        root = root.child(scrim).child(menu);
    }
    root
}

fn first_save_error(p: &Palette, error: &str) -> El {
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(20.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(
            ui::card_padded(p, "launcher-save-error", 20.0)
                .w_full()
                .gap(14.0)
                .child(ui::card_header(
                    p,
                    "Couldn’t save the project",
                    "Fix the error, then retry to open Studio.",
                ))
                .child(
                    text(error)
                        .font(p.font_body())
                        .color(p.destructive)
                        .wrap()
                        .w_full(),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(
                            ui::button_sm(
                                p,
                                "launcher-save-back",
                                "Back to Projects",
                                BtnVariant::Ghost,
                            )
                            .on_press(|s: &mut State| s.cancel_launcher_save()),
                        )
                        .child(spacer())
                        .child(
                            ui::button_sm(
                                p,
                                "launcher-save-retry",
                                "Retry Save",
                                BtnVariant::Primary,
                            )
                            .on_press(|s: &mut State| s.retry_launcher_save()),
                        ),
                ),
        )
}

fn library_toolbar(s: &State, p: &Palette) -> El {
    let mut toolbar = row().w_full().gap(6.0).center_y();
    for (filter, key, label) in [
        (ProjectFilter::All, "launcher-filter-all", "All projects"),
        (ProjectFilter::Saved, "launcher-filter-saved", "Saved"),
        (
            ProjectFilter::Recovery,
            "launcher-filter-recovery",
            "Recovery",
        ),
    ] {
        toolbar = toolbar.child(
            ui::button_sm(
                p,
                key,
                label,
                if s.launcher_filter == filter {
                    BtnVariant::AccentSoft
                } else {
                    BtnVariant::Ghost
                },
            )
            .on_press(move |s: &mut State| s.launcher_filter = filter),
        );
    }

    toolbar.child(spacer()).child(
        ui::button_sm(
            p,
            "launcher-sort",
            if s.launcher_sort_by_name {
                "Name (A–Z)"
            } else {
                "Recently updated"
            },
            BtnVariant::Outline,
        )
        .help("Switch between sorting by name and last update")
        .on_press(|s: &mut State| s.launcher_sort_by_name = !s.launcher_sort_by_name),
    )
}

fn new_project_form(s: &State, p: &Palette) -> El {
    ui::card_padded(p, "launcher-create", 20.0)
        .w_full()
        .gap(12.0)
        .child(ui::card_header(
            p,
            "New Project",
            "Choose a local file or folder, or import from a link.",
        ))
        .child(
            col()
                .gap(5.0)
                .w_full()
                .child(text("Project name").font(p.font_label()).color(p.fg))
                .child(
                    text_input(&s.launcher_project_name, p.font_body())
                        .key("launcher-project-name")
                        .label("Project name")
                        .placeholder("Optional · defaults to the source filename", p.fg_muted)
                        .color(p.fg)
                        .w_full()
                        .h(p.sz(34.0))
                        .px(10.0)
                        .py(5.0)
                        .radius(p.r_sm)
                        .fill(p.input_bg)
                        .border(1.0, p.border)
                        .focus_border(p.ring)
                        .on_edit(|s: &mut State| &mut s.launcher_project_name)
                        .on_submit(|s: &mut State, _| s.start_file_picker(false, false)),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    ui::button_sm(
                        p,
                        "launcher-choose-file",
                        "Choose Local File",
                        BtnVariant::Primary,
                    )
                    .on_press(|s: &mut State| s.start_file_picker(false, false)),
                )
                .child(
                    ui::button_sm(
                        p,
                        "launcher-choose-folder",
                        "Choose Folder",
                        BtnVariant::Outline,
                    )
                    .help("Open the only episode in a folder, or queue a folder of episodes in Batch Queue")
                    .on_press(|s: &mut State| s.start_folder_picker()),
                )
                .child(
                    ui::button_sm(
                        p,
                        "launcher-new-link",
                        "Import from Link",
                        BtnVariant::Outline,
                    )
                    .on_press(|s: &mut State| s.show_launcher_page(LauncherPage::ImportLink)),
                ),
        )
}

fn begin_new_project(s: &mut State, tx: &mut Tx) {
    s.show_launcher_page(LauncherPage::NewProject);
    if s.launcher_page() == Some(LauncherPage::NewProject) {
        tx.focus_when_shown("launcher-project-name", false);
    }
}

fn launcher_key(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    if s.open_dropdown.is_some() {
        return dropdown_handle_nav_key(s, event, tx);
    }
    if event.key == Key::Escape {
        if s.pending_workspace_action.is_some() {
            s.cancel_workspace_action();
        } else if s.launcher_save_error.is_some() {
            return true;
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
    if s.pending_workspace_action.is_none()
        && s.local_media_choice.is_none()
        && s.launcher_page() == Some(LauncherPage::Projects)
    {
        if event.is_command('n') {
            begin_new_project(s, tx);
            return true;
        }
        if event.is_command('o') {
            s.browse_saved_project();
            return true;
        }
        if event.is_command('f') {
            tx.focus("dash-recent-search", true);
            return true;
        }
    }
    false
}
