use super::icons::{Icon, icon_el};
use crate::i18n::UiLocale;
use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::State;
use rune::tok::motion;
use rune::{Cursor, El, Key, ScrollSpec, Tx, col, el, row, spacer, text, text_input};
use vellum_core::edit::{ExportPlatformPreset, RenderQualityPreset, VideoEncoderMode};
use vellum_core::glossary::SeriesPreset;
use vellum_core::languages::{GenreTone, SourceLanguage, TargetLanguage};
use vellum_core::subtitle::{BurnTrackMode, SocialCaptionStyle};
use vellum_core::translate::ProviderPreset;

/// All searchable dropdown select popovers available across Vellum.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DropdownKind {
    SourceLanguage,
    TargetLanguage,
    GenreTone,
    Provider,
    MultiLangTargets,
    SeriesPreset,
    UiLocale,
    VideoEncoder,
    RenderQuality,
    ExportPlatform,
    BurnTrackMode,
    SocialCaptionStyle,
    CueAiProvider,
    RetentionDays,
    WhisperModel,
    YouTubeCookies,
}

struct DropdownItem {
    key: String,
    title: String,
    desc: String,
    badge: Option<String>,
    active: bool,
    group_header: Option<&'static str>,
    action: Box<dyn Fn(&mut State) + 'static>,
}

/// Returns the initial keyboard-focus index when opening a dropdown (highlights current active value).
pub fn initial_dropdown_focus_idx(s: &State, kind: DropdownKind) -> usize {
    let items = build_dropdown_items(s, kind, "");
    items.iter().position(|it| it.active).unwrap_or(0)
}

fn reveal_dropdown_idx(items: &[DropdownItem], idx: usize, tx: &mut Tx) {
    if idx == 0 {
        tx.scroll_to_y("dd-scroll-list", 0.0);
    } else if let Some(item) = items.get(idx) {
        tx.scroll_into_view_in("dd-scroll-list", &item.key);
    }
}

/// Handles Up / Down / PageUp / PageDown / Home / End / Tab / Enter / Escape keyboard navigation
/// inside an open searchable dropdown, automatically scrolling the highlighted row into view.
pub fn dropdown_handle_nav_key(s: &mut State, ev: &rune::KeyEvent, tx: &mut Tx) -> bool {
    let Some(kind) = s.open_dropdown else {
        return false;
    };
    let query = s.dropdown_search.text.trim().to_lowercase();
    let items = build_dropdown_items(s, kind, &query);
    match &ev.key {
        Key::Escape => {
            s.close_dropdown();
            tx.blur();
            true
        }
        Key::Down => {
            if !items.is_empty() {
                s.dropdown_hover_idx = (s.dropdown_hover_idx + 1) % items.len();
                reveal_dropdown_idx(&items, s.dropdown_hover_idx, tx);
            }
            true
        }
        Key::Up => {
            if !items.is_empty() {
                s.dropdown_hover_idx = if s.dropdown_hover_idx == 0 {
                    items.len() - 1
                } else {
                    (s.dropdown_hover_idx - 1).min(items.len() - 1)
                };
                reveal_dropdown_idx(&items, s.dropdown_hover_idx, tx);
            }
            true
        }
        Key::Home if s.dropdown_search.text.is_empty() => {
            if !items.is_empty() {
                s.dropdown_hover_idx = 0;
                reveal_dropdown_idx(&items, 0, tx);
            }
            true
        }
        Key::End if s.dropdown_search.text.is_empty() => {
            if !items.is_empty() {
                s.dropdown_hover_idx = items.len() - 1;
                reveal_dropdown_idx(&items, s.dropdown_hover_idx, tx);
            }
            true
        }
        Key::Tab => {
            if !items.is_empty() {
                s.dropdown_hover_idx = if ev.mods.shift {
                    if s.dropdown_hover_idx == 0 {
                        items.len() - 1
                    } else {
                        (s.dropdown_hover_idx - 1).min(items.len() - 1)
                    }
                } else {
                    (s.dropdown_hover_idx + 1) % items.len()
                };
                reveal_dropdown_idx(&items, s.dropdown_hover_idx, tx);
            }
            true
        }
        Key::PageDown => {
            if !items.is_empty() {
                s.dropdown_hover_idx = (s.dropdown_hover_idx + 5).min(items.len() - 1);
                reveal_dropdown_idx(&items, s.dropdown_hover_idx, tx);
            }
            true
        }
        Key::PageUp => {
            if !items.is_empty() {
                s.dropdown_hover_idx = s.dropdown_hover_idx.saturating_sub(5);
                reveal_dropdown_idx(&items, s.dropdown_hover_idx, tx);
            }
            true
        }
        Key::Enter => {
            if !items.is_empty() {
                let idx = s.dropdown_hover_idx.min(items.len() - 1);
                (items[idx].action)(s);
                if s.open_dropdown.is_none() {
                    tx.blur();
                }
            }
            true
        }
        _ => false,
    }
}

