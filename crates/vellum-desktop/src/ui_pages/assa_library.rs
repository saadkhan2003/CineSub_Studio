use super::assa_pro::ass_code_inspector_card;
use crate::shadcn::{self as ui, BtnVariant, Palette};
use crate::state::State;
use rune::{El, col, row, spacer, text, text_input};
use vellum_core::subtitle::AssStyleConfig;

pub(super) fn style_library(s: &State, p: &Palette, style: &AssStyleConfig) -> El {
    col()
        .w_full()
        .gap(10.0)
        .child(presets(s, p))
        .child(ass_code_inspector_card(s, p, style))
}

fn presets(s: &State, p: &Palette) -> El {
    // Custom saved user presets
    let mut custom_list = col().w_full();
    if s.settings.saved_ass_presets.is_empty() {
        custom_list = custom_list.child(
            text("Save a style to reuse it across episodes.")
                .font(p.font_small())
                .color(p.fg_muted)
                .w_full()
                .wrap(),
        );
    } else {
        for (idx, preset) in s.settings.saved_ass_presets.iter().enumerate() {
            custom_list = custom_list
                .child(
                    row()
                        .key(format!("as-mypre-{idx}"))
                        .w_full()
                        .px(4.0)
                        .py(6.0)
                        .gap(8.0)
                        .center_y()
                        .hover_fill(p.hover)
                        .radius(p.r_sm)
                        .child(
                            text(preset.name.clone())
                                .font(p.font_label())
                                .color(p.fg)
                                .grow(1.0),
                        )
                        .child(
                            text(format!(
                                "{} · {}px",
                                preset.style.font_name, preset.style.font_size
                            ))
                            .font(p.font_mono_sm())
                            .color(p.fg_muted),
                        )
                        .child(
                            ui::button_sm(
                                p,
                                format!("as-my-load-{idx}"),
                                "Apply",
                                BtnVariant::AccentSoft,
                            )
                            .on_press(move |s: &mut State| s.apply_custom_ass_preset(idx)),
                        )
                        .child(
                            ui::button_sm(p, format!("as-my-del-{idx}"), "×", BtnVariant::Ghost)
                                .on_press(move |s: &mut State| s.delete_custom_ass_preset(idx)),
                        ),
                )
                .child(ui::separator(p));
        }
    }

    let builtins = vellum_core::subtitle::AssStyleConfig::builtin_commercial_presets();
    let mut b_grid = col().w_full().gap(5.0);
    for (ci, chunk) in builtins.chunks(4).enumerate() {
        let mut b_row = row().w_full().gap(5.0);
        for (bi, (bname, bdesc, bstyle)) in chunk.iter().enumerate() {
            let bname_s = (*bname).to_string();
            let style_c = bstyle.clone();
            b_row = b_row.child(
                ui::button_sm(
                    p,
                    format!("as-builtin-{ci}-{bi}"),
                    *bname,
                    BtnVariant::Outline,
                )
                .grow(1.0)
                .help(*bdesc)
                .on_press(move |s: &mut State| {
                    s.apply_builtin_ass_preset(&bname_s, style_c.clone());
                }),
            );
        }
        b_grid = b_grid.child(b_row);
    }
    ui::card_padded(p, "assa-presets-card", 14.0)
        .w_full()
        .gap(10.0)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(6.0)
                .child(text("Style Library").font(p.font_h2()).color(p.fg))
                .child(spacer())
                .child(
                    ui::button_sm(p, "as-imp-tpl", "Import Template", BtnVariant::Outline)
                        .on_press(|s: &mut State| s.pick_import_ass_template()),
                )
                .child(
                    ui::button_sm(p, "as-exp-tpl", "Export Template", BtnVariant::Outline)
                        .on_press(|s: &mut State| s.pick_export_ass_template()),
                ),
        )
        .child(b_grid)
        .child(ui::separator(p))
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(
                    text_input(&s.ass_preset_name_input, p.font_small())
                        .key("as-save-name")
                        .label("Style name")
                        .placeholder("Save current look as My Style...", p.fg_muted)
                        .color(p.fg)
                        .grow(1.0)
                        .h(p.sz(30.0))
                        .px(8.0)
                        .py(5.0)
                        .radius(p.r_sm)
                        .fill(p.input_bg)
                        .border(1.0, p.border)
                        .focus_border(p.ring)
                        .on_edit(|s: &mut State| &mut s.ass_preset_name_input),
                )
                .child(
                    ui::button_sm(p, "as-save-pre", "Save My Style", BtnVariant::Primary)
                        .on_press(|s: &mut State| s.save_custom_ass_preset()),
                ),
        )
        .child(custom_list)
}
