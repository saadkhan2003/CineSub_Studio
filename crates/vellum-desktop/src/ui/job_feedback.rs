use crate::shadcn::{self as ui, BtnVariant, Palette};
use crate::state::{JobStatus, NavPage, SettingsTab, SetupIssue, State};
use rune::{El, Tx, row, text};
use std::path::Path;
use vellum_core::downloads::{DownloadableId, catalog_whisper_id};

pub(crate) fn setup_issue_banner(s: &State, p: &Palette, issue: SetupIssue) -> El {
    let busy = s.is_running();
    let mut actions = row().gap(8.0).center_y();
    let (description, detail) = match issue {
        SetupIssue::Whisper => {
            let health = &s.deps.active_whisper;
            let model = health.path.as_deref().and_then(catalog_whisper_id);
            let fallback = DownloadableId::WHISPER_MODELS
                .iter()
                .copied()
                .find(|&id| Some(id) != model && s.deps.whisper_health(id).installed);
            let primary = if let Some(id) =
                model.or_else(|| fallback.is_none().then_some(DownloadableId::WhisperTurbo))
            {
                ui::button_sm(
                    p,
                    "setup-download-whisper",
                    if model.is_some() {
                        "Download model"
                    } else {
                        "Download Turbo"
                    },
                    if busy {
                        BtnVariant::Disabled
                    } else if fallback.is_some() {
                        BtnVariant::Outline
                    } else {
                        BtnVariant::Primary
                    },
                )
                .on_press(move |s: &mut State| {
                    if !s.is_running() {
                        if model.is_none()
                            && let Some(path) = id.whisper_rel_path()
                        {
                            s.activate_whisper_model(path);
                        }
                        s.open_page(NavPage::Downloads);
                        s.start_download_item(id);
                    }
                })
            } else {
                model_settings_button(p, BtnVariant::Outline)
            };
            if let Some(id) = fallback
                && let Some(path) = id.whisper_rel_path()
            {
                actions = actions.child(
                    ui::button_sm(
                        p,
                        "setup-use-whisper",
                        "Use installed model",
                        if busy {
                            BtnVariant::Disabled
                        } else {
                            BtnVariant::Primary
                        },
                    )
                    .help(id.title())
                    .on_press(move |s: &mut State| s.activate_whisper_model(path)),
                );
            }
            actions = actions.child(primary);
            if model.is_some() || fallback.is_none() {
                actions = actions.child(model_settings_button(p, BtnVariant::Ghost));
            }
            let filename = health
                .path
                .as_deref()
                .and_then(Path::file_name)
                .map(|name| name.to_string_lossy())
                .filter(|name| !name.is_empty());
            let name = model
                .map(DownloadableId::whisper_short_label)
                .or(filename.as_deref())
                .unwrap_or("The selected model");
            let description = if health.size_bytes > 0 {
                format!("{name} is incomplete. Choose a model to continue.")
            } else {
                format!("{name} could not be found. Choose a model to continue.")
            };
            let detail = format!(
                "{}\nConfigured path: {}\nResolved path: {}\n{}",
                issue.title(),
                s.settings.whisper_model_path,
                health
                    .path
                    .as_deref()
                    .map_or_else(|| "None".to_string(), |path| path.display().to_string()),
                health.detail
            );
            (description, detail)
        }
        SetupIssue::Ffmpeg => {
            actions = actions.child(
                ui::button_sm(
                    p,
                    "setup-download-ffmpeg",
                    "Install FFmpeg",
                    if busy {
                        BtnVariant::Disabled
                    } else {
                        BtnVariant::Primary
                    },
                )
                .on_press(|s: &mut State| {
                    s.open_page(NavPage::Downloads);
                    s.start_download_item(DownloadableId::FfmpegSuite);
                }),
            );
            (
                "Vellum needs FFmpeg to read audio and video. Install it, then retry the job."
                    .into(),
                format!("{}\n{}", issue.title(), s.deps.ffmpeg.detail),
            )
        }
    };
    problem_card(
        p,
        "setup-issue",
        issue.title(),
        &description,
        actions.child(copy_details(p, detail)),
        true,
    )
}

fn model_settings_button(p: &Palette, variant: BtnVariant) -> El {
    ui::button_sm(p, "setup-model-paths", "Model paths", variant).on_press(|s: &mut State| {
        s.open_page(NavPage::Settings);
        s.settings_tab = SettingsTab::Paths;
    })
}

pub(crate) fn job_error_banner(p: &Palette, err: &str) -> El {
    let summary = super::shell::truncate_middle(err.lines().next().unwrap_or_default(), 170);
    problem_card(
        p,
        "job-error",
        "Task failed",
        &summary,
        row()
            .gap(8.0)
            .center_y()
            .child(copy_details(p, err.to_owned()))
            .child(dismiss_error(p)),
        false,
    )
}

pub(crate) fn download_error_banner(p: &Palette, id: DownloadableId, detail: &str) -> El {
    problem_card(
        p,
        "download-error",
        "Download failed",
        &format!(
            "{} couldn’t be downloaded. Retry the download or copy the details.",
            id.title()
        ),
        row()
            .gap(8.0)
            .center_y()
            .child(
                ui::button_sm(p, "download-retry", "Retry download", BtnVariant::Primary).on_press(
                    move |s: &mut State| {
                        s.open_page(NavPage::Downloads);
                        s.start_download_item(id);
                    },
                ),
            )
            .child(copy_details(p, format!("{}\n{detail}", id.title())))
            .child(dismiss_error(p)),
        false,
    )
}

fn dismiss_error(p: &Palette) -> El {
    ui::button_sm(p, "job-error-dismiss", "Dismiss", BtnVariant::Ghost).on_press(|s: &mut State| {
        if matches!(
            s.status,
            JobStatus::Error(_) | JobStatus::DownloadError { .. }
        ) {
            s.status = JobStatus::Idle;
            s.toast = None;
        }
    })
}

fn copy_details(p: &Palette, detail: String) -> El {
    ui::button_sm(p, "job-copy-details", "Copy details", BtnVariant::Ghost).on_press(
        move |s: &mut State, tx: &mut Tx| {
            tx.copy(detail.clone());
            s.toast = Some("Copied error details.".into());
        },
    )
}

fn problem_card(
    p: &Palette,
    key: &str,
    title: &str,
    description: &str,
    actions: El,
    setup: bool,
) -> El {
    let (background, border, accent) = if setup {
        (p.warning_soft, p.warning_border, p.warning)
    } else {
        (p.destructive_soft, p.destructive_border, p.destructive)
    };
    ui::card_padded(p, key, 12.0)
        .w_full()
        .gap(5.0)
        .fill(background)
        .border(1.0, border)
        .child(text(title).font(p.font_label()).color(accent))
        .child(
            text(description)
                .font(p.font_small())
                .color(p.fg)
                .w_full()
                .wrap(),
        )
        .child(actions)
}