/// Authentic Google Material Design 3 Exposed Dropdown Select trigger:
/// `[Current Value  [Badge]  ⌄]` — clicking opens a compact floating menu
/// anchored directly underneath this trigger with instant type-to-search & keyboard nav.
pub fn select_trigger(
    p: &Palette,
    key: impl Into<String>,
    label: Option<&str>,
    value: impl Into<String>,
    badge: Option<(&str, BadgeVariant)>,
    kind: DropdownKind,
    is_open: bool,
) -> El {
    let key_str = key.into();
    let anchor_key = key_str.clone();
    let mut trigger_row = row()
        .key(key_str)
        .w_full()
        .h(p.sz(34.0))
        .px(12.0)
        .gap(8.0)
        .center_y()
        .radius(10.0)
        .cursor(Cursor::Pointer)
        .fill(if is_open { p.selected } else { p.input_bg })
        .hover_fill(p.hover)
        .border(
            if is_open { 1.5 } else { 1.0 },
            if is_open { p.accent } else { p.border },
        )
        .motion(motion::SNAPPY)
        .on_press(move |s: &mut State, tx: &mut Tx| {
            s.toggle_dropdown(kind, anchor_key.clone());
            if s.open_dropdown.is_some() {
                let k = anchor_key.clone();
                let active_key = build_dropdown_items(s, kind, "")
                    .get(s.dropdown_hover_idx)
                    .map(|it| it.key.clone());
                tx.read_layout(k, |s: &mut State, rect, _tx| {
                    if let Some(r) = rect {
                        if r[2] > 40.0 {
                            s.open_dropdown_rect = Some(r);
                        }
                    }
                });
                tx.focus_when_shown("dd-search-input", false);
                if s.dropdown_hover_idx > 0 {
                    if let Some(ak) = active_key {
                        tx.scroll_into_view_in("dd-scroll-list", ak);
                    }
                }
            }
        })
        .child(
            el().grow(1.0)
                .min_w(0.0)
                .clip_x()
                .child(text(value.into()).font(p.font_label()).color(p.fg)),
        );

    if let Some((b_txt, b_var)) = badge {
        trigger_row = trigger_row.child(ui::badge(p, b_txt, b_var));
    }

    trigger_row = trigger_row.child(icon_el(
        if is_open {
            Icon::ChevronUp
        } else {
            Icon::ChevronDown
        },
        p.sz(14.0),
        if is_open { p.accent } else { p.fg_muted },
    ));

    if let Some(lbl) = label {
        col()
            .w_full()
            .min_w(0.0)
            .gap(4.0)
            .child(ui::section_label(p, lbl))
            .child(trigger_row)
    } else {
        trigger_row
    }
}

