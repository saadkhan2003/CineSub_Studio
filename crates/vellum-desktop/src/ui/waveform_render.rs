use crate::state::State;
use rune::Pixels;
use std::cell::RefCell;

/// Computes a clean human-friendly ruler step in seconds for the visible viewport span.
pub(super) fn nice_ruler_step_s(span_s: f64) -> f64 {
    for &step in &[
        0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0,
    ] {
        if span_s / step <= 10.0 {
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
    shot_cuts_len: usize,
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

/// Rasterizes (and caches) a HiDPI 1920×160 DaVinci Fairlight / Pro Tools style studio audio
/// waveform with emerald-teal speech peaks, royal indigo active-cue glow, amber ♪ music regions,
/// crisp RMS inner energy core, calibrated −6dB / 0dB guides, and optional Thermal Spectrogram.
pub(super) fn cached_waveform_pixels(
    s: &State,
    is_light: bool,
    view_start_s: f64,
    view_end_s: f64,
    dur_s: f64,
    step_s: f64,
) -> Pixels {
    let w = 1600usize;
    let h = 152usize;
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
        music_sig =
            music_sig.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (a as u64).rotate_left(13) ^ (b as u64);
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
        shot_cuts_len: s.shot_changes_ms.len(),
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
    let (bg_r, bg_g, bg_b) = if is_light {
        (248, 250, 253)
    } else {
        (19, 19, 20)
    };
    let (grid_r, grid_g, grid_b) = if is_light {
        (215, 222, 233)
    } else {
        (38, 40, 46)
    };
    let (sub_r, sub_g, sub_b) = if is_light {
        (232, 238, 248)
    } else {
        (28, 30, 34)
    };
    let (axis_r, axis_g, axis_b) = if is_light {
        (186, 198, 214)
    } else {
        (56, 60, 68)
    };

    for px in buf.as_chunks_mut::<4>().0 {
        px[0] = bg_r;
        px[1] = bg_g;
        px[2] = bg_b;
        px[3] = 255;
    }

    let mid_f = (h as f32) * 0.5;
    let mid = (h / 2) as i32;
    let half_h = (h as f32 * 0.45).max(12.0);
    let q_6db_top = (mid_f - half_h * 0.5).round() as usize;
    let q_6db_bot = (mid_f + half_h * 0.5).round() as usize;
    let q_12db_top = (mid_f - half_h * 0.25).round() as usize;
    let q_12db_bot = (mid_f + half_h * 0.25).round() as usize;

    // Horizontal calibrated studio dB guides (-6dB & -12dB dashed) + center 0-axis
    for x in 0..w {
        let i_mid = (mid as usize * w + x) * 4;
        blend_px(&mut buf, i_mid, axis_r, axis_g, axis_b, 190);
        if (x / 4) % 2 == 0 {
            blend_px(
                &mut buf,
                (q_6db_top.min(h - 1) * w + x) * 4,
                grid_r,
                grid_g,
                grid_b,
                130,
            );
            blend_px(
                &mut buf,
                (q_6db_bot.min(h - 1) * w + x) * 4,
                grid_r,
                grid_g,
                grid_b,
                130,
            );
        }
        if (x / 2) % 4 == 0 {
            blend_px(
                &mut buf,
                (q_12db_top.min(h - 1) * w + x) * 4,
                sub_r,
                sub_g,
                sub_b,
                110,
            );
            blend_px(
                &mut buf,
                (q_12db_bot.min(h - 1) * w + x) * 4,
                sub_r,
                sub_g,
                sub_b,
                110,
            );
        }
    }

    // Vertical time gridlines synced with top ruler
    let view_span_s = (view_end_s - view_start_s).max(0.1);
    let minor_step = (step_s * 0.25).max(0.05);
    let first_minor = (view_start_s / minor_step).ceil() * minor_step;
    let mut mtk = first_minor;
    let mut guard = 0usize;
    while mtk < view_end_s && guard < 180 {
        let xf = ((mtk - view_start_s) / view_span_s * w as f64).round() as usize;
        if xf < w {
            for y in (0..h).step_by(3) {
                blend_px(&mut buf, (y * w + xf) * 4, sub_r, sub_g, sub_b, 150);
            }
        }
        mtk += minor_step;
        guard += 1;
    }
    let first_tick = (view_start_s / step_s).ceil() * step_s;
    let mut tk = first_tick;
    guard = 0;
    while tk < view_end_s && guard < 60 {
        let xf = ((tk - view_start_s) / view_span_s * w as f64).round() as usize;
        if xf < w {
            for y in 0..h {
                blend_px(&mut buf, (y * w + xf) * 4, grid_r, grid_g, grid_b, 175);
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
                let f_mid = (0.5 * (f0 + f1)).clamp(0.0, (n_p - 1) as f64);
                let i0 = (f_mid.floor() as usize).min(n_p - 1);
                let i1 = (i0 + 1).min(n_p - 1);
                let frac = (f_mid - i0 as f64) as f32;
                let mu = 0.5 - 0.5 * (frac * std::f32::consts::PI).cos();
                let v = s.waveform_peaks[i0] + (s.waveform_peaks[i1] - s.waveform_peaks[i0]) * mu;
                (v, v * 0.54)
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
                let rms = (sum_sq / cnt).sqrt().min(mx * 0.80);
                (mx, rms)
            }
        } else {
            let v = 0.08
                + 0.30 * ((t_mid * 3.1) as f32).sin().abs() * ((t_mid * 0.7) as f32).cos().abs();
            (v, v * 0.54)
        };

        let peak_amp = (raw_peak * vzoom).clamp(0.012, 1.0);
        let rms_amp = (raw_rms * vzoom).clamp(0.006, peak_amp * 0.80);
        let outer_f = (peak_amp * half_h).max(1.0);
        let outer_px = outer_f.floor() as i32;
        let tip_frac = (outer_f - outer_f.floor()).clamp(0.0, 1.0);
        let inner_px = ((rms_amp * half_h).round() as i32).max(0);

        let in_drag = drag_sel.is_some_and(|(a, b)| t_ms >= a && t_ms <= b);
        let in_sel = sel_cue.is_some_and(|(a, b)| t_ms >= a && t_ms <= b);
        let in_music = music_spans.iter().any(|&(a, b)| t_ms >= a && t_ms <= b);
        let played = t_mid <= s.player_time_s;

        // Commercial Fairlight / Audition color science:
        // Crisp Emerald-Teal speech peaks, Royal Indigo selected cue, Cinema Amber music, Electric Cyan drag selection
        let (out_c, core_c, crest_c) = if s.waveform_spectrogram && !in_drag {
            if peak_amp > 0.70 {
                ((239, 68, 68), (249, 115, 22), (254, 240, 138))
            } else if peak_amp > 0.38 {
                ((168, 85, 247), (236, 72, 153), (253, 186, 116))
            } else {
                ((29, 78, 216), (59, 130, 246), (147, 197, 253))
            }
        } else if in_drag {
            ((6, 182, 212), (34, 211, 238), (207, 250, 254))
        } else if in_sel {
            if is_light {
                ((26, 115, 232), (11, 87, 208), (6, 46, 111))
            } else {
                ((66, 133, 244), (138, 180, 248), (211, 227, 253))
            }
        } else if in_music {
            if is_light {
                ((217, 119, 6), (249, 171, 0), (176, 96, 0))
            } else {
                ((196, 138, 22), (253, 214, 99), (254, 239, 195))
            }
        } else if played {
            if is_light {
                ((13, 148, 136), (15, 118, 110), (17, 94, 89))
            } else {
                ((15, 118, 110), (45, 212, 191), (153, 246, 228))
            }
        } else if is_light {
            ((71, 130, 145), (51, 105, 118), (38, 84, 96))
        } else {
            ((22, 92, 98), (36, 154, 158), (110, 222, 216))
        };

        // Subtle studio vertical rib cadence (creates crisp high-definition DAW feel instead of flat mud!)
        let rib_boost: i16 = if x % 2 == 0 { 16 } else { -10 };

        let y_top = (mid - outer_px).max(0) as usize;
        let y_bot = (mid + outer_px).min(h as i32 - 1) as usize;
        let c_top = (mid - inner_px).max(0) as usize;
        let c_bot = (mid + inner_px).min(h as i32 - 1) as usize;

        for y in y_top..=y_bot {
            let idx = (y * w + x) * 4;
            let dist_norm = ((y as i32 - mid).abs() as f32 / outer_f.max(1.0)).clamp(0.0, 1.0);
            if y == y_top || y == y_bot {
                blend_px(&mut buf, idx, crest_c.0, crest_c.1, crest_c.2, 235);
            } else if y >= c_top && y <= c_bot {
                let a = ((232.0 - dist_norm * 42.0) as i16 + rib_boost).clamp(110, 245) as u8;
                blend_px(&mut buf, idx, core_c.0, core_c.1, core_c.2, a);
            } else {
                let a = ((148.0 - dist_norm * 58.0) as i16 + rib_boost).clamp(55, 200) as u8;
                blend_px(&mut buf, idx, out_c.0, out_c.1, out_c.2, a);
            }
        }
        if tip_frac > 0.08 {
            let tip_a = (tip_frac * 165.0) as u8;
            if y_top > 0 {
                blend_px(
                    &mut buf,
                    ((y_top - 1) * w + x) * 4,
                    crest_c.0,
                    crest_c.1,
                    crest_c.2,
                    tip_a,
                );
            }
            if y_bot + 1 < h {
                blend_px(
                    &mut buf,
                    ((y_bot + 1) * w + x) * 4,
                    crest_c.0,
                    crest_c.1,
                    crest_c.2,
                    tip_a,
                );
            }
        }
    }

    // Draw detected Scene / Shot-Cut vertical markers (crisp amber dashed lines + top diamond pip)
    if !s.shot_changes_ms.is_empty() {
        let (cr, cg, cb) = if is_light {
            (217, 119, 6)
        } else {
            (251, 191, 36)
        };
        for &cut_ms in &s.shot_changes_ms {
            let cut_s = cut_ms as f64 / 1000.0;
            if cut_s < view_start_s || cut_s > view_end_s {
                continue;
            }
            let cx = (((cut_s - view_start_s) / view_span_s) * w as f64).round() as usize;
            if cx >= w {
                continue;
            }
            // Top diamond marker (6px tall)
            for dy in 0..6usize.min(h) {
                let half = (5 - dy) / 2;
                let x0 = cx.saturating_sub(half);
                let x1 = (cx + half).min(w - 1);
                for px_x in x0..=x1 {
                    blend_px(&mut buf, (dy * w + px_x) * 4, cr, cg, cb, 225);
                }
            }
            // Crisp vertical dashed line across waveform height
            for y in 6..h {
                if (y / 4) % 2 == 0 {
                    blend_px(&mut buf, (y * w + cx) * 4, cr, cg, cb, 130);
                }
            }
        }
    }

    Pixels::from_rgba(w as u32, h as u32, buf)
}

/// Rasterizes (and caches) a crisp 26px full-episode overview navigator minimap.
pub(super) fn cached_minimap_pixels(
    s: &State,
    is_light: bool,
    dur_s: f64,
    view_start_s: f64,
    view_end_s: f64,
    zoomed: bool,
) -> Pixels {
    let w = 960usize;
    let h = 26usize;
    let dur_safe = dur_s.max(0.1);
    let mut segs_sig = s.segments.len() as u64;
    for seg in s.segments.iter().take(64) {
        segs_sig = segs_sig.wrapping_mul(0x9e37_79b9_7f4a_7c15)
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
        let px = render_minimap_pixels(
            s,
            is_light,
            w,
            h,
            dur_safe,
            view_start_s,
            view_end_s,
            zoomed,
        );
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
    let (bg_r, bg_g, bg_b) = if is_light {
        (241, 245, 249)
    } else {
        (10, 12, 18)
    };
    for px in buf.as_chunks_mut::<4>().0 {
        px[0] = bg_r;
        px[1] = bg_g;
        px[2] = bg_b;
        px[3] = 255;
    }

    let mid = ((h + 4) / 2) as i32;
    let half_h = (h as f32 * 0.34).max(3.0);
    let n_p = s.waveform_peaks.len();

    for x in 0..w {
        let t_mid = ((x as f64 + 0.5) / w as f64) * dur_safe;
        let t_ms = (t_mid * 1000.0).round() as i64;
        let in_view = !zoomed || (t_mid >= view_start_s && t_mid <= view_end_s);

        // Subtle focus brightening inside active viewport window
        if in_view && zoomed {
            for y in 0..h {
                blend_px(
                    &mut buf,
                    (y * w + x) * 4,
                    if is_light { 99 } else { 30 },
                    if is_light { 102 } else { 42 },
                    if is_light { 241 } else { 68 },
                    if is_light { 20 } else { 95 },
                );
            }
        }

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

        // Top 3px episode subtitle density ribbon
        if let Some(seg) = seg_hit {
            let (cr, cg, cb) = if seg.is_music {
                (245, 178, 42)
            } else {
                (99, 102, 241)
            };
            let ca = if in_view { 235 } else { 85 };
            for y in 0..3 {
                blend_px(&mut buf, (y * w + x) * 4, cr, cg, cb, ca);
            }
        }

        let (r, g, b) = if is_music {
            (245, 178, 42)
        } else if is_light {
            (15, 118, 110)
        } else {
            (45, 185, 178)
        };
        let wa = if in_view { 225 } else { 70 };
        let px_h = ((amp * half_h).round() as i32).max(1);
        let y0 = (mid - px_h).max(4) as usize;
        let y1 = (mid + px_h).min(h as i32 - 1) as usize;
        for y in y0..=y1 {
            blend_px(&mut buf, (y * w + x) * 4, r, g, b, wa);
        }
    }

    Pixels::from_rgba(w as u32, h as u32, buf)
}
