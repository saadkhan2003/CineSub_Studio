use super::icons::Icon;
use super::shell::truncate_middle;
use super::studio_layouts::MonitorSizing;
use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::{State, StudioDockTab};
use crate::ui_pages::{SubtitleOverlayCfg, subtitle_overlay};
use rune::{Color, Cursor, Drag, El, Phase, SurfaceFit, Tx, col, el, row, text};
use vellum_core::subtitle::{BurnTrackMode, format_short_ts};

/// Reusable tactile video seek / scrub bar (click anywhere or drag forward/backward)
/// used across Studio Monitor, ASSA Designer, Logo & Mosaic, Export & Burn, and Sync & Timing.
pub fn video_scrubber_bar(
    p: &Palette,
    key: &'static str,
    cur_s: f64,
    dur_s: f64,
    accent: Color,
    completed_video_mode: bool,
) -> El {
    let frac = (cur_s / dur_s.max(0.1)).clamp(0.0, 1.0) as f32;
    let right_inset = (1.0 - frac).clamp(0.0, 1.0);
    let track_bg = if p.is_light {
        ui::rgba(15, 23, 42, 0.16)
    } else {
        ui::rgba(255, 255, 255, 0.16)
    };
    let thumb_ring = if p.is_light {
        p.card
    } else {
        ui::rgb(12, 13, 18)
    };
    let thumb_fill = if p.is_light {
        accent
    } else {
        ui::rgb(248, 250, 252)
    };

    el().key(key)
        .w_full()
        .h(18.0)
        .cursor(Cursor::Pointer)
        .help("Click or drag to scrub forward / backward through the video")
        .on_drag(move |s: &mut State, d: &mut Drag, _tx: &mut Tx| {
            if !d.cancelled && matches!(d.phase, Phase::Down | Phase::Move) {
                let f = ((d.x - 6.0) / (d.w - 12.0).max(1.0)).clamp(0.0, 1.0) as f64;
                if completed_video_mode {
                    let target = f * s.rendered_player_dur_s.max(0.1);
                    s.seek_rendered_s(target);
                } else {
                    let target = f * s.effective_duration_s().max(0.1);
                    s.seek_player_ms((target * 1000.0).round() as i64);
                }
            }
        })
        .child(
            el().pin(Some(6.0), Some(6.0), Some(6.0), Some(6.0))
                .child(
                    el().pin_frac(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                        .radius(3.0)
                        .fill(track_bg),
                )
                .child(
                    el().pin_frac(Some(0.0), Some(0.0), Some(right_inset), Some(0.0))
                        .radius(3.0)
                        .fill(accent),
                ),
        )
        .child(
            el().pin(Some(0.0), Some(3.0), Some(12.0), Some(3.0)).child(
                el().pin_frac(Some(frac), Some(0.0), None, Some(0.0))
                    .w(12.0)
                    .radius(6.0)
                    .fill(thumb_fill)
                    .border(2.0, if p.is_light { thumb_ring } else { accent }),
            ),
        )
}

/// 16:9 Cinema Video / Audio Monitor Pane (side-by-side or stacked) with TRUE WYSIWYG
/// aspect-ratio-locked Video Frame Canvas (`resolve_rect` matches FFmpeg 1:1!),
/// live free-drag pixel-exact logo watermark + rotation, and 9-point ASSA subtitle preview.
pub(super) fn studio_monitor_pane(s: &State, p: &Palette, sizing: MonitorSizing) -> El {
    let side_by_side = matches!(sizing, MonitorSizing::FixedWidth(_));
    let dur_s = s.effective_duration_s();
    let cur_ms = (s.player_time_s * 1000.0).round() as i64;
    let dur_ms = (dur_s * 1000.0).round() as i64;
    let is_playing = s.player.as_ref().is_some_and(|pl| pl.is_playing());
    let is_muted = s.player.as_ref().is_some_and(|pl| pl.muted());
    let rate = s.player.as_ref().map(|pl| pl.rate()).unwrap_or(1.0);
    let stage_bg = ui::rgb(5, 5, 8);
    let (vw, vh) = s.video_size;
    let vw_f = vw.max(16) as f32;
    let vh_f = vh.max(16) as f32;
    let aspect = (vw_f / vh_f).clamp(0.4, 3.5);

    let tr_code = s.settings.target_lang.code().to_ascii_uppercase();
    let track_mode = s.settings.burn_track_mode;
    let mon_track_pills = row()
        .key("mon-track-pills")
        .gap(2.0)
        .padding(2.0)
        .radius(14.0)
        .fill(p.bg)
        .border(1.0, p.border)
        .child(
            el().key("mon-trk-orig")
                .px(8.0)
                .py(2.0)
                .radius(12.0)
                .cursor(Cursor::Pointer)
                .fill(if track_mode == BurnTrackMode::OriginalOnly {
                    p.accent
                } else {
                    Color::TRANSPARENT
                })
                .on_press(|s: &mut State| {
                    s.settings.burn_track_mode = BurnTrackMode::OriginalOnly;
                    s.ass_preview_bilingual = false;
                    s.settings_dirty = true;
                    s.mark_project_unsaved();
                })
                .child(
                    text(if s.source_lang_code() == tr_code {
                        "SRC"
                    } else {
                        s.source_lang_code()
                    })
                    .font(p.font_micro())
                    .color(if track_mode == BurnTrackMode::OriginalOnly {
                        p.accent_fg
                    } else {
                        p.fg_muted
                    }),
                ),
        )
        .child(
            el().key("mon-trk-tr")
                .px(8.0)
                .py(2.0)
                .radius(12.0)
                .cursor(Cursor::Pointer)
                .fill(if track_mode == BurnTrackMode::TranslatedOnly {
                    p.accent
                } else {
                    Color::TRANSPARENT
                })
                .on_press(|s: &mut State| {
                    s.settings.burn_track_mode = BurnTrackMode::TranslatedOnly;
                    s.ass_preview_bilingual = false;
                    s.settings_dirty = true;
                    s.mark_project_unsaved();
                })
                .child(text(&tr_code).font(p.font_micro()).color(
                    if track_mode == BurnTrackMode::TranslatedOnly {
                        p.accent_fg
                    } else {
                        p.fg_muted
                    },
                )),
        )
        .child(
            el().key("mon-trk-both")
                .px(8.0)
                .py(2.0)
                .radius(12.0)
                .cursor(Cursor::Pointer)
                .fill(if track_mode == BurnTrackMode::Bilingual {
                    p.accent
                } else {
                    Color::TRANSPARENT
                })
                .on_press(|s: &mut State| {
                    s.settings.burn_track_mode = BurnTrackMode::Bilingual;
                    s.ass_preview_bilingual = true;
                    s.settings_dirty = true;
                    s.mark_project_unsaved();
                })
                .child(text("Both").font(p.font_micro()).color(
                    if track_mode == BurnTrackMode::Bilingual {
                        p.accent_fg
                    } else {
                        p.fg_muted
                    },
                )),
        );
    let mon_track_pills = ui::studio_control(p, mon_track_pills, "mon-track-pills");

    let mon_meta = if side_by_side {
        format!("{vw}×{vh}")
    } else {
        format!("{vw}×{vh} · {}", truncate_middle(&s.active_filename(), 28))
    };
    let mon_header = row()
        .key("studio-mon-hdr")
        .w_full()
        .h(p.sz(30.0))
        .px(10.0)
        .gap(6.0)
        .center_y()
        .fill(p.sidebar)
        .child(ui::badge(
            p,
            if s.player_audio_only {
                "AUDIO"
            } else {
                "MONITOR"
            },
            if s.player_audio_only {
                BadgeVariant::Accent
            } else {
                BadgeVariant::Secondary
            },
        ))
        .child(
            el().grow(1.0)
                .min_w(0.0)
                .clip_x()
                .child(text(mon_meta).font(p.font_mono_sm()).color(p.fg_muted)),
        )
        .child(mon_track_pills)
        .child(
            ui::button_sm(
                p,
                "mon-flip-layout",
                format!("L{}/9", s.settings.studio_layout.number()),
                BtnVariant::Ghost,
            )
            .on_press(|s: &mut State| {
                let next = s.settings.studio_layout.next();
                s.apply_studio_layout(next);
            }),
        )
        .child(
            ui::button_sm(p, "mon-mpv", "mpv", BtnVariant::Outline)
                .on_press(|s: &mut State| s.open_external_mpv()),
        );

    // Inner WYSIWYG Video Frame locked to exact video aspect ratio (vw / vh).
    // (0,0)..(vw,vh) inside this box maps 1:1 to FFmpeg's burn-in pixel coordinates!
    let mut video_frame = el()
        .key("studio-video-frame")
        .aspect_fit(aspect)
        .fill(ui::rgb(12, 12, 17))
        .border(1.0, ui::rgba(255, 255, 255, 0.08))
        .clip_rounded(0.0);

    if !s.player_audio_only {
        if let Some(ref player) = s.player {
            video_frame = video_frame.child(
                el().key("studio-video-surface")
                    .w_full()
                    .h_full()
                    .video(player, SurfaceFit::Fit),
            );
        } else {
            video_frame = video_frame.child(
                col()
                    .w_full()
                    .h_full()
                    .center()
                    .gap(5.0)
                    .pb(28.0)
                    .child(
                        text(if s.input_path.text.trim().is_empty() {
                            "Drop video or audio"
                        } else {
                            "WYSIWYG Video Canvas"
                        })
                        .font(p.font_small())
                        .color(ui::rgb(161, 161, 170)),
                    )
                    .child(
                        text(format!("{vw}×{vh}"))
                            .font(p.font_mono_sm())
                            .color(ui::rgb(113, 113, 122)),
                    ),
            );
        }
    } else {
        let mut spectrum = row()
            .w(p.sz(260.0))
            .h(p.sz(48.0))
            .gap(3.0)
            .center_y()
            .justify_center();
        let bars_n = 36usize;
        let play_frac = (s.player_time_s / dur_s.max(0.1)).clamp(0.0, 1.0);
        for i in 0..bars_n {
            let frac = i as f32 / bars_n as f32;
            let amp = if !s.waveform_peaks.is_empty() {
                let idx = ((frac * s.waveform_peaks.len() as f32) as usize)
                    .min(s.waveform_peaks.len() - 1);
                s.waveform_peaks[idx]
            } else {
                0.25 + 0.55 * ((i as f32 * 0.45).sin().abs())
            };
            let bh = (amp * p.sz(44.0)).clamp(4.0, p.sz(44.0));
            let played = (frac as f64) <= play_frac;
            spectrum = spectrum.child(el().grow(1.0).h(bh).radius(1.5).fill(if played {
                p.accent
            } else {
                ui::rgb(52, 52, 64)
            }));
        }

        video_frame = video_frame.child(
            col()
                .key("studio-audio-stage")
                .w_full()
                .h_full()
                .center()
                .gap(6.0)
                .pb(38.0)
                .child(ui::badge(p, "♪ AUDIO STUDIO", BadgeVariant::Accent))
                .child(
                    text(truncate_middle(&s.active_filename(), 34))
                        .font(p.font_label())
                        .color(ui::rgb(244, 244, 245)),
                )
                .child(spectrum),
        );
    }

    // Live Logo Watermark rendered directly inside video_frame.

    // 1:1 Pixel-Exact Free-Drag Logo Overlay INSIDE video_frame (never in black pillarbox!)
    let primary_logo_op = s.settings.logo.opacity_at(s.player_time_s, dur_s);
    if s.settings.logo.enabled
        && s.settings.logo.visible_at(s.player_time_s)
        && primary_logo_op > 0.01
    {
        if let Some(ref lpx) = s.logo_pixels {
            let (lx, ly, lw, lh) = s.settings.logo.resolve_rect(vw, vh, s.logo_aspect);
            let left_f = (lx as f32 / vw_f).clamp(0.0, 0.98);
            let top_f = (ly as f32 / vh_f).clamp(0.0, 0.98);
            let right_inset = (1.0 - ((lx + lw as i32) as f32 / vw_f)).clamp(0.0, 0.98);
            let bottom_inset = (1.0 - ((ly + lh as i32) as f32 / vh_f)).clamp(0.0, 0.98);
            let alpha = s.settings.logo.base_opacity();
            let logo_fade = s.settings.logo.fade_multiplier_at(s.player_time_s, dur_s);
            let rot_rad = s.settings.logo.rotation_deg.to_radians();
            let style_open = s.studio_dock == StudioDockTab::Style;

            let backing = s
                .settings
                .logo
                .resolved_backing_rgb()
                .map(|(r, g, b)| ui::rgb(r, g, b));
            let mut logo_el = el()
                .key("stage-logo-overlay")
                .pin_frac(
                    Some(left_f),
                    Some(top_f),
                    Some(right_inset),
                    Some(bottom_inset),
                )
                .cursor(Cursor::Grab)
                .rotate(rot_rad);
            if let Some(color) = backing {
                logo_el = logo_el.layer_opacity(logo_fade).fill(color).child(
                    el().w_full()
                        .h_full()
                        .layer_opacity(alpha)
                        .pixels_fit(lpx, SurfaceFit::Fill),
                );
            } else {
                logo_el = logo_el
                    .layer_opacity(primary_logo_op)
                    .pixels_fit(lpx, SurfaceFit::Fill);
            }
            logo_el =
                logo_el.on_drag(
                    move |s: &mut State, d: &mut Drag, _tx: &mut Tx| match d.phase {
                        Phase::Down => {
                            let (cx, cy, _, _) = s.settings.logo.resolve_rect(
                                s.video_size.0,
                                s.video_size.1,
                                s.logo_aspect,
                            );
                            d.data_xy = [cx as f32, cy as f32];
                        }
                        Phase::Move => {
                            if !d.cancelled {
                                let px_per_pt = (lw as f32) / d.w.max(1.0);
                                let nx = (d.data_xy[0] + d.dx * px_per_pt).round() as i32;
                                let ny = (d.data_xy[1] + d.dy * px_per_pt).round() as i32;
                                s.move_logo_to_video_px(nx, ny);
                            }
                        }
                        Phase::Up => {
                            if !d.cancelled {
                                s.mark_project_unsaved();
                            }
                        }
                    },
                );

            if style_open {
                logo_el = logo_el.border(1.0, p.accent);
            }

            video_frame = video_frame.child(logo_el);
        }
    }

    // Secondary / Extra Watermark Layers rendered live inside Studio Monitor!
    for (ei, ex) in s.settings.extra_logos.iter().enumerate() {
        let ex_op = ex.opacity_at(s.player_time_s, dur_s);
        if !ex.visible_at(s.player_time_s) || ex_op <= 0.01 {
            continue;
        }
        let ex_path = ex.logo_path.trim();
        let px_pair: Option<(&rune::Pixels, f32)> = s
            .extra_logo_pixels
            .get(ex_path)
            .map(|(px, asp)| (px, *asp))
            .or_else(|| {
                if ex_path == s.settings.logo.logo_path.trim() {
                    s.logo_pixels.as_ref().map(|px| (px, s.logo_aspect))
                } else {
                    None
                }
            });
        if let Some((lpx, asp)) = px_pair {
            let (lx, ly, lw, lh) = ex.resolve_rect(vw, vh, asp);
            let mut layer = el().key(format!("stage-extra-logo-{ei}")).pin_frac(
                Some((lx as f32 / vw_f).clamp(0.0, 0.985)),
                Some((ly as f32 / vh_f).clamp(0.0, 0.985)),
                Some((1.0 - ((lx + lw as i32) as f32 / vw_f)).clamp(0.0, 0.985)),
                Some((1.0 - ((ly + lh as i32) as f32 / vh_f)).clamp(0.0, 0.985)),
            );
            if let Some((r, g, b)) = ex.resolved_backing_rgb() {
                layer = layer
                    .layer_opacity(ex.fade_multiplier_at(s.player_time_s, dur_s))
                    .fill(ui::rgb(r, g, b))
                    .rotate(ex.rotation_deg.to_radians())
                    .child(
                        el().w_full()
                            .h_full()
                            .layer_opacity(ex.base_opacity())
                            .pixels_fit(lpx, SurfaceFit::Fill),
                    );
            } else {
                layer = layer.child(
                    el().w_full()
                        .h_full()
                        .layer_opacity(ex_op.clamp(0.05, 1.0))
                        .rotate(ex.rotation_deg.to_radians())
                        .pixels_fit(lpx, SurfaceFit::Fill),
                );
            }
            video_frame = video_frame.child(layer);
        }
    }

    // Live 9-Point ASSA Subtitle Preview Overlay INSIDE video_frame — shared renderer with
    // exact .ASS parity (style, effects, real cue text & live editor text; no dummy samples).
    let mon_unit = if side_by_side {
        0.24 * p.scale
    } else {
        0.19 * p.scale
    };
    let sub_overlay = subtitle_overlay(
        s,
        &SubtitleOverlayCfg {
            key: "stage-sub-overlay",
            unit: mon_unit,
            preview_music_override: None,
            preview_bilingual_override: None,
            sample_when_empty: false,
            show_fx_badge: false,
            canvas_accent: None,
        },
    );
    if let Some(node) = sub_overlay.overlay {
        video_frame = video_frame.child(node);
    }

    let viewport = el()
        .key("studio-media-viewport")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(6.0)
        .center()
        .fill(stage_bg)
        .clip_rounded(0.0)
        .child(video_frame);

    // Clean Docked Transport Bar directly under Monitor (stays uncluttered even at 125%-140% zoom)
    let compact_tr = match sizing {
        MonitorSizing::FixedWidth(w) => (w / p.scale) < 420.0,
        _ => false,
    };
    let tc_label = if compact_tr {
        format!(
            "{:02}:{:02}/{:02}:{:02}",
            (cur_ms / 1000) / 60,
            (cur_ms / 1000) % 60,
            (dur_ms / 1000) / 60,
            (dur_ms / 1000) % 60,
        )
    } else {
        format!("{} / {}", format_short_ts(cur_ms), format_short_ts(dur_ms))
    };
    let mut transport = row()
        .key("studio-transport")
        .w_full()
        .h(p.sz(34.0))
        .px(6.0)
        .gap(2.0)
        .center_y()
        .clip_x()
        .fill(p.card);
    if !compact_tr {
        transport = transport.child(
            ui::button_sm(p, "tr-b5", "−5s", BtnVariant::Ghost)
                .on_press(|s: &mut State| s.seek_player_delta_s(-5.0)),
        );
    }
    transport = transport
        .child(
            ui::button_sm(p, "tr-bf", "−1f", BtnVariant::Ghost)
                .on_press(|s: &mut State| s.step_player_frames(-1)),
        )
        .child(
            ui::button_sm_icon(
                p,
                "tr-play",
                if is_playing { Icon::Pause } else { Icon::Play },
                "",
                if is_playing {
                    BtnVariant::AccentSoft
                } else {
                    BtnVariant::Primary
                },
            )
            .w(p.sz(32.0))
            .h(p.sz(32.0))
            .radius(p.sz(16.0))
            .px(0.0)
            .on_press(|s: &mut State| s.toggle_play()),
        )
        .child(
            ui::button_sm(p, "tr-ff", "+1f", BtnVariant::Ghost)
                .on_press(|s: &mut State| s.step_player_frames(1)),
        );
    if !compact_tr {
        transport = transport.child(
            ui::button_sm(p, "tr-f5", "+5s", BtnVariant::Ghost)
                .on_press(|s: &mut State| s.seek_player_delta_s(5.0)),
        );
    }
    let transport = transport
        .child(el().w(1.0).h(14.0).fill(p.border))
        .child(
            el().grow(1.0)
                .min_w(0.0)
                .clip_x()
                .child(text(tc_label).font(p.font_mono_sm()).color(p.fg)),
        )
        .child(
            ui::button_sm(p, "tr-rate", format!("{rate:.1}×"), BtnVariant::Ghost)
                .on_press(|s: &mut State| s.cycle_playback_rate()),
        )
        .child(
            ui::button_sm_icon(
                p,
                "tr-mute",
                if is_muted || s.player_volume <= 0.01 {
                    Icon::VolumeMute
                } else {
                    Icon::Volume
                },
                "",
                BtnVariant::Ghost,
            )
            .w(p.sz(28.0))
            .px(0.0)
            .on_press(|s: &mut State| s.toggle_mute()),
        )
        .child(if !compact_tr {
            let vf = if is_muted {
                0.0
            } else {
                s.player_volume.clamp(0.0, 1.0)
            };
            el().key("tr-vol-slider")
                .w(p.sz(54.0))
                .h(16.0)
                .cursor(Cursor::Pointer)
                .help(format!("Volume: {:.0}% (drag to adjust)", vf * 100.0))
                .on_drag(|s: &mut State, d: &mut Drag, _tx: &mut Tx| {
                    if !d.cancelled && matches!(d.phase, Phase::Down | Phase::Move) {
                        let v = (d.x / d.w.max(1.0)).clamp(0.0, 1.0);
                        s.set_player_volume(v);
                    }
                })
                .child(
                    el().pin(Some(2.0), Some(6.0), Some(2.0), Some(6.0))
                        .radius(2.0)
                        .fill(p.muted)
                        .child(
                            el().pin_frac(
                                Some(0.0),
                                Some(0.0),
                                Some((1.0 - vf).clamp(0.0, 1.0)),
                                Some(0.0),
                            )
                            .radius(2.0)
                            .fill(p.accent),
                        ),
                )
        } else {
            el()
        });

    let scrub_strip = el()
        .key("studio-monitor-scrub-strip")
        .w_full()
        .px(6.0)
        .pt(2.0)
        .fill(p.card)
        .child(video_scrubber_bar(
            p,
            "studio-monitor-scrub",
            s.player_time_s,
            dur_s,
            p.accent,
            false,
        ));

    let pane = col()
        .key("studio-monitor-pane")
        .fill(stage_bg)
        .child(mon_header)
        .child(ui::separator(p))
        .child(viewport)
        .child(ui::separator(p))
        .child(scrub_strip)
        .child(transport);

    match sizing {
        MonitorSizing::FixedWidth(w) => pane.w(w).h_full(),
        MonitorSizing::FixedHeight(h) => pane.w_full().h(h),
        MonitorSizing::Flex(g) => pane.grow(g).min_w(0.0).min_h(0.0).w_full().h_full(),
    }
}
