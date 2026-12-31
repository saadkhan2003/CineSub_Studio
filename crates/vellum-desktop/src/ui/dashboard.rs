use super::shell::{job_status_banner, short_preset_name, truncate_middle};
use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::{NavPage, ProjectFilter, RecentProjectSummary, State};
use rune::{El, ScrollSpec, SurfaceFit, col, el, row, spacer, text, text_input};
use vellum_core::ytdl::{UrlQuality, detect_js_runtime, resolve_ytdlp_bin};

// ─── Projects ────────────────────────────────────────────────────────

pub(super) fn project_library(s: &State, p: &Palette, compact: bool) -> El {
    let filtered_recent = filtered_library(s, compact);
    let mut recent_list = col().w_full();
    if filtered_recent.is_empty() {
        recent_list = recent_list.child(
            col()
                .w_full()
                .py(20.0)
                .center()
                .gap(6.0)
                .child(
                    text(if s.recent_projects.is_empty() {
                        "No projects yet"
                    } else if compact && s.recent_search.text.trim().is_empty() {
                        match s.launcher_filter {
                            ProjectFilter::All => "No projects yet",
                            ProjectFilter::Saved => "No saved projects",
                            ProjectFilter::Recovery => "No drafts to recover",
                        }
                    } else {
                        "No matching projects"
                    })
                    .font(p.font_label())
                    .color(p.fg_secondary),
                )
                .child(if s.recent_projects.is_empty() {
                    text("Choose New Project or drop a media file here.")
                        .font(p.font_small())
                        .color(p.fg_muted)
                } else {
                    el()
                }),
        );
    } else {
        for (idx, proj) in filtered_recent.iter().enumerate() {
            let p_open = proj.media_path.clone();
            let p_double = proj.media_path.clone();
            let p_pin = proj.media_path.clone();
            let p_recover = proj.media_path.clone();
            let p_del = proj.media_path.clone();
            let exists = proj.exists_on_disk;
            let saved_perm = proj.is_saved_permanently;
            let draft = proj.has_newer_draft;
            let subtitle_status = if proj.cues == 0 {
                "No subtitles".to_string()
            } else if proj.translated > 0 {
                format!("{} cues · {} translated", proj.cues, proj.translated)
            } else {
                format!("{} cues", proj.cues)
            };
            let project_title = if proj.project_name.is_empty() {
                &proj.filename
            } else {
                &proj.project_name
            };
            let thumb_box = if let Some(px) = s.recent_thumbs.get(&proj.media_path) {
                el().w(p.sz(68.0))
                    .h(p.sz(40.0))
                    .radius(p.r_sm)
                    .clip_rounded(p.r_sm)
                    .border(1.0, p.border)
                    .child(el().w_full().h_full().pixels_fit(px, SurfaceFit::Fill))
            } else {
                el().w(p.sz(68.0))
                    .h(p.sz(40.0))
                    .radius(p.r_sm)
                    .fill(p.muted)
                    .border(1.0, p.border)
                    .center()
                    .child(
                        text(if vellum_core::edit::is_audio_only_path(&proj.media_path) {
                            "AUDIO"
                        } else {
                            "MEDIA"
                        })
                        .font(p.font_micro())
                        .color(p.fg_muted),
                    )
            };
            recent_list = recent_list
                .child(
                    row()
                        .key(format!("dash-proj-{idx}"))
                        .w_full()
                        .px(4.0)
                        .py(9.0)
                        .gap(12.0)
                        .center_y()
                        .hover_fill(p.hover)
                        .radius(p.r_sm)
                        .child(thumb_box)
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .clip_x()
                                .gap(2.0)
                                .help(proj.media_path.display().to_string())
                                .on_double_press(move |s: &mut State| {
                                    if exists {
                                        s.open_library_project(p_double.clone(), !saved_perm);
                                    }
                                })
                                .child(
                                    text(truncate_middle(
                                        project_title,
                                        if compact { 38 } else { 50 },
                                    ))
                                    .font(p.font_label())
                                    .color(if exists {
                                        p.fg
                                    } else {
                                        p.fg_muted
                                    }),
                                )
                                .child(
                                    row()
                                        .gap(5.0)
                                        .center_y()
                                        .child(
                                            text(subtitle_status)
                                                .font(p.font_small())
                                                .color(p.fg_muted),
                                        )
                                        .child(if draft {
                                            ui::badge(
                                                p,
                                                if compact {
                                                    "Draft"
                                                } else {
                                                    "Recovery available"
                                                },
                                                BadgeVariant::Warning,
                                            )
                                        } else {
                                            el().w(0.0)
                                        }),
                                ),
                        )
                        .child(if compact {
                            text(updated_label(proj.modified))
                                .font(p.font_small())
                                .color(p.fg_muted)
                        } else {
                            ui::badge(p, short_preset_name(proj.series), BadgeVariant::Secondary)
                        })
                        .child(if !saved_perm && !compact {
                            ui::button_sm(
                                p,
                                format!("dash-proj-pin-{idx}"),
                                "Save",
                                BtnVariant::Primary,
                            )
                            .help("Save permanently (protected from auto-cleanup)")
                            .on_press(move |s: &mut State| s.pin_recent_project(&p_pin))
                        } else {
                            el().w(0.0)
                        })
                        .child(
                            ui::button_sm(
                                p,
                                format!("dash-proj-open-{idx}"),
                                if !exists {
                                    "Missing file"
                                } else if saved_perm {
                                    "Open"
                                } else {
                                    "Recover"
                                },
                                if exists {
                                    BtnVariant::AccentSoft
                                } else {
                                    BtnVariant::Disabled
                                },
                            )
                            .on_press(move |s: &mut State| {
                                if exists {
                                    s.open_library_project(p_open.clone(), !saved_perm);
                                }
                            }),
                        )
                        .child(if saved_perm && draft && exists {
                            ui::button_sm(
                                p,
                                format!("dash-proj-recover-{idx}"),
                                "Recover draft",
                                BtnVariant::Outline,
                            )
                            .on_press(move |s: &mut State| {
                                s.open_library_project(p_recover.clone(), true);
                            })
                        } else {
                            el().w(0.0)
                        })
                        .child(if compact {
                            el().w(0.0)
                        } else {
                            ui::button_sm(
                                p,
                                format!("dash-proj-del-{idx}"),
                                "×",
                                BtnVariant::Ghost,
                            )
                            .help("Remove project and draft from the library (keeps source media)")
                            .on_press(move |s: &mut State| s.delete_recent_project(&p_del))
                        }),
                )
                .child(ui::separator(p));
        }
    }

    ui::card_padded(p, "dash-recent-projects", 16.0)
        .w_full()
        .gap(10.0)
        .child(
            row()
                .w_full()
                .gap(10.0)
                .center_y()
                .child(
                    col()
                        .gap(2.0)
                        .child(text("Your projects").font(p.font_h2()).color(p.fg)),
                )
                .child(spacer())
                .child(
                    text_input(&s.recent_search, p.font_small())
                        .key("dash-recent-search")
                        .label("Search projects")
                        .placeholder("Filter projects...", p.fg_muted)
                        .color(p.fg)
                        .w(p.sz(170.0))
                        .h(p.sz(26.0))
                        .px(8.0)
                        .py(4.0)
                        .radius(p.r_sm)
                        .fill(p.input_bg)
                        .border(1.0, p.border)
                        .focus_border(p.ring)
                        .on_edit(|s: &mut State| &mut s.recent_search)
                        .on_submit(move |s: &mut State, _| {
                            if let Some(project) = filtered_library(s, compact)
                                .into_iter()
                                .find(|project| project.exists_on_disk)
                            {
                                s.open_library_project(
                                    project.media_path.clone(),
                                    !project.is_saved_permanently,
                                );
                            }
                        }),
                )
                .child(ui::badge(
                    p,
                    format!("{}", filtered_recent.len()),
                    BadgeVariant::Secondary,
                )),
        )
        .child(ui::separator(p))
        .child(recent_list)
}

