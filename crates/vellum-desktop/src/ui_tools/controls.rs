use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::State;
use rune::{Cursor, El, col, el, row, text, text_input};

pub(super) fn qc_stat_row(p: &Palette, label: &str, count: usize) -> El {
    col()
        .w_full()
        .child(
            row()
                .w_full()
                .px(2.0)
                .py(6.0)
                .gap(8.0)
                .center_y()
                .justify_between()
                .child(text(label).font(p.font_small()).color(p.fg_secondary))
                .child(ui::badge(
                    p,
                    format!("{count}"),
                    if count == 0 {
                        BadgeVariant::Success
                    } else {
                        BadgeVariant::Destructive
                    },
                )),
        )
        .child(ui::separator(p))
}

/// Modular card-based Sync & Timing controls for the dedicated Sync & Timing page.

pub(crate) fn kv_line(p: &Palette, k: &str, v: &str) -> El {
    col()
        .w_full()
        .child(
            row()
                .w_full()
                .px(2.0)
                .py(6.0)
                .gap(10.0)
                .center_y()
                .justify_between()
                .child(text(k).font(p.font_small()).color(p.fg_secondary))
                .child(text(v).font(p.font_mono_sm()).color(p.fg)),
        )
        .child(ui::separator(p))
}

#[allow(dead_code)]
pub(crate) fn number_control(
    s: &State,
    p: &Palette,
    key: &'static str,
    (label, unit): (&str, &str),
    value: f64,
    default_value: f64,
    range: std::ops::RangeInclusive<f64>,
    step: f64,
    apply: impl Fn(&mut State, f64) + 'static,
) -> El {
    number_control_with_draft(
        s,
        p,
        key,
        (label, unit),
        (Some(value), Some(default_value), false, false),
        range,
        step,
        move |s, v| {
            if let Some(v) = v {
                apply(s, v);
            }
        },
    )
}

/// A direct-entry value with a mouse-draggable slider, 1-step revert (`↶`), and reset-to-default (`↺`).
pub(crate) fn visual_number_control(
    s: &State,
    p: &Palette,
    key: &'static str,
    label_and_unit: (&str, &str),
    value: f64,
    default_value: f64,
    range: std::ops::RangeInclusive<f64>,
    step: f64,
    apply: impl Fn(&mut State, f64) + 'static,
) -> El {
    number_control_with_draft(
        s,
        p,
        key,
        label_and_unit,
        (Some(value), Some(default_value), false, true),
        range,
        step,
        move |s, v| {
            if let Some(v) = v {
                apply(s, v);
            }
        },
    )
}

pub(crate) fn visual_optional_number_control(
    s: &State,
    p: &Palette,
    key: &'static str,
    label_and_unit: (&str, &str),
    value: Option<f64>,
    default_value: Option<f64>,
    range: std::ops::RangeInclusive<f64>,
    step: f64,
    apply: impl Fn(&mut State, Option<f64>) + 'static,
) -> El {
    number_control_with_draft(
        s,
        p,
        key,
        label_and_unit,
        (value, default_value, true, true),
        range,
        step,
        apply,
    )
}

fn step_decimals(step: f64) -> u8 {
    if (step * 10.0).fract().abs() > 1e-4 {
        2
    } else if step.fract().abs() > 1e-4 {
        1
    } else {
        0
    }
}

fn fmt_opt_num(val: Option<f64>, decimals: u8) -> String {
    match val {
        Some(v) => match decimals {
            2 => format!("{v:.2}"),
            1 => format!("{v:.1}"),
            _ => format!("{v:.0}"),
        },
        None => "Off".to_string(),
    }
}

fn opt_differs(a: Option<f64>, b: Option<f64>) -> bool {
    match (a, b) {
        (Some(x), Some(y)) => (x - y).abs() > 1e-4,
        (None, None) => false,
        _ => true,
    }
}

