use crate::state::{DesignSnapshot, State};
use rune::{Cursor, Drag, El, Phase};
use rune_headless::number_field::{
    DEFAULT_SCRUB_RATE, NumberFieldSpec, NumberFieldState, ScrubContext, ScrubEffect, ScrubEvent,
    ScrubState, step_scrub,
};

const EDGE_INSET: f32 = 5.0;
const LANDING_INSET: f32 = 14.0;

#[derive(Clone, Copy)]
struct HorizontalBounds {
    left: f32,
    right: f32,
}

impl HorizontalBounds {
    fn for_window(window: &rune::WindowHandle, width: f32) -> Self {
        if let Some(placement) = window.placement()
            && let Some(((display_x, _), (display_w, _))) = placement.display
            && placement.scale.is_finite()
            && placement.scale > 0.0
        {
            let left =
                (f64::from(display_x) - f64::from(placement.content_position.0)) / placement.scale;
            return Self {
                left: left as f32,
                right: (left + f64::from(display_w) / placement.scale) as f32,
            };
        }

        // Wayland exposes window-relative pointer warps, without a desktop window origin.
        Self {
            left: 0.0,
            right: width,
        }
    }

    fn destination(self, x: f32, dx: f32) -> Option<f32> {
        if self.right - self.left < 4.0 * LANDING_INSET {
            return None;
        }
        if dx > 0.0 && x >= self.right - EDGE_INSET {
            Some(self.left + LANDING_INSET)
        } else if dx < 0.0 && x <= self.left + EDGE_INSET {
            Some(self.right - LANDING_INSET)
        } else {
            None
        }
    }
}

struct PendingWarp {
    from: f32,
    to: f32,
    requested_at: f64,
}

#[derive(Default)]
struct PointerTravel {
    last: Option<f32>,
    offset: f32,
    pending: Option<PendingWarp>,
}

impl PointerTravel {
    fn observe(&mut self, x: f32, time: f64) -> (f32, f32) {
        let dx = self.last.replace(x).map_or(0.0, |last| x - last);
        if let Some(warp) = &self.pending {
            // The compositor may decline a warp even if the request was sent. Only
            // rebase once we observe a jump to the requested side.
            let span = (warp.to - warp.from).abs();
            let arrived = dx.signum() == (warp.to - warp.from).signum()
                && dx.abs() >= span * 0.5
                && (x - warp.to).abs() < (span * 0.2).min(64.0);
            if arrived {
                self.offset += warp.from - warp.to;
                let remaining_dx = x - warp.to;
                self.pending = None;
                return (x + self.offset, remaining_dx);
            }
            if time - warp.requested_at > 0.25 {
                self.pending = None;
            }
        }
        (x + self.offset, dx)
    }
}

pub(crate) struct NumberScrub {
    key: &'static str,
    scrub: ScrubState,
    travel: PointerTravel,
    bounds: Option<HorizontalBounds>,
    initial: Option<f64>,
    value: Option<f64>,
    before: Option<DesignSnapshot>,
}

