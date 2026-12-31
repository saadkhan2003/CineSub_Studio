mod appearance;
mod engine;
mod paths;
mod translation;
mod whisper_music;

use crate::shadcn::{self as ui, BtnVariant, Palette};
use crate::state::{SettingsTab, State};
use crate::ui::icons::{Icon, icon_el};
use appearance::tab_appearance;
use engine::{tab_audio_vad, tab_engine};
use paths::tab_paths;
use rune::tok::motion;
use rune::{Cursor, El, ScrollSpec, col, el, row, text, text_input};
use translation::tab_translation;
use whisper_music::tab_whisper_music;

/// Full-page Settings view (accessed from sidebar).
pub fn page_settings(s: &State, p: &Palette) -> El {
    let tabs = settings_tab_bar(s, p, false);

    let settings_unsaved = s.has_unsaved_settings();
    let unsaved = settings_unsaved || s.has_unsaved_project();
    let actions = row()
        .gap(6.0)
        .center_y()
        .child(
            ui::button_sm(
                p,
                "btn-hdr-exp-prof",
                "Export .vellumprofile",
                BtnVariant::Outline,
            )
            .help("Export full portable Studio profile (Settings, Styles, Logo Presets, Bibles)")
            .on_press(|s: &mut State| s.pick_export_profile()),
        )
        .child(
            ui::button_sm(p, "btn-hdr-imp-prof", "Import Profile", BtnVariant::Outline)
                .help("Import a .vellumprofile backup on a new PC")
                .on_press(|s: &mut State| s.pick_import_profile()),
        )
        .child(
            ui::button_sm(
                p,
                "btn-reset-settings",
                "Reset Defaults",
                BtnVariant::Outline,
            )
            .on_press(|s: &mut State| s.reset_settings()),
        )
        .child(if settings_unsaved {
            ui::button_sm(
                p,
                "btn-discard-settings",
                crate::i18n::t(s.settings.ui_locale, "btn.discard"),
                BtnVariant::Ghost,
            )
            .help("Discard unsaved settings and reload saved config")
            .on_press(|s: &mut State| s.discard_unsaved_settings())
        } else {
            el().w(0.0)
        })
        .child(
            ui::button(
                p,
                "btn-save-settings",
                if unsaved {
                    format!(
                        "{} •",
                        crate::i18n::t(s.settings.ui_locale, "btn.save_changes")
                    )
                } else {
                    crate::i18n::t(s.settings.ui_locale, "btn.save_changes").to_string()
                },
                if unsaved {
                    BtnVariant::Primary
                } else {
                    BtnVariant::Outline
                },
            )
            .on_press(|s: &mut State| s.save_settings()),
        );

    let sq = s.settings_search.text.trim().to_lowercase();
    let search_hits: Vec<(&'static str, SettingsTab)> = if sq.is_empty() {
        Vec::new()
    } else {
        const INDEX: &[(&str, &str, SettingsTab)] = &[
            (
                "Theme, Accent, Corner Radius & UI Scale",
                "theme dark light oled accent color radius scale font density sidebar",
                SettingsTab::Appearance,
            ),
            (
                "Vulkan GPU Acceleration & Threads",
                "gpu vulkan cpu threads yield device dtw performance",
                SettingsTab::Engine,
            ),
            (
                "Vocal Separation & Silero VAD Thresholds",
                "vocal separate kim vad silence speech audio stems dialogue filter",
                SettingsTab::AudioVad,
            ),
            (
                "Whisper Beam Size, Music Detection & Word Wrap",
                "whisper beam music harmonic wrap words cue series default",
                SettingsTab::WhisperMusic,
            ),
            (
                "AI Translation Provider, Model, API Key & Bilingual",
                "translate ai provider acp codex opencode antigravity gemini openai ollama model api key urdu english bilingual",
                SettingsTab::Translation,
            ),
            (
                "Model Paths, Storage Cleanup, Shortcuts & Portable Profile",
                "paths models format storage cleanup retention cache temp draft delete shortcuts rebind keybinding profile backup vellumprofile update version",
                SettingsTab::Paths,
            ),
        ];
        INDEX
            .iter()
            .filter(|(title, keys, _)| title.to_lowercase().contains(&sq) || keys.contains(&sq))
            .map(|(title, _, tab)| (*title, *tab))
            .collect()
    };

    let search_bar = row()
        .key("settings-search-row")
        .w_full()
        .h(p.sz(38.0))
        .px(14.0)
        .gap(10.0)
        .center_y()
        .radius(19.0)
        .fill(p.card)
        .border(1.0, p.border)
        .child(icon_el(Icon::Search, p.sz(16.0), p.fg_muted))
        .child(
            text_input(&s.settings_search, p.font_body())
                .key("settings-search-in")
                .label("Search settings")
                .placeholder(
                    "Search settings (e.g. vulkan, language, vad, storage, shortcuts, whisper)...",
                    p.fg_muted,
                )
                .color(p.fg)
                .grow(1.0)
                .min_w(0.0)
                .py(5.0)
                .on_edit(|s: &mut State| &mut s.settings_search),
        )
        .child(if !sq.is_empty() {
            el().key("settings-search-clr")
                .w(p.sz(24.0))
                .h(p.sz(24.0))
                .radius(12.0)
                .center()
                .cursor(Cursor::Pointer)
                .hover_fill(p.hover)
                .on_press(|s: &mut State| s.settings_search.replace_text(String::new()))
                .child(icon_el(Icon::Close, p.sz(13.0), p.fg_muted))
        } else {
            el()
        });

    let mut search_results = row().w_full().wrap().gap(5.0);
    for (hi, (title, tab)) in search_hits.iter().enumerate() {
        let t_go = *tab;
        search_results = search_results.child(
            ui::button_sm(
                p,
                format!("set-hit-{hi}"),
                format!("{} → {}", tab.label(), title),
                if s.settings_tab == t_go {
                    BtnVariant::Primary
                } else {
                    BtnVariant::AccentSoft
                },
            )
            .on_press(move |s: &mut State| s.settings_tab = t_go),
        );
    }

    let inner = col()
        .key("settings-container")
        .w_full()
        .max_w(940.0)
        .h_full()
        .gap(12.0)
        .child(ui::page_header(
            p,
            crate::i18n::t(s.settings.ui_locale, "hdr.settings"),
            "Customize appearance, Vulkan GPU engine, Silero VAD, Whisper, AI translation, storage retention, and portable profiles.",
            Some(actions),
        ))
        .child(search_bar)
        .child(if !search_hits.is_empty() { search_results } else { el() })
        .child(row().key("settings-top").w_full().child(tabs))
        .child(
            col()
                .key("settings-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(14.0)
                .scroll(ScrollSpec { stick_bottom: false })
                .child(render_settings_body(s, p, false))
                .child(el().h(20.0)),
        );

    row()
        .key("page-settings")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(20.0)
        .justify_center()
        .child(inner)
}

/// Embedded `Pipeline` tab inside Studio's right dock — flat Figma/Linear inspector
/// with every episode engine, GPU/CPU, audio/VAD, Whisper, ♪ music, and translation control.
#[allow(dead_code)]
fn settings_tab_bar(s: &State, p: &Palette, compact: bool) -> El {
    let r_inner = p.r_sm.min(2.0);
    if compact {
        // 2 rows of 3 crisp tabs so all 6 fit cleanly inside the Studio dock without clipping
        let mut grid = col()
            .key("st-set-tabs")
            .w_full()
            .padding(2.0)
            .gap(2.0)
            .radius(p.r_sm)
            .fill(p.muted)
            .border(1.0, p.border);
        for chunk in SettingsTab::ALL.chunks(3) {
            let mut r = row().w_full().gap(2.0);
            for &tab in chunk {
                let active = s.settings_tab == tab;
                r = r.child(
                    el().key(format!("st-stab-{}", tab.label()))
                        .grow(1.0)
                        .h(p.sz(25.0))
                        .px(6.0)
                        .radius(r_inner)
                        .center()
                        .cursor(Cursor::Pointer)
                        .fill(if active {
                            p.card
                        } else {
                            rune::Color::TRANSPARENT
                        })
                        .hover_fill(if active { p.card } else { p.hover })
                        .border(
                            1.0,
                            if active {
                                p.border
                            } else {
                                rune::Color::TRANSPARENT
                            },
                        )
                        .motion(motion::SNAPPY)
                        .on_press(move |s: &mut State| s.settings_tab = tab)
                        .child(text(tab.label()).font(p.font_micro()).color(if active {
                            p.fg
                        } else {
                            p.fg_secondary
                        })),
                );
            }
            grid = grid.child(r);
        }
        grid
    } else {
        // Authentic Google Material Design 3 Primary Tabs with 3px bottom indicator pill
        let mut tabs = row().key("settings-tabs").w_full().gap(4.0);

        for &tab in SettingsTab::ALL {
            let active = s.settings_tab == tab;
            tabs = tabs.child(
                col()
                    .key(format!("stab-{}", tab.label()))
                    .grow(1.0)
                    .h(p.sz(38.0))
                    .radius(10.0)
                    .cursor(Cursor::Pointer)
                    .hover_fill(p.hover)
                    .motion(motion::SNAPPY)
                    .on_press(move |s: &mut State| s.settings_tab = tab)
                    .child(
                        el().grow(1.0).w_full().center().child(
                            text(tab.label())
                                .font(rune::tok::TextStyle::new(
                                    p.fs(12.5),
                                    if active { 600.0 } else { 500.0 },
                                ))
                                .color(if active { p.accent } else { p.fg_secondary }),
                        ),
                    )
                    .child(el().w_full().h(3.0).px(22.0).child(
                        el().w_full().h(3.0).radius(1.5).fill(if active {
                            p.accent
                        } else {
                            rune::Color::TRANSPARENT
                        }),
                    )),
            );
        }
        col().w_full().child(tabs).child(ui::separator(p))
    }
}

fn render_settings_body(s: &State, p: &Palette, compact: bool) -> El {
    match s.settings_tab {
        SettingsTab::Appearance => tab_appearance(s, p, compact),
        SettingsTab::Engine => tab_engine(s, p, compact),
        SettingsTab::AudioVad => tab_audio_vad(s, p, compact),
        SettingsTab::WhisperMusic => tab_whisper_music(s, p, compact),
        SettingsTab::Translation => tab_translation(s, p, compact),
        SettingsTab::Paths => tab_paths(s, p, compact),
    }
}

pub fn stepper<F1, F2>(p: &Palette, key: &str, value: &str, on_dec: F1, on_inc: F2) -> El
where
    F1: Fn(&mut State) + 'static,
    F2: Fn(&mut State) + 'static,
{
    let r_in = p.r_sm.min(2.0);
    row()
        .key(format!("stepper-{key}"))
        .h(p.sz(28.0))
        .padding(2.0)
        .gap(3.0)
        .center_y()
        .radius(p.r_sm)
        .fill(p.muted)
        .border(1.0, p.border)
        .child(
            el().key(format!("{key}-dec"))
                .w(p.sz(22.0))
                .h(p.sz(22.0))
                .radius(r_in)
                .center()
                .cursor(Cursor::Pointer)
                .fill(p.card)
                .hover_fill(p.hover)
                .on_press(on_dec)
                .child(text("−").font(p.font_label()).color(p.fg)),
        )
        .child(
            el().px(6.0)
                .center()
                .child(text(value).font(p.font_mono_sm()).color(p.fg)),
        )
        .child(
            el().key(format!("{key}-inc"))
                .w(p.sz(22.0))
                .h(p.sz(22.0))
                .radius(r_in)
                .center()
                .cursor(Cursor::Pointer)
                .fill(p.card)
                .hover_fill(p.hover)
                .on_press(on_inc)
                .child(text("+").font(p.font_label()).color(p.fg)),
        )
}