fn number_control_with_draft(
    s: &State,
    p: &Palette,
    key: &'static str,
    (label, unit): (&str, &str),
    (value, default_value, allow_empty, show_slider): (Option<f64>, Option<f64>, bool, bool),
    range: std::ops::RangeInclusive<f64>,
    step: f64,
    apply: impl Fn(&mut State, Option<f64>) + 'static,
) -> El {
    let decimals = step_decimals(step);
    let def_txt = fmt_opt_num(default_value, decimals);
    let hint = format!(
        "{label} · {}–{} · Default: {def_txt} · Drag to adjust · Shift faster · Alt finer",
        range.start(),
        range.end(),
    );
    use rune_headless::{NumberField, NumberFieldState, Slider, SliderChangePhase};
    let apply = std::rc::Rc::new(apply);
    let apply_field = apply.clone();
    let apply_revert = apply.clone();
    let apply_reset = apply.clone();
    let label_owned = label.to_string();
    let label_slider = label_owned.clone();
    let label_rev = label_owned.clone();
    let label_def = label_owned.clone();
    let current_before = value;
    let prev_opt = s.number_prev_values.get(key).copied();
    let can_revert = prev_opt.is_some_and(|prev| opt_differs(prev, value));
    let can_reset_default = opt_differs(default_value, value);

    let empty = NumberFieldState::empty();
    let wire = NumberField::new(s.ass_number_drafts.get(key).unwrap_or(&empty))
        .controlled_value(value)
        .range(range.clone())
        .step(step)
        .decimals(decimals)
        .allow_empty(allow_empty)
        .alternate_decimal_separator(',')
        .select_all_on_focus(true)
        .label(label)
        .description(&hint)
        .on_edit(move |s: &mut State| {
            s.ass_number_drafts
                .entry(key)
                .or_insert_with(NumberFieldState::empty)
        })
        .on_change(move |s: &mut State, new_val| {
            if opt_differs(current_before, new_val) {
                s.push_design_undo(&label_owned);
                s.number_prev_values.insert(key, current_before);
            }
            apply_field(s, new_val);
            s.mark_project_unsaved();
        })
        .wiring();

    let height = p.sz(21.0);
    let input = text_input(wire.display_edit(), p.font_mono_sm())
        .key("input")
        .single_line()
        .w(p.sz(42.0))
        .h(height)
        .px(2.0)
        .align(rune::Align::Center)
        .align_y(rune::Align::Center)
        .color(p.fg)
        .placeholder(if allow_empty { "Off" } else { "" }, p.fg_muted)
        .fill(p.input_bg)
        .radius(p.r_sm)
        .border(
            1.0,
            if wire.is_invalid() {
                p.destructive
            } else {
                p.border
            },
        )
        .focus_border(p.ring);
    let make_scrub_handle = |target| {
        let apply_scrub = apply.clone();
        super::number_scrub::scrub_handle(
            target,
            key,
            label.to_string(),
            wire.spec(),
            value,
            move |s, value| {
                apply_scrub(s, value);
            },
        )
    };
    let mut number = el().w(p.sz(42.0)).h(height).child(wire.bind_input(input));
    if !wire.display_edit().focused {
        number = number.child(make_scrub_handle(
            el().key("scrub-number")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .help(&hint),
        ));
    }

    let scrub = el()
        .key("drag-value")
        .h(height)
        .px(2.0)
        .center()
        .radius(p.r_sm)
        .hover_fill(p.hover)
        .help(&hint)
        .child(text(unit).font(p.font_micro()).color(p.fg_muted));

    let dec = if wire.decrement_disabled() {
        BtnVariant::Disabled
    } else {
        BtnVariant::Outline
    };
    let inc = if wire.increment_disabled() {
        BtnVariant::Disabled
    } else {
        BtnVariant::Outline
    };
    let mut val_row = row()
        .key("value")
        .gap(2.0)
        .center_y()
        .child(
            wire.bind_decrement(
                ui::button_sm(p, "minus", "−", dec)
                    .size(p.sz(17.0), height)
                    .px(0.0),
            ),
        )
        .child(number)
        .child(make_scrub_handle(scrub))
        .child(
            wire.bind_increment(
                ui::button_sm(p, "plus", "+", inc)
                    .size(p.sz(17.0), height)
                    .px(0.0),
            ),
        );

    if can_revert {
        let prev_val = prev_opt.unwrap();
        let prev_txt = fmt_opt_num(prev_val, decimals);
        val_row = val_row.child(
            ui::button_sm(p, "revert", "↶", BtnVariant::Ghost)
                .size(p.sz(17.0), height)
                .px(0.0)
                .help(format!("Revert {label_rev} 1 step back ({prev_txt})"))
                .on_press(move |s: &mut State| {
                    s.push_design_undo(&format!("Revert {label_rev}"));
                    s.number_prev_values.insert(key, current_before);
                    s.ass_number_drafts.remove(key);
                    apply_revert(s, prev_val);
                    s.mark_project_unsaved();
                    s.toast = Some(format!("Reverted {label_rev} → {prev_txt}"));
                }),
        );
    }

    if can_reset_default {
        let def_txt_toast = def_txt.clone();
        val_row = val_row.child(
            ui::button_sm(p, "reset-default", "↺", BtnVariant::Outline)
                .size(p.sz(17.0), height)
                .px(0.0)
                .help(format!("Reset {label_def} to default ({def_txt})"))
                .on_press(move |s: &mut State| {
                    s.push_design_undo(&format!("Reset {label_def}"));
                    s.number_prev_values.insert(key, current_before);
                    s.ass_number_drafts.remove(key);
                    apply_reset(s, default_value);
                    s.mark_project_unsaved();
                    s.toast = Some(format!("Reset {label_def} → default ({def_txt_toast})"));
                }),
        );
    }

    let field = val_row;
    if !show_slider {
        return field.key(key);
    }

    let (min, max) = (*range.start(), *range.end());
    // Reserve one slider step for Off so optional values are also reachable by mouse.
    let slider_min = if allow_empty { min - step } else { min };
    let current = value.unwrap_or(slider_min);
    let width = p.sz(84.0);
    let knob = p.sz(7.0);
    let frac =
        ((current - slider_min) / (max - slider_min).max(f64::EPSILON)).clamp(0.0, 1.0) as f32;
    let offset = frac * (width - knob);
    let track = el()
        .w(width)
        .h(p.sz(12.0))
        .cursor(Cursor::Pointer)
        .help(hint)
        .child(
            el().pin(Some(knob * 0.5), Some(p.sz(4.5)), Some(knob * 0.5), None)
                .h(p.sz(3.0))
                .radius(p.sz(2.0))
                .fill(p.muted),
        )
        .child(
            el().pin(Some(knob * 0.5), Some(p.sz(4.5)), None, None)
                .w(offset)
                .h(p.sz(3.0))
                .radius(p.sz(2.0))
                .fill(p.accent),
        )
        .child(
            el().pin(Some(offset), Some(p.sz(2.5)), None, None)
                .size(knob, knob)
                .radius(knob * 0.5)
                .fill(p.accent),
        );
    let slider = Slider::new_f64("slider", current)
        .range_f64(slider_min..=max)
        .step_f64(step)
        .label(label)
        .knob_size(knob)
        .content(track)
        .on_change_phase_f64(move |s: &mut State, v, phase| {
            let new_opt = (v >= min).then_some(v);
            match phase {
                SliderChangePhase::Live => {
                    if s.slider_drag_snapshot
                        .as_ref()
                        .is_none_or(|(k, _, _)| *k != key)
                    {
                        let snap = s.capture_design_snapshot(&label_slider);
                        s.slider_drag_snapshot = Some((key, snap, current_before));
                    }
                    apply(s, new_opt);
                }
                SliderChangePhase::Commit => {
                    let pre = s
                        .slider_drag_snapshot
                        .take()
                        .filter(|(k, _, _)| *k == key)
                        .map(|(_, snap, prev)| (snap, prev))
                        .unwrap_or_else(|| {
                            (s.capture_design_snapshot(&label_slider), current_before)
                        });
                    apply(s, new_opt);
                    let changed = match (pre.1, new_opt) {
                        (Some(a), Some(b)) => (a - b).abs() > 1e-4,
                        (None, None) => false,
                        _ => true,
                    };
                    if changed {
                        s.push_design_undo_snapshot(pre.0);
                        s.number_prev_values.insert(key, pre.1);
                    }
                    s.mark_project_unsaved();
                }
                SliderChangePhase::Cancel => {
                    s.slider_drag_snapshot = None;
                    apply(s, new_opt);
                }
            }
        })
        .build();

    col().key(key).gap(1.0).child(slider).child(field)
}

