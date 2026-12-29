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
    range: std::ops::RangeInclusive<f64>,
    step: f64,
    apply: impl Fn(&mut State, f64) + 'static,
) -> El {
    number_control_with_draft(s, p, key, (label, unit), (Some(value), false, false), range, step, move |s, v| {
        if let Some(v) = v {
            apply(s, v);
        }
    })
}

/// A direct-entry value with a mouse-draggable slider. Optional values can be
/// cleared in the field and retain their unset state if a slider drag is cancelled.
pub(crate) fn visual_number_control(
    s: &State,
    p: &Palette,
    key: &'static str,
    label_and_unit: (&str, &str),
    value: f64,
    range: std::ops::RangeInclusive<f64>,
    step: f64,
    apply: impl Fn(&mut State, f64) + 'static,
) -> El {
    number_control_with_draft(s, p, key, label_and_unit, (Some(value), false, true), range, step, move |s, v| {
        if let Some(v) = v {
            apply(s, v);
        }
    })
}

pub(crate) fn visual_optional_number_control(
    s: &State,
    p: &Palette,
    key: &'static str,
    label_and_unit: (&str, &str),
    value: Option<f64>,
    range: std::ops::RangeInclusive<f64>,
    step: f64,
    apply: impl Fn(&mut State, Option<f64>) + 'static,
) -> El {
    number_control_with_draft(s, p, key, label_and_unit, (value, true, true), range, step, apply)
}

fn number_control_with_draft(
    s: &State,
    p: &Palette,
    key: &'static str,
    (label, unit): (&str, &str),
    (value, allow_empty, show_slider): (Option<f64>, bool, bool),
    range: std::ops::RangeInclusive<f64>,
    step: f64,
    apply: impl Fn(&mut State, Option<f64>) + 'static,
) -> El {
    let hint = format!(
        "{label} · {}–{} · Type a value, drag slider/unit, or click ↺ to revert one step",
        range.start(), range.end(),
    );
    use rune_headless::{NumberField, NumberFieldState, Slider, SliderChangePhase};
    let apply = std::rc::Rc::new(apply);
    let apply_field = apply.clone();
    let apply_revert = apply.clone();
    let label_owned = label.to_string();
    let label_slider = label_owned.clone();
    let label_rev = label_owned.clone();
    let current_before = value;
    let prev_opt = s.number_prev_values.get(key).copied();
    let can_revert = prev_opt.is_some_and(|prev| match (prev, value) {
        (Some(a), Some(b)) => (a - b).abs() > 1e-4,
        (None, None) => false,
        _ => true,
    });

    let empty = NumberFieldState::empty();
    let wire = NumberField::new(s.ass_number_drafts.get(key).unwrap_or(&empty))
        .controlled_value(value)
        .range(range.clone())
        .step(step)
        .decimals(u8::from(step.fract() != 0.0))
        .allow_empty(allow_empty)
        .alternate_decimal_separator(',')
        .select_all_on_focus(true)
        .scrub(true)
        .label(label)
        .description(&hint)
        .on_edit(move |s: &mut State| s.ass_number_drafts.entry(key).or_insert_with(NumberFieldState::empty))
        .on_change(move |s: &mut State, new_val| {
            let changed = match (current_before, new_val) {
                (Some(a), Some(b)) => (a - b).abs() > 1e-4,
                (None, None) => false,
                _ => true,
            };
            if changed {
                s.push_design_undo(&label_owned);
                s.number_prev_values.insert(key, current_before);
            }
            apply_field(s, new_val);
            s.save_active_video_project();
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
        .border(1.0, if wire.is_invalid() { p.destructive } else { p.border })
        .focus_border(p.ring);
    let scrub = el().key("drag-value")
        .h(height)
        .px(2.0)
        .center()
        .radius(p.r_sm)
        .hover_fill(p.hover)
        .help(&hint)
        .child(text(unit).font(p.font_micro()).color(p.fg_muted));

    let dec = if wire.decrement_disabled() { BtnVariant::Disabled } else { BtnVariant::Outline };
    let inc = if wire.increment_disabled() { BtnVariant::Disabled } else { BtnVariant::Outline };
    let mut val_row = row().key("value").gap(2.0).center_y()
        .child(wire.bind_decrement(ui::button_sm(p, "minus", "−", dec).size(p.sz(17.0), height).px(0.0)))
        .child(wire.bind_input(input))
        .child(wire.bind_scrub(scrub))
        .child(wire.bind_increment(ui::button_sm(p, "plus", "+", inc).size(p.sz(17.0), height).px(0.0)));

    if can_revert {
        let prev_val = prev_opt.unwrap();
        let prev_txt = prev_val
            .map(|v| {
                if step.fract() != 0.0 {
                    format!("{v:.1}")
                } else {
                    format!("{v:.0}")
                }
            })
            .unwrap_or_else(|| "Off".to_string());
        val_row = val_row.child(
            ui::button_sm(p, "revert", "↺", BtnVariant::Ghost)
                .size(p.sz(17.0), height)
                .px(0.0)
                .help(format!("Revert {label_rev} to previous value ({prev_txt})"))
                .on_press(move |s: &mut State| {
                    s.push_design_undo(&format!("Revert {label_rev}"));
                    s.number_prev_values.insert(key, current_before);
                    s.ass_number_drafts.remove(key);
                    apply_revert(s, prev_val);
                    s.save_active_video_project();
                    s.toast = Some(format!("Reverted {label_rev} → {prev_txt}"));
                }),
        );
    }

    let field = wire.bind_scrub_observer(val_row);
    if !show_slider {
        return field.key(key);
    }

    let (min, max) = (*range.start(), *range.end());
    // Reserve one slider step for Off so optional values are also reachable by mouse.
    let slider_min = if allow_empty { min - step } else { min };
    let current = value.unwrap_or(slider_min);
    let width = p.sz(84.0);
    let knob = p.sz(7.0);
    let frac = ((current - slider_min) / (max - slider_min).max(f64::EPSILON))
        .clamp(0.0, 1.0) as f32;
    let offset = frac * (width - knob);
    let track = el()
        .w(width)
        .h(p.sz(12.0))
        .cursor(Cursor::Pointer)
        .help(hint)
        .child(el().pin(Some(knob * 0.5), Some(p.sz(4.5)), Some(knob * 0.5), None)
            .h(p.sz(3.0)).radius(p.sz(2.0)).fill(p.muted))
        .child(el().pin(Some(knob * 0.5), Some(p.sz(4.5)), None, None)
            .w(offset).h(p.sz(3.0)).radius(p.sz(2.0)).fill(p.accent))
        .child(el().pin(Some(offset), Some(p.sz(2.5)), None, None)
            .size(knob, knob).radius(knob * 0.5).fill(p.accent));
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
                    s.save_active_video_project();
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
