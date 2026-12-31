use crate::shadcn::{self as ui, BtnVariant, Palette};
use crate::state::{FontFilter, State};
use rune::{Cursor, El, ScrollSpec, col, el, row, text, text_input};
use vellum_core::subtitle::AssStyleConfig;

/// Rows drawn at once. Each row renders its name in its own family, so very long lists are
/// narrowed with search or the script filter instead of drawn in full.
const MAX_ROWS: usize = 120;

/// Typography picker: recommended font, searchable list of every installed family previewed in
/// its own typeface, and an importer for font files.
pub(super) fn font_picker(
    s: &State,
    p: &Palette,
    style: &AssStyleConfig,
    rec_font: &'static str,
    rec_label: String,
) -> El {
    let picker = &s.font_picker;
    let mut root = col().key("as-font-picker").w_full().gap(6.0).child(
        ui::button_sm(
            p,
            "as-font-rec",
            rec_label,
            if style.font_name.eq_ignore_ascii_case(rec_font) {
                BtnVariant::Primary
            } else {
                BtnVariant::Outline
            },
        )
        .w_full()
        .h(p.sz(28.0))
        .help("Use the recommended broadcast font for the active target language")
        .on_press(move |s: &mut State| s.set_ass_font(rec_font)),
    );

    root = root.child(
        row()
            .w_full()
            .gap(4.0)
            .child(
                ui::button_sm(
                    p,
                    "as-font-browse",
                    format!(
                        "{} Browse all fonts ({})",
                        if picker.open { "▾" } else { "▸" },
                        s.system_fonts.len()
                    ),
                    if picker.open {
                        BtnVariant::AccentSoft
                    } else {
                        BtnVariant::Outline
                    },
                )
                .grow(1.0)
                .on_press(|s: &mut State| s.font_picker.open = !s.font_picker.open),
            )
            .child(
                ui::button_sm(
                    p,
                    "as-font-add",
                    if picker.add_rx.is_some() {
                        "Adding…"
                    } else {
                        "Add font file…"
                    },
                    BtnVariant::Outline,
                )
                .help("Copy a .ttf, .otf or .ttc into your user fonts folder and use it")
                .on_press(|s: &mut State| s.add_font_files()),
            ),
    );

    if !picker.open {
        return root;
    }

    let fonts = s.picker_fonts();
    let total = fonts.len();

    let mut filters = row().w_full().gap(4.0);
    for filter in FontFilter::ALL {
        filters = filters.child(
            ui::button_sm(
                p,
                format!("as-font-flt-{}", filter.label()),
                filter.label(),
                if picker.filter == filter {
                    BtnVariant::Primary
                } else {
                    BtnVariant::Outline
                },
            )
            .grow(1.0)
            .on_press(move |s: &mut State| s.font_picker.filter = filter),
        );
    }

    let mut list = col()
        .key("as-font-list")
        .w_full()
        .h(p.sz(280.0))
        .padding(4.0)
        .gap(2.0)
        .radius(p.r_sm)
        .fill(p.input_bg)
        .border(1.0, p.border)
        .scroll(ScrollSpec {
            stick_bottom: false,
        });

    if fonts.is_empty() {
        list = list.child(
            el().w_full().py(16.0).center().child(
                text("No matching fonts")
                    .font(p.font_small())
                    .color(p.fg_muted),
            ),
        );
    }
    for name in fonts.into_iter().take(MAX_ROWS) {
        let active = style.font_name.eq_ignore_ascii_case(name);
        let chosen = name.clone();
        let family = rune::tok::Family::intern(&format!("{name}, Noto Naskh Arabic, Inter"));
        list = list.child(
            row()
                .key(format!("as-fnt-{name}"))
                .w_full()
                .min_h(p.sz(30.0))
                .px(10.0)
                .py(3.0)
                .center_y()
                .radius(p.r_sm)
                .cursor(Cursor::Pointer)
                .fill(if active { p.accent_soft } else { p.input_bg })
                .hover_fill(p.hover)
                .border(1.0, if active { p.accent } else { p.input_bg })
                .on_press(move |s: &mut State| s.set_ass_font(&chosen))
                .child(
                    text(name.as_str())
                        .font(rune::tok::TextStyle::new(p.fs(16.0), 400.0).family(family))
                        .color(p.fg),
                ),
        );
    }

    let footer = if total > MAX_ROWS {
        format!("Showing {MAX_ROWS} of {total} · search to narrow the list")
    } else {
        format!("{total} font{}", if total == 1 { "" } else { "s" })
    };

    root.child(
        text_input(&picker.search, p.font_mono_sm())
            .key("as-font-search")
            .placeholder("Search installed fonts…", p.fg_muted)
            .color(p.fg)
            .w_full()
            .h(p.sz(30.0))
            .px(8.0)
            .py(5.0)
            .radius(p.r_sm)
            .fill(p.input_bg)
            .border(1.0, p.border)
            .focus_border(p.ring)
            .on_edit(|s: &mut State| &mut s.font_picker.search),
    )
    .child(filters)
    .child(list)
    .child(text(footer).font(p.font_micro()).color(p.fg_muted))
}