fn filtered_library(s: &State, compact: bool) -> Vec<&RecentProjectSummary> {
    let query = s.recent_search.text.trim().to_lowercase();
    let mut projects: Vec<_> = s
        .recent_projects
        .iter()
        .filter(|project| {
            query.is_empty()
                || project.filename.to_lowercase().contains(&query)
                || project.project_name.to_lowercase().contains(&query)
                || short_preset_name(project.series)
                    .to_lowercase()
                    .contains(&query)
        })
        .filter(|project| {
            !compact
                || match s.launcher_filter {
                    ProjectFilter::All => true,
                    ProjectFilter::Saved => project.is_saved_permanently,
                    ProjectFilter::Recovery => project.has_newer_draft,
                }
        })
        .collect();
    if compact && s.launcher_sort_by_name {
        projects.sort_by_cached_key(|project| {
            if project.project_name.is_empty() {
                &project.filename
            } else {
                &project.project_name
            }
            .to_lowercase()
        });
    }
    projects
}

fn updated_label(modified: std::time::SystemTime) -> String {
    let days = modified.elapsed().unwrap_or_default().as_secs() / 86_400;
    match days {
        0 => "Past day".into(),
        1 => "1 day ago".into(),
        n => format!("{n} days ago"),
    }
}

pub(super) fn url_import_card(s: &State, p: &Palette) -> El {
    let has_ytdlp = resolve_ytdlp_bin().is_some();
    let js_rt = detect_js_runtime().map(|(name, _)| name);
    let mut url_q_row = row().gap(4.0).center_y();
    for &uq in UrlQuality::ALL {
        let active = s.url_quality == uq;
        url_q_row = url_q_row.child(
            ui::button_sm(
                p,
                format!("dash-uq-{}", uq.label()),
                uq.label(),
                if active {
                    BtnVariant::Primary
                } else {
                    BtnVariant::Outline
                },
            )
            .on_press(move |s: &mut State| {
                if !s.url_downloading {
                    s.url_quality = uq;
                }
            }),
        );
    }

    let mut url_card = ui::card_padded(p, "dash-url-importer", 16.0)
        .w_full()
        .gap(10.0)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    col()
                        .gap(2.0)
                        .child(
                            text("Import from YouTube or a URL")
                                .font(p.font_h2())
                                .color(p.fg),
                        )
                        .child(
                            text("Choose audio only or video with audio before downloading.")
                                .font(p.font_small())
                                .color(p.fg_muted),
                        ),
                )

        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    text_input(&s.url_input, p.font_body())
                        .key("dash-url-in")
                        .label("Media URL")
                        .placeholder(
                            "Paste a YouTube or media URL",
                            p.fg_muted,
                        )
                        .color(p.fg)
                        .grow(1.0)
                        .h(p.sz(32.0))
                        .px(10.0)
                        .py(5.0)
                        .radius(p.r_sm)
                        .fill(p.input_bg)
                        .border(1.0, p.border)
                        .focus_border(p.ring)
                        .on_edit(|s: &mut State| &mut s.url_input)
                        .on_submit(|s: &mut State, _| s.start_url_download()),
                )
                .child(if s.url_downloading {
                    ui::button(p, "dash-url-stop", "Cancel", BtnVariant::Destructive)
                        .on_press(|s: &mut State| s.cancel_url_download())
                } else {
                    ui::button(
                        p,
                        "dash-url-go",
                        "Download & Open →",
                        if has_ytdlp {
                            BtnVariant::Primary
                        } else {
                            BtnVariant::Disabled
                        },
                    )
                    .on_press(|s: &mut State| s.start_url_download())
                }),
        )
        .child(url_q_row)
        .child(
            row()
                .w_full()
                .gap(12.0)
                .center_y()
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(
                            ui::switch_pill(p, "dash-url-ff", s.url_use_firefox_cookies).help("Optional: use your Firefox session for links that require sign-in")
                            .on_press(
                                |s: &mut State| {
                                    if !s.url_downloading {
                                        s.url_use_firefox_cookies = !s.url_use_firefox_cookies;
                                    }
                                },
                            ),
                        )
                        .child(
                            text("Use Firefox cookies")
                                .font(p.font_small())
                                .color(p.fg_secondary),
                        ),
                )
                .child(spacer())
                .child(
                    text("Saves to ~/Downloads")
                        .font(p.font_micro())
                        .color(p.fg_muted),
                ),
        );

    if !has_ytdlp || js_rt.is_none() {
        let hint = if !has_ytdlp {
            "Install yt-dlp and restart Vellum to enable URL import."
        } else {
            "YouTube may need Deno or Node.js. Direct media links are still available."
        };
        url_card = url_card.child(
            text(hint)
                .font(p.font_small())
                .color(p.fg_secondary)
                .wrap()
                .w_full(),
        );
    }

    if let Some(error) = &s.url_import_error {
        url_card = url_card.child(
            text(error)
                .font(p.font_small())
                .color(p.destructive)
                .w_full()
                .wrap(),
        );
    } else if s.url_downloading
        && let Some(banner) = job_status_banner(s, p)
    {
        url_card = url_card.child(banner);
    }
    url_card
}

