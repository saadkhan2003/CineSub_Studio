use super::shell::truncate_middle;
use crate::settings::StudioLayout;
use crate::shadcn::{self as ui, BtnVariant, Palette};
use crate::state::{CueDragMode, State};
use cinesub_core::edit::QcReport;
use cinesub_core::subtitle::{BurnTrackMode, format_short_ts};
use rune::{
    Cursor, Drag, El, Phase, Pixels, SurfaceFit, Tx, WheelEvent, col, el, row, spacer, text,
};
use std::cell::RefCell;

const GUTTER_W: f32 = 34.0;

/// Computes a clean human-friendly ruler step in seconds for the visible viewport span.
fn nice_ruler_step_s(span_s: f64) -> f64 {
    for &step in &[0.5, 1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0] {
        if span_s / step <= 9.0 {
            return step;
        }
    }
    600.0
}

#[inline]
fn blend_px(buf: &mut [u8], idx: usize, r: u8, g: u8, b: u8, a: u8) {
    if a == 255 {
        buf[idx] = r;
        buf[idx + 1] = g;
        buf[idx + 2] = b;
        buf[idx + 3] = 255;
    } else if a > 0 {
        let af = a as u32;
        let inv = 255 - af;
        buf[idx] = ((r as u32 * af + buf[idx] as u32 * inv) / 255) as u8;
        buf[idx + 1] = ((g as u32 * af + buf[idx + 1] as u32 * inv) / 255) as u8;
        buf[idx + 2] = ((b as u32 * af + buf[idx + 2] as u32 * inv) / 255) as u8;
        buf[idx + 3] = 255;
    }
}

#[derive(PartialEq)]
struct WaveformCacheKey {
    is_light: bool,
    peaks_len: usize,
    peaks_sig: u64,
    view_start_ms: i64,
    view_end_ms: i64,
    dur_ms: i64,
    step_ms: i64,
    vzoom_q: i32,
    play_x: i32,
    sel_cue: Option<(i64, i64)>,
    drag_sel: Option<(i64, i64)>,
    music_sig: u64,
    spectrogram: bool,
}

#[derive(PartialEq)]
struct MinimapCacheKey {
    is_light: bool,
    peaks_len: usize,
    peaks_sig: u64,
    dur_ms: i64,
    view_start_q: i32,
    view_end_q: i32,
    zoomed: bool,
    segs_sig: u64,
}

thread_local! {
    static WF_CACHE: RefCell<Option<(WaveformCacheKey, Pixels)>> = const { RefCell::new(None) };
    static MM_CACHE: RefCell<Option<(MinimapCacheKey, Pixels)>> = const { RefCell::new(None) };
}

fn peaks_signature(peaks: &[f32]) -> u64 {
    let n = peaks.len();
    if n == 0 {
        return 0;
    }
    let mut h = n as u64;
    for &i in &[0, n / 4, n / 2, (n * 3) / 4, n - 1] {
        h = h.wrapping_mul(0x517c_c1b7_2722_0a95) ^ u64::from(peaks[i].to_bits());
    }
    h
}

/// Rasterizes (and caches) a razor-sharp, anti-aliased, dual-layer DAW audio waveform texture
/// (soft gradient peak envelope + glowing inner RMS core + subtle dB & time gridlines).
fn cached_waveform_pixels(
    s: &State,
    is_light: bool,
    view_start_s: f64,
    view_end_s: f64,
    dur_s: f64,
    step_s: f64,
) -> Pixels {
    let w = 1280usize;
    let h = 128usize;
    let view_start_ms = (view_start_s * 1000.0).round() as i64;
    let view_end_ms = (view_end_s * 1000.0).round() as i64;
    let view_span_s = (view_end_s - view_start_s).max(0.1);
    let play_x = (((s.player_time_s - view_start_s) / view_span_s) * w as f64)
        .round()
        .clamp(-4.0, (w + 4) as f64) as i32;

    let music_spans: Vec<(i64, i64)> = s
        .segments
        .iter()
        .filter(|seg| seg.is_music && seg.end_ms >= view_start_ms && seg.start_ms <= view_end_ms)
        .map(|seg| (seg.start_ms, seg.end_ms))
        .collect();
    let mut music_sig = music_spans.len() as u64;
    for &(a, b) in &music_spans {
        music_sig = music_sig
            .wrapping_mul(0x9e37_79b9_7f4a_7c15)
            ^ (a as u64).rotate_left(13)
            ^ (b as u64);
    }

    let sel_cue = s.selected_segment().map(|seg| (seg.start_ms, seg.end_ms));
    let drag_sel = s.waveform_selection.map(|(a, b)| {
        let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
        ((lo * 1000.0).round() as i64, (hi * 1000.0).round() as i64)
    });

    let key = WaveformCacheKey {
        is_light,
        peaks_len: s.waveform_peaks.len(),
        peaks_sig: peaks_signature(&s.waveform_peaks),
        view_start_ms,
        view_end_ms,
        dur_ms: (dur_s * 1000.0).round() as i64,
        step_ms: (step_s * 1000.0).round() as i64,
        vzoom_q: (s.waveform_vzoom * 100.0).round() as i32,
        play_x,
        sel_cue,
        drag_sel,
        music_sig,
        spectrogram: s.waveform_spectrogram,
    };

    WF_CACHE.with(|cell| {
        if let Some((ref cached_key, ref px)) = *cell.borrow() {
            if *cached_key == key {
                return px.clone();
            }
        }
        let px = render_waveform_pixels(
            s,
            is_light,
            w,
            h,
            view_start_s,
            view_end_s,
            dur_s,
            step_s,
            &music_spans,
            sel_cue,
            drag_sel,
        );
        *cell.borrow_mut() = Some((key, px.clone()));
        px
    })
}

