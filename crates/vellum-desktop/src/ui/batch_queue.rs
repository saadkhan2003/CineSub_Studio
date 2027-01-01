use super::shell::{job_status_banner, short_preset_name, truncate_middle};
use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::{QueueItem, QueueItemStatus, State};
use rune::{El, ScrollSpec, col, el, row, spacer, text, text_input};
use std::sync::atomic::Ordering;

// ─── Page 3: Batch Queue ──────────────────────────────────────────────────────

pub(super) fn page_batch_queue(s: &State, p: &Palette) -> El {
    let pending = s
        .queue
        .iter()
        .filter(|q| {
            matches!(
                q.status,
                QueueItemStatus::Pending | QueueItemStatus::Failed(_)
            )
        })
        .count();
    let done_count = s
        .queue
        .iter()
        .filter(|q| matches!(q.status, QueueItemStatus::Done { .. }))
        .count();
    let failed_count = s
        .queue
        .iter()
        .filter(|q| matches!(q.status, QueueItemStatus::Failed(_)))
        .count();
    let is_paused = s.queue_paused.load(Ordering::Relaxed);
    let run_disabled = s.is_running() || pending == 0;

    let mut header_actions = row()
        .gap(6.0)
        .center_y()
        .child(
            ui::button_sm(p, "bq-add-files", "+ Episodes", BtnVariant::Outline)
                .on_press(|s: &mut State| s.start_file_picker(false, true)),
        )
        .child(
            ui::button_sm(p, "bq-add-folder", "+ Folder", BtnVariant::Outline)
                .help("Add all supported media files from a folder and its subfolders")
                .on_press(|s: &mut State| s.start_folder_picker()),
        )
        .child(
            ui::button_sm(p, "bq-add-cur", "+ Current", BtnVariant::Outline)
                .on_press(|s: &mut State| s.enqueue_current_file()),
        );
    if failed_count > 0 && !s.queue_running {
        header_actions = header_actions.child(
            ui::button_sm(
                p,
                "bq-retry-fail",
                format!("Retry ({failed_count})"),
                BtnVariant::Outline,
            )
            .on_press(|s: &mut State| s.retry_failed_queue_items()),
        );
    }
    if s.queue_running {
        header_actions = header_actions
            .child(
                ui::button_sm(
                    p,
                    "bq-pause",
                    if is_paused { "▶ Resume" } else { "⏸ Pause" },
                    BtnVariant::AccentSoft,
                )
                .on_press(|s: &mut State| s.toggle_queue_pause()),
            )
            .child(
                ui::button_sm(p, "bq-skip", "Skip", BtnVariant::Outline)
                    .on_press(|s: &mut State| s.skip_current_queue_item()),
            )
            .child(
                ui::button_sm(p, "bq-cancel", "Cancel", BtnVariant::Destructive)
                    .on_press(|s: &mut State| s.cancel_batch_queue()),
            );
    } else {
        header_actions = header_actions.child(
            ui::button(
                p,
                "bq-run",
                format!("▶ Run Queue ({pending})"),
                if run_disabled {
                    BtnVariant::Disabled
                } else {
                    BtnVariant::Primary
                },
            )
            .on_press(|s: &mut State| s.start_batch_queue()),
        );
    }

    let mut options_strip = row()
        .key("bq-options-strip")
        .w_full()
        .px(16.0)
        .py(11.0)
        .gap(16.0)
        .center_y()
        .radius(p.r_md)
        .fill(p.card)
        .border(1.0, p.border)
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(
                    ui::switch_pill(p, "bq-split-pill", s.settings.batch_auto_split).on_press(
                        |s: &mut State| {
                            s.settings.batch_auto_split = !s.settings.batch_auto_split;
                            s.settings_dirty = true;
                        },
                    ),
                )
                .child(
                    col()
                        .gap(1.0)
                        .child(text("Auto-Split").font(p.font_label()).color(p.fg))
                        .child(
                            text(format!("≤{}w/sent", s.settings.max_words_per_cue))
                                .font(p.font_micro())
                                .color(p.fg_muted),
                        ),
                ),
        )
        .child(el().w(1.0).h(24.0).fill(p.border))
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(
                    ui::switch_pill(
                        p,
                        "bq-auto-pill",
                        s.settings.batch_ai_translate || s.settings.auto_translate_after,
                    )
                    .on_press(|s: &mut State| {
                        let next =
                            !(s.settings.batch_ai_translate || s.settings.auto_translate_after);
                        s.settings.batch_ai_translate = next;
                        s.settings.auto_translate_after = next;
                        s.settings_dirty = true;
                    }),
                )
                .child(
                    col()
                        .gap(1.0)
                        .child(text("AI Fix + Translate").font(p.font_label()).color(p.fg))
                        .child(
                            text(format!("→ {}", s.settings.target_lang.short_label()))
                                .font(p.font_micro())
                                .color(p.fg_muted),
                        ),
                ),
        )
        .child(el().w(1.0).h(24.0).fill(p.border))
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(
                    ui::switch_pill(p, "bq-burn-pill", s.settings.batch_burn_mp4).on_press(
                        |s: &mut State| {
                            s.settings.batch_burn_mp4 = !s.settings.batch_burn_mp4;
                            s.settings_dirty = true;
                        },
                    ),
                )
                .child(
                    col()
                        .gap(1.0)
                        .child(text("Burn MP4").font(p.font_label()).color(p.fg))
                        .child(
                            text(s.settings.video_encoder.label())
                                .font(p.font_micro())
                                .color(p.fg_muted),
                        ),
                ),
        )
        .child(el().w(1.0).h(24.0).fill(p.border))
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(
                    ui::switch_pill(p, "bq-biling-pill", s.settings.bilingual_export).on_press(
                        |s: &mut State| {
                            s.settings.bilingual_export = !s.settings.bilingual_export;
                            s.settings_dirty = true;
                        },
                    ),
                )
                .child(
                    col()
                        .gap(1.0)
                        .child(text("Bilingual").font(p.font_label()).color(p.fg))
                        .child(
                            text("TR + Translated")
                                .font(p.font_micro())
                                .color(p.fg_muted),
                        ),
                ),
        )
        .child(el().w(1.0).h(24.0).fill(p.border))
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(
                    ui::switch_pill(p, "bq-notify-pill", s.settings.notify_on_complete).on_press(
                        |s: &mut State| {
                            s.settings.notify_on_complete = !s.settings.notify_on_complete;
                            s.settings_dirty = true;
                        },
                    ),
                )
                .child(
                    col()
                        .gap(1.0)
                        .child(text("Notify").font(p.font_label()).color(p.fg))
                        .child(text("Desktop alert").font(p.font_micro()).color(p.fg_muted)),
                ),
        )
        .child(spacer())
        .child(ui::badge(
            p,
            format!("{} total · {} done", s.queue.len(), done_count),
            BadgeVariant::Secondary,
        ));

    if done_count > 0 {
        options_strip = options_strip.child(
            ui::button_sm(p, "bq-clear-done", "Clear Done", BtnVariant::Outline)
                .on_press(|s: &mut State| s.clear_finished_queue()),
        );
    }

    let mut list = ui::card(p, "bq-table").w_full();
    list = list
        .child(
            row()
                .w_full()
                .h(p.sz(32.0))
                .px(16.0)
                .gap(12.0)
                .center_y()
                .fill(p.muted)
                .child(el().grow(1.5).child(ui::section_label(p, "EPISODE FILE")))
                .child(
                    el().w(p.sz(140.0))
                        .child(ui::section_label(p, "SERIES (CLICK)")),
                )
                .child(el().w(p.sz(210.0)).child(ui::section_label(p, "STATUS")))
                .child(
                    el().w(p.sz(112.0))
                        .center()
                        .child(ui::section_label(p, "ACTIONS")),
                ),
        )
        .child(ui::separator(p));

    if s.queue.is_empty() {
        list = list.child(
            col()
                .w_full()
                .py(44.0)
                .center()
                .gap(8.0)
                .child(
                    text("No episodes in queue")
                        .font(p.font_h2())
                        .color(p.fg_secondary),
                )
                .child(
                    text("Drag & drop episodes, movies, clips, or whole folders anywhere on the window, or click + Episodes or + Folder to batch-process overnight.")
                        .font(p.font_small())
                        .color(p.fg_muted),
                )
                .child(
                    el().pt(6.0).child(
                        row()
                            .gap(8.0)
                            .child(
                                ui::button_sm(
                                    p,
                                    "bq-empty-add",
                                    "+ Add Episodes",
                                    BtnVariant::AccentSoft,
                                )
                                .on_press(|s: &mut State| s.start_file_picker(false, true)),
                            )
                            .child(
                                ui::button_sm(
                                    p,
                                    "bq-empty-folder",
                                    "+ Add Folder",
                                    BtnVariant::Outline,
                                )
                                .on_press(|s: &mut State| s.start_folder_picker()),
                            ),
                    ),
                ),
        );
    } else {
        for item in &s.queue {
            list = list.child(batch_queue_row(p, item)).child(ui::separator(p));
        }
    }

    let watch_on = s.settings.watch_config.enabled;
    let watch_card = ui::card_padded(p, "bq-watch-card", 14.0)
        .w_full()
        .gap(9.0)
        .border(1.0, if watch_on { p.accent } else { p.border })
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    ui::switch_pill(p, "bq-watch-en", watch_on)
                        .help("Automatically monitor this folder for new episodes/movies and run overnight pipeline")
                        .on_press(|s: &mut State| s.toggle_watch_folder()),
                )
                .child(
                    text("Watch Folder Automation (Overnight Inbox)")
                        .font(p.font_h2())
                        .color(p.fg),
                )
                .child(ui::badge(
                    p,
                    if watch_on {
                        format!("Watching · {} done", s.watch_history.processed_keys.len())
                    } else {
                        "Off".to_string()
                    },
                    if watch_on { BadgeVariant::Success } else { BadgeVariant::Secondary },
                ))
                .child(spacer())
                .child(
                    ui::button_sm(p, "bq-watch-browse", "Browse...", BtnVariant::Outline)
                        .on_press(|s: &mut State| s.pick_watch_folder()),
                )
                .child(
                    ui::button_sm(p, "bq-watch-open", "Open Inbox", BtnVariant::Outline)
                        .on_press(|s: &mut State| s.open_watch_folder()),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    text_input(&s.watch_folder_input, p.font_mono_sm())
                        .key("bq-watch-path")
                        .label("Watch folder path")
                        .placeholder("~/VellumInbox", p.fg_muted)
                        .color(p.fg)
                        .grow(1.0)
                        .h(p.sz(28.0))
                        .px(8.0)
                        .py(4.0)
                        .radius(p.r_sm)
                        .fill(p.input_bg)
                        .border(1.0, p.border)
                        .focus_border(p.ring)
                        .on_edit(|s: &mut State| &mut s.watch_folder_input),
                )
                .child(
                    ui::button_sm(
                        p,
                        "bq-watch-scout",
                        if s.settings.watch_config.auto_entity_scout {
                            "Auto-Scout Names ✓"
                        } else {
                            "Auto-Scout Names"
                        },
                        if s.settings.watch_config.auto_entity_scout {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Outline
                        },
                    )
                    .help("Discover new characters & places into Living Series Memory before translating")
                    .on_press(|s: &mut State| {
                        s.settings.watch_config.auto_entity_scout =
                            !s.settings.watch_config.auto_entity_scout;
                        s.settings_dirty = true;
                    }),
                )
                .child(
                    ui::button_sm(
                        p,
                        "bq-watch-qc",
                        if s.settings.watch_config.auto_qc_fix {
                            "Auto-QC ✓"
                        } else {
                            "Auto-QC"
                        },
                        if s.settings.watch_config.auto_qc_fix {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Outline
                        },
                    )
                    .help("Automatically run Netflix QC cleanup before saving & burning MP4")
                    .on_press(|s: &mut State| {
                        s.settings.watch_config.auto_qc_fix =
                            !s.settings.watch_config.auto_qc_fix;
                        s.settings_dirty = true;
                    }),
                )
                .child(
                    ui::button_sm(
                        p,
                        "bq-watch-move",
                        if s.settings.watch_config.move_processed {
                            "Move → Processed ✓"
                        } else {
                            "Keep in Inbox"
                        },
                        if s.settings.watch_config.move_processed {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Outline
                        },
                    )
                    .help("Move completed source files into <Inbox>/Processed/ after rendering")
                    .on_press(|s: &mut State| {
                        s.settings.watch_config.move_processed =
                            !s.settings.watch_config.move_processed;
                        s.settings_dirty = true;
                    }),
                ),
        );

    let mut page = col()
        .key("page-batch-queue")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(20.0)
        .gap(16.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .child(ui::page_header(
            p,
            "Batch Queue",
            "Transcribe, scout new names, translate, QC-fix, and burn multiple episodes or Watch Folder drops automatically.",
            Some(header_actions),
        ))
        .child(options_strip)
        .child(watch_card);

    if let Some(banner) = job_status_banner(s, p) {
        page = page.child(banner);
    }

    if let Some(ref summary) = s.batch_summary_note {
        page = page.child(
            row()
                .key("bq-summary-banner")
                .w_full()
                .px(14.0)
                .py(9.0)
                .gap(8.0)
                .center_y()
                .radius(p.r_sm)
                .fill(p.success_soft)
                .border(1.0, p.success)
                .child(ui::badge(p, "BATCH REPORT", BadgeVariant::Success))
                .child(
                    text(summary.clone())
                        .font(p.font_small())
                        .color(p.fg)
                        .grow(1.0)
                        .min_w(0.0)
                        .wrap(),
                )
                .child(
                    ui::button_sm(p, "bq-summary-clr", "Dismiss", BtnVariant::Ghost)
                        .on_press(|s: &mut State| s.batch_summary_note = None),
                ),
        );
    }

    page.child(list)
}

