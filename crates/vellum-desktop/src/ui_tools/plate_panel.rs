use super::controls::visual_number_control;
use crate::shadcn::{self as ui, BtnVariant, Palette};
use crate::state::State;
use crate::ui::icons::Icon;
use rune::{El, col, el, row, text_input};
use vellum_core::edit::{LOGO_BACKING_CHARCOAL, LOGO_BACKING_CRIMSON};

pub(super) fn plate_panel(s: &State, p: &Palette) -> El {
    let logo = s.plate_logo();
    let mut panel = col()
        .key("lg-backing")
        .w_full()
        .gap(3.0)
        .child(ui::inspector_header(
            p,
            "BACKGROUND PLATE",
            Some(
                row()
                    .gap(4.0)
                    .center_y()
                    .child(history_button(
                        p,
                        "lg-design-undo",
                        Icon::Undo,
                        "Undo last design edit",
                        !s.design_undo_stack.is_empty(),
                        |s| {
                            s.undo_design();
                        },
                    ))
                    .child(history_button(
                        p,
                        "lg-design-redo",
                        Icon::Redo,
                        "Redo last design edit",
                        !s.design_redo_stack.is_empty(),
                        |s| {
                            s.redo_design();
                        },
                    ))
                    .child(
                        ui::switch_pill(p, "lg-sw-backing", logo.backing_enabled)
                            .help("Enable or disable the background plate")
                            .on_press(|s: &mut State| {
                                s.push_design_undo("Toggle Background Plate");
                                let logo = s.plate_logo_mut();
                                logo.backing_enabled = !logo.backing_enabled;
                                s.settings_dirty = true;
                                s.mark_project_unsaved();
                            }),
                    ),
            ),
        ));

    if !s.settings.extra_logos.is_empty() {
        let mut selectors = col().w_full().gap(3.0);
        for chunk in (0..=s.settings.extra_logos.len())
            .collect::<Vec<_>>()
            .chunks(5)
        {
            let mut buttons = row().w_full().gap(3.0);
            for &index in chunk {
                let slot = index.checked_sub(1);
                buttons = buttons.child(
                    ui::button_sm(
                        p,
                        format!("lg-backing-layer-{index}"),
                        format!("L{}", index + 1),
                        selected(s.plate_logo_slot == slot),
                    )
                    .help(format!(
                        "Edit background plate for logo layer {}",
                        index + 1
                    ))
                    .on_press(move |s: &mut State| s.select_plate_logo(slot)),
                );
            }
            selectors = selectors.child(buttons);
        }
        panel = panel.child(selectors);
    }

    if !logo.backing_enabled {
        return panel;
    }

    let (r, g, b) = logo.backing_rgb_or_fallback();
    let preset = |key, label, hex: &'static str| {
        ui::button_sm(p, key, label, selected(logo.backing_color_hex == hex))
            .grow(1.0)
            .on_press(move |s: &mut State| s.set_plate_color(hex))
    };
    let color = col()
        .w(p.sz(152.0))
        .gap(3.0)
        .child(
            row()
                .w_full()
                .gap(4.0)
                .child(preset(
                    "lg-backing-charcoal",
                    "Charcoal",
                    LOGO_BACKING_CHARCOAL,
                ))
                .child(preset(
                    "lg-backing-crimson",
                    "Crimson",
                    LOGO_BACKING_CRIMSON,
                )),
        )
        .child(
            row()
                .w_full()
                .gap(4.0)
                .center_y()
                .child(
                    el().size(p.sz(15.0), p.sz(15.0))
                        .radius(p.r_sm)
                        .fill(ui::rgb(r, g, b))
                        .border(1.0, p.border),
                )
                .child(
                    text_input(&s.plate_color_input, p.font_mono_sm())
                        .key("lg-backing-hex")
                        .label("Background plate hex color")
                        .placeholder("#RRGGBB", p.fg_muted)
                        .color(p.fg)
                        .grow(1.0)
                        .min_w(0.0)
                        .h(p.sz(23.0))
                        .px(4.0)
                        .radius(p.r_sm)
                        .fill(p.input_bg)
                        .border(1.0, p.border)
                        .on_edit(|s: &mut State| &mut s.plate_color_input)
                        .on_submit(|s: &mut State, _| apply_plate_color(s)),
                )
                .child(
                    ui::button_sm(p, "lg-backing-apply", "Apply", BtnVariant::Outline)
                        .on_press(apply_plate_color),
                ),
        );

    let linked = logo.backing_follow_logo;
    panel = panel
        .child(ui::inspector_row(p, "lg-backing-color", "Color", "", color))
        .child(ui::inspector_row(
            p,
            "lg-backing-follow",
            "Follow Logo",
            "Turn off to pin the plate to the video frame",
            ui::switch_pill(p, "lg-sw-backing-follow", linked)
                .on_press(|s: &mut State| s.toggle_plate_attachment()),
        ));

    if linked {
        panel = panel.child(ui::inspector_row(
            p,
            "lg-backing-autofit",
            "Fit Visible Logo",
            "",
            ui::switch_pill(p, "lg-sw-backing-auto", logo.backing_auto_fit == Some(true)).on_press(
                |s: &mut State| {
                    s.push_design_undo("Plate Fit");
                    let logo = s.plate_logo_mut();
                    let fit = logo.backing_auto_fit != Some(true);
                    logo.backing_auto_fit = Some(fit);
                    if !fit {
                        logo.backing_width_pct = 100.0;
                        logo.backing_height_pct = 100.0;
                    }
                    s.settings_dirty = true;
                    s.mark_project_unsaved();
                },
            ),
        ));
    }

    // Use the shared numeric editor for live scrubbing, undo, and keyboard entry.
    macro_rules! plate_number {
        ($key:literal, $label:expr, $hint:expr, $field:ident, $default:expr, $range:expr, $step:expr) => {
            ui::inspector_row(
                p,
                concat!($key, "-row"),
                $label,
                $hint,
                visual_number_control(
                    s,
                    p,
                    $key,
                    ($label, "%"),
                    logo.$field as f64,
                    $default,
                    $range,
                    $step,
                    |s, value| {
                        s.plate_logo_mut().$field = value as _;
                        s.settings_dirty = true;
                    },
                ),
            )
        };
    }

    if !linked || logo.backing_auto_fit == Some(false) {
        let basis = if linked {
            "% of visible logo"
        } else {
            "% of video frame"
        };
        let max = if linked {
            f64::from(logo.backing_width_pct.max(logo.backing_height_pct)).max(400.0)
        } else {
            200.0
        };
        panel = panel
            .child(plate_number!(
                "lg-bk-w",
                "Width",
                basis,
                backing_width_pct,
                100.0,
                0.1..=max,
                0.1
            ))
            .child(plate_number!(
                "lg-bk-h",
                "Height",
                basis,
                backing_height_pct,
                100.0,
                0.1..=max,
                0.1
            ));
    }

    let (x_label, y_label) = if linked {
        ("Offset X", "Offset Y")
    } else {
        ("Center X", "Center Y")
    };
    panel
        .child(plate_number!(
            "lg-bk-pad",
            "Padding",
            "Per side",
            backing_padding_pct,
            0.0,
            0.0..=100.0,
            1.0
        ))
        .child(plate_number!(
            "lg-bk-ox",
            x_label,
            "% of video width",
            backing_offset_x_pct,
            if linked { 0.0 } else { 50.0 },
            -200.0..=200.0,
            0.1
        ))
        .child(plate_number!(
            "lg-bk-oy",
            y_label,
            "% of video height",
            backing_offset_y_pct,
            if linked { 0.0 } else { 50.0 },
            -200.0..=200.0,
            0.1
        ))
        .child(plate_number!(
            "lg-bk-op",
            "Opacity",
            "",
            backing_opacity_pct,
            100.0,
            0.0..=100.0,
            1.0
        ))
        .child(plate_number!(
            "lg-bk-rad",
            "Corner Radius",
            "% of shorter side",
            backing_radius_pct,
            0.0,
            0.0..=50.0,
            1.0
        ))
}

fn selected(active: bool) -> BtnVariant {
    if active {
        BtnVariant::AccentSoft
    } else {
        BtnVariant::Outline
    }
}

fn apply_plate_color(s: &mut State) {
    let hex = s.plate_color_input.text.clone();
    s.set_plate_color(&hex);
}

fn history_button(
    p: &Palette,
    key: &str,
    icon: Icon,
    label: &str,
    enabled: bool,
    action: impl Fn(&mut State) + 'static,
) -> El {
    ui::button_sm_icon(
        p,
        key,
        icon,
        "",
        if enabled {
            BtnVariant::Outline
        } else {
            BtnVariant::Disabled
        },
    )
    .w(p.sz(27.0))
    .px(0.0)
    .help(label.to_string())
    .on_press(action)
}