#[allow(clippy::too_many_arguments)]
fn render_waveform_pixels(
    s: &State,
    is_light: bool,
    w: usize,
    h: usize,
    view_start_s: f64,
    view_end_s: f64,
    dur_s: f64,
    step_s: f64,
    music_spans: &[(i64, i64)],
    sel_cue: Option<(i64, i64)>,
    drag_sel: Option<(i64, i64)>,
) -> Pixels {
    let mut buf = vec![0u8; w * h * 4];
    let (bg_r, bg_g, bg_b) = if is_light { (248, 250, 252) } else { (9, 11, 16) };
    let (grid_r, grid_g, grid_b) = if is_light { (226, 232, 240) } else { (22, 26, 36) };
    let (sub_r, sub_g, sub_b) = if is_light { (237, 241, 247) } else { (15, 18, 26) };
    let (axis_r, axis_g, axis_b) = if is_light { (203, 213, 225) } else { (38, 45, 62) };

    for px in buf.chunks_exact_mut(4) {
        px[0] = bg_r;
        px[1] = bg_g;
        px[2] = bg_b;
        px[3] = 255;
    }

    let mid_f = (h as f32) * 0.5;
    let mid = (h / 2) as i32;
    let half_h = (h as f32 * 0.44).max(10.0);
    let q1 = (mid_f - half_h * 0.5).round() as usize;
    let q3 = (mid_f + half_h * 0.5).round() as usize;

    // Subtle horizontal dB guides (-6dB dashed) + crisp center 0.0 axis
    for x in 0..w {
        let i_mid = (mid as usize * w + x) * 4;
        blend_px(&mut buf, i_mid, axis_r, axis_g, axis_b, 175);
        if (x / 3) % 3 != 0 {
            let i_q1 = (q1.min(h - 1) * w + x) * 4;
            let i_q3 = (q3.min(h - 1) * w + x) * 4;
            blend_px(&mut buf, i_q1, grid_r, grid_g, grid_b, 115);
            blend_px(&mut buf, i_q3, grid_r, grid_g, grid_b, 115);
        }
    }

    // Major & minor vertical time gridlines synced to the top ruler
    let view_span_s = (view_end_s - view_start_s).max(0.1);
    let minor_step = (step_s * 0.25).max(0.05);
    let first_minor = (view_start_s / minor_step).ceil() * minor_step;
    let mut mtk = first_minor;
    let mut guard = 0usize;
    while mtk < view_end_s && guard < 160 {
        let xf = ((mtk - view_start_s) / view_span_s * w as f64).round() as usize;
        if xf < w {
            for y in (0..h).step_by(3) {
                let idx = (y * w + xf) * 4;
                blend_px(&mut buf, idx, sub_r, sub_g, sub_b, 140);
            }
        }
        mtk += minor_step;
        guard += 1;
    }
    let first_tick = (view_start_s / step_s).ceil() * step_s;
    let mut tk = first_tick;
    guard = 0;
    while tk < view_end_s && guard < 48 {
        let xf = ((tk - view_start_s) / view_span_s * w as f64).round() as usize;
        if xf < w {
            for y in 0..h {
                let idx = (y * w + xf) * 4;
                blend_px(&mut buf, idx, grid_r, grid_g, grid_b, 155);
            }
        }
        tk += step_s;
        guard += 1;
    }

    let vzoom = s.waveform_vzoom.clamp(0.5, 4.5);
    let n_p = s.waveform_peaks.len();
    let dur_safe = dur_s.max(0.1);

    for x in 0..w {
        let t0 = view_start_s + (x as f64 / w as f64) * view_span_s;
        let t1 = view_start_s + ((x + 1) as f64 / w as f64) * view_span_s;
        let t_mid = 0.5 * (t0 + t1);
        let t_ms = (t_mid * 1000.0).round() as i64;

        let (raw_peak, raw_rms) = if n_p > 1 {
            let f0 = (t0 / dur_safe) * (n_p - 1) as f64;
            let f1 = (t1 / dur_safe) * (n_p - 1) as f64;
            if (f1 - f0) <= 1.25 {
                // Smooth cosine interpolation when zoomed past 1 peak/pixel
                let f_mid = (0.5 * (f0 + f1)).clamp(0.0, (n_p - 1) as f64);
                let i0 = (f_mid.floor() as usize).min(n_p - 1);
                let i1 = (i0 + 1).min(n_p - 1);
                let frac = (f_mid - i0 as f64) as f32;
                let mu = 0.5 - 0.5 * (frac * std::f32::consts::PI).cos();
                let v = s.waveform_peaks[i0] + (s.waveform_peaks[i1] - s.waveform_peaks[i0]) * mu;
                (v, v * 0.56)
            } else {
                let i0 = (f0.floor() as usize).min(n_p - 1);
                let i1 = (f1.ceil() as usize).clamp(i0, n_p - 1);
                let mut mx = 0.0_f32;
                let mut sum_sq = 0.0_f32;
                let cnt = (i1 - i0 + 1) as f32;
                for &v in &s.waveform_peaks[i0..=i1] {
                    if v > mx {
                        mx = v;
                    }
                    sum_sq += v * v;
                }
                let rms = (sum_sq / cnt).sqrt().min(mx * 0.84);
                (mx, rms)
            }
        } else {
            let v = 0.10
                + 0.28 * ((t_mid * 3.1) as f32).sin().abs() * ((t_mid * 0.7) as f32).cos().abs();
            (v, v * 0.55)
        };

        let peak_amp = (raw_peak * vzoom).clamp(0.015, 1.0);
        let rms_amp = (raw_rms * vzoom).clamp(0.008, peak_amp * 0.84);
        let outer_f = (peak_amp * half_h).max(1.0);
        let outer_px = outer_f.floor() as i32;
        let tip_frac = (outer_f - outer_f.floor()).clamp(0.0, 1.0);
        let inner_px = ((rms_amp * half_h).round() as i32).max(0);

        let in_drag = drag_sel.is_some_and(|(a, b)| t_ms >= a && t_ms <= b);
        let in_sel = sel_cue.is_some_and(|(a, b)| t_ms >= a && t_ms <= b);
        let in_music = music_spans.iter().any(|&(a, b)| t_ms >= a && t_ms <= b);
        let played = t_mid <= s.player_time_s;

        // Sleek Pro DAW color palette (translucent peak envelope + luminous RMS core)
        // OR warm Heat-Energy Spectrogram coloring when `s.waveform_spectrogram` is enabled!
        let (out_c, core_c, crest_c) = if s.waveform_spectrogram && !in_drag {
            if peak_amp > 0.72 {
                ((220, 38, 38), (249, 115, 22), (254, 240, 138))
            } else if peak_amp > 0.42 {
                ((168, 85, 247), (236, 72, 153), (253, 186, 116))
            } else {
                ((30, 58, 138), (59, 130, 246), (147, 197, 253))
            }
        } else if in_drag {
            ((14, 165, 233), (56, 189, 248), (186, 230, 253))
        } else if in_sel {
            if is_light {
                ((99, 102, 241), (79, 70, 229), (67, 56, 202))
            } else {
                ((99, 102, 241), (139, 148, 255), (218, 224, 255))
            }
        } else if in_music {
            if is_light {
                ((217, 119, 6), (245, 158, 11), (180, 83, 9))
            } else {
                ((168, 110, 22), (224, 162, 46), (252, 214, 118))
            }
        } else if played {
            if is_light {
                ((71, 130, 168), (37, 99, 138), (30, 74, 108))
            } else {
                ((56, 118, 148), (86, 166, 204), (156, 218, 242))
            }
        } else if is_light {
            ((148, 163, 184), (108, 126, 150), (88, 106, 132))
        } else {
            ((46, 68, 92), (72, 104, 136), (118, 156, 192))
        };

        let y_top = (mid - outer_px).max(0) as usize;
        let y_bot = (mid + outer_px).min(h as i32 - 1) as usize;
        let c_top = (mid - inner_px).max(0) as usize;
        let c_bot = (mid + inner_px).min(h as i32 - 1) as usize;

        for y in y_top..=y_bot {
            let idx = (y * w + x) * 4;
            let dist_norm = ((y as i32 - mid).abs() as f32 / outer_f.max(1.0)).clamp(0.0, 1.0);
            if y == y_top || y == y_bot {
                blend_px(&mut buf, idx, crest_c.0, crest_c.1, crest_c.2, 220);
            } else if y >= c_top && y <= c_bot {
                let a = (225.0 - dist_norm * 45.0) as u8;
                blend_px(&mut buf, idx, core_c.0, core_c.1, core_c.2, a);
            } else {
                let a = (145.0 - dist_norm * 55.0) as u8;
                blend_px(&mut buf, idx, out_c.0, out_c.1, out_c.2, a);
            }
        }
        // Sub-pixel vertical anti-aliasing at waveform crests
        if tip_frac > 0.08 {
            let tip_a = (tip_frac * 155.0) as u8;
            if y_top > 0 {
                let idx = ((y_top - 1) * w + x) * 4;
                blend_px(&mut buf, idx, crest_c.0, crest_c.1, crest_c.2, tip_a);
            }
            if y_bot + 1 < h {
                let idx = ((y_bot + 1) * w + x) * 4;
                blend_px(&mut buf, idx, crest_c.0, crest_c.1, crest_c.2, tip_a);
            }
        }
    }

    Pixels::from_rgba(w as u32, h as u32, buf)
}