/// Anchored Google Material Design 3 floating searchable dropdown menu:
/// returns `(transparent_outside_scrim, anchored_floating_menu)` sized to the exact
/// width of the clicked trigger and using the recommended M3 menu height (up to 288px,
/// shrinking cleanly into available downward space and flipping up only near the bottom edge).
pub(super) fn dropdown_overlay(s: &State, p: &Palette, win_size: (f32, f32)) -> Option<(El, El)> {
    let kind = s.open_dropdown?;
    let anchor_key = s.open_dropdown_anchor.clone()?;
    let query = s.dropdown_search.text.trim().to_lowercase();
    let items = build_dropdown_items(s, kind, &query);
    let focused_idx = if items.is_empty() {
        0
    } else {
        s.dropdown_hover_idx.min(items.len() - 1)
    };

    // Match the exact laid-out width of the clicked trigger button (native Google / HTML select)
    let menu_width = s
        .open_dropdown_rect
        .map(|r| r[2].clamp(220.0, 760.0))
        .unwrap_or_else(|| match kind {
            DropdownKind::TargetLanguage
            | DropdownKind::MultiLangTargets
            | DropdownKind::Provider
            | DropdownKind::CueAiProvider
            | DropdownKind::SeriesPreset => p.sz(340.0),
            _ => p.sz(296.0),
        });

    // Recommended Material Design 3 menu list height (~288px = 6–8 comfortable rows):
    // Prefer opening downward whenever >= 200px exists below the trigger, shrinking smoothly
    // to fit if space is 200..330px; flip upward only when the trigger sits near the bottom edge.
    let chrome_h = p.sz(38.0)
        + if kind == DropdownKind::MultiLangTargets {
            p.sz(44.0)
        } else {
            0.0
        };
    let ideal_list_h = p.sz(288.0);
    let (open_side, list_max_h) = if let Some([_x, y, _w, h]) = s.open_dropdown_rect {
        let win_h = win_size.1.max(480.0);
        let space_below = (win_h - (y + h) - 12.0).max(0.0);
        let space_above = (y - 12.0).max(0.0);
        if space_below >= 200.0 || space_below >= space_above {
            let max_l = (space_below - chrome_h).clamp(150.0, ideal_list_h);
            (rune::Side::Bottom, max_l)
        } else {
            let max_l = (space_above - chrome_h).clamp(150.0, ideal_list_h);
            (rune::Side::Top, max_l)
        }
    } else {
        (rune::Side::Bottom, ideal_list_h)
    };

    let mut list = col()
        .key("dd-scroll-list")
        .w_full()
        .max_h(list_max_h)
        .min_h(0.0)
        .shrink()
        .px(6.0)
        .py(6.0)
        .gap(2.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        });

    if items.is_empty() && !query.is_empty() {
        list = list.child(
            el().w_full().py(14.0).center().child(
                text("No matching results")
                    .font(p.font_small())
                    .color(p.fg_muted),
            ),
        );
    } else {
        for (idx, item) in items.into_iter().enumerate() {
            if let Some(grp) = item.group_header {
                list = list.child(
                    el().pt(6.0).pb(2.0).px(10.0).child(
                        text(grp)
                            .font(rune::tok::TextStyle::new(p.fs(10.4), 600.0))
                            .color(p.fg_muted),
                    ),
                );
            }
            let kb_focused = idx == focused_idx;
            list = list.child(dd_option_row(
                p,
                item.key,
                &item.title,
                &item.desc,
                item.badge.as_deref(),
                item.active,
                kb_focused,
                item.action,
            ));
        }
    }

    let has_q = !s.dropdown_search.text.is_empty();
    let mut search_bar = row()
        .w_full()
        .h(p.sz(36.0))
        .px(12.0)
        .gap(8.0)
        .center_y()
        .child(icon_el(Icon::Search, p.sz(15.0), p.fg_muted))
        .child(
            text_input(&s.dropdown_search, p.font_small())
                .key("dd-search-input")
                .autofocus()
                .label("Filter options")
                .placeholder("Type to search…", p.fg_muted)
                .color(p.fg)
                .grow(1.0)
                .min_w(0.0)
                .py(4.0)
                .on_submit(|s: &mut State, tx: &mut Tx| {
                    let ev = rune::KeyEvent::from(Key::Enter);
                    dropdown_handle_nav_key(s, &ev, tx);
                })
                .on_edit(|s: &mut State| &mut s.dropdown_search)
                .on_input_change(|s: &mut State, tx: &mut Tx| {
                    s.dropdown_hover_idx = 0;
                    tx.scroll_to_y("dd-scroll-list", 0.0);
                }),
        );

    if has_q {
        search_bar = search_bar.child(
            el().key("dd-search-clr")
                .w(p.sz(22.0))
                .h(p.sz(22.0))
                .radius(11.0)
                .center()
                .cursor(Cursor::Pointer)
                .hover_fill(p.hover)
                .on_press(|s: &mut State, tx: &mut Tx| {
                    s.dropdown_search.replace_text(String::new());
                    s.dropdown_hover_idx = 0;
                    tx.scroll_to_y("dd-scroll-list", 0.0);
                    tx.focus("dd-search-input", false);
                })
                .child(icon_el(Icon::Close, p.sz(12.0), p.fg_muted)),
        );
    } else {
        search_bar = search_bar.child(
            text("↑↓ ↵")
                .font(rune::tok::TextStyle::new(p.fs(9.6), 500.0).mono())
                .color(p.fg_muted),
        );
    }

    let mut menu = col()
        .key("dropdown-popover-card")
        .anchored_fit(&anchor_key, open_side, rune::Align::Start, 4.0)
        .anchored_flip(s.open_dropdown_rect.is_none())
        .anchored_round()
        .w(menu_width)
        .min_h(0.0)
        .radius(12.0)
        .fill(p.popover)
        .border(1.0, p.border)
        .shadow(
            8.0,
            24.0,
            ui::rgba(0, 0, 0, if p.is_light { 0.18 } else { 0.52 }),
        )
        .on_key_preview(|s: &mut State, ev: &rune::KeyEvent, tx: &mut Tx| {
            dropdown_handle_nav_key(s, ev, tx)
        })
        .on_press(|_s: &mut State| {})
        .child(search_bar)
        .child(ui::separator(p))
        .child(list);

    if kind == DropdownKind::MultiLangTargets {
        menu = menu.child(ui::separator(p)).child(
            row()
                .w_full()
                .px(8.0)
                .py(7.0)
                .gap(5.0)
                .center_y()
                .child(
                    ui::button_sm(p, "dd-ml-top5", "Top 5", BtnVariant::Outline)
                        .h(p.sz(26.0))
                        .px(9.0)
                        .on_press(|s: &mut State| {
                            s.multilang_targets = vec![
                                TargetLanguage::English,
                                TargetLanguage::Spanish,
                                TargetLanguage::French,
                                TargetLanguage::Arabic,
                                TargetLanguage::Urdu,
                            ];
                        }),
                )
                .child(
                    ui::button_sm(p, "dd-ml-clr", "Clear", BtnVariant::Ghost)
                        .h(p.sz(26.0))
                        .px(8.0)
                        .on_press(|s: &mut State| s.multilang_targets.clear()),
                )
                .child(spacer())
                .child(
                    ui::button_sm(
                        p,
                        "dd-ml-done",
                        format!("Done ({})", s.multilang_targets.len()),
                        BtnVariant::Primary,
                    )
                    .h(p.sz(26.0))
                    .px(11.0)
                    .on_press(|s: &mut State| s.close_dropdown()),
                ),
        );
    }

    let scrim = el()
        .key("dropdown-backdrop")
        .w_full()
        .h_full()
        .anchored_backdrop(&anchor_key)
        .fill(rune::Color::TRANSPARENT)
        .hover_passes_below()
        .press_on_down()
        .on_press(|s: &mut State| s.close_dropdown());

    Some((scrim, menu))
}