pub(super) fn scrub_handle(
    element: El,
    key: &'static str,
    label: String,
    spec: NumberFieldSpec,
    initial: Option<f64>,
    apply: impl Fn(&mut State, Option<f64>) + 'static,
) -> El {
    element
        .focusable(false)
        .preserve_focus_on_press(true)
        .cursor(Cursor::ResizeEw)
        .touch_drag_axis(true)
        .on_drag(move |s: &mut State, drag, tx| {
            if drag.phase == Phase::Down {
                s.number_scrub = Some(NumberScrub {
                    key,
                    scrub: ScrubState::Idle,
                    travel: PointerTravel::default(),
                    bounds: s
                        .main_window
                        .as_ref()
                        .filter(|_| !drag.touch())
                        .map(|window| {
                            HorizontalBounds::for_window(window, s.number_scrub_viewport.0)
                        }),
                    initial,
                    value: initial,
                    before: None,
                });
            }
            let Some(mut gesture) = s.number_scrub.take_if(|g| g.key == key) else {
                return;
            };
            let [x, y] = drag.window_point();
            let (continuous_x, dx) = gesture.travel.observe(x, drag.time);
            let point = [continuous_x, y];
            let mods = tx.mods();
            let event = match drag.phase {
                Phase::Down => ScrubEvent::Down { point },
                Phase::Move => ScrubEvent::Move {
                    point,
                    shift: mods.shift,
                    alt: mods.alt,
                },
                Phase::Up => ScrubEvent::Up {
                    point,
                    cancelled: drag.cancelled(),
                    escaped: drag.escaped(),
                },
            };
            let stored_text = s
                .ass_number_drafts
                .get(key)
                .filter(|field| field.is_focused())
                .map(NumberFieldState::text);
            let formatted;
            let text = if let Some(text) = stored_text {
                text
            } else {
                formatted = gesture
                    .value
                    .map(|value| spec.format(value))
                    .unwrap_or_default();
                &formatted
            };
            let effects = step_scrub(
                &mut gesture.scrub,
                event,
                ScrubContext {
                    spec,
                    rate: DEFAULT_SCRUB_RATE,
                    current_value: gesture.value,
                    current_text: text,
                },
            );

            for effect in effects {
                match effect {
                    ScrubEffect::Began(_) => {
                        gesture.before = Some(s.capture_design_snapshot(&label));
                    }
                    ScrubEffect::Changed(value) => {
                        gesture.value = Some(value);
                        spec.apply_scrub(s.ass_number_drafts.entry(key).or_default(), value);
                        apply(s, Some(value));
                    }
                    ScrubEffect::Ended(_) => {
                        if gesture.value != gesture.initial
                            && let Some(before) = gesture.before.take()
                        {
                            s.push_design_undo_snapshot(before);
                            s.number_prev_values.insert(key, gesture.initial);
                            s.mark_project_unsaved();
                        }
                    }
                    ScrubEffect::Cancelled {
                        restore_value,
                        restore_text,
                        ..
                    } => {
                        if gesture.value != restore_value {
                            spec.restore_scrub(
                                s.ass_number_drafts.entry(key).or_default(),
                                restore_value,
                                restore_text,
                            );
                            apply(s, restore_value);
                        }
                    }
                    ScrubEffect::FocusInput => tx.focus_in(key, "input", false),
                }
            }

            if drag.phase != Phase::Up {
                if matches!(gesture.scrub, ScrubState::Active { .. }) {
                    tx.set_cursor(Some(Cursor::ResizeEw));
                    gesture.wrap(s, drag, x, y, dx);
                }
                s.number_scrub = Some(gesture);
            } else if gesture.before.is_some() || gesture.value != gesture.initial {
                tx.set_cursor(None);
            }
        })
}

impl NumberScrub {
    fn wrap(&mut self, s: &State, drag: &Drag, x: f32, y: f32, dx: f32) {
        if drag.phase != Phase::Move || drag.cancelled() || self.travel.pending.is_some() {
            return;
        }
        let Some((bounds, window)) = self.bounds.zip(s.main_window.as_ref()) else {
            return;
        };
        let Some(target) = bounds.destination(x, dx) else {
            return;
        };
        let height = s.number_scrub_viewport.1;
        if height < 2.0 {
            return;
        }
        if window
            .set_pointer_position((f64::from(target), f64::from(y.clamp(1.0, height - 1.0))))
            .is_ok()
        {
            self.travel.pending = Some(PendingWarp {
                from: x,
                to: target,
                requested_at: drag.time,
            });
        } else {
            // This compositor cannot move the pointer. Keep using ordinary drag events.
            self.bounds = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_in_both_directions_without_counting_the_jump() {
        let bounds = HorizontalBounds {
            left: 0.0,
            right: 1000.0,
        };
        assert_eq!(bounds.destination(500.0, 3.0), None);
        assert_eq!(bounds.destination(997.0, -3.0), None);
        let mut travel = PointerTravel::default();
        travel.observe(970.0, 0.0);
        let (_, dx) = travel.observe(997.0, 0.01);
        let target = bounds.destination(997.0, dx).unwrap();
        assert_eq!(target, 14.0);
        travel.pending = Some(PendingWarp {
            from: 997.0,
            to: target,
            requested_at: 0.01,
        });
        // Some backends report the new position only on the next physical move.
        assert_eq!(travel.observe(34.0, 0.5), (1017.0, 20.0));
        assert_eq!(travel.observe(54.0, 0.51), (1037.0, 20.0));

        let (_, dx) = travel.observe(2.0, 0.52);
        let target = bounds.destination(2.0, dx).unwrap();
        assert_eq!(target, 986.0);
        travel.pending = Some(PendingWarp {
            from: 2.0,
            to: target,
            requested_at: 0.52,
        });
        assert_eq!(travel.observe(986.0, 0.53), (985.0, 0.0));
        assert_eq!(travel.observe(976.0, 0.54), (975.0, -10.0));
    }

    #[test]
    fn an_ignored_warp_keeps_normal_motion() {
        let mut travel = PointerTravel::default();
        travel.observe(998.0, 0.0);
        travel.pending = Some(PendingWarp {
            from: 998.0,
            to: 14.0,
            requested_at: 0.0,
        });
        assert_eq!(travel.observe(999.0, 0.05), (999.0, 1.0));
        assert_eq!(travel.observe(900.0, 0.3), (900.0, -99.0));
        assert!(travel.pending.is_none());
    }
}
