use super::dropdown::{DropdownKind, select_trigger};
use super::shell::{job_status_banner, short_preset_name, truncate_middle};
use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::{JobStatus, NavPage, QueueItemStatus, State, shorten_gpu};
use rune::{El, ScrollSpec, SurfaceFit, col, el, row, spacer, text, text_input};
use vellum_core::ytdl::{UrlQuality, detect_js_runtime, resolve_ytdlp_bin};

// ─── Page 1: Dashboard ────────────────────────────────────────────────────────

pub(super) fn page_dashboard(s: &State, p: &Palette) -> El {
    let gpu_val = s
        .sys_info
        .gpus
        .first()
        .map(|g| format!("{:.1} GB", g.free_mb as f32 / 1024.0))
        .unwrap_or_else(|| "CPU".to_string());
    let gpu_sub = s
        .sys_info
        .gpus
        .first()
        .map(|g| shorten_gpu(&g.name))
        .unwrap_or_else(|| format!("{} threads", s.sys_info.cpu_threads));

    let music_cues = s.segments.iter().filter(|x| x.is_music).count();
    let tr_cues = s
        .segments
        .iter()
        .filter(|x| {
            x.translation
                .as_deref()
                .is_some_and(|t| !t.trim().is_empty())
        })
        .count();
    let pending_q = s
        .queue
        .iter()
        .filter(|q| matches!(q.status, QueueItemStatus::Pending))
        .count();
    let done_q = s
        .queue
        .iter()
        .filter(|q| matches!(q.status, QueueItemStatus::Done { .. }))
        .count();

    let kpi_row = row()
        .key("dash-kpis")
        .w_full()
        .gap(12.0)
        .child(ui::kpi_card(p, "kpi-gpu", "Vulkan GPU", gpu_val, gpu_sub))
        .child(ui::kpi_card(
            p,
            "kpi-models",
            "Local Models",
            format!("{}/3", s.ready_model_count()),
            "Whisper · Silero VAD · Kim_Vocal_2",
        ))
        .child(ui::kpi_card(
            p,
            "kpi-cues",
            "Cues",
            format!("{}", s.segments.len()),
            format!("{music_cues} ♪ · {tr_cues} translated"),
        ))
        .child(ui::kpi_card(
            p,
            "kpi-queue",
            "Batch Queue",
            format!("{}", s.queue.len()),
            format!("{done_q} done · {pending_q} pending"),
        ));

    let series_dd = select_trigger(
        p,
        "dash-dd-series",
        Some("SERIES GLOSSARY & BIBLE"),
        s.series.display_name(),
        None,
        DropdownKind::SeriesPreset,
        s.open_dropdown == Some(DropdownKind::SeriesPreset),
    );
    let src_dd = select_trigger(
        p,
        "dash-dd-src",
        Some("SOURCE AUDIO LANGUAGE"),
        s.settings.source_lang.label(),
        Some((s.settings.source_lang.short_code(), BadgeVariant::Secondary)),
        DropdownKind::SourceLanguage,
        s.open_dropdown == Some(DropdownKind::SourceLanguage),
    );

    let left_card = ui::card_padded(p, "dash-quick-launch", 16.0)
        .grow(1.25)
        .min_w(0.0)
        .gap(12.0)
        .child(ui::card_header(
            p,
            "Quick Launch",
            "Select a video or subtitle file and choose the series dictionary.",
        ))
        .child(
            row()
                .w_full()
                .px(10.0)
                .py(8.0)
                .gap(8.0)
                .center_y()
                .justify_between()
                .radius(p.r_sm)
                .fill(p.input_bg)
                .border(1.0, p.border)
                .child(
                    el().grow(1.0).min_w(0.0).clip_x().child(
                        text(truncate_middle(&s.active_filename(), 46))
                            .font(p.font_mono())
                            .color(if s.input_path.text.trim().is_empty() {
                                p.fg_muted
                            } else {
                                p.fg
                            }),
                    ),
                )
                .child(
                    ui::button_sm(p, "dash-pick-vid", "Media", BtnVariant::Outline)
                        .on_press(|s: &mut State| s.start_file_picker(false, false)),
                )
                .child(
                    ui::button_sm(p, "dash-pick-srt", "Subs", BtnVariant::Ghost)
                        .on_press(|s: &mut State| s.start_file_picker(true, false)),
                ),
        )
        .child(row().w_full().gap(10.0).child(series_dd.grow(1.0)).child(src_dd.grow(1.0)))
        .child(spacer())
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(
                    ui::button_icon(
                        p,
                        "dash-run-now",
                        crate::ui::icons::Icon::Play,
                        "Transcribe",
                        BtnVariant::Primary,
                    )
                    .grow(1.1)
                    .on_press(|s: &mut State| s.start_transcription()),
                )
                .child(
                    ui::button_icon(
                        p,
                        "dash-full-auto",
                        crate::ui::icons::Icon::Wand,
                        "Full Auto",
                        BtnVariant::AccentSoft,
                    )
                    .grow(1.1)
                    .help("1-Click Commercial Pipeline: Transcribe → AI Fix & Translate → QC Fix → Burn MP4")
                    .on_press(|s: &mut State| s.start_full_auto_episode()),
                )
                .child(
                    ui::button(p, "dash-go-studio", "Studio", BtnVariant::Outline)
                        .grow(0.85)
                        .on_press(|s: &mut State| s.open_page(NavPage::Studio)),
                )
                .child(
                    ui::button(p, "dash-go-queue", "Batch", BtnVariant::Outline)
                        .grow(0.85)
                        .on_press(|s: &mut State| s.open_page(NavPage::BatchQueue)),
                ),
        );

    let right_card = ui::card_padded(p, "dash-workspace-card", 16.0)
        .grow(1.0)
        .min_w(0.0)
        .gap(10.0)
        .child(ui::card_header(
            p,
            "Active Pipeline",
            "Current engine, translation, and subtitle styling profile.",
        ))
        .child(
            col()
                .w_full()
                .child(profile_kv(
                    p,
                    "Engine",
                    &format!(
                        "Whisper {} · Vocals {}T CPU",
                        if s.settings.use_gpu { "Vulkan" } else { "CPU" },
                        s.settings.threads
                    ),
                ))
                .child(profile_kv(
                    p,
                    "Translation",
                    &format!(
                        "{} · {}",
                        s.settings.target_lang.short_label(),
                        truncate_middle(&s.settings.api_model, 22)
                    ),
                ))
                .child(profile_kv(
                    p,
                    "Silero VAD",
                    &format!(
                        "{:.2} · {}ms / {}ms",
                        s.settings.vad_threshold,
                        s.settings.vad_min_speech_ms,
                        s.settings.vad_min_silence_ms
                    ),
                ))
                .child(profile_kv(
                    p,
                    "Music ♪ Detection",
                    &format!(
                        "harm {:.2} · {:.0}ms",
                        s.settings.music_config.harm_threshold,
                        s.settings.music_config.min_steady_ms
                    ),
                ))
                .child(profile_kv(
                    p,
                    "Subtitle Style",
                    &format!(
                        "{} · {}px",
                        truncate_middle(&s.settings.ass_style.font_name, 18),
                        s.settings.ass_style.font_size
                    ),
                )),
        )
        .child(spacer())
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(
                    ui::button_sm(
                        p,
                        "dash-edit-settings",
                        "Engine Settings",
                        BtnVariant::Outline,
                    )
                    .grow(1.0)
                    .on_press(|s: &mut State| s.open_page(NavPage::Settings)),
                )
                .child(
                    ui::button_sm(p, "dash-open-tr", "AI Translator", BtnVariant::Outline)
                        .grow(1.0)
                        .on_press(|s: &mut State| s.open_page(NavPage::Translator)),
                ),
        );

    let rq = s.recent_search.text.trim().to_lowercase();
    let filtered_recent: Vec<_> = s
        .recent_projects
        .iter()
        .filter(|pr| {
            rq.is_empty()
                || pr.filename.to_lowercase().contains(&rq)
                || short_preset_name(pr.series).to_lowercase().contains(&rq)
        })
        .take(8)
        .collect();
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
                        "No saved video projects yet"
                    } else {
                        "No matching recent projects"
                    })
                    .font(p.font_label())
                    .color(p.fg_secondary),
                )
                .child(
                    text("Open or drag & drop any video anywhere on the window — each episode automatically gets its own isolated subtitles, logo, and .ASS design.")
                        .font(p.font_small())
                        .color(p.fg_muted),
                ),
        );
    } else {
        for (idx, proj) in filtered_recent.iter().enumerate() {
            let p_open = proj.media_path.clone();
            let p_pin = proj.media_path.clone();
            let p_del = proj.media_path.clone();
            let exists = proj.exists_on_disk;
            let saved_perm = proj.is_saved_permanently;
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
                    .child(text("16:9").font(p.font_micro()).color(p.fg_muted))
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
                                .gap(2.0)
                                .child(
                                    text(truncate_middle(&proj.filename, 50))
                                        .font(p.font_label())
                                        .color(if exists { p.fg } else { p.fg_muted }),
                                )
                                .child(
                                    row()
                                        .gap(5.0)
                                        .center_y()
                                        .child(ui::badge(
                                            p,
                                            if saved_perm { "Saved" } else { "Unsaved Draft" },
                                            if saved_perm {
                                                BadgeVariant::Success
                                            } else {
                                                BadgeVariant::Warning
                                            },
                                        ))
                                        .child(ui::badge(
                                            p,
                                            if proj.cues > 0 {
                                                format!("Transcribed · {}", proj.cues)
                                            } else {
                                                "No Subs".to_string()
                                            },
                                            if proj.cues > 0 {
                                                BadgeVariant::Success
                                            } else {
                                                BadgeVariant::Secondary
                                            },
                                        ))
                                        .child(ui::badge(
                                            p,
                                            format!("Translated {}/{}", proj.translated, proj.cues),
                                            if proj.cues > 0 && proj.translated >= proj.cues {
                                                BadgeVariant::Accent
                                            } else {
                                                BadgeVariant::Secondary
                                            },
                                        ))
                                        .child(ui::badge(
                                            p,
                                            format!("QC {}%", proj.qc_pass_pct),
                                            if proj.qc_pass_pct >= 90 {
                                                BadgeVariant::Success
                                            } else if proj.cues > 0 {
                                                BadgeVariant::Warning
                                            } else {
                                                BadgeVariant::Secondary
                                            },
                                        ))
                                        .child(ui::badge(
                                            p,
                                            if proj.has_rendered_mp4 {
                                                "MP4 ✓"
                                            } else {
                                                "Not Rendered"
                                            },
                                            if proj.has_rendered_mp4 {
                                                BadgeVariant::Success
                                            } else {
                                                BadgeVariant::Secondary
                                            },
                                        ))
                                        .child(if proj.file_size_mb > 0 {
                                            ui::badge(
                                                p,
                                                format!("{} MB", proj.file_size_mb),
                                                BadgeVariant::Secondary,
                                            )
                                        } else {
                                            el().w(0.0)
                                        })
                                        .child(if proj.has_logo {
                                            ui::badge(p, "Logo", BadgeVariant::Secondary)
                                        } else {
                                            el().w(0.0)
                                        }),
                                ),
                        )
                        .child(ui::badge(
                            p,
                            short_preset_name(proj.series),
                            BadgeVariant::Secondary,
                        ))
                        .child(if !saved_perm {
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
                                if exists { "Open →" } else { "Missing" },
                                if exists {
                                    BtnVariant::AccentSoft
                                } else {
                                    BtnVariant::Disabled
                                },
                            )
                            .on_press(move |s: &mut State| {
                                if p_open.exists() {
                                    let action = if saved_perm {
                                        crate::state::WorkspaceAction::OpenMedia(p_open.clone())
                                    } else {
                                        crate::state::WorkspaceAction::RecoverDraft(p_open.clone())
                                    };
                                    s.request_workspace_action(action);
                                }
                            }),
                        )
                        .child(
                            ui::button_sm(
                                p,
                                format!("dash-proj-del-{idx}"),
                                "×",
                                BtnVariant::Ghost,
                            )
                            .help("Remove from Recent Projects (keeps original video file)")
                            .on_press(move |s: &mut State| s.delete_recent_project(&p_del)),
                        ),
                )
                .child(ui::separator(p));
        }
    }

    let recent_card = ui::card_padded(p, "dash-recent-projects", 16.0)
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
                        .child(text("Recent Video Projects").font(p.font_h2()).color(p.fg))
                        .child(
                            text("Drag & drop MP4/SRT/PNG anywhere on the window · each episode keeps isolated subtitles, .ASS style, and logo.")
                                .font(p.font_small())
                                .color(p.fg_muted),
                        ),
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
                        .on_edit(|s: &mut State| &mut s.recent_search),
                )
                .child(ui::badge(
                    p,
                    format!("{} saved", s.recent_projects.len()),
                    BadgeVariant::Secondary,
                )),
        )
        .child(ui::separator(p))
        .child(recent_list);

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
            .on_press(move |s: &mut State| s.url_quality = uq),
        );
    }

    let url_card = ui::card_padded(p, "dash-url-importer", 16.0)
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
                            text("Import from YouTube / Direct URL")
                                .font(p.font_h2())
                                .color(p.fg),
                        )
                        .child(
                            text("Auto-solves YouTube EJS challenge with local JS runtime & Firefox cookies, then opens straight into Studio.")
                                .font(p.font_small())
                                .color(p.fg_muted),
                        ),
                )
                .child(spacer())
                .child(ui::badge(
                    p,
                    if !has_ytdlp {
                        "yt-dlp Missing".to_string()
                    } else if let Some(rt) = js_rt {
                        format!("yt-dlp + {rt} JS ✓")
                    } else {
                        "yt-dlp Ready".to_string()
                    },
                    if has_ytdlp && js_rt.is_some() {
                        BadgeVariant::Success
                    } else {
                        BadgeVariant::Warning
                    },
                )),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    text_input(&s.url_input, p.font_body())
                        .key("dash-url-in")
                        .label("Video URL")
                        .placeholder("Paste YouTube, Vimeo, or direct media URL (https://...)...", p.fg_muted)
                        .color(p.fg)
                        .grow(1.0)
                        .h(p.sz(32.0))
                        .px(10.0)
                        .py(5.0)
                        .radius(p.r_sm)
                        .fill(p.input_bg)
                        .border(1.0, p.border)
                        .focus_border(p.ring)
                        .on_edit(|s: &mut State| &mut s.url_input),
                )
                .child(if s.url_downloading {
                    ui::button(p, "dash-url-stop", "Stop", BtnVariant::Destructive)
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
        .child(
            row()
                .w_full()
                .gap(12.0)
                .center_y()
                .child(url_q_row)
                .child(el().w(1.0).h(20.0).fill(p.border))
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(
                            ui::switch_pill(p, "dash-url-ff", s.url_use_firefox_cookies)
                                .on_press(|s: &mut State| {
                                    s.url_use_firefox_cookies = !s.url_use_firefox_cookies;
                                }),
                        )
                        .child(
                            text("Use Firefox Cookies")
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

    let mut content = col()
        .key("page-dashboard")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(20.0)
        .gap(16.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .child(ui::page_header(
            p,
            "Workspace Overview",
            "GPU-accelerated movie & series transcription, bilingual AI translation, and broadcast .ASS mastering.",
            Some(
                row()
                    .gap(8.0)
                    .child(
                        ui::button_sm(p, "dash-hdr-media", "+ Open Video", BtnVariant::Outline)
                            .on_press(|s: &mut State| s.start_file_picker(false, false)),
                    )
                    .child(
                        ui::button_sm(p, "dash-hdr-studio", "Open Studio →", BtnVariant::AccentSoft)
                            .on_press(|s: &mut State| s.open_page(NavPage::Studio)),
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

    let transcription_issue =
        if s.is_running() || matches!(s.status, JobStatus::DownloadError { .. }) {
            None
        } else {
            s.transcription_setup_issue()
        };
    if let Some(issue) = transcription_issue {
        content = content.child(super::setup_issue_banner(s, p, issue));
    } else if let Some(setup_b) = setup_missing_banner(s, p) {
        content = content.child(setup_b);
    }

    content = content.child(kpi_row).child(url_card);

    if !(transcription_issue.is_some() && matches!(s.status, JobStatus::SetupRequired(_)))
        && let Some(banner) = job_status_banner(s, p)
    {
        content = content.child(banner);
    }

    content
        .child(row().w_full().gap(16.0).child(left_card).child(right_card))
        .child(recent_card)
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

fn profile_kv(p: &Palette, k: &str, v: &str) -> El {
    col()
        .w_full()
        .child(
            row()
                .w_full()
                .py(7.0)
                .px(2.0)
                .gap(10.0)
                .center_y()
                .justify_between()
                .child(text(k).font(p.font_small()).color(p.fg_secondary))
                .child(text(v).font(p.font_mono_sm()).color(p.fg)),
        )
        .child(ui::separator(p))
}
