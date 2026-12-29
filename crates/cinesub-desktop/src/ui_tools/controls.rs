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
        "{label} · {}–{} · Type a value or drag the unit · Page Up/Down for larger steps",
        range.start(), range.end(),
    );
    use rune_headless::{NumberField, NumberFieldState, Slider, SliderChangePhase};
    let apply = std::rc::Rc::new(apply);
    let apply_field = apply.clone();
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
        .on_change(move |s, value| {
            apply_field(s, value);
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
    let field = wire.bind_scrub_observer(
        row().key("value").gap(2.0).center_y()
            .child(wire.bind_decrement(ui::button_sm(p, "minus", "−", dec).size(p.sz(17.0), height).px(0.0)))
            .child(wire.bind_input(input))
            .child(wire.bind_scrub(scrub))
            .child(wire.bind_increment(ui::button_sm(p, "plus", "+", inc).size(p.sz(17.0), height).px(0.0))),
    );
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
            apply(s, (v >= min).then_some(v));
            if phase == SliderChangePhase::Commit {
                s.save_active_video_project();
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
