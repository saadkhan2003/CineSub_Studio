use crate::shadcn as ui;
use crate::state::{
    AssCanvasAction, AssCanvasDrag, AssCanvasTool, OverlayCanvasAction, OverlayCanvasDrag, State,
};
use cinesub_core::edit::LogoSizeMode;
use cinesub_core::subtitle::ass_limits;
use rune::{Color, Cursor, Drag, El, Phase, Tx, el};

const HANDLE: f32 = 10.0;
const CORNERS: [[f32; 2]; 4] = [[1.0, 0.0], [1.0, 1.0], [0.0, 0.0], [0.0, 1.0]];
const RIGHT: [f32; 2] = [1.0, 0.5];
const BOTTOM: [f32; 2] = [0.5, 1.0];
const TOP: [f32; 2] = [0.5, 0.0];

fn pin_axis(at: f32) -> (Option<f32>, Option<f32>) {
    if at == 1.0 {
        (None, Some(0.0))
    } else {
        (Some(at), None)
    }
}

fn handle(key: &str, at: [f32; 2], circle: bool, cursor: Cursor, label: &str, accent: Color) -> El {
    let (left, right) = pin_axis(at[0]);
    let (top, bottom) = pin_axis(at[1]);
    el().key(key)
        .pin_frac(left, top, right, bottom)
        .size(HANDLE, HANDLE)
        .ml(if at[0] == 0.5 { -HANDLE / 2.0 } else { 0.0 })
        .mt(if at[1] == 0.5 { -HANDLE / 2.0 } else { 0.0 })
        .radius(if circle { HANDLE / 2.0 } else { 2.0 })
        .fill(accent)
        .border(1.0, ui::rgba(255, 255, 255, 0.9))
        .cursor(cursor)
        .help(label)
}

fn in_handle(d: &Drag, at: [f32; 2]) -> bool {
    let center = |size: f32, fraction: f32| {
        (size * fraction)
            .max(HANDLE / 2.0_f32)
            .min(size - HANDLE / 2.0)
    };
    let offset = [
        d.start_x - center(d.w, at[0]),
        d.start_y - center(d.h, at[1]),
    ];
    offset.into_iter().all(|n| n.abs() <= HANDLE / 2.0)
}

fn corner_handles(mut target: El, accent: Color) -> El {
    for (i, at) in CORNERS.into_iter().enumerate() {
        let cursor = if at[0] == at[1] {
            Cursor::ResizeNwse
        } else {
            Cursor::ResizeNesw
        };
        target = target.child(handle(
            &format!("corner-{i}"),
            at,
            false,
            cursor,
            "Drag to resize",
            accent,
        ));
    }
    target
}

fn drag_corner(d: &Drag) -> Option<[f32; 2]> {
    CORNERS
        .into_iter()
        .find(|&at| in_handle(d, at))
        .map(|at| at.map(|v| v * 2.0 - 1.0))
}

fn rotation_delta(start: [f32; 2], d: &Drag) -> f32 {
    let [x, y] = start;
    if (x + d.dx).hypot(y + d.dy) < 2.0 {
        return 0.0;
    }
    ((y + d.dy).atan2(x + d.dx) - y.atan2(x)).to_degrees()
}

fn rotation(angle: f32, snap: bool) -> f32 {
    let angle = if snap {
        (angle / 15.0).round() * 15.0
    } else {
        angle
    };
    ((angle + 180.0).rem_euclid(360.0) - 180.0).round()
}

fn pause_for_edit(s: &mut State) {
    if s.player.as_ref().is_some_and(|player| player.is_playing()) {
        s.toggle_play();
    }
}