fn build_dropdown_items(s: &State, kind: DropdownKind, query: &str) -> Vec<DropdownItem> {
    let mut out = Vec::new();
    match kind {
        DropdownKind::SourceLanguage => {
            for &src in SourceLanguage::ALL {
                if !matches_q(query, &[src.label(), src.short_code()]) {
                    continue;
                }
                out.push(DropdownItem {
                    key: format!("dd-src-{}", src.short_code()),
                    title: src.label().to_string(),
                    desc: if src == SourceLanguage::Auto {
                        "Auto-detect any language".to_string()
                    } else {
                        String::new()
                    },
                    badge: Some(src.short_code().to_string()),
                    active: s.settings.source_lang == src,
                    group_header: None,
                    action: Box::new(move |s: &mut State| {
                        s.select_source_language(src);
                        s.close_dropdown();
                    }),
                });
            }
        }
        DropdownKind::TargetLanguage => {
            for &lang in TargetLanguage::ALL {
                if !matches_q(
                    query,
                    &[lang.display_name(), lang.short_label(), lang.code()],
                ) {
                    continue;
                }
                let sub = format!(
                    "{:.0} CPS · {}{}",
                    lang.netflix_max_cps(),
                    lang.default_font(),
                    if lang.is_rtl() {
                        " · RTL"
                    } else if lang.is_cjk() {
                        " · CJK"
                    } else {
                        ""
                    }
                );
                out.push(DropdownItem {
                    key: format!("dd-tgt-{}", lang.code()),
                    title: lang.display_name().to_string(),
                    desc: sub,
                    badge: Some(lang.short_code().to_string()),
                    active: s.settings.target_lang == lang,
                    group_header: None,
                    action: Box::new(move |s: &mut State| {
                        s.settings.target_lang = lang;
                        s.settings.ass_style.font_name = lang.default_font().to_string();
                        s.settings_dirty = true;
                        s.close_dropdown();
                    }),
                });
            }
        }
        DropdownKind::GenreTone => {
            for &g in GenreTone::ALL {
                let desc = match g {
                    GenreTone::HollywoodCinema => "Natural theatrical / Netflix cadence",
                    GenreTone::TvDramaThriller => "Sharp modern series & thriller rhythm",
                    GenreTone::OttomanHistorical => "Royal titles, courtly & classical register",
                    GenreTone::AnimeKDrama => "Preserves -san / -sama / -nim honorifics",
                    GenreTone::DocumentaryYouTube => "Clear factual & narration style",
                    GenreTone::ComedyModern => "Idiomatic punchy jokes & casual flow",
                    GenreTone::FormalReligious => "Classical wording & reverent tone",
                };
                if !matches_q(query, &[g.label(), desc]) {
                    continue;
                }
                out.push(DropdownItem {
                    key: format!("dd-gen-{}", g.short_label()),
                    title: g.label().to_string(),
                    desc: desc.to_string(),
                    badge: None,
                    active: s.settings.genre_tone == g,
                    group_header: None,
                    action: Box::new(move |s: &mut State| {
                        s.select_genre_tone(g);
                        s.close_dropdown();
                    }),
                });
            }
        }
        DropdownKind::Provider => {
            for &prov in ProviderPreset::ALL {
                let tag = if prov.protocol_kind().is_some() {
                    "No Key"
                } else if !prov.requires_api_key() {
                    "Local"
                } else {
                    "API"
                };
                if !matches_q(query, &[prov.label(), prov.default_model(), tag]) {
                    continue;
                }
                out.push(DropdownItem {
                    key: format!("dd-prov-{}", prov.label()),
                    title: prov.label().to_string(),
                    desc: prov.default_model().to_string(),
                    badge: Some(tag.to_string()),
                    active: s.settings.provider == prov,
                    group_header: None,
                    action: Box::new(move |s: &mut State| {
                        s.set_provider(prov);
                        s.close_dropdown();
                    }),
                });
            }
        }
        DropdownKind::MultiLangTargets => {
            for &lang in TargetLanguage::ALL {
                if !matches_q(
                    query,
                    &[lang.display_name(), lang.short_label(), lang.code()],
                ) {
                    continue;
                }
                let sub = format!(
                    "ISO {} · {} · {:.0} CPS",
                    lang.iso639_2(),
                    lang.default_font(),
                    lang.netflix_max_cps()
                );
                out.push(DropdownItem {
                    key: format!("dd-ml-{}", lang.code()),
                    title: lang.display_name().to_string(),
                    desc: sub,
                    badge: Some(lang.short_code().to_string()),
                    active: s.multilang_targets.contains(&lang),
                    group_header: None,
                    action: Box::new(move |s: &mut State| s.toggle_multilang_target(lang)),
                });
            }
        }
        DropdownKind::SeriesPreset => {
            for (grp, items) in [
                ("Global Cinema & Media", SeriesPreset::GLOBAL),
                ("Turkish Historical", SeriesPreset::TURKISH_HISTORICAL),
            ] {
                let mut first_in_grp = true;
                for &pr in items {
                    if !matches_q(query, &[pr.display_name(), pr.cli_slug(), grp]) {
                        continue;
                    }
                    let hdr = if first_in_grp {
                        first_in_grp = false;
                        Some(grp)
                    } else {
                        None
                    };
                    out.push(DropdownItem {
                        key: format!("dd-ser-{}", pr.cli_slug()),
                        title: pr.display_name().to_string(),
                        desc: pr.default_genre().label().to_string(),
                        badge: Some(pr.default_source_lang().short_code().to_string()),
                        active: s.active_custom_bible.is_none() && s.series == pr,
                        group_header: hdr,
                        action: Box::new(move |s: &mut State| {
                            s.select_custom_bible(None);
                            s.series = pr;
                            s.settings.default_series = pr;
                            s.settings.genre_tone = pr.default_genre();
                            s.settings.source_lang = pr.default_source_lang();
                            s.reload_series_memory();
                            s.settings_dirty = true;
                            s.close_dropdown();
                        }),
                    });
                }
            }
        }
        DropdownKind::UiLocale => {
            for &loc in UiLocale::ALL {
                if !matches_q(query, &[loc.label(), loc.short_code()]) {
                    continue;
                }
                out.push(DropdownItem {
                    key: format!("dd-loc-{}", loc.short_code()),
                    title: loc.label().to_string(),
                    desc: String::new(),
                    badge: Some(loc.short_code().to_string()),
                    active: s.settings.ui_locale == loc,
                    group_header: None,
                    action: Box::new(move |s: &mut State| {
                        s.select_ui_locale(loc);
                        s.close_dropdown();
                    }),
                });
            }
        }
        DropdownKind::VideoEncoder => {
            for &enc in VideoEncoderMode::ALL {
                let detected = enc == VideoEncoderMode::AutoGpu
                    || enc == VideoEncoderMode::CpuX264
                    || s.hw_encoders_detected.contains(&enc);
                let desc = if enc == VideoEncoderMode::AutoGpu {
                    "Fastest detected GPU encoder"
                } else if enc == VideoEncoderMode::CpuX264 {
                    "Universal software H.264"
                } else if detected {
                    "Detected on this workstation"
                } else {
                    "Auto-falls back to CPU if unavailable"
                };
                if !matches_q(query, &[enc.label(), desc]) {
                    continue;
                }
                out.push(DropdownItem {
                    key: format!("dd-enc-{}", enc.label()),
                    title: enc.label().to_string(),
                    desc: desc.to_string(),
                    badge: Some(if detected { "Ready" } else { "Fallback" }.to_string()),
                    active: s.settings.video_encoder == enc,
                    group_header: None,
                    action: Box::new(move |s: &mut State| {
                        s.settings.video_encoder = enc;
                        s.settings_dirty = true;
                        s.close_dropdown();
                    }),
                });
            }
        }
        DropdownKind::RenderQuality => {
            for &q in RenderQualityPreset::ALL {
                let tag = format!("CRF {}", q.crf());
                if !matches_q(query, &[q.label(), tag.as_str()]) {
                    continue;
                }
                out.push(DropdownItem {
                    key: format!("dd-qual-{}", q.label()),
                    title: q.label().to_string(),
                    desc: String::new(),
                    badge: Some(tag),
                    active: s.settings.render_quality == q,
                    group_header: None,
                    action: Box::new(move |s: &mut State| {
                        s.settings.render_quality = q;
                        s.settings_dirty = true;
                        s.close_dropdown();
                    }),
                });
            }
        }
        DropdownKind::ExportPlatform => {
            for &pl in ExportPlatformPreset::ALL {
                let desc = match pl {
                    ExportPlatformPreset::Standard16x9 => "Keep native resolution & aspect",
                    ExportPlatformPreset::YouTube1080p => "1920×1080 landscape",
                    ExportPlatformPreset::Vertical9x16 => "1080×1920 TikTok / Reels / Shorts",
                    _ => "1280×720 lightweight web export",
                };
                if !matches_q(query, &[pl.label(), desc]) {
                    continue;
                }
                out.push(DropdownItem {
                    key: format!("dd-plat-{}", pl.label()),
                    title: pl.label().to_string(),
                    desc: desc.to_string(),
                    badge: None,
                    active: s.settings.export_platform == pl,
                    group_header: None,
                    action: Box::new(move |s: &mut State| {
                        s.settings.export_platform = pl;
                        s.settings_dirty = true;
                        s.close_dropdown();
                    }),
                });
            }
        }
        DropdownKind::BurnTrackMode => {
            for &mode in BurnTrackMode::ALL {
                let desc = match mode {
                    BurnTrackMode::OriginalOnly => "Source-language subtitles only",
                    BurnTrackMode::TranslatedOnly => "Translated subtitles with .ASS style",
                    BurnTrackMode::Bilingual => "Original + translated stacked",
                    BurnTrackMode::ExternalFile => "Burn any external .srt / .ass / .vtt",
                };
                if !matches_q(query, &[mode.label(), desc]) {
                    continue;
                }
                out.push(DropdownItem {
                    key: format!("dd-trk-{}", mode.short_label()),
                    title: mode.label().to_string(),
                    desc: desc.to_string(),
                    badge: None,
                    active: s.settings.burn_track_mode == mode,
                    group_header: None,
                    action: Box::new(move |s: &mut State| {
                        s.settings.burn_track_mode = mode;
                        s.settings_dirty = true;
                        s.close_dropdown();
                    }),
                });
            }
        }
        DropdownKind::SocialCaptionStyle => {
            for &ks in SocialCaptionStyle::ALL {
                let desc = match ks {
                    SocialCaptionStyle::HormoziPop => "Bold yellow active-word pop",
                    SocialCaptionStyle::NeonGlow => "Cyan/magenta viral TikTok glow",
                    SocialCaptionStyle::CinemaClean => "Minimal crisp white highlight",
                    SocialCaptionStyle::UrduNastaleeqVertical => "Jameel Noori Nastaleeq gold 9:16",
                };
                if !matches_q(query, &[ks.label(), desc]) {
                    continue;
                }
                out.push(DropdownItem {
                    key: format!("dd-soc-{}", ks.label()),
                    title: ks.label().to_string(),
                    desc: desc.to_string(),
                    badge: None,
                    active: s.settings.social_caption_style == ks,
                    group_header: None,
                    action: Box::new(move |s: &mut State| {
                        s.set_social_caption_style(ks);
                        s.close_dropdown();
                    }),
                });
            }
        }
        DropdownKind::CueAiProvider => {
            let options: &[(Option<ProviderPreset>, &str, &str)] = &[
                (
                    None,
                    "Studio Default Provider",
                    "Use configured default provider",
                ),
                (
                    Some(ProviderPreset::AntigravityAcp),
                    "Antigravity (ACP)",
                    "Official ACP · No Key",
                ),
                (
                    Some(ProviderPreset::OpenCodeAcp),
                    "OpenCode (ACP)",
                    "Official ACP · No Key",
                ),
                (
                    Some(ProviderPreset::CodexCli),
                    "Codex (App-Server)",
                    "Official CLI · No Key",
                ),
                (
                    Some(ProviderPreset::OllamaLocal),
                    "Ollama (Local)",
                    "Offline local models",
                ),
                (
                    Some(ProviderPreset::Gemini),
                    "Gemini API",
                    "Google Gemini API",
                ),
                (
                    Some(ProviderPreset::OpenAI),
                    "OpenAI API",
                    "GPT-4.1 / GPT-4o API",
                ),
                (
                    Some(ProviderPreset::Groq),
                    "Groq API",
                    "Ultra-fast LPU inference",
                ),
                (
                    Some(ProviderPreset::OpenRouter),
                    "OpenRouter",
                    "Multi-provider router",
                ),
            ];
            for &(opt_p, lbl, desc) in options {
                if !matches_q(query, &[lbl, desc]) {
                    continue;
                }
                out.push(DropdownItem {
                    key: format!("dd-caip-{lbl}"),
                    title: lbl.to_string(),
                    desc: desc.to_string(),
                    badge: None,
                    active: s.cue_ai_provider_override == opt_p,
                    group_header: None,
                    action: Box::new(move |s: &mut State| {
                        s.cue_ai_provider_override = opt_p;
                        if let Some(pr) = opt_p {
                            if pr != s.settings.provider {
                                s.cue_ai_model_override
                                    .replace_text(pr.default_model().to_string());
                            } else {
                                s.cue_ai_model_override.replace_text(String::new());
                            }
                        } else {
                            s.cue_ai_model_override.replace_text(String::new());
                        }
                        s.close_dropdown();
                    }),
                });
            }
        }
        DropdownKind::RetentionDays => {
            for &rd in vellum_core::storage::RetentionDays::ALL {
                if !matches_q(query, &[rd.label(), rd.short_label(), rd.description()]) {
                    continue;
                }
                out.push(DropdownItem {
                    key: format!("dd-ret-{}", rd.short_label()),
                    title: rd.label().to_string(),
                    desc: rd.description().to_string(),
                    badge: Some(rd.short_label().to_string()),
                    active: s.settings.retention_days == rd,
                    group_header: None,
                    action: Box::new(move |s: &mut State| {
                        s.settings.retention_days = rd;
                        s.settings_dirty = true;
                        s.close_dropdown();
                        s.toast = Some(format!(
                            "Auto-cleanup retention → {} (click Save Changes to persist)",
                            rd.label()
                        ));
                    }),
                });
            }
        }
        DropdownKind::YouTubeCookies => {
            for browser in
                std::iter::once(None).chain(s.url_installed_browsers.iter().copied().map(Some))
            {
                let title = browser.map_or("Off", |browser| browser.label());
                let desc = match browser {
                    None if s.url_installed_browsers.is_empty() => "No supported browsers detected",
                    None => "Use a signed-out session",
                    Some(_) => "Use this browser’s YouTube session",
                };
                if matches_q(query, &[title, desc]) {
                    let id = browser.map_or("off", |browser| browser.id());
                    out.push(DropdownItem {
                        key: format!("dd-youtube-cookies-{id}"),
                        title: title.into(),
                        desc: desc.into(),
                        badge: None,
                        active: s.url_cookie_browser == browser,
                        group_header: None,
                        action: Box::new(move |s| {
                            s.url_cookie_browser = browser;
                            s.url_import_error = None;
                            s.close_dropdown();
                        }),
                    });
                }
            }
        }
        DropdownKind::WhisperModel => {
            use vellum_core::downloads::DownloadableId;
            let active_id = DownloadableId::active_whisper_id(&s.settings.whisper_model_path);
            for &id in DownloadableId::WHISPER_MODELS {
                let h = s.deps.whisper_health(id);
                let title = id.whisper_short_label();
                let desc = id.description();
                let badge = if h.installed {
                    format!("Ready · {}", h.size_display())
                } else {
                    format!("Download · {}", id.approx_size_label())
                };
                if !matches_q(query, &[title, id.title(), desc, &badge]) {
                    continue;
                }
                let installed = h.installed;
                let rel_path = id
                    .whisper_rel_path()
                    .unwrap_or("models/ggml-large-v3-turbo-q5_0.bin");
                out.push(DropdownItem {
                    key: format!("dd-wh-{id:?}"),
                    title: title.to_string(),
                    desc: desc.to_string(),
                    badge: Some(badge),
                    active: active_id == Some(id),
                    group_header: None,
                    action: Box::new(move |s: &mut State| {
                        s.close_dropdown();
                        if installed {
                            s.settings.whisper_model_path = rel_path.to_string();
                            s.whisper_model_input.replace_text(rel_path.to_string());
                            s.settings_dirty = true;
                            s.refresh_sys_info();
                            s.toast = Some(format!(
                                "Active Whisper model → {} (click Save Changes to persist)",
                                id.whisper_short_label()
                            ));
                        } else {
                            s.open_page(crate::state::NavPage::Downloads);
                            if !s.is_running() && !s.download_running {
                                s.start_download_item(id);
                            } else {
                                s.toast = Some(format!(
                                    "Opened Downloads to install {}",
                                    id.whisper_short_label()
                                ));
                            }
                        }
                    }),
                });
            }
        }
    }
    out
}