fn batch_queue_row(p: &Palette, item: &QueueItem) -> El {
    let id = item.id;
    let name = item
        .path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("episode.mp4");

    let (status_badge, bar_pct, bar_color) = match &item.status {
        QueueItemStatus::Pending => (
            ui::badge(p, "Queued", BadgeVariant::Secondary),
            None,
            p.fg_muted,
        ),
        QueueItemStatus::Running { progress, stage } => (
            ui::badge(
                p,
                format!("{stage} · {:.0}%", progress * 100.0),
                BadgeVariant::Accent,
            ),
            Some(*progress),
            p.accent,
        ),
        QueueItemStatus::Done { cues, music, .. } => (
            ui::badge(p, format!("{cues} cues · {music} ♪"), BadgeVariant::Success),
            Some(1.0),
            p.success,
        ),
        QueueItemStatus::Failed(err) => (
            ui::badge(p, truncate_middle(err, 22), BadgeVariant::Destructive),
            None,
            p.destructive,
        ),
    };

    let mut progress_col = col().w(p.sz(210.0)).gap(5.0).child(status_badge);
    if let Some(pct) = bar_pct {
        progress_col = progress_col.child(ui::progress_bar(p, pct, bar_color, 3.0));
    }

    let outputs = match &item.status {
        QueueItemStatus::Done { outputs, .. } => Some(outputs),
        _ => None,
    };
    let is_done = outputs.is_some();
    let item_path = item.path.clone();
    let item_path_dir = outputs
        .and_then(|paths| paths.first())
        .cloned()
        .unwrap_or_else(|| item.path.clone());
    row()
        .key(format!("bq-row-{id}"))
        .w_full()
        .px(14.0)
        .py(10.0)
        .gap(12.0)
        .center_y()
        .hover_fill(p.hover)
        .child(
            text(name)
                .font(p.font_label())
                .color(p.fg)
                .grow(1.5)
                .min_w(0.0),
        )
        .child(
            el().w(p.sz(140.0)).child(
                ui::button_sm(
                    p,
                    format!("bq-ser-{id}"),
                    short_preset_name(item.series),
                    BtnVariant::Outline,
                )
                .help("Click to cycle Series Glossary for this episode")
                .on_press(move |s: &mut State| s.cycle_queue_item_series(id)),
            ),
        )
        .child(progress_col)
        .child(
            row()
                .w(p.sz(112.0))
                .gap(3.0)
                .center()
                .child(if is_done {
                    ui::button_sm(p, format!("bq-open-{id}"), "Open", BtnVariant::AccentSoft)
                        .px(5.0)
                        .on_press(move |s: &mut State| {
                            s.request_workspace_action(crate::state::WorkspaceAction::OpenMedia(
                                item_path.clone(),
                            ));
                        })
                } else {
                    ui::button_sm(p, format!("bq-up-{id}"), "↑", BtnVariant::Ghost)
                        .px(4.0)
                        .on_press(move |s: &mut State| s.move_queue_item(id, -1))
                })
                .child(if is_done {
                    ui::button_sm(p, format!("bq-dir-{id}"), "Files", BtnVariant::Outline)
                        .px(5.0)
                        .on_press(move |s: &mut State| s.open_path_in_file_manager(&item_path_dir))
                } else {
                    ui::button_sm(p, format!("bq-dn-{id}"), "↓", BtnVariant::Ghost)
                        .px(4.0)
                        .on_press(move |s: &mut State| s.move_queue_item(id, 1))
                })
                .child(
                    ui::button_sm(p, format!("bq-rm-{id}"), "×", BtnVariant::Ghost)
                        .px(4.0)
                        .on_press(move |s: &mut State| s.remove_queue_item(id)),
                ),
        )
}