pub(crate) fn stepper(
    p: &Palette,
    key: &str,
    val: &str,
    on_dec: impl Fn(&mut State) + 'static,
    on_inc: impl Fn(&mut State) + 'static,
) -> El {
    row()
        .gap(3.0)
        .center_y()
        .child(ui::button_sm(p, format!("{key}-m"), "−", BtnVariant::Outline).on_press(on_dec))
        .child(
            el().min_w(p.sz(48.0))
                .px(5.0)
                .center()
                .child(text(val).font(p.font_mono_sm()).color(p.fg)),
        )
        .child(ui::button_sm(p, format!("{key}-p"), "+", BtnVariant::Outline).on_press(on_inc))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Key, KeyEvent, Runtime};
    use rune_headless::NumberFieldState;

    const CONTROL: &str = "test-logo-angle";

    fn view(s: &State, _: &mut Cx<State>) -> El {
        let p = Palette::from_settings(&s.settings);
        number_control(
            s,
            &p,
            CONTROL,
            ("Angle", "°"),
            f64::from(s.settings.logo.rotation_deg),
            0.0,
            -180.0..=180.0,
            1.0,
            |s, value| s.settings.logo.rotation_deg = value as f32,
        )
    }

    #[test]
    fn dragging_the_number_updates_live_and_undoes_as_one_edit() {
        let mut state = State::new();
        state.settings.logo.rotation_deg = 0.0;
        let mut runtime = Runtime::new(state, view, (300.0, 120.0), Env::new(true, 1.0));
        runtime.frame(0.0);

        let (x, y) = runtime.find("scrub-number").expect("numeric drag target");
        runtime.pointer_down(x, y);
        runtime.pointer_move(x + 40.0, y);
        runtime.frame(0.016);
        assert_eq!(runtime.state.settings.logo.rotation_deg, 10.0);
        assert!(runtime.state.design_undo_stack.is_empty());

        runtime.pointer_move(x + 80.0, y);
        runtime.pointer_up(x + 80.0, y);
        runtime.frame(0.032);
        assert_eq!(runtime.state.settings.logo.rotation_deg, 20.0);
        assert_eq!(runtime.state.design_undo_stack.len(), 1);
        assert!(runtime.state.undo_design());
        assert_eq!(runtime.state.settings.logo.rotation_deg, 0.0);
    }

    #[test]
    fn escape_restores_the_value_and_clicking_enters_text_edit() {
        let mut state = State::new();
        state.settings.logo.rotation_deg = 0.0;
        let mut runtime = Runtime::new(state, view, (300.0, 120.0), Env::new(true, 1.0));
        runtime.frame(0.0);

        let (x, y) = runtime.find("scrub-number").expect("numeric drag target");
        runtime.pointer_down(x, y);
        runtime.pointer_move(x + 40.0, y);
        runtime.frame(0.016);
        assert_eq!(runtime.state.settings.logo.rotation_deg, 10.0);
        runtime.key(KeyEvent::from(Key::Escape));
        runtime.frame(0.032);
        runtime.pointer_up(x + 40.0, y);
        assert_eq!(runtime.state.settings.logo.rotation_deg, 0.0);
        assert!(runtime.state.design_undo_stack.is_empty());

        runtime.click("scrub-number");
        runtime.frame(0.048);
        assert!(
            runtime
                .state
                .ass_number_drafts
                .get(CONTROL)
                .is_some_and(NumberFieldState::is_focused)
        );
        assert!(runtime.find("scrub-number").is_none());
    }
}