pub(super) fn subtitle_arrange_target(
    overlay: El,
    accent: Color,
    s: &State,
    bounds: [f32; 4],
) -> El {
    use AssCanvasAction as Action;
    let Some(tool) = s.ass_canvas_tool else {
        return overlay;
    };
    let cursor = if s.ass_canvas_drag.is_some() {
        Cursor::Grabbing
    } else {
        Cursor::Grab
    };
    let mut overlay = overlay
        .label("Subtitle canvas selection")
        .cursor(cursor)
        .border(1.0, accent);
    match tool {
        AssCanvasTool::Arrange => {
            overlay = corner_handles(overlay, accent)
                .child(handle(
                    "scale-x",
                    RIGHT,
                    false,
                    Cursor::ResizeEw,
                    "Stretch text horizontally",
                    accent,
                ))
                .child(handle(
                    "scale-y",
                    BOTTOM,
                    false,
                    Cursor::ResizeNs,
                    "Stretch text vertically",
                    accent,
                ))
                .child(handle(
                    "rotate",
                    TOP,
                    true,
                    Cursor::Grab,
                    "Rotate text · Shift snaps to 15°",
                    accent,
                ));
        }
        AssCanvasTool::BoxPadding => {
            overlay = overlay
                .help("Drag outward to add background padding")
                .child(handle(
                    "padding",
                    [1.0, 1.0],
                    false,
                    Cursor::ResizeNwse,
                    "Adjust box padding",
                    accent,
                ));
        }
        AssCanvasTool::Shadow => {
            overlay = overlay.help("Drag the shadow away from the text or back toward it");
        }
    }

    overlay.on_drag(
        move |s: &mut State, d: &mut Drag, _tx: &mut Tx| match d.phase {
            Phase::Down => {
                let [_, _, w, h] = bounds;
                if d.w < 1.0 || d.h < 1.0 || w <= 0.0 || h <= 0.0 {
                    return;
                }
                pause_for_edit(s);
                let action = match tool {
                    AssCanvasTool::Arrange => {
                        if let Some(direction) = drag_corner(d) {
                            Action::Resize(direction)
                        } else if in_handle(d, RIGHT) {
                            Action::ScaleX
                        } else if in_handle(d, BOTTOM) {
                            Action::ScaleY
                        } else if in_handle(d, TOP) {
                            Action::Rotate
                        } else {
                            Action::Move
                        }
                    }
                    AssCanvasTool::BoxPadding => Action::BoxPadding,
                    AssCanvasTool::Shadow => Action::Shadow,
                };
                s.ass_canvas_drag = Some(AssCanvasDrag {
                    style: s.settings.ass_style.clone(),
                    frame_points: [d.w / w, d.h / h],
                    bounds,
                    start: [d.start_x - d.w * 0.5, d.start_y - d.h * 0.5],
                    action,
                    snap: [false, false],
                });
            }
            Phase::Move if !d.cancelled() => {
                let Some(g) = s.ass_canvas_drag.as_mut() else {
                    return;
                };
                let [x, y, w, h] = g.bounds;
                let [fw, fh] = g.frame_points;
                let (bw, bh) = (w * fw, h * fh);
                let (dx, dy) = (d.dx / fw * 1920.0, d.dy / fh * 1080.0);
                let style = &mut s.settings.ass_style;
                let unsigned = |value: f32, limits: std::ops::RangeInclusive<u32>| {
                    value
                        .round()
                        .clamp(*limits.start() as f32, *limits.end() as f32)
                        as u32
                };
                match g.action {
                    Action::Move => {
                        let snap = !d.press_mods.alt;
                        let (dx, snap_x) = canvas_delta(d.dx, fw, x, w, snap);
                        let (dy, snap_y) = canvas_delta(d.dy, fh, y, h, snap);
                        g.snap = [snap_x, snap_y];
                        let (ox, oy) = g.style.position_offset();
                        style.set_position_offset(
                            ox + (dx * 1920.0).round() as i32,
                            oy + (dy * 1080.0).round() as i32,
                        );
                    }
                    Action::Resize([sx, sy]) => {
                        let projected =
                            (d.dx * bw * sx + d.dy * bh * sy) / (bw * bw + bh * bh).max(1.0);
                        style.font_size = unsigned(
                            g.style.font_size as f32 * (1.0 + projected),
                            ass_limits::FONT_SIZE,
                        );
                    }
                    Action::ScaleX => {
                        style.scale_x = unsigned(
                            g.style.scale_x as f32 * (1.0 + d.dx / bw),
                            ass_limits::SCALE,
                        )
                    }
                    Action::ScaleY => {
                        style.scale_y = unsigned(
                            g.style.scale_y as f32 * (1.0 + d.dy / bh),
                            ass_limits::SCALE,
                        )
                    }
                    // ASS angles increase counterclockwise, opposite to window-coordinate rotation.
                    Action::Rotate => {
                        style.angle = rotation(
                            g.style.angle - rotation_delta(g.start, d),
                            d.press_mods.shift,
                        )
                    }
                    Action::BoxPadding => {
                        style.box_pad_x =
                            unsigned(g.style.box_pad_x as f32 + dx, ass_limits::BOX_PAD_X);
                        style.box_pad_y =
                            unsigned(g.style.box_pad_y as f32 + dy, ass_limits::BOX_PAD_Y);
                    }
                    Action::Shadow => {
                        let (lo, hi) = (
                            *ass_limits::SHADOW_OFFSET.start(),
                            *ass_limits::SHADOW_OFFSET.end(),
                        );
                        style.shadow_x = (g.style.shadow_x + dx).clamp(lo, hi);
                        style.shadow_y = (g.style.shadow_y + dy).clamp(lo, hi);
                    }
                }
            }
            Phase::Up => {
                let Some(g) = s.ass_canvas_drag.take() else {
                    return;
                };
                if d.cancelled() {
                    s.settings.ass_style = g.style;
                } else if d.dx != 0.0 || d.dy != 0.0 {
                    let mut snap = s.capture_design_snapshot("Canvas Subtitle Edit");
                    snap.ass_style = g.style;
                    s.push_design_undo_snapshot(snap);
                    s.settings_dirty = true;
                    s.save_active_video_project();
                }
            }
            Phase::Move => {}
        },
    )
}

