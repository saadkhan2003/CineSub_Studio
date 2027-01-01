use super::{assa_canvas::designer_canvas, assa_inspector, assa_library::style_library};
use crate::shadcn::{self as ui, BtnVariant, Palette};
use crate::state::{AssaDesignTab, NavPage, State};
use crate::ui_tools::style_logo_tab;
use rune::{El, ScrollSpec, col, row, spacer};

pub fn page_assa_designer(s: &State, p: &Palette) -> El {
    let style = s.live_ass_style();
    let mut tabs = row().gap(4.0).center_y();
    for tab in AssaDesignTab::ALL {
        tabs = tabs.child(
            ui::button_sm(
                p,
                format!("assa-tab-{}", tab.label()),
                tab.label(),
                if s.assa_tab == tab {
                    BtnVariant::Primary
                } else {
                    BtnVariant::Ghost
                },
            )
            .on_press(move |s: &mut State| s.open_assa_tab(tab)),
        );
    }

    let toolbar = row()
        .key("assa-toolbar")
        .w_full()
        .gap(8.0)
        .center_y()
        .child(tabs)
        .child(spacer())
        .child(
            ui::button_sm(p, "as-exp-ass", "Export Styled .ASS", BtnVariant::Outline)
                .on_press(|s: &mut State| s.export_styled_ass(false)),
        )
        .child(
            ui::button_sm(p, "as-go-burn", "Export Video", BtnVariant::Outline)
                .on_press(|s: &mut State| s.open_page(NavPage::ExportBurn)),
        );

    let inspector = match s.assa_tab {
        AssaDesignTab::SubtitleStyle => assa_inspector::typography(s, p, &style),
        AssaDesignTab::Layout => assa_inspector::layout(s, p, &style),
        AssaDesignTab::Effects => assa_inspector::effects(s, p, &style),
        AssaDesignTab::Styles => style_library(s, p, &style),
        AssaDesignTab::LogoWatermark => ui::card_padded(p, "assa-logo-card", 14.0)
            .w_full()
            .gap(10.0)
            .child(style_logo_tab(s, p))
            .child(ui::separator(p))
            .child(
                ui::button_sm(p, "lg-pg-reset", "Reset Logo", BtnVariant::Outline)
                    .on_press(|s: &mut State| s.reset_overlay_layout()),
            ),
    };

    col()
        .key("page-assa-designer")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(16.0)
        .gap(10.0)
        .child(toolbar)
        .child(ui::separator(p))
        .child(
            row()
                .key("assa-workspace")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(12.0)
                .child(designer_canvas(s, p, &style))
                .child(
                    col()
                        .key(format!("assa-scroll-{}", s.assa_tab.label()))
                        .grow(1.0)
                        .min_w(0.0)
                        .min_h(0.0)
                        .h_full()
                        .scroll(ScrollSpec {
                            stick_bottom: false,
                        })
                        .child(inspector),
                ),
        )
}