/// Rasterizes (and caches) a full-episode miniature overview waveform with cue-presence strip.
fn cached_minimap_pixels(
    s: &State,
    is_light: bool,
    dur_s: f64,
    view_start_s: f64,
    view_end_s: f64,
    zoomed: bool,
) -> Pixels {
    let w = 720usize;
    let h = 18usize;
    let dur_safe = dur_s.max(0.1);
    let mut segs_sig = s.segments.len() as u64;
    for seg in s.segments.iter().take(64) {
        segs_sig = segs_sig
            .wrapping_mul(0x9e37_79b9_7f4a_7c15)
            ^ (seg.start_ms as u64)
            ^ ((seg.end_ms as u64) << 1)
            ^ u64::from(seg.is_music);
    }
    let key = MinimapCacheKey {
        is_light,
        peaks_len: s.waveform_peaks.len(),
        peaks_sig: peaks_signature(&s.waveform_peaks),
        dur_ms: (dur_safe * 1000.0).round() as i64,
        view_start_q: ((view_start_s / dur_safe) * w as f64).round() as i32,
        view_end_q: ((view_end_s / dur_safe) * w as f64).round() as i32,
        zoomed,
        segs_sig,
    };

    MM_CACHE.with(|cell| {
        if let Some((ref cached_key, ref px)) = *cell.borrow() {
            if *cached_key == key {
                return px.clone();
            }
        }
        let px = render_minimap_pixels(s, is_light, w, h, dur_safe, view_start_s, view_end_s, zoomed);
        *cell.borrow_mut() = Some((key, px.clone()));
        px
    })
}

#[allow(clippy::too_many_arguments)]
fn render_minimap_pixels(
    s: &State,
    is_light: bool,
    w: usize,
    h: usize,
    dur_safe: f64,
    view_start_s: f64,
    view_end_s: f64,
    zoomed: bool,
) -> Pixels {
    let mut buf = vec![0u8; w * h * 4];
    let (bg_r, bg_g, bg_b) = if is_light { (241, 245, 249) } else { (12, 14, 20) };
    for px in buf.chunks_exact_mut(4) {
        px[0] = bg_r;
        px[1] = bg_g;
        px[2] = bg_b;
        px[3] = 255;
    }

    let mid = ((h + 2) / 2) as i32;
    let half_h = (h as f32 * 0.34).max(2.0);
    let n_p = s.waveform_peaks.len();

    for x in 0..w {
        let t_mid = ((x as f64 + 0.5) / w as f64) * dur_safe;
        let t_ms = (t_mid * 1000.0).round() as i64;
        let in_view = !zoomed || (t_mid >= view_start_s && t_mid <= view_end_s);

        let amp = if n_p > 1 {
            let f0 = (x as f64 / w as f64) * (n_p - 1) as f64;
            let f1 = ((x + 1) as f64 / w as f64) * (n_p - 1) as f64;
            let i0 = (f0.floor() as usize).min(n_p - 1);
            let i1 = (f1.ceil() as usize).clamp(i0, n_p - 1);
            s.waveform_peaks[i0..=i1]
                .iter()
                .copied()
                .fold(0.0_f32, f32::max)
        } else {
            0.20
        };

        let seg_hit = s
            .segments
            .iter()
            .find(|seg| t_ms >= seg.start_ms && t_ms <= seg.end_ms);
        let is_music = seg_hit.is_some_and(|seg| seg.is_music);

        // Top 2px episode cue distribution bar
        if let Some(seg) = seg_hit {
            let (cr, cg, cb) = if seg.is_music {
                (234, 165, 22)
            } else {
                (99, 102, 241)
            };
            let ca = if in_view { 215 } else { 85 };
            for y in 0..2 {
                let idx = (y * w + x) * 4;
                blend_px(&mut buf, idx, cr, cg, cb, ca);
            }
        }

        let (r, g, b) = if is_music {
            (224, 162, 46)
        } else if is_light {
            (100, 116, 139)
        } else {
            (72, 104, 136)
        };
        let wa = if in_view { 215 } else { 75 };
        let px_h = ((amp * half_h).round() as i32).max(1);
        let y0 = (mid - px_h).max(2) as usize;
        let y1 = (mid + px_h).min(h as i32 - 1) as usize;
        for y in y0..=y1 {
            let idx = (y * w + x) * 4;
            blend_px(&mut buf, idx, r, g, b, wa);
        }
    }

    Pixels::from_rgba(w as u32, h as u32, buf)
}

fn track_gutter_cell(p: &Palette, label: &str, accent: bool) -> El {
    el().w(GUTTER_W)
        .h_full()
        .center()
        .fill(p.sidebar)
        .child(
            text(label)
                .font(rune::tok::TextStyle::new(9.5, 700.0))
                .color(if accent { p.accent } else { p.fg_muted }),
        )
}

