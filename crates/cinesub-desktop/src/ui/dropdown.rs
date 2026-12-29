use super::icons::{Icon, icon_el};
use crate::i18n::UiLocale;
use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::State;
use cinesub_core::edit::{ExportPlatformPreset, RenderQualityPreset, VideoEncoderMode};
use cinesub_core::glossary::SeriesPreset;
use cinesub_core::languages::{GenreTone, SourceLanguage, TargetLanguage};
use cinesub_core::subtitle::{BurnTrackMode, SocialCaptionStyle};
use cinesub_core::translate::ProviderPreset;
use rune::tok::motion;
use rune::{Cursor, El, ScrollSpec, Tx, col, el, row, spacer, text, text_input};

/// All searchable dropdown select popovers available across CineSub Studio.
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
}

/// Authentic Google Material Design 3 Exposed Dropdown Select trigger:
/// `[Current Value  [Badge]  ⌄]` — clicking opens a compact floating menu
/// anchored directly underneath this trigger (no dark full-screen modal).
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
        .border(if is_open { 1.5 } else { 1.0 }, if is_open { p.accent } else { p.border })
        .motion(motion::SNAPPY)
        .on_press(move |s: &mut State, tx: &mut Tx| {
            s.toggle_dropdown(kind, anchor_key.clone());
            if s.open_dropdown.is_some() {
                tx.focus_when_shown("dd-search-input", false);
            }
        })
        .child(
            el().grow(1.0).min_w(0.0).clip_x().child(
                text(value.into())
                    .font(p.font_label())
                    .color(p.fg),
            ),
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
/// returns `(transparent_outside_scrim, anchored_floating_menu)` so the page stays
/// crisp and undimmed while the menu drops cleanly directly underneath its trigger.
pub(super) fn dropdown_overlay(s: &State, p: &Palette) -> Option<(El, El)> {
    let kind = s.open_dropdown?;
    let anchor_key = s.open_dropdown_anchor.clone()?;
    let query = s.dropdown_search.text.trim().to_lowercase();
    let searchable = true;

    let menu_width = match kind {
        DropdownKind::TargetLanguage
        | DropdownKind::MultiLangTargets
        | DropdownKind::Provider
        | DropdownKind::CueAiProvider
        | DropdownKind::SeriesPreset => p.sz(340.0),
        _ => p.sz(296.0),
    };

    let mut list = col()
        .key("dd-scroll-list")
        .w_full()
        .max_h(192.0)
        .min_h(0.0)
        .shrink()
        .px(6.0)
        .py(6.0)
        .gap(2.0)
        .scroll(ScrollSpec { stick_bottom: false });
    let mut item_count = 0usize;

    match kind {
        DropdownKind::SourceLanguage => {
            for &src in SourceLanguage::ALL {
                if !matches_q(&query, &[src.label(), src.short_code()]) {
                    continue;
                }
                let active = s.settings.source_lang == src;
                item_count += 1;
                list = list.child(dd_option_row(
                    p,
                    format!("dd-src-{}", src.short_code()),
                    src.label(),
                    if src == SourceLanguage::Auto {
                        "Auto-detect any language"
                    } else {
                        ""
                    },
                    Some(src.short_code()),
                    active,
                    move |s: &mut State| {
                        s.select_source_language(src);
                        s.close_dropdown();
                    },
                ));
            }
        }
        DropdownKind::TargetLanguage => {
            for &lang in TargetLanguage::ALL {
                if !matches_q(&query, &[lang.display_name(), lang.short_label(), lang.code()]) {
                    continue;
                }
                let active = s.settings.target_lang == lang;
                item_count += 1;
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
                list = list.child(dd_option_row(
                    p,
                    format!("dd-tgt-{}", lang.code()),
                    lang.display_name(),
                    &sub,
                    Some(lang.short_code()),
                    active,
                    move |s: &mut State| {
                        s.settings.target_lang = lang;
                        s.settings.ass_style.font_name = lang.default_font().to_string();
                        s.settings_dirty = true;
                        let _ = s.settings.save();
                        s.close_dropdown();
                    },
                ));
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
                if !matches_q(&query, &[g.label(), desc]) {
                    continue;
                }
                let active = s.settings.genre_tone == g;
                item_count += 1;
                list = list.child(dd_option_row(
                    p,
                    format!("dd-gen-{}", g.short_label()),
                    g.label(),
                    desc,
                    None,
                    active,
                    move |s: &mut State| {
                        s.select_genre_tone(g);
                        s.close_dropdown();
                    },
                ));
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
                if !matches_q(&query, &[prov.label(), prov.default_model(), tag]) {
                    continue;
                }
                item_count += 1;
                let active = s.settings.provider == prov;
                list = list.child(dd_option_row(
                    p,
                    format!("dd-prov-{}", prov.label()),
                    prov.label(),
                    prov.default_model(),
                    Some(tag),
                    active,
                    move |s: &mut State| {
                        s.set_provider(prov);
                        s.close_dropdown();
                    },
                ));
            }
        }
        DropdownKind::MultiLangTargets => {
            for &lang in TargetLanguage::ALL {
                if !matches_q(&query, &[lang.display_name(), lang.short_label(), lang.code()]) {
                    continue;
                }
                item_count += 1;
                let selected = s.multilang_targets.contains(&lang);
                let sub = format!(
                    "ISO {} · {} · {:.0} CPS",
                    lang.iso639_2(),
                    lang.default_font(),
                    lang.netflix_max_cps()
                );
                list = list.child(dd_option_row(
                    p,
                    format!("dd-ml-{}", lang.code()),
                    lang.display_name(),
                    &sub,
                    Some(lang.short_code()),
                    selected,
                    move |s: &mut State| s.toggle_multilang_target(lang),
                ));
            }
        }
        DropdownKind::SeriesPreset => {
            for (grp, items) in [
                ("Global Cinema & Media", SeriesPreset::GLOBAL),
                ("Turkish Historical", SeriesPreset::TURKISH_HISTORICAL),
            ] {
                let matched: Vec<SeriesPreset> = items
                    .iter()
                    .copied()
                    .filter(|pr| matches_q(&query, &[pr.display_name(), pr.cli_slug(), grp]))
                    .collect();
                if matched.is_empty() {
                    continue;
                }
                list = list.child(
                    el().pt(6.0)
                        .pb(2.0)
                        .px(10.0)
                        .child(
                            text(grp)
                                .font(rune::tok::TextStyle::new(p.fs(10.4), 600.0))
                                .color(p.fg_muted),
                        ),
                );
                for pr in matched {
                    item_count += 1;
                    let active = s.active_custom_bible.is_none() && s.series == pr;
                    list = list.child(dd_option_row(
                        p,
                        format!("dd-ser-{}", pr.cli_slug()),
                        pr.display_name(),
                        pr.default_genre().label(),
                        Some(pr.default_source_lang().short_code()),
                        active,
                        move |s: &mut State| {
                            s.select_custom_bible(None);
                            s.series = pr;
                            s.settings.default_series = pr;
                            s.settings.genre_tone = pr.default_genre();
                            s.settings.source_lang = pr.default_source_lang();
                            s.reload_series_memory();
                            s.settings_dirty = true;
                            let _ = s.settings.save();
                            s.close_dropdown();
                        },
                    ));
                }
            }
        }
        DropdownKind::UiLocale => {
            for &loc in UiLocale::ALL {
                if !matches_q(&query, &[loc.label(), loc.short_code()]) {
                    continue;
                }
                item_count += 1;
                let active = s.settings.ui_locale == loc;
                list = list.child(dd_option_row(
                    p,
                    format!("dd-loc-{}", loc.short_code()),
                    loc.label(),
                    "",
                    Some(loc.short_code()),
                    active,
                    move |s: &mut State| {
                        s.select_ui_locale(loc);
                        s.close_dropdown();
                    },
                ));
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
                if !matches_q(&query, &[enc.label(), desc]) {
                    continue;
                }
                item_count += 1;
                let active = s.settings.video_encoder == enc;
                list = list.child(dd_option_row(
                    p,
                    format!("dd-enc-{}", enc.label()),
                    enc.label(),
                    desc,
                    Some(if detected { "Ready" } else { "Fallback" }),
                    active,
                    move |s: &mut State| {
                        s.settings.video_encoder = enc;
                        s.settings_dirty = true;
                        let _ = s.settings.save();
                        s.close_dropdown();
                    },
                ));
            }
        }
        DropdownKind::RenderQuality => {
            for &q in RenderQualityPreset::ALL {
                let tag = format!("CRF {}", q.crf());
                if !matches_q(&query, &[q.label(), tag.as_str()]) {
                    continue;
                }
                item_count += 1;
                let active = s.settings.render_quality == q;
                list = list.child(dd_option_row(
                    p,
                    format!("dd-qual-{}", q.label()),
                    q.label(),
                    "",
                    Some(tag.as_str()),
                    active,
                    move |s: &mut State| {
                        s.settings.render_quality = q;
                        s.settings_dirty = true;
                        let _ = s.settings.save();
                        s.close_dropdown();
                    },
                ));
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
                if !matches_q(&query, &[pl.label(), desc]) {
                    continue;
                }
                item_count += 1;
                let active = s.settings.export_platform == pl;
                list = list.child(dd_option_row(
                    p,
                    format!("dd-plat-{}", pl.label()),
                    pl.label(),
                    desc,
                    None,
                    active,
                    move |s: &mut State| {
                        s.settings.export_platform = pl;
                        s.settings_dirty = true;
                        let _ = s.settings.save();
                        s.close_dropdown();
                    },
                ));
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
                if !matches_q(&query, &[mode.label(), desc]) {
                    continue;
                }
                item_count += 1;
                let active = s.settings.burn_track_mode == mode;
                list = list.child(dd_option_row(
                    p,
                    format!("dd-trk-{}", mode.short_label()),
                    mode.label(),
                    desc,
                    None,
                    active,
                    move |s: &mut State| {
                        s.settings.burn_track_mode = mode;
                        s.settings_dirty = true;
                        let _ = s.settings.save();
                        s.close_dropdown();
                    },
                ));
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
                if !matches_q(&query, &[ks.label(), desc]) {
                    continue;
                }
                item_count += 1;
                let active = s.settings.social_caption_style == ks;
                list = list.child(dd_option_row(
                    p,
                    format!("dd-soc-{}", ks.label()),
                    ks.label(),
                    desc,
                    None,
                    active,
                    move |s: &mut State| {
                        s.set_social_caption_style(ks);
                        s.close_dropdown();
                    },
                ));
            }
        }
        DropdownKind::CueAiProvider => {
            let options: &[(Option<ProviderPreset>, &str, &str)] = &[
                (None, "Studio Default Provider", "Use configured default provider"),
                (Some(ProviderPreset::AntigravityAcp), "Antigravity (ACP)", "Official ACP · No Key"),
                (Some(ProviderPreset::OpenCodeAcp), "OpenCode (ACP)", "Official ACP · No Key"),
                (Some(ProviderPreset::CodexCli), "Codex (App-Server)", "Official CLI · No Key"),
                (Some(ProviderPreset::OllamaLocal), "Ollama (Local)", "Offline local models"),
                (Some(ProviderPreset::Gemini), "Gemini API", "Google Gemini API"),
                (Some(ProviderPreset::OpenAI), "OpenAI API", "GPT-4.1 / GPT-4o API"),
                (Some(ProviderPreset::Groq), "Groq API", "Ultra-fast LPU inference"),
                (Some(ProviderPreset::OpenRouter), "OpenRouter", "Multi-provider router"),
            ];
            for &(opt_p, lbl, desc) in options {
                if !matches_q(&query, &[lbl, desc]) {
                    continue;
                }
                item_count += 1;
                let active = s.cue_ai_provider_override == opt_p;
                list = list.child(dd_option_row(
                    p,
                    format!("dd-caip-{lbl}"),
                    lbl,
                    desc,
                    None,
                    active,
                    move |s: &mut State| {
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
                    },
                ));
            }
        }
    }

    let mut menu = col()
        .key("dropdown-popover-card")
        .anchored_fit(&anchor_key, rune::Side::Bottom, rune::Align::Start, 4.0)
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
        .on_press(|_s: &mut State| {});

    if searchable {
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
                    .on_edit(|s: &mut State| &mut s.dropdown_search),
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
                    .on_press(|s: &mut State| s.dropdown_search.replace_text(String::new()))
                    .child(icon_el(Icon::Close, p.sz(12.0), p.fg_muted)),
            );
        }
        menu = menu.child(search_bar).child(ui::separator(p));
    }

    if item_count == 0 && !query.is_empty() {
        list = list.child(
            el().w_full().py(14.0).center().child(
                text("No matching results")
                    .font(p.font_small())
                    .color(p.fg_muted),
            ),
        );
    }

    menu = menu.child(list);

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

    // Transparent outside-press scrim (zero dark dimming!) + anchored Material 3 menu
    let scrim = el()
        .key("dropdown-backdrop")
        .anchored_backdrop(&anchor_key)
        .fill(rune::Color::TRANSPARENT)
        .cursor(Cursor::Default)
        .on_press(|s: &mut State| s.close_dropdown());

    Some((scrim, menu))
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
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    let active_fg = if p.is_light {
        ui::rgb(4, 30, 73)
    } else {
        ui::rgb(194, 231, 255)
    };
    let mut text_col = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(1.0)
        .child(
            text(title)
                .font(rune::tok::TextStyle::new(
                    p.fs(12.6),
                    if active { 600.0 } else { 400.0 },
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
            if p.is_light {
                ui::rgb(211, 227, 253)
            } else {
                p.accent_soft
            }
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_fill(if active {
            if p.is_light {
                ui::rgb(211, 227, 253)
            } else {
                p.accent_soft
            }
        } else {
            p.hover
        })
        .motion(motion::SNAPPY)
        .on_press(on_press)
        .child(
            el().w(p.sz(16.0)).h(p.sz(16.0)).center().child(if active {
                icon_el(Icon::Check, p.sz(15.0), active_fg)
            } else {
                el().w(1.0).h(1.0)
            }),
        )
        .child(text_col);

    if let Some(b) = badge {
        r = r.child(
            text(b)
                .font(rune::tok::TextStyle::new(p.fs(10.2), 600.0).mono())
                .color(if active { active_fg } else { p.fg_muted }),
        );
    }
    r
}
