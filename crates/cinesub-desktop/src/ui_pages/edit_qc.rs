use crate::shadcn::Palette;
use crate::state::State;
use crate::ui_tools::{page_edit_cards, page_qc_cards};
use rune::{El, ScrollSpec, col, row};

// ─── Page E: Dedicated Edit, Batch Replace, QC & Backup Studio ───────────────

pub fn page_edit_qc(s: &State, p: &Palette) -> El {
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

    row()
        .key("page-edit-qc")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(18.0)
        .gap(16.0)
        .child(left_col)
        .child(right_col)
}