/// Full-Width Pro NLE Studio Waveform & Subtitle Timeline Dock:
/// - Clean 3-zone transport & zoom toolbar (no redundant Start/Len fields or wasted padding)
/// - Dedicated **Timecode Ruler** lane with click/drag scrub and non-overlapping playhead handle
/// - Dedicated **Subtitle Clips** lane above the audio so speech peaks are never buried
/// - Dedicated **Cached GPU Dual-Layer Audio Waveform** lane with selected-cue alignment guides
/// - Cached **Full-Episode Overview Minimap** scrubber bar
pub(super) fn studio_timeline_dock(s: &State, p: &Palette, qc: &QcReport) -> El {
    let dur_s = s.effective_duration_s();
    let (view_start_s, view_end_s) = s.waveform_window();
    let view_span_s = (view_end_s - view_start_s).max(0.5);
    let view_start_ms = (view_start_s * 1000.0).round() as i64;
    let view_end_ms = (view_end_s * 1000.0).round() as i64;
    let view_span_ms = (view_span_s * 1000.0).max(500.0);

    let play_in_view = s.player_time_s >= view_start_s && s.player_time_s <= view_end_s;
    let play_frac = ((s.player_time_s - view_start_s) / view_span_s).clamp(0.0, 0.998) as f32;
    let can_undo = !s.undo_stack.is_empty();
    let can_redo = !s.redo_stack.is_empty();
    let has_sel = s.selected_index.is_some();
    let drag_range = s.waveform_selection.and_then(|(a, b)| {
        let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
        if (hi - lo) >= 0.18 {
            Some((lo, hi))
        } else {
            None
        }
    });
    let zoomed = s.waveform_zoom > 1.05;
    let is_5s = zoomed && (view_span_s - 5.0).abs() < 1.2;
    let is_15s = zoomed && (view_span_s - 15.0).abs() < 2.5;
    let is_30s = zoomed && (view_span_s - 30.0).abs() < 4.0;
    let compact_wf = p.scale >= 1.20
        || matches!(
            s.settings.studio_layout,
            StudioLayout::VideoRight | StudioLayout::VideoLeft
        );
    let tight_wf = p.scale >= 1.32;
    let btn_px = if compact_wf { 4.5 } else { 6.0 };
    let pri_px = if compact_wf { 5.5 } else { 7.5 };

    // ─── Top Control Bar (Clean 3-Zone Pro NLE Toolbar) ───────────────────────
    let mut bar = row()
        .key("timeline-toolbar")
        .w_full()
        .h(p.sz(32.0))
        .px(if compact_wf { 6.0 } else { 10.0 })
        .gap(if compact_wf { 2.0 } else { 3.0 })
        .center_y()
        .fill(p.sidebar)
        .child(
            ui::button_sm(
                p,
                "st-undo",
                "↶",
                if can_undo { BtnVariant::Ghost } else { BtnVariant::Disabled },
            )
            .h(p.sz(24.0))
            .px(btn_px)
            .on_press(|s: &mut State| s.undo()),
        )
        .child(
            ui::button_sm(
                p,
                "st-redo",
                "↷",
                if can_redo { BtnVariant::Ghost } else { BtnVariant::Disabled },
            )
            .h(p.sz(24.0))
            .px(btn_px)
            .on_press(|s: &mut State| s.redo()),
        )
        .child(el().w(1.0).h(14.0).mx(2.0).fill(p.border))
        .child(
            ui::button_sm_kbd(
                p,
                "tl-play-sel",
                if drag_range.is_some() { "▶ Sel" } else { "▶ Cue" },
                if compact_wf { "" } else { "P" },
                if drag_range.is_some() {
                    BtnVariant::Primary
                } else if has_sel {
                    BtnVariant::AccentSoft
                } else {
                    BtnVariant::Outline
                },
            )
            .h(p.sz(24.0))
            .px(pri_px)
            .on_press(|s: &mut State| s.play_waveform_selection_or_cue()),
        )
        .child(
            ui::button_sm_kbd(
                p,
                "tl-add-cue",
                if drag_range.is_some() { "+Sel" } else { "+Cue" },
                if compact_wf { "" } else { "N" },
                if drag_range.is_some() {
                    BtnVariant::Primary
                } else {
                    BtnVariant::Outline
                },
            )
            .h(p.sz(24.0))
            .px(pri_px)
            .on_press(|s: &mut State| s.insert_cue_from_selection_or_playhead()),
        )
        .child(
            ui::button_sm_kbd(
                p,
                "tl-rescue-sel",
                if compact_wf { "Rescue" } else { "Transcribe Sel" },
                if compact_wf { "" } else { "⇧T" },
                if s.is_running() {
                    BtnVariant::Disabled
                } else if drag_range.is_some() {
                    BtnVariant::Primary
                } else {
                    BtnVariant::Outline
                },
            )
            .h(p.sz(24.0))
            .px(pri_px)
            .on_press(|s: &mut State| s.start_rescue_transcribe_selection()),
        )
        .child(el().w(1.0).h(14.0).mx(2.0).fill(p.border))
        .child(
            ui::button_sm_kbd(
                p,
                "tr-set-in",
                "In",
                if compact_wf { "" } else { "I" },
                BtnVariant::Ghost,
            )
            .h(p.sz(24.0))
            .px(btn_px)
            .on_press(|s: &mut State| s.set_selected_in_from_playhead()),
        )
        .child(
            ui::button_sm_kbd(
                p,
                "tr-set-out",
                "Out",
                if compact_wf { "" } else { "O" },
                BtnVariant::Ghost,
            )
            .h(p.sz(24.0))
            .px(btn_px)
            .on_press(|s: &mut State| s.set_selected_out_from_playhead()),
        )
        .child(
            ui::button_sm_kbd(
                p,
                "tr-loop",
                "Loop",
                if compact_wf { "" } else { "R" },
                if s.loop_selected_cue {
                    BtnVariant::AccentSoft
                } else {
                    BtnVariant::Ghost
                },
            )
            .h(p.sz(24.0))
            .px(btn_px)
            .on_press(|s: &mut State| s.loop_selected_cue = !s.loop_selected_cue),
        );

    if let Some((a, b)) = drag_range {
        bar = bar.child(el().w(1.0).h(14.0).mx(2.0).fill(p.border)).child(
            ui::button_sm(
                p,
                "wf-clr-sel",
                format!("Sel {:.2}s ×", b - a),
                BtnVariant::AccentSoft,
            )
            .h(p.sz(24.0))
            .px(pri_px)
            .on_press(|s: &mut State| s.waveform_selection = None),
        );
    }

    bar = bar.child(spacer());

    // Live Timecode Readout Pill (keeps the ruler completely uncluttered!)
    if !tight_wf {
        bar = bar.child(
            row()
                .key("tl-live-tc")
                .h(p.sz(22.0))
                .px(8.0)
                .gap(4.0)
                .center_y()
                .radius(p.r_sm)
                .fill(p.input_bg)
                .border(1.0, p.border)
                .child(
                    text(format_short_ts((s.player_time_s * 1000.0).round() as i64))
                        .font(p.font_mono_sm())
                        .color(p.accent),
                )
                .child(text("/").font(p.font_micro()).color(p.fg_muted))
                .child(
                    text(format_short_ts((dur_s * 1000.0).round() as i64))
                        .font(p.font_mono_sm())
                        .color(p.fg_muted),
                ),
        );
    }

    bar = bar
        .child(el().w(1.0).h(14.0).mx(2.0).fill(p.border))
        .child(
            ui::button_sm(p, "wf-zm-out", "−", BtnVariant::Ghost)
                .h(p.sz(24.0))
                .px(4.5)
                .on_press(|s: &mut State| s.zoom_waveform(1.0 / 1.5, 0.5)),
        )
        .child(
            row()
                .padding(1.5)
                .gap(1.0)
                .radius(p.r_sm)
                .fill(p.input_bg)
                .border(1.0, p.border)
                .child(
                    ui::button_sm(
                        p,
                        "wf-sp-5",
                        "5s",
                        if is_5s { BtnVariant::Primary } else { BtnVariant::Ghost },
                    )
                    .h(p.sz(20.0))
                    .px(btn_px)
                    .on_press(|s: &mut State| s.set_waveform_span_s(5.0)),
                )
                .child(
                    ui::button_sm(
                        p,
                        "wf-sp-15",
                        "15s",
                        if is_15s { BtnVariant::Primary } else { BtnVariant::Ghost },
                    )
                    .h(p.sz(20.0))
                    .px(btn_px)
                    .on_press(|s: &mut State| s.set_waveform_span_s(15.0)),
                )
                .child(
                    ui::button_sm(
                        p,
                        "wf-sp-30",
                        "30s",
                        if is_30s { BtnVariant::Primary } else { BtnVariant::Ghost },
                    )
                    .h(p.sz(20.0))
                    .px(btn_px)
                    .on_press(|s: &mut State| s.set_waveform_span_s(30.0)),
                )
                .child(
                    ui::button_sm(
                        p,
                        "wf-zm-fit",
                        if !zoomed {
                            "Fit".to_string()
                        } else if !is_5s && !is_15s && !is_30s {
                            if view_span_s < 60.0 {
                                format!("{view_span_s:.0}s")
                            } else {
                                format!("{:.1}m", view_span_s / 60.0)
                            }
                        } else {
                            "Fit".to_string()
                        },
                        if !zoomed || (!is_5s && !is_15s && !is_30s) {
                            BtnVariant::AccentSoft
                        } else {
                            BtnVariant::Ghost
                        },
                    )
                    .h(p.sz(20.0))
                    .px(btn_px)
                    .on_press(|s: &mut State| s.reset_waveform_zoom()),
                ),
        )
        .child(
            ui::button_sm(p, "wf-zm-in", "+", BtnVariant::Ghost)
                .h(p.sz(24.0))
                .px(4.5)
                .on_press(|s: &mut State| s.zoom_waveform(1.5, 0.5)),
        )
        .child(
            ui::button_sm(
                p,
                "wf-vzoom-btn",
                format!("↕{:.1}×", s.waveform_vzoom),
                if s.waveform_vzoom > 1.05 {
                    BtnVariant::AccentSoft
                } else {
                    BtnVariant::Ghost
                },
            )
            .h(p.sz(24.0))
            .px(btn_px)
            .on_press(|s: &mut State| s.cycle_waveform_vzoom()),
        )
        .child(
            ui::button_sm(
                p,
                "wf-spec-btn",
                "Spec",
                if s.waveform_spectrogram {
                    BtnVariant::AccentSoft
                } else {
                    BtnVariant::Ghost
                },
            )
            .h(p.sz(24.0))
            .px(btn_px)
            .help("Toggle Heat-Energy Spectrogram coloring to spot quiet dialogue under music")
            .on_press(|s: &mut State| s.waveform_spectrogram = !s.waveform_spectrogram),
        )
        .child(
            ui::button_sm(p, "wf-center-btn", "◎", BtnVariant::Ghost)
                .h(p.sz(24.0))
                .px(4.5)
                .on_press(|s: &mut State| {
                    let t = s.player_time_s;
                    s.center_waveform_on(t);
                }),
        )
        .child(
            ui::button_sm(
                p,
                "wf-follow-btn",
                if tight_wf { "Flw" } else { "Follow" },
                if s.waveform_follow_playhead {
                    BtnVariant::AccentSoft
                } else {
                    BtnVariant::Ghost
                },
            )
            .h(p.sz(24.0))
            .px(btn_px)
            .on_press(|s: &mut State| {
                s.waveform_follow_playhead = !s.waveform_follow_playhead;
                if s.waveform_follow_playhead {
                    let t = s.player_time_s;
                    s.center_waveform_on(t);
                }
            }),
        )
        .child(
            ui::button_sm(
                p,
                "wf-snap-btn",
                "Snap",
                if s.waveform_snap_shots {
                    BtnVariant::AccentSoft
                } else {
                    BtnVariant::Ghost
                },
            )
            .h(p.sz(24.0))
            .px(btn_px)
            .on_press(|s: &mut State| {
                s.waveform_snap_shots = !s.waveform_snap_shots;
                s.toast = Some(if s.waveform_snap_shots {
                    "Magnetic Shot-Cut Snap ON (180ms)".to_string()
                } else {
                    "Magnetic Shot-Cut Snap OFF".to_string()
                });
            }),
        );

    if !tight_wf {
        bar = bar.child(el().w(1.0).h(14.0).mx(2.0).fill(p.border)).child(
            ui::button_sm(
                p,
                "st-toggle-player",
                if s.settings.show_player { "Monitor" } else { "+ Monitor" },
                if s.settings.show_player {
                    BtnVariant::AccentSoft
                } else {
                    BtnVariant::Outline
                },
            )
            .h(p.sz(24.0))
            .px(pri_px)
            .on_press(|s: &mut State| {
                s.settings.show_player = !s.settings.show_player;
                let _ = s.settings.save();
            }),
        );
    }

    // ─── Lane 1: Scrubbable Precision Timecode Ruler ──────────────────────────
    let step_s = nice_ruler_step_s(view_span_s);
    let mut ruler_track = el()
        .key("timeline-ruler")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .fill(p.sidebar)
        .clip_rounded(0.0)
        .cursor(Cursor::Pointer)
        .on_drag(move |s: &mut State, d: &mut Drag, _tx: &mut Tx| {
            if !d.cancelled && matches!(d.phase, Phase::Down | Phase::Move) {
                let frac = (d.x / d.w.max(1.0)).clamp(0.0, 1.0) as f64;
                let (vs, ve) = s.waveform_window();
                s.seek_player_seconds(vs + (ve - vs) * frac);
            }
        });

    let minor_step = (step_s * 0.25).max(0.05);
    let first_minor = (view_start_s / minor_step).ceil() * minor_step;
    let mut mtk = first_minor;
    let mut mi = 0usize;
    while mtk <= view_end_s && mi < 96 {
        let tf = ((mtk - view_start_s) / view_span_s) as f32;
        if (0.004..=0.996).contains(&tf) {
            ruler_track = ruler_track.child(
                el().key(format!("tl-mtk-{mi}"))
                    .pin_frac(Some(tf), None, None, Some(0.0))
                    .w(1.0)
                    .h(4.0)
                    .fill(p.border),
            );
        }
        mtk += minor_step;
        mi += 1;
    }

    let first_tick = (view_start_s / step_s).ceil() * step_s;
    let mut tk = first_tick;
    let mut ti = 0usize;
    while tk <= view_end_s && ti < 24 {
        let tf = ((tk - view_start_s) / view_span_s) as f32;
        if (0.004..=0.945).contains(&tf) {
            ruler_track = ruler_track.child(
                row()
                    .key(format!("tl-tick-{ti}"))
                    .pin_frac(Some(tf), Some(0.0), None, Some(0.0))
                    .gap(4.0)
                    .center_y()
                    .child(el().w(1.0).h(10.0).fill(p.border_strong))
                    .child(
                        text(format_short_ts((tk * 1000.0).round() as i64))
                            .font(rune::tok::TextStyle::new(10.0, 500.0).mono())
                            .color(p.fg_muted),
                    ),
            );
        }
        tk += step_s;
        ti += 1;
    }
    if play_in_view {
        ruler_track = ruler_track.child(
            el().key("tl-playhead-cap")
                .pin_frac(Some(play_frac), None, None, Some(0.0))
                .ml(-5.0)
                .w(11.0)
                .h(9.0)
                .radius(2.5)
                .fill(p.accent)
                .border(1.0, ui::rgba(255, 255, 255, 0.45)),
        );
    }

    let ruler_row = row()
        .key("timeline-ruler-row")
        .w_full()
        .h(22.0)
        .child(track_gutter_cell(p, "TIME", false))
        .child(el().w(1.0).h_full().fill(p.border))
        .child(ruler_track);

    // ─── Lane 2: Dedicated NLE Subtitle Clips Track (Never Buries Audio!) ────
    let sub_lane_bg = if p.is_light {
        ui::rgb(241, 245, 249)
    } else {
        ui::rgb(13, 16, 23)
    };
    let mut sub_track = el()
        .key("timeline-sub-track")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .fill(sub_lane_bg)
        .clip_rounded(0.0)
        .cursor(Cursor::Pointer)
        .on_drag(move |s: &mut State, d: &mut Drag, _tx: &mut Tx| {
            if !d.cancelled && matches!(d.phase, Phase::Down) {
                let frac = (d.x / d.w.max(1.0)).clamp(0.0, 1.0) as f64;
                let (vs, ve) = s.waveform_window();
                s.seek_player_seconds(vs + (ve - vs) * frac);
            }
        });

    // Subtle vertical gridlines synced with ruler
    let mut stk = first_tick;
    let mut sti = 0usize;
    while stk <= view_end_s && sti < 24 {
        let tf = ((stk - view_start_s) / view_span_s) as f32;
        if (0.004..=0.996).contains(&tf) {
            sub_track = sub_track.child(
                el().key(format!("tl-sg-{sti}"))
                    .pin_frac(Some(tf), Some(0.0), None, Some(0.0))
                    .w(1.0)
                    .fill(if p.is_light {
                        ui::rgba(148, 163, 184, 0.22)
                    } else {
                        ui::rgba(255, 255, 255, 0.04)
                    }),
            );
        }
        stk += step_s;
        sti += 1;
    }

    for seg in s
        .segments
        .iter()
        .filter(|seg| seg.end_ms >= view_start_ms && seg.start_ms <= view_end_ms)
        .take(120)
    {
        let vis_start_ms = seg.start_ms.max(view_start_ms);
        let vis_end_ms = seg.end_ms.min(view_end_ms).max(vis_start_ms + 80);
        let vis_dur_ms = (vis_end_ms - vis_start_ms).max(80) as f64;
        let left_f = (((vis_start_ms - view_start_ms) as f64 / view_span_ms) as f32).clamp(0.0, 0.985);
        let min_right = (left_f + 0.009).min(1.0);
        let right_end = (((vis_end_ms - view_start_ms) as f64 / view_span_ms) as f32)
            .clamp(min_right, 1.0);
        let right_inset = (1.0 - right_end).clamp(0.0, 0.99);
        let selected = s.selected_index == Some(seg.index);
        let has_err = qc.has_issue(seg.index);
        let idx = seg.index;

        let block_w = (right_end - left_f).max(0.0);
        let pad_gap = if block_w > 0.012 { 0.0012 } else { 0.0 };
        let pinned_left = (left_f + pad_gap).min(0.99);
        let pinned_right = (right_inset + pad_gap).min(0.99);

        let (clip_fill, clip_hover, bar_c, border_c, fg) = if selected {
            (
                if p.is_light {
                    ui::rgba(99, 102, 241, 0.18)
                } else {
                    ui::rgba(99, 102, 241, 0.30)
                },
                if p.is_light {
                    ui::rgba(99, 102, 241, 0.24)
                } else {
                    ui::rgba(99, 102, 241, 0.38)
                },
                p.accent,
                if has_err { p.destructive } else { p.accent },
                p.fg,
            )
        } else if seg.is_music {
            (
                if p.is_light {
                    ui::rgba(245, 158, 11, 0.14)
                } else {
                    ui::rgba(180, 115, 18, 0.22)
                },
                if p.is_light {
                    ui::rgba(245, 158, 11, 0.22)
                } else {
                    ui::rgba(180, 115, 18, 0.32)
                },
                p.warning,
                if has_err { p.destructive } else { p.warning_border },
                if p.is_light {
                    ui::rgb(146, 64, 14)
                } else {
                    ui::rgb(253, 230, 138)
                },
            )
        } else {
            (
                if p.is_light {
                    ui::rgb(255, 255, 255)
                } else {
                    ui::rgb(26, 31, 44)
                },
                if p.is_light {
                    ui::rgb(248, 250, 252)
                } else {
                    ui::rgb(34, 41, 58)
                },
                if p.is_light {
                    ui::rgb(100, 116, 139)
                } else {
                    ui::rgb(96, 132, 168)
                },
                if has_err { p.destructive } else { p.border_strong },
                p.fg,
            )
        };

        let cue_display_raw = if s.settings.burn_track_mode == BurnTrackMode::TranslatedOnly {
            seg.translation
                .as_deref()
                .filter(|t| !t.trim().is_empty())
                .unwrap_or(&seg.text)
        } else {
            &seg.text
        };

        let (num_lbl, text_lbl) = if block_w > 0.085 {
            let preview_txt = truncate_middle(cue_display_raw, 30);
            let badge = if seg.is_music {
                format!("♪{idx:02}")
            } else {
                format!("{idx:02}")
            };
            (badge, preview_txt)
        } else if block_w > 0.036 {
            let badge = if seg.is_music {
                format!("♪{idx:02}")
            } else {
                format!("#{idx:02}")
            };
            (badge, String::new())
        } else if block_w > 0.018 {
            (format!("{idx}"), String::new())
        } else {
            (String::new(), String::new())
        };

        let clip_text_style = if !text_lbl.is_empty() {
            let base = rune::tok::TextStyle::new(11.0, 500.0);
            let mut styled = p.translation_font_for(base, Some(&text_lbl));
            // Keep Nastaleeq compact enough to sit cleanly inside the 30px subtitle clip lane
            if styled.size > 16.5 {
                styled.size = 16.5;
                styled.line_height = 22.0;
            }
            styled
        } else {
            p.font_micro()
        };

        let mut clip_row = row()
            .w_full()
            .h_full()
            .pl(6.0)
            .pr(6.0)
            .gap(5.0)
            .center_y()
            .clip_x();

        if !num_lbl.is_empty() {
            clip_row = clip_row.child(
                text(num_lbl)
                    .font(rune::tok::TextStyle::new(10.0, 700.0).mono())
                    .color(if selected { p.accent } else if seg.is_music { p.warning } else { p.fg_muted }),
            );
        }
        if !text_lbl.is_empty() {
            clip_row = clip_row.child(
                el().grow(1.0)
                    .min_w(0.0)
                    .clip_x()
                    .child(text(text_lbl).font(clip_text_style).color(fg)),
            );
        }

        let mut blk = el()
            .key(format!("tl-blk-{idx}"))
            .pin_frac(Some(pinned_left), Some(0.08), Some(pinned_right), Some(0.08))
            .radius(4.0)
            .fill(clip_fill)
            .hover_fill(clip_hover)
            .border(if selected { 1.5 } else { 1.0 }, border_c)
            .cursor(Cursor::Grab)
            .clip_rounded(4.0)
            .on_drag(move |s: &mut State, d: &mut Drag, _tx: &mut Tx| match d.phase {
                Phase::Down => {
                    let edge_px = 9.0_f32.min(d.w * 0.28);
                    let mode_code = if d.x <= edge_px {
                        1.0 // ResizeStart
                    } else if d.x >= d.w - edge_px {
                        2.0 // ResizeEnd
                    } else {
                        0.0 // Move
                    };
                    let ms_per_px = (vis_dur_ms / (d.w.max(8.0) as f64)) as f32;
                    d.data_xy = [ms_per_px, mode_code];
                    let mode = match mode_code as u8 {
                        1 => CueDragMode::ResizeStart,
                        2 => CueDragMode::ResizeEnd,
                        _ => CueDragMode::Move,
                    };
                    s.begin_cue_drag(idx, mode);
                }
                Phase::Move => {
                    if !d.cancelled && d.dx.abs() > 1.5 {
                        let mode = match d.data_xy[1] as u8 {
                            1 => CueDragMode::ResizeStart,
                            2 => CueDragMode::ResizeEnd,
                            _ => CueDragMode::Move,
                        };
                        let delta_ms = (d.dx * d.data_xy[0]).round() as i64;
                        s.update_cue_drag(idx, mode, delta_ms);
                    }
                }
                Phase::Up => {
                    s.end_cue_drag();
                }
            })
            // Left color accent rail
            .child(
                el().pin_frac(Some(0.0), Some(0.0), None, Some(0.0))
                    .w(3.0)
                    .fill(bar_c),
            )
            .child(clip_row);

        // Sleek left/right trim edge grips on the selected clip
        if selected {
            blk = blk
                .child(
                    el().pin_frac(Some(0.0), Some(0.18), None, Some(0.18))
                        .w(3.0)
                        .radius(1.5)
                        .fill(p.fg),
                )
                .child(
                    el().pin_frac(None, Some(0.18), Some(0.0), Some(0.18))
                        .w(3.0)
                        .radius(1.5)
                        .fill(p.fg),
                );
        }

        sub_track = sub_track.child(blk);
    }

    if play_in_view {
        sub_track = sub_track.child(
            el().key("timeline-sub-playhead")
                .pin_frac(Some(play_frac), Some(0.0), None, Some(0.0))
                .w(2.0)
                .fill(p.accent),
        );
    }

    let sub_lane_row = row()
        .key("timeline-sub-row")
        .w_full()
        .h(36.0)
        .child(track_gutter_cell(p, "SUB", true))
        .child(el().w(1.0).h_full().fill(p.border))
        .child(sub_track);

    // ─── Lane 3: Unobstructed High-Resolution Cached GPU Audio Waveform ───────
    let wf_pixels =
        cached_waveform_pixels(s, p.is_light, view_start_s, view_end_s, dur_s, step_s);

    let mut stage = el()
        .key("timeline-waveform-stage")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .clip_rounded(0.0)
        .cursor(Cursor::ResizeColumn)
        .on_wheel(|s: &mut State, ev: WheelEvent, _tx: &mut Tx| {
            if ev.mods.alt && ev.dy.abs() > 0.1 {
                if ev.dy < 0.0 {
                    s.adjust_waveform_vzoom(1.15);
                } else {
                    s.adjust_waveform_vzoom(1.0 / 1.15);
                }
            } else if ev.dx.abs() > ev.dy.abs() && ev.dx.abs() > 0.1 {
                let delta_frac = (ev.dx as f64 / 320.0).clamp(-0.35, 0.35);
                s.pan_waveform(delta_frac);
            } else if ev.mods.shift && ev.dy.abs() > 0.1 {
                let delta_frac = (ev.dy as f64 / 320.0).clamp(-0.35, 0.35);
                s.pan_waveform(delta_frac);
            } else if ev.dy.abs() > 0.1 {
                let (vs, ve) = s.waveform_window();
                let anchor = if s.player_time_s >= vs && s.player_time_s <= ve {
                    ((s.player_time_s - vs) / (ve - vs).max(0.1)).clamp(0.05, 0.95)
                } else {
                    0.5
                };
                if ev.dy < 0.0 {
                    s.zoom_waveform(1.30, anchor);
                } else {
                    s.zoom_waveform(1.0 / 1.30, anchor);
                }
            }
            true
        })
        .on_drag(move |s: &mut State, d: &mut Drag, _tx: &mut Tx| {
            if d.cancelled {
                return;
            }
            let frac = (d.x / d.w.max(1.0)).clamp(0.0, 1.0) as f64;
            let (vs, ve) = s.waveform_window();
            let t_now = vs + (ve - vs) * frac;
            match d.phase {
                Phase::Down => {
                    d.data = t_now as f32;
                    s.waveform_selection = None;
                    s.seek_player_seconds(t_now);
                    if d.clicks == 2 {
                        s.toggle_play();
                    }
                }
                Phase::Move => {
                    if d.dx.abs() > 6.0 {
                        let t0 = d.data as f64;
                        s.waveform_selection = Some((t0, t_now));
                    } else {
                        s.seek_player_seconds(t_now);
                    }
                }
                Phase::Up => {
                    if let Some((a, b)) = s.waveform_selection {
                        if (b - a).abs() < 0.18 {
                            s.waveform_selection = None;
                        }
                    }
                }
            }
        })
        .child(
            el().key("timeline-wf-gpu-tex")
                .pin_frac(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .pixels_fit(&wf_pixels, SurfaceFit::Fill),
        );

    // Subtle vertical alignment guide over the waveform for ONLY the active/selected cue
    if let Some(seg) = s.selected_segment() {
        if seg.end_ms >= view_start_ms && seg.start_ms <= view_end_ms {
            let sl = (((seg.start_ms.max(view_start_ms) - view_start_ms) as f64 / view_span_ms)
                as f32)
                .clamp(0.0, 0.995);
            let sr_end = (((seg.end_ms.min(view_end_ms) - view_start_ms) as f64 / view_span_ms)
                as f32)
                .clamp((sl + 0.004).min(1.0), 1.0);
            let sr = (1.0 - sr_end).clamp(0.0, 0.996);
            stage = stage
                .child(
                    el().key("timeline-sel-guide")
                        .pin_frac(Some(sl), Some(0.0), Some(sr), Some(0.0))
                        .fill(ui::rgba(99, 102, 241, 0.08)),
                )
                .child(
                    el().key("timeline-sel-in-line")
                        .pin_frac(Some(sl), Some(0.0), None, Some(0.0))
                        .w(1.0)
                        .fill(ui::rgba(129, 140, 248, 0.65)),
                )
                .child(
                    el().key("timeline-sel-out-line")
                        .pin_frac(Some(sr_end), Some(0.0), None, Some(0.0))
                        .w(1.0)
                        .fill(ui::rgba(129, 140, 248, 0.65)),
                );
        }
    }

    // Dragged Cyan Range Selection Overlay (for Play Sel / +Sel / Whisper Rescue)
    if let Some((a, b)) = drag_range {
        if b >= view_start_s && a <= view_end_s {
            let sl = (((a.max(view_start_s) - view_start_s) / view_span_s) as f32).clamp(0.0, 0.99);
            let sr_end = (((b.min(view_end_s) - view_start_s) / view_span_s) as f32)
                .clamp((sl + 0.005).min(1.0), 1.0);
            let sr = (1.0 - sr_end).clamp(0.0, 0.995);
            stage = stage.child(
                el().key("timeline-drag-sel")
                    .pin_frac(Some(sl), Some(0.0), Some(sr), Some(0.0))
                    .fill(ui::rgba(6, 182, 212, 0.16))
                    .border(1.5, ui::rgba(34, 211, 238, 0.92))
                    .child(
                        el().pin_frac(Some(0.0), None, None, Some(0.0))
                            .px(6.0)
                            .py(2.0)
                            .radius(2.0)
                            .fill(ui::rgba(6, 182, 212, 0.94))
                            .child(
                                text(format!("{:.2}s", b - a))
                                    .font(rune::tok::TextStyle::new(10.0, 700.0).mono())
                                    .color(ui::rgb(6, 14, 18)),
                            ),
                    ),
            );
        }
    }

    // Shot-Change Vertical Markers
    for (ci, &cut_ms) in s
        .shot_changes_ms
        .iter()
        .filter(|&&ms| ms >= view_start_ms && ms <= view_end_ms)
        .take(120)
        .enumerate()
    {
        let cf = (((cut_ms - view_start_ms) as f64 / view_span_ms) as f32).clamp(0.0, 0.998);
        stage = stage.child(
            el().key(format!("tl-shot-{ci}"))
                .pin_frac(Some(cf), Some(0.0), None, Some(0.0))
                .w(1.0)
                .fill(ui::rgba(56, 189, 248, 0.72)),
        );
    }

    // Crisp Vertical Playhead Needle with soft highlight
    if play_in_view {
        stage = stage.child(
            el().key("timeline-playhead")
                .pin_frac(Some(play_frac), Some(0.0), None, Some(0.0))
                .w(2.0)
                .fill(p.accent),
        );
    }

    let aud_gutter = col()
        .w(GUTTER_W)
        .h_full()
        .py(4.0)
        .center()
        .justify_between()
        .fill(p.sidebar)
        .child(
            text("0dB")
                .font(rune::tok::TextStyle::new(8.5, 500.0).mono())
                .color(ui::rgba(148, 163, 184, 0.55)),
        )
        .child(
            text("AUD")
                .font(rune::tok::TextStyle::new(9.5, 700.0))
                .color(p.fg_muted),
        )
        .child(
            text("-6")
                .font(rune::tok::TextStyle::new(8.5, 500.0).mono())
                .color(ui::rgba(148, 163, 184, 0.48)),
        );

    let wf_lane_row = row()
        .key("timeline-wf-row")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(aud_gutter)
        .child(el().w(1.0).h_full().fill(p.border))
        .child(stage);

    // ─── Lane 4: Cached Full-Episode Audio Overview Minimap ───────────────────
    let minimap_px =
        cached_minimap_pixels(s, p.is_light, dur_s, view_start_s, view_end_s, zoomed);
    let thumb_left = (view_start_s / dur_s.max(0.1)).clamp(0.0, 0.95) as f32;
    let min_thumb_right = (thumb_left as f64 + 0.03).min(1.0);
    let thumb_right = (view_end_s / dur_s.max(0.1)).clamp(min_thumb_right, 1.0) as f32;
    let thumb_right_inset = (1.0 - thumb_right).clamp(0.0, 0.97);
    let global_play_frac = (s.player_time_s / dur_s.max(0.1)).clamp(0.0, 0.996) as f32;

    let h_minimap = el()
        .key("timeline-h-scrollbar")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .cursor(Cursor::Grab)
        .clip_rounded(0.0)
        .on_drag(|s: &mut State, d: &mut Drag, _tx: &mut Tx| {
            if !d.cancelled && matches!(d.phase, Phase::Down | Phase::Move) {
                let frac = (d.x / d.w.max(1.0)).clamp(0.0, 1.0) as f64;
                let target_center = frac * s.effective_duration_s();
                s.center_waveform_on(target_center);
            }
        })
        .on_wheel(|s: &mut State, ev: WheelEvent, _tx: &mut Tx| {
            let delta = if ev.dx.abs() > ev.dy.abs() { ev.dx } else { ev.dy };
            if delta.abs() > 0.1 {
                s.pan_waveform((delta as f64 / 320.0).clamp(-0.35, 0.35));
            }
            true
        })
        .child(
            el().key("timeline-minimap-tex")
                .pin_frac(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .pixels_fit(&minimap_px, SurfaceFit::Fill),
        )
        .child(
            el().key("timeline-h-thumb")
                .pin_frac(Some(thumb_left), Some(0.06), Some(thumb_right_inset), Some(0.06))
                .radius(2.5)
                .fill(if zoomed {
                    ui::rgba(99, 102, 241, 0.24)
                } else {
                    ui::rgba(148, 163, 184, 0.10)
                })
                .border(1.5, if zoomed { p.accent } else { p.border_strong }),
        )
        .child(
            el().key("timeline-h-playdot")
                .pin_frac(Some(global_play_frac), Some(0.0), None, Some(0.0))
                .w(2.0)
                .fill(p.fg),
        );

    let minimap_row = row()
        .key("timeline-minimap-row")
        .w_full()
        .h(18.0)
        .child(track_gutter_cell(p, "ALL", false))
        .child(el().w(1.0).h_full().fill(p.border))
        .child(h_minimap);

    col()
        .key("studio-timeline-dock")
        .w_full()
        .h(s.settings.timeline_height.max(168.0))
        .fill(p.bg)
        .child(
            el().key("timeline-toolbar-scroll")
                .w_full()
                .min_w(0.0)
                .h(p.sz(32.0))
                .fill(p.sidebar)
                .scroll_x()
                .scroll_x_wheel(true)
                .child(bar),
        )
        .child(ui::separator(p))
        .child(ruler_row)
        .child(ui::separator(p))
        .child(sub_lane_row)
        .child(ui::separator(p))
        .child(wf_lane_row)
        .child(ui::separator(p))
        .child(minimap_row)
}
