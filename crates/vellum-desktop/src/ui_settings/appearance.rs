use super::stepper;
use crate::settings::{AccentColor, RowDensity, ThemeMode};
use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::State;
use crate::ui::dropdown::{DropdownKind, select_trigger};
use rune::tok::motion;
use rune::{Cursor, El, col, el, row, text};

pub(super) fn tab_appearance(s: &State, p: &Palette, compact: bool) -> El {
    let pad = if compact { 10.0 } else { 14.0 };

    // Theme selector
    let mut theme_row = row().w_full().gap(6.0);
    for &mode in ThemeMode::ALL {
        let active = s.settings.theme == mode;
        theme_row = theme_row.child(
            ui::button_sm(
                p,
                format!("theme-btn-{}", mode.label()),
                mode.label(),
                if active {
                    BtnVariant::AccentSoft
                } else {
                    BtnVariant::Outline
                },
            )
            .grow(1.0)
            .on_press(move |s: &mut State| s.set_theme(mode)),
        );
    }

    // Accent swatches (2x3 in compact dock, 1x6 in full page)
    let accents = if compact {
        let mut g = col().w_full().gap(5.0);
        for chunk in AccentColor::ALL.chunks(3) {
            let mut r = row().w_full().gap(5.0);
            for &acc in chunk {
                r = r.child(accent_btn(s, p, acc));
            }
            g = g.child(r);
        }
        g
    } else {
        let mut r = row().w_full().gap(6.0);
        for &acc in AccentColor::ALL {
            r = r.child(accent_btn(s, p, acc));
        }
        r
    };

    // Corner radius presets (0px Sharp -> 10px Rounded)
    let radii: &[(f32, &str)] = &[
        (0.0, "0px"),
        (2.0, "2px"),
        (3.0, "3px"),
        (6.0, "6px"),
        (10.0, "10px"),
    ];
    let mut radius_row = row().w_full().gap(4.0);
    for &(rv, lbl) in radii {
        let active = (s.settings.corner_radius - rv).abs() < 0.25;
        radius_row = radius_row.child(
            ui::button_sm(
                p,
                format!("rad-{lbl}"),
                lbl,
                if active {
                    BtnVariant::Primary
                } else {
                    BtnVariant::Outline
                },
            )
            .grow(1.0)
            .on_press(move |s: &mut State| {
                s.settings.corner_radius = rv;
                s.settings_dirty = true;
            }),
        );
    }

    // Row density selector
    let mut density_row = row().gap(4.0);
    for &d in RowDensity::ALL {
        let active = s.settings.row_density == d;
        density_row = density_row.child(
            ui::button_sm(
                p,
                format!("dens-{}", d.label()),
                d.label(),
                if active {
                    BtnVariant::Primary
                } else {
                    BtnVariant::Outline
                },
            )
            .on_press(move |s: &mut State| {
                s.settings.row_density = d;
                s.settings_dirty = true;
            }),
        );
    }

    let locale_dd = select_trigger(
        p,
        "set-dd-locale",
        Some("APP UI LANGUAGE"),
        s.settings.ui_locale.label(),
        Some((s.settings.ui_locale.short_code(), BadgeVariant::Accent)),
        DropdownKind::UiLocale,
        s.open_dropdown == Some(DropdownKind::UiLocale),
    );
    let src_dd = select_trigger(
        p,
        "set-dd-src",
        Some("SOURCE AUDIO LANGUAGE"),
        s.settings.source_lang.label(),
        Some((s.settings.source_lang.short_code(), BadgeVariant::Secondary)),
        DropdownKind::SourceLanguage,
        s.open_dropdown == Some(DropdownKind::SourceLanguage),
    );
    let genre_dd = select_trigger(
        p,
        "set-dd-genre",
        Some("CONTENT GENRE & TONE"),
        s.settings.genre_tone.label(),
        None,
        DropdownKind::GenreTone,
        s.open_dropdown == Some(DropdownKind::GenreTone),
    );

    let global_body = if compact {
        col()
            .w_full()
            .gap(8.0)
            .child(locale_dd)
            .child(src_dd)
            .child(genre_dd)
    } else {
        row()
            .w_full()
            .gap(8.0)
            .child(locale_dd.grow(1.0))
            .child(src_dd.grow(1.0))
            .child(genre_dd.grow(1.0))
    };

    let global_card = ui::card_padded(p, "card-global-i18n", pad)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(8.0)
                .child(
                    text("Global Languages & Setup Wizard")
                        .font(p.font_h2())
                        .color(p.fg),
                )
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(
                            ui::button_sm(
                                p,
                                "set-start-tour",
                                "Interactive Tour",
                                BtnVariant::Outline,
                            )
                            .on_press(|s: &mut State| s.start_walkthrough_tour()),
                        )
                        .child(
                            ui::button_sm(
                                p,
                                "set-open-onb",
                                "Run Setup Wizard",
                                BtnVariant::AccentSoft,
                            )
                            .on_press(|s: &mut State| s.open_onboarding()),
                        ),
                ),
        )
        .child(global_body);

    let style_card = ui::card_padded(p, "card-theme", pad)
        .child(ui::card_header(p, "Theme & Radius", ""))
        .child(theme_row)
        .child(accents)
        .child(
            col()
                .w_full()
                .gap(5.0)
                .child(text("Corner Radius").font(p.font_small()).color(p.fg_muted))
                .child(radius_row),
        );

    let typo_card = ui::card_padded(p, "card-typography", pad)
        .child(ui::card_header(p, "Typography", ""))
        .child(ui::setting_row(
            p,
            "row-zoom-scale",
            "UI Scale",
            "Ctrl + Wheel",
            stepper(
                p,
                "set-zoom",
                &format!("{}%", s.zoom_percent()),
                |s| s.adjust_zoom(-1),
                |s| s.adjust_zoom(1),
            ),
        ))
        .child(ui::setting_row(
            p,
            "row-cue-fs",
            "Cue Font Size",
            "",
            stepper(
                p,
                "cue-fs",
                &format!("{:.1}px", s.settings.cue_font_size),
                |s| {
                    s.settings.cue_font_size = (s.settings.cue_font_size - 0.5).max(11.0);
                    s.settings_dirty = true;
                },
                |s| {
                    s.settings.cue_font_size = (s.settings.cue_font_size + 0.5).min(22.0);
                    s.settings_dirty = true;
                },
            ),
        ))
        .child(ui::setting_row(
            p,
            "row-density",
            "Row Density",
            "",
            density_row,
        ));

    let layout_card = ui::card_padded(p, "card-studio-layout", pad)
        .child(ui::card_header(p, "Studio Panels & Columns", ""))
        .child(ui::setting_row(
            p,
            "row-show-sb",
            "Left Sidebar",
            "",
            ui::switch_pill(p, "sw-show-sb", s.settings.show_sidebar).on_press(|s: &mut State| {
                s.settings.show_sidebar = !s.settings.show_sidebar;
                s.settings_dirty = true;
            }),
        ))
        .child(ui::setting_row(
            p,
            "row-sb-w",
            "Sidebar Width",
            "",
            stepper(
                p,
                "sb-w",
                &format!("{:.0}px", s.settings.sidebar_width),
                |s| {
                    s.settings.sidebar_width = (s.settings.sidebar_width - 12.0).max(160.0);
                    s.settings_dirty = true;
                },
                |s| {
                    s.settings.sidebar_width = (s.settings.sidebar_width + 12.0).min(260.0);
                    s.settings_dirty = true;
                },
            ),
        ))
        .child(ui::setting_row(
            p,
            "row-rp-w",
            "Studio Panel Width",
            "",
            stepper(
                p,
                "rp-w",
                &format!("{:.0}px", s.settings.right_panel_width),
                |s| {
                    s.settings.right_panel_width = (s.settings.right_panel_width - 20.0).max(290.0);
                    s.settings_dirty = true;
                },
                |s| {
                    s.settings.right_panel_width = (s.settings.right_panel_width + 20.0).min(540.0);
                    s.settings_dirty = true;
                },
            ),
        ))
        .child(ui::setting_row(
            p,
            "row-st-tb",
            "Search & Slice Bar",
            "",
            ui::switch_pill(p, "sw-st-tb", s.settings.show_studio_toolbar).on_press(
                |s: &mut State| {
                    s.settings.show_studio_toolbar = !s.settings.show_studio_toolbar;
                    s.settings_dirty = true;
                },
            ),
        ))
        .child(ui::setting_row(
            p,
            "row-st-bar",
            "Bottom Status Bar",
            "",
            ui::switch_pill(p, "sw-st-bar", s.settings.show_status_bar).on_press(
                |s: &mut State| {
                    s.settings.show_status_bar = !s.settings.show_status_bar;
                    s.settings_dirty = true;
                },
            ),
        ))
        .child(ui::setting_row(
            p,
            "row-line-numbers",
            "Cue # Column",
            "",
            ui::switch_pill(p, "sw-line-nums", s.settings.show_line_numbers).on_press(
                |s: &mut State| {
                    s.settings.show_line_numbers = !s.settings.show_line_numbers;
                    s.settings_dirty = true;
                },
            ),
        ))
        .child(ui::setting_row(
            p,
            "row-tc-col",
            "Timecode Column",
            "",
            ui::switch_pill(p, "sw-tc-col", s.settings.show_timecode_col).on_press(
                |s: &mut State| {
                    s.settings.show_timecode_col = !s.settings.show_timecode_col;
                    s.settings_dirty = true;
                },
            ),
        ))
        .child(ui::setting_row(
            p,
            "row-tr-inline",
            "Inline Translation",
            "",
            ui::switch_pill(p, "sw-tr-inline", s.settings.show_translation_inline).on_press(
                |s: &mut State| {
                    s.settings.show_translation_inline = !s.settings.show_translation_inline;
                    s.settings_dirty = true;
                },
            ),
        ))
        .child(ui::setting_row(
            p,
            "row-type-col",
            "Voice / ♪ Column",
            "",
            ui::switch_pill(p, "sw-type-col", s.settings.show_type_col).on_press(
                |s: &mut State| {
                    s.settings.show_type_col = !s.settings.show_type_col;
                    s.settings_dirty = true;
                },
            ),
        ))
        .child(ui::setting_row(
            p,
            "row-srt-prev",
            "SRT Preview Box",
            "",
            ui::switch_pill(p, "sw-srt-prev", s.settings.show_srt_preview).on_press(
                |s: &mut State| {
                    s.settings.show_srt_preview = !s.settings.show_srt_preview;
                    s.settings_dirty = true;
                },
            ),
        ))
        .child(ui::setting_row(
            p,
            "row-conf-badges",
            "Confidence Warnings",
            "",
            ui::switch_pill(p, "sw-conf-badges", s.settings.show_confidence_badges).on_press(
                |s: &mut State| {
                    s.settings.show_confidence_badges = !s.settings.show_confidence_badges;
                    s.settings_dirty = true;
                },
            ),
        ));

    col()
        .w_full()
        .gap(10.0)
        .child(global_card)
        .child(style_card)
        .child(typo_card)
        .child(layout_card)
}

fn accent_btn(s: &State, p: &Palette, acc: AccentColor) -> El {
    let active = s.settings.accent == acc;
    let swatch = Palette::accent_swatch(acc);
    row()
        .key(format!("accent-{}", acc.label()))
        .grow(1.0)
        .h(p.sz(29.0))
        .px(8.0)
        .gap(6.0)
        .center_y()
        .radius(p.r_sm)
        .cursor(Cursor::Pointer)
        .fill(if active { p.accent_soft } else { p.bg })
        .hover_fill(if active { p.accent_soft } else { p.hover })
        .border(1.0, if active { p.accent } else { p.border })
        .motion(motion::SNAPPY)
        .on_press(move |s: &mut State| s.set_accent(acc))
        .child(el().w(9.0).h(9.0).radius(p.r_sm.min(2.0)).fill(swatch))
        .child(text(acc.label()).font(p.font_small()).color(if active {
            p.fg
        } else {
            p.fg_secondary
        }))
}