pub(super) fn page_dashboard(s: &State, p: &Palette) -> El {
    let mut content = col()
        .key("page-dashboard")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(20.0)
        .gap(16.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(ui::page_header(
            p,
            "Projects",
            "Start with a local file or a link, or reopen a project.",
            Some(
                row().gap(8.0).child(
                    ui::button_sm(p, "dash-hdr-media", "New Project", BtnVariant::Primary)
                        .on_press(|s: &mut State| s.start_file_picker(false, false)),
                ),
            ),
        ));

    if let Some(ref rec) = s.recovery_prompt {
        content = content.child(
            row()
                .key("dash-recovery-banner")
                .w_full()
                .px(14.0)
                .py(10.0)
                .gap(12.0)
                .center_y()
                .radius(p.r_md)
                .fill(p.accent_soft)
                .border(1.0, p.accent)
                .child(ui::badge(p, "AUTO-SAVE RECOVERY", BadgeVariant::Accent))
                .child(
                    text(format!(
                        "Resume last session: {} ({} cues · {} translated)",
                        truncate_middle(&rec.filename, 46),
                        rec.cues,
                        rec.translated
                    ))
                    .font(p.font_label())
                    .color(p.fg)
                    .grow(1.0)
                    .min_w(0.0),
                )
                .child(
                    ui::button_sm(p, "dash-rec-go", "Restore Session →", BtnVariant::Primary)
                        .on_press(|s: &mut State| s.restore_recovery_session()),
                )
                .child(
                    ui::button_sm(p, "dash-rec-dim", "Discard Draft", BtnVariant::Ghost)
                        .on_press(|s: &mut State| s.discard_recovery_draft()),
                ),
        );
    }

    content
        .child(url_import_card(s, p))
        .child(project_library(s, p, false))
}

pub(super) fn setup_missing_banner(s: &State, p: &Palette) -> Option<El> {
    if s.deps.is_fully_ready() || s.is_running() || s.transcription_setup_issue().is_some() {
        return None;
    }
    let missing = s.deps.missing_core_ids();
    let names: Vec<&str> = missing.iter().map(|id| id.title()).collect();
    Some(
        row()
            .key("first-run-setup-banner")
            .w_full()
            .px(14.0)
            .py(10.0)
            .gap(10.0)
            .center_y()
            .radius(p.r_md)
            .fill(p.warning_soft)
            .border(1.0, p.warning_border)
            .child(ui::badge(p, "Setup Needed", BadgeVariant::Warning))
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(1.0)
                    .child(
                        text(format!(
                            "{} core component(s) not installed on this PC yet",
                            missing.len()
                        ))
                        .font(p.font_label())
                        .color(p.fg),
                    )
                    .child(
                        text(names.join(" · "))
                            .font(p.font_small())
                            .color(p.fg_secondary)
                            .w_full()
                            .wrap(),
                    ),
            )
            .child(
                ui::button_sm(
                    p,
                    "setup-banner-dl",
                    "Download All Missing",
                    BtnVariant::Primary,
                )
                .on_press(|s: &mut State| {
                    s.open_page(NavPage::Downloads);
                    s.start_download_all_missing();
                }),
            )
            .child(
                ui::button_sm(p, "setup-banner-open", "Setup →", BtnVariant::Outline)
                    .on_press(|s: &mut State| s.open_page(NavPage::Downloads)),
            ),
    )
}