fn matches_q(q: &str, fields: &[&str]) -> bool {
    q.is_empty() || fields.iter().any(|f| f.to_lowercase().contains(q))
}

#[allow(clippy::too_many_arguments)]
fn dd_option_row(
    p: &Palette,
    key: String,
    title: &str,
    desc: &str,
    badge: Option<&str>,
    active: bool,
    kb_focused: bool,
    on_press: Box<dyn Fn(&mut State) + 'static>,
) -> El {
    let active_fg = if p.is_light {
        ui::rgb(4, 30, 73)
    } else {
        ui::rgb(194, 231, 255)
    };
    let active_fill = if p.is_light {
        ui::rgb(211, 227, 253)
    } else {
        p.accent_soft
    };
    let mut text_col = col().grow(1.0).min_w(0.0).clip_x().gap(1.0).child(
        text(title)
            .font(rune::tok::TextStyle::new(
                p.fs(12.6),
                if active || kb_focused { 600.0 } else { 400.0 },
            ))
            .color(if active { active_fg } else { p.fg }),
    );
    if !desc.is_empty() {
        text_col = text_col.child(
            text(desc)
                .font(rune::tok::TextStyle::new(p.fs(10.0), 400.0))
                .color(if active {
                    if p.is_light {
                        ui::rgba(4, 30, 73, 0.72)
                    } else {
                        ui::rgba(194, 231, 255, 0.76)
                    }
                } else {
                    p.fg_muted
                }),
        );
    }

    let mut r = row()
        .key(key)
        .w_full()
        .px(10.0)
        .py(if desc.is_empty() { 7.5 } else { 6.5 })
        .gap(9.0)
        .center_y()
        .radius(8.0)
        .cursor(Cursor::Pointer)
        .fill(if active {
            active_fill
        } else if kb_focused {
            p.hover
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_fill(if active { active_fill } else { p.hover })
        .motion(motion::SNAPPY)
        .on_press(move |s: &mut State| on_press(s))
        .child(el().w(p.sz(16.0)).h(p.sz(16.0)).center().child(if active {
            icon_el(Icon::Check, p.sz(15.0), active_fg)
        } else {
            el().w(1.0).h(1.0)
        }))
        .child(text_col);

    if kb_focused && !active {
        r = r.border(1.0, p.accent_border);
    }

    if let Some(b) = badge {
        r = r.child(
            text(b)
                .font(rune::tok::TextStyle::new(p.fs(10.2), 600.0).mono())
                .color(if active { active_fg } else { p.fg_muted }),
        );
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::NavPage;
    use rune::{Env, KeyEvent, Runtime};

    #[test]
    fn youtube_cookie_picker_offers_only_installed_browsers() {
        use vellum_core::ytdl::CookieBrowser;

        let mut state = State::new();
        state.url_installed_browsers = vec![CookieBrowser::Firefox, CookieBrowser::Chrome];
        let options = build_dropdown_items(&state, DropdownKind::YouTubeCookies, "");
        assert_eq!(
            options
                .iter()
                .map(|item| item.title.as_str())
                .collect::<Vec<_>>(),
            ["Off", "Firefox", "Google Chrome"],
        );
        assert!(options[0].active);
        (options[2].action)(&mut state);
        assert_eq!(state.url_cookie_browser, Some(CookieBrowser::Chrome));
        (options[0].action)(&mut state);
        assert_eq!(state.url_cookie_browser, None);
    }

    #[test]
    fn youtube_cookie_picker_opens_and_closes_in_compact_launcher() {
        use crate::state::{LAUNCHER_SIZE, LauncherPage};

        let mut init = State::new_launcher();
        init.show_launcher_page(LauncherPage::ImportLink);
        let mut rt = Runtime::new(
            init,
            crate::ui::shell::view,
            LAUNCHER_SIZE,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        rt.click("dash-url-cookie-browser");
        rt.frame(0.016);
        assert_eq!(rt.state.open_dropdown, Some(DropdownKind::YouTubeCookies));
        assert_eq!(rt.state.url_cookie_browser, None);
        rt.key(KeyEvent::from(Key::Escape));
        rt.frame(0.016);
        assert_eq!(rt.state.open_dropdown, None);
        assert_eq!(rt.state.launcher_page(), Some(LauncherPage::ImportLink));
    }

    #[test]
    fn dropdown_keyboard_up_down_search_and_enter_work_in_runtime() {
        let mut init = State::new();
        init.onboarding_open = false;
        init.walkthrough_active = false;
        init.page = NavPage::ExportBurn;
        init.settings.video_encoder = VideoEncoderMode::AutoGpu;
        init.settings_dirty = false;

        let mut rt = Runtime::new(
            init,
            crate::ui::shell::view,
            (1440.0, 900.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        // Open the Video Encoder dropdown
        rt.click("eb-dd-enc");
        rt.frame(0.016);
        assert_eq!(rt.state.open_dropdown, Some(DropdownKind::VideoEncoder));
        assert_eq!(rt.state.dropdown_hover_idx, 0);

        // Press Down 4 times — must advance 0 -> 1 -> 2 -> 3 -> 4 (never stuck at 1!)
        for expected in 1..=4 {
            rt.key(KeyEvent::from(Key::Down));
            rt.frame(0.016);
            assert_eq!(
                rt.state.dropdown_hover_idx, expected,
                "Down press #{expected} must advance highlight index"
            );
        }

        // Press Up twice — must step 4 -> 3 -> 2
        rt.key(KeyEvent::from(Key::Up));
        rt.frame(0.016);
        assert_eq!(rt.state.dropdown_hover_idx, 3);
        rt.key(KeyEvent::from(Key::Up));
        rt.frame(0.016);
        assert_eq!(rt.state.dropdown_hover_idx, 2);

        // Type "vaapi" into search — must filter list and reset highlight to 0
        for ch in "vaapi".chars() {
            rt.key(KeyEvent::from(Key::Text(ch.to_string())));
            rt.frame(0.016);
        }
        assert_eq!(rt.state.dropdown_search.text, "vaapi");
        assert_eq!(rt.state.dropdown_hover_idx, 0);

        // Step Down once to select second VAAPI entry (VAAPI HEVC), then press Enter
        rt.key(KeyEvent::from(Key::Down));
        rt.frame(0.016);
        assert_eq!(rt.state.dropdown_hover_idx, 1);

        rt.key(KeyEvent::from(Key::Enter));
        rt.frame(0.016);
        assert_eq!(
            rt.state.open_dropdown, None,
            "Enter must select and close dropdown"
        );
        assert_eq!(
            rt.state.settings.video_encoder,
            VideoEncoderMode::GpuVaapiHevc
        );
        assert!(
            rt.state.settings_dirty,
            "Dropdown selection must mark settings_dirty (explicit Save only)"
        );
    }
}
