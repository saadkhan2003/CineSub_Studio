use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::State;
use crate::ui_tools::{page_edit_cards, page_qc_cards};
use rune::{El, ScrollSpec, col, row, spacer, text};

// ─── Page E: Dedicated Edit, Batch Replace, QC & Backup Studio ───────────────

pub fn page_edit_qc(s: &State, p: &Palette) -> El {
    let unsaved = s.has_unsaved_changes();
    let header = row()
        .w_full()
        .center_y()
        .gap(8.0)
        .child(text("Edit, Cleanup & Broadcast QC").font(p.font_h2()).color(p.fg))
        .child(if unsaved {
            ui::badge(p, "Unsaved changes", BadgeVariant::Warning)
        } else {
            ui::badge(p, "Saved", BadgeVariant::Success)
        })
        .child(spacer())
        .child(
            ui::button_sm(
                p,
                "eqc-save-btn",
                if unsaved { "Save Changes •" } else { "Save Changes" },
                if unsaved { BtnVariant::Primary } else { BtnVariant::Outline },
            )
            .help("Save edited subtitles & project permanently (Ctrl+S)")
            .on_press(|s: &mut State| {
                if !s.segments.is_empty() {
                    s.export_current(s.settings.output_format);
                } else {
                    s.save_all_changes("Edit & QC");
                }
            }),
        );

    let left_col = col()
        .key("eqc-edit-scroll")
        .grow(1.1)
        .min_w(0.0)
        .h_full()
        .scroll(ScrollSpec { stick_bottom: false })
        .child(page_edit_cards(s, p));

    let right_col = col()
        .key("eqc-qc-scroll")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .scroll(ScrollSpec { stick_bottom: false })
        .child(page_qc_cards(s, p));

    col()
        .key("page-edit-qc")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(18.0)
        .gap(12.0)
        .child(header)
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(16.0)
                .child(left_col)
                .child(right_col),
        )
}