fn canvas_delta(points: f32, frame_points: f32, start: f32, size: f32, snap: bool) -> (f32, bool) {
    let min = -start;
    let max = (1.0 - start - size).max(min);
    let delta = (points / frame_points).clamp(min, max);
    let centered = 0.5 - start - size * 0.5;
    if snap && (min..=max).contains(&centered) && (centered - delta).abs() * frame_points <= 5.0 {
        (centered, true)
    } else {
        (delta, false)
    }
}

pub(super) fn logo_target(target: El, rect: (i32, i32, u32, u32), accent: Color) -> El {
    corner_handles(target.border(1.0, accent), accent)
        .child(handle(
            "rotate",
            TOP,
            true,
            Cursor::Grab,
            "Rotate logo · Shift snaps to 15°",
            accent,
        ))
        .cursor(Cursor::Grab)
        .label("Logo canvas selection")
        .on_drag(
            move |s: &mut State, d: &mut Drag, _tx: &mut Tx| match d.phase {
                Phase::Down => {
                    pause_for_edit(s);
                    let action = if let Some(direction) = drag_corner(d) {
                        OverlayCanvasAction::Resize(direction)
                    } else if in_handle(d, TOP) {
                        OverlayCanvasAction::Rotate
                    } else {
                        OverlayCanvasAction::Move
                    };
                    s.overlay_canvas_drag = Some(OverlayCanvasDrag::Logo {
                        original: s.settings.logo.clone(),
                        rect,
                        action,
                        box_points: [d.w.max(1.0), d.h.max(1.0)],
                        start: [d.start_x - d.w * 0.5, d.start_y - d.h * 0.5],
                    });
                }
                Phase::Move if !d.cancelled() => {
                    let Some(OverlayCanvasDrag::Logo {
                        original,
                        rect: (x, y, w, h),
                        action,
                        box_points,
                        start,
                    }) = s.overlay_canvas_drag.as_ref()
                    else {
                        return;
                    };
                    let (x, y, w, h) = (*x, *y, *w as f32, *h as f32);
                    let [box_w, box_h] = *box_points;
                    let (dx, dy) = (d.dx * w / box_w, d.dy * h / box_h);
                    match *action {
                        OverlayCanvasAction::Move => {
                            s.move_logo_to_video_px(x + dx.round() as i32, y + dy.round() as i32);
                        }
                        OverlayCanvasAction::Rotate => {
                            s.settings.logo.rotation_deg = rotation(
                                original.rotation_deg + rotation_delta(*start, d),
                                d.press_mods.shift,
                            )
                        }
                        OverlayCanvasAction::Resize([sx, sy]) => {
                            let (vw, vh) = s.video_size;
                            let lock = original.lock_aspect;
                            let (new_w, new_h) = if lock {
                                let scale = 1.0
                                    + (d.dx * box_w * sx + d.dy * box_h * sy)
                                        / (box_w * box_w + box_h * box_h).max(1.0);
                                let min = (16.0 / w).max(16.0 / h);
                                let max = (vw as f32 / w).min(vh as f32 / h).max(min);
                                let scale = scale.clamp(min, max);
                                (w * scale, h * scale)
                            } else {
                                (
                                    (w + dx * sx).clamp(16.0, vw.max(16) as f32),
                                    (h + dy * sy).clamp(16.0, vh.max(16) as f32),
                                )
                            };
                            s.settings.logo.size_mode = LogoSizeMode::ExactPixels;
                            s.settings.logo.width_px = new_w.round() as u32;
                            s.settings.logo.height_px = new_h.round() as u32;
                            s.move_logo_to_video_px(
                                x + if sx < 0.0 {
                                    (w - new_w).round() as i32
                                } else {
                                    0
                                },
                                y + if sy < 0.0 {
                                    (h - new_h).round() as i32
                                } else {
                                    0
                                },
                            );
                        }
                    }
                }
                Phase::Up => {
                    let Some(OverlayCanvasDrag::Logo { original, .. }) =
                        s.overlay_canvas_drag.take()
                    else {
                        return;
                    };
                    if d.cancelled() {
                        s.settings.logo = original;
                        s.sync_logo_inputs_from_settings();
                    } else if d.dx != 0.0 || d.dy != 0.0 {
                        let mut snap = s.capture_design_snapshot("Canvas Logo Edit");
                        snap.logo = original;
                        s.push_design_undo_snapshot(snap);
                        s.settings_dirty = true;
                        s.save_active_video_project();
                    }
                }
                Phase::Move => {}
            },
        )
}
