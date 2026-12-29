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
use rune::{Cursor, El, ScrollSpec, col, el, row, spacer, text, text_input};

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

/// Crisp shadcn-style Select trigger button: `[Current Value   ▾]` (with optional badge & label).
pub fn select_trigger(
    p: &Palette,
    key: impl Into<String>,
    label: Option<&str>,
    value: impl Into<String>,
    badge: Option<(&str, BadgeVariant)>,
    kind: DropdownKind,
    is_open: bool,
) -> El {
    let mut trigger_row = row()
        .key(key.into())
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
        .on_press(move |s: &mut State| s.toggle_dropdown(kind))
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

/// Root-level floating searchable Dropdown Popover rendered over the active page/modal.
pub(super) fn dropdown_overlay(s: &State, p: &Palette) -> Option<El> {
    let kind = s.open_dropdown?;
    let query = s.dropdown_search.text.trim().to_lowercase();
    let searchable = matches!(
        kind,
        DropdownKind::SourceLanguage
            | DropdownKind::TargetLanguage
            | DropdownKind::MultiLangTargets
            | DropdownKind::SeriesPreset
            | DropdownKind::Provider
    );

    let (title, subtitle) = match kind {
        DropdownKind::SourceLanguage => (
            "Source Audio Language",
            "Whisper 99-language speech recognition source",
        ),
        DropdownKind::TargetLanguage => (
            "Target Subtitle Language",
            "21 global languages with Netflix CPS & native fonts",
        ),
        DropdownKind::GenreTone => (
            "Genre & Translation Tone",
            "Adapts dialogue register & idioms independently of language",
        ),
        DropdownKind::Provider => (
            "AI Provider",
            "Choose local ACP/CLI agents, Ollama, or cloud APIs",
        ),
        DropdownKind::MultiLangTargets => (
            "Multi-Language Export Targets",
            "Select multiple languages to translate & mux into one .mkv",
        ),
        DropdownKind::SeriesPreset => (
            "Series Glossary & Character Bible",
            "Global Cinema, Anime, K-Drama & Historical dictionaries",
        ),
        DropdownKind::UiLocale => ("App Interface Language", "Localize navigation & controls"),
        DropdownKind::VideoEncoder => (
            "Hardware GPU Video Encoder",
            "Select Auto GPU or force a specific hardware/CPU encoder",
        ),
        DropdownKind::RenderQuality => ("Render Quality Preset", "FFmpeg CRF quality & bitrate"),
        DropdownKind::ExportPlatform => ("Output Aspect & Platform", "Target frame geometry"),
        DropdownKind::BurnTrackMode => ("Subtitle Track to Burn / Remux", "Select track source"),
        DropdownKind::SocialCaptionStyle => (
            "9:16 Social Karaoke Style",
            "Word-by-word active-word highlight styling for Shorts/Reels",
        ),
        DropdownKind::CueAiProvider => (
            "Single-Cue AI Provider Override",
            "Use Studio default or temporarily pick another provider",
        ),
    };

    let mut list = col()
        .key("dd-scroll-list")
        .w_full()
        .max_h(p.sz(380.0))
        .gap(3.0)
        .scroll(ScrollSpec { stick_bottom: false });

    match kind {
        DropdownKind::SourceLanguage => {
            for &src in SourceLanguage::ALL {
                if !matches_q(&query, &[src.label(), src.short_code()]) {
                    continue;
                }
                let active = s.settings.source_lang == src;
                list = list.child(dd_option_row(
                    p,
                    format!("dd-src-{}", src.short_code()),
                    src.label(),
                    if src == SourceLanguage::Auto {
                        "Auto-detect any of 99 languages"
                    } else {
                        "Force Whisper transcription language"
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
                let sub = format!(
                    "Netflix {:.0} CPS · {} ch/line · {}{}",
                    lang.netflix_max_cps(),
                    lang.netflix_max_chars_per_line(),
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
                let active = s.settings.genre_tone == g;
                let desc = match g {
                    GenreTone::HollywoodCinema => "Natural theatrical / Netflix cinematic rhythm",
                    GenreTone::TvDramaThriller => "Sharp modern series, legal & thriller cadence",
                    GenreTone::OttomanHistorical => "Dignified royal titles, courtly & classical register",
                    GenreTone::AnimeKDrama => "Expressive dialogue preserving -san/-sama/-nim",
                    GenreTone::DocumentaryYouTube => "Clear factual, technical & narration style",
                    GenreTone::ComedyModern => "Idiomatic punchy jokes & casual adaptation",
                    GenreTone::FormalReligious => "Reverent classical wording & accurate scripture",
                };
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
                if !matches_q(&query, &[prov.label(), prov.default_model()]) {
                    continue;
                }
                let active = s.settings.provider == prov;
                let tag = if prov.protocol_kind().is_some() {
                    "Official · No Key"
                } else if !prov.requires_api_key() {
                    "Local · Free"
                } else {
                    "Cloud API"
                };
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
                ("GLOBAL CINEMA & MEDIA", SeriesPreset::GLOBAL),
                ("TURKISH HISTORICAL", SeriesPreset::TURKISH_HISTORICAL),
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
                    el().pt(5.0)
                        .pb(2.0)
                        .px(8.0)
                        .child(ui::section_label(p, grp)),
                );
                for pr in matched {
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
                let active = s.settings.ui_locale == loc;
                list = list.child(dd_option_row(
                    p,
                    format!("dd-loc-{}", loc.short_code()),
                    loc.label(),
                    "App navigation & sidebar language",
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
                let active = s.settings.video_encoder == enc;
                let detected = enc == VideoEncoderMode::AutoGpu
                    || enc == VideoEncoderMode::CpuX264
                    || s.hw_encoders_detected.contains(&enc);
                list = list.child(dd_option_row(
                    p,
                    format!("dd-enc-{}", enc.label()),
                    enc.label(),
                    if enc == VideoEncoderMode::AutoGpu {
                        "Automatically uses the fastest detected GPU encoder on this PC"
                    } else if enc == VideoEncoderMode::CpuX264 {
                        "Universal software H.264 (works on every CPU)"
                    } else if detected {
                        "Detected & ready on this workstation"
                    } else {
                        "Hardware encoder (auto-falls back to CPU if unavailable)"
                    },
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
                let active = s.settings.render_quality == q;
                let tag = format!("CRF {}", q.crf());
                list = list.child(dd_option_row(
                    p,
                    format!("dd-qual-{}", q.label()),
                    q.label(),
                    "FFmpeg encoding quality / file-size balance",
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
                let active = s.settings.export_platform == pl;
                let desc = match pl {
                    ExportPlatformPreset::Standard16x9 => "Keep native video resolution & aspect ratio",
                    ExportPlatformPreset::YouTube1080p => "1920×1080 landscape mastered for YouTube",
                    ExportPlatformPreset::Vertical9x16 => "1080×1920 vertical crop for TikTok, Reels & Shorts",
                    _ => "1280×720 lightweight web / mobile export",
                };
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
                let active = s.settings.burn_track_mode == mode;
                let desc = match mode {
                    BurnTrackMode::OriginalOnly => "Burns ONLY original source-language subtitles",
                    BurnTrackMode::TranslatedOnly => "Burns ONLY translated subtitles with custom .ASS font",
                    BurnTrackMode::Bilingual => "Burns BOTH original + translated stacked together",
                    BurnTrackMode::ExternalFile => "Burns any external .srt / .ass / .vtt file directly",
                };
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
                let active = s.settings.social_caption_style == ks;
                let desc = match ks {
                    SocialCaptionStyle::HormoziPop => "Bold yellow active-word pop with heavy black outline",
                    SocialCaptionStyle::NeonGlow => "Electric cyan/magenta viral TikTok highlight style",
                    SocialCaptionStyle::CinemaClean => "Minimal crisp white highlight for film clips",
                    SocialCaptionStyle::UrduNastaleeqVertical => "Jameel Noori Nastaleeq RTL gold highlight in 9:16",
                };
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
                (None, "Studio Default Provider", "Use your pre-default configured provider & model"),
                (Some(ProviderPreset::AntigravityAcp), "Antigravity (ACP)", "Official ACP · No API Key"),
                (Some(ProviderPreset::OpenCodeAcp), "OpenCode (ACP)", "Official ACP · No API Key"),
                (Some(ProviderPreset::CodexCli), "Codex (App-Server)", "Official CLI · No API Key"),
                (Some(ProviderPreset::OllamaLocal), "Ollama (Local)", "Offline local models"),
                (Some(ProviderPreset::Gemini), "Gemini API", "Google Gemini API"),
                (Some(ProviderPreset::OpenAI), "OpenAI API", "GPT-4.1 / GPT-4o API"),
                (Some(ProviderPreset::Groq), "Groq API", "Ultra-fast LPU inference"),
                (Some(ProviderPreset::OpenRouter), "OpenRouter", "Multi-provider cloud router"),
            ];
            for &(opt_p, lbl, desc) in options {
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

    let mut card = col()
        .key("dropdown-popover-card")
        .w(p.sz(480.0))
        .padding(18.0)
        .gap(12.0)
        .radius(20.0)
        .fill(p.popover)
        .border(1.0, p.border)
        .on_press(|_s: &mut State| {})
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    col()
                        .grow(1.0)
                        .gap(2.0)
                        .child(text(title).font(p.font_h2()).color(p.fg))
                        .child(text(subtitle).font(p.font_micro()).color(p.fg_muted)),
                )
                .child(
                    ui::button_sm_icon(p, "dd-close", Icon::Close, "", BtnVariant::Ghost)
                        .w(p.sz(30.0))
                        .px(0.0)
                        .on_press(|s: &mut State| s.close_dropdown()),
                ),
        );

    if searchable {
        card = card.child(
            row()
                .w_full()
                .h(p.sz(36.0))
                .px(12.0)
                .gap(8.0)
                .center_y()
                .radius(18.0)
                .fill(p.input_bg)
                .border(1.0, p.border)
                .child(icon_el(Icon::Search, p.sz(14.5), p.fg_muted))
                .child(
                    text_input(&s.dropdown_search, p.font_small())
                        .key("dd-search-input")
                        .label("Filter options")
                        .placeholder("Search...", p.fg_muted)
                        .color(p.fg)
                        .grow(1.0)
                        .min_w(0.0)
                        .py(4.0)
                        .on_edit(|s: &mut State| &mut s.dropdown_search),
                ),
        );
    }

    card = card.child(ui::separator(p)).child(list);

    if kind == DropdownKind::MultiLangTargets {
        card = card.child(ui::separator(p)).child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(
                    ui::button_sm(p, "dd-ml-top5", "Top 5 Global", BtnVariant::Outline).on_press(
                        |s: &mut State| {
                            s.multilang_targets = vec![
                                TargetLanguage::English,
                                TargetLanguage::Spanish,
                                TargetLanguage::French,
                                TargetLanguage::Arabic,
                                TargetLanguage::Urdu,
                            ];
                        },
                    ),
                )
                .child(
                    ui::button_sm(p, "dd-ml-clr", "Clear All", BtnVariant::Ghost)
                        .on_press(|s: &mut State| s.multilang_targets.clear()),
                )
                .child(spacer())
                .child(
                    ui::button_sm(
                        p,
                        "dd-ml-done",
                        format!("Done ({} selected)", s.multilang_targets.len()),
                        BtnVariant::Primary,
                    )
                    .on_press(|s: &mut State| s.close_dropdown()),
                ),
        );
    }

    Some(
        el().key("dropdown-backdrop")
            .pin_frac(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .center()
            .fill(ui::rgba(4, 5, 10, 0.52))
            .cursor(Cursor::Default)
            .on_press(|s: &mut State| s.close_dropdown())
            .child(card),
    )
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
    let mut r = row()
        .key(key)
        .w_full()
        .px(12.0)
        .py(8.0)
        .gap(10.0)
        .center_y()
        .radius(14.0)
        .cursor(Cursor::Pointer)
        .fill(if active { p.accent_soft } else { rune::Color::TRANSPARENT })
        .hover_fill(if active { p.accent_soft } else { p.hover })
        .motion(motion::SNAPPY)
        .on_press(on_press)
        .child(
            el().w(p.sz(18.0)).h(p.sz(18.0)).center().child(if active {
                icon_el(Icon::Check, p.sz(15.0), p.accent)
            } else {
                el().w(1.0).h(1.0)
            }),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(1.0)
                .child(
                    text(title)
                        .font(p.font_label())
                        .color(if active { p.fg } else { p.fg_secondary }),
                )
                .child(
                    text(desc)
                        .font(p.font_micro())
                        .color(p.fg_muted),
                ),
        );

    if let Some(b) = badge {
        r = r.child(ui::badge(
            p,
            b,
            if active {
                BadgeVariant::Accent
            } else {
                BadgeVariant::Secondary
            },
        ));
    }
    r
}
