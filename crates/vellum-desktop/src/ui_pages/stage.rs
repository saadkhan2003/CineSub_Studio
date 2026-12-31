use super::canvas_edit::{logo_target, subtitle_arrange_target};
use crate::shadcn::{self as ui, BadgeVariant, Palette};
use crate::state::State;
use rune::{Color, El, Pixels, SurfaceFit, col, el, row, spacer, text};
use std::cell::RefCell;
use vellum_core::subtitle::{
    AssAlignment, AssEffect, AssStyleConfig, BurnTrackMode, TranscriptSegment,
};

// ─── Shared Large 16:9 WYSIWYG Preview Stage (ASSA & Logo Designer) ──────────

pub(super) fn wysiwyg_stage(
    s: &State,
    p: &Palette,
    key_prefix: &str,
    show_logo_border: bool,
    show_fx_badge: bool,
    preview_music_override: Option<bool>,
    preview_bilingual_override: Option<bool>,
) -> El {
    wysiwyg_stage_sized(
        s,
        p,
        key_prefix,
        show_logo_border,
        show_fx_badge,
        preview_music_override,
        preview_bilingual_override,
        320.0,
    )
}

// ─── Shared Live .ASS Subtitle Preview (parity with cinesub-core write_ass_for_track) ───

pub(crate) struct SubtitleOverlayCfg {
    pub key: &'static str,
    /// On-screen points per ASS PlayRes pixel (PlayResY = 1080) for the preview frame.
    pub unit: f32,
    pub preview_music_override: Option<bool>,
    pub preview_bilingual_override: Option<bool>,
    /// Show designer sample copy only when there are no cues loaded at all.
    pub sample_when_empty: bool,
    /// Surface the active FX override tag as a badge (ASSA Designer).
    pub show_fx_badge: bool,
    pub canvas_accent: Option<Color>,
}

pub(crate) struct SubtitleOverlayOut {
    pub overlay: Option<El>,
    pub fx_badge: Option<String>,
}

struct PreviewCue {
    main: String,
    translation: Option<String>,
    is_music: bool,
    start_ms: i64,
    end_ms: i64,
}

struct AssPreviewCtx {
    single_line: bool,
    family: rune::tok::Family,
    is_nastaleeq: bool,
    align: rune::Align,
    origin_x: f32,
    unit: f32,
    spacing_pt: f32,
    sx: f32,
    sy: f32,
    angle_rad: f32,
    is_box: bool,
    box_fill: Color,
    box_border: Option<(f32, Color)>,
    pad_x: f32,
    pad_y: f32,
    radius: f32,
    has_shadow: bool,
    shadow_off_pt: (f32, f32),
    shadow_blur_pt: f32,
    shadow_rgb: (u8, u8, u8),
    shadow_alpha: f32,
    outline_rgb: (u8, u8, u8),
    outline_px: f32,
    blur_px: f32,
}

struct AssLineLook {
    font_px: u32,
    weight: f32,
    italic: bool,
    underline: bool,
    strikeout: bool,
    color: (u8, u8, u8),
    outline_scale: f32,
    pop: f32,
    fade: bool,
    glow: bool,
}

/// Colors each space-separated word according to the ASS `\k` karaoke progress:
/// words whose `\k` duration has elapsed use the main primary color, upcoming words use the
/// style SecondaryColour (`&H000000FF` = red).
fn karaoke_spans(
    text_str: &str,
    filled_words: usize,
    primary: (u8, u8, u8),
    secondary: (u8, u8, u8),
) -> Vec<rune::Span> {
    let mut spans = Vec::new();
    let mut word_idx = 0usize;
    let mut start = 0usize;
    for (i, ch) in text_str.char_indices() {
        if ch == ' ' {
            if i > start {
                let c = if word_idx < filled_words {
                    primary
                } else {
                    secondary
                };
                spans.push(rune::Span::new(start, i).color(ui::rgb(c.0, c.1, c.2)));
            }
            word_idx += 1;
            start = i + 1;
        }
    }
    if start < text_str.len() {
        let c = if word_idx < filled_words {
            primary
        } else {
            secondary
        };
        spans.push(rune::Span::new(start, text_str.len()).color(ui::rgb(c.0, c.1, c.2)));
    }
    spans
}

fn build_ass_pill(
    ctx: &AssPreviewCtx,
    look: &AssLineLook,
    text_str: String,
    spans: Vec<rune::Span>,
) -> El {
    let font_pt = (look.font_px as f32 * ctx.unit).max(1.0);
    let mut ts = rune::tok::TextStyle::new(font_pt, look.weight)
        .family(ctx.family)
        .tracking(ctx.spacing_pt);
    if ctx.is_nastaleeq {
        ts = ts.lh(font_pt * 1.75);
    }
    if look.italic {
        ts = ts.italic();
    }
    let text_len = text_str.len();
    let mut text_el = text(text_str)
        .font(ts)
        .color(ui::rgb(look.color.0, look.color.1, look.color.2))
        .align(ctx.align);
    if !ctx.single_line {
        text_el = text_el.wrap();
    }
    if !spans.is_empty() {
        text_el = text_el.spans(spans);
    }
    let mut decos = Vec::new();
    if look.underline && text_len > 0 {
        decos.push(rune::TextDecoration::underline(0..text_len));
    }
    if look.strikeout && text_len > 0 {
        decos.push(rune::TextDecoration::strikethrough(0..text_len));
    }
    if !decos.is_empty() {
        text_el = text_el.text_decorations(decos);
    }

    let mut pill = col()
        .px(ctx.pad_x)
        .py(ctx.pad_y)
        .center()
        .radius(ctx.radius)
        .fill(ctx.box_fill)
        .child(text_el);
    if let Some((w, c)) = ctx.box_border {
        pill = pill.border(w, c);
    }
    if ctx.is_box {
        if ctx.has_shadow {
            pill = pill.box_shadow(rune::Shadow {
                x: ctx.shadow_off_pt.0,
                y: ctx.shadow_off_pt.1,
                blur: ctx.shadow_blur_pt,
                spread: 0.0,
                color: ui::rgba(
                    ctx.shadow_rgb.0,
                    ctx.shadow_rgb.1,
                    ctx.shadow_rgb.2,
                    ctx.shadow_alpha,
                ),
                inset: false,
            });
        }
    } else {
        let eff_outline = (ctx.outline_px * look.outline_scale).max(0.0);
        if eff_outline > 0.1 {
            let blur = ((eff_outline * ctx.unit) * 2.0 + ctx.blur_px * ctx.unit).clamp(0.7, 14.0);
            pill = pill.drop_shadow(
                0.0,
                0.0,
                blur,
                ui::rgba(
                    ctx.outline_rgb.0,
                    ctx.outline_rgb.1,
                    ctx.outline_rgb.2,
                    0.95,
                ),
            );
        }
        if ctx.has_shadow {
            pill = pill.drop_shadow(
                ctx.shadow_off_pt.0,
                ctx.shadow_off_pt.1,
                ctx.shadow_blur_pt,
                ui::rgba(
                    ctx.shadow_rgb.0,
                    ctx.shadow_rgb.1,
                    ctx.shadow_rgb.2,
                    ctx.shadow_alpha,
                ),
            );
        }
    }
    if look.glow {
        let glow_blur = ((ctx.blur_px + 6.0) * ctx.unit * 2.0).clamp(2.0, 26.0);
        pill = pill.drop_shadow(
            0.0,
            0.0,
            glow_blur,
            ui::rgba(look.color.0, look.color.1, look.color.2, 0.6),
        );
    } else if ctx.blur_px > 0.05 {
        // Base \blur is applied to every event (style override tag) — show it as a soft halo.
        let blur = (ctx.blur_px * ctx.unit * 3.0).clamp(0.6, 24.0);
        pill = pill.drop_shadow(
            0.0,
            0.0,
            blur,
            ui::rgba(look.color.0, look.color.1, look.color.2, 0.45),
        );
    }
    let scale_x = ctx.sx * look.pop;
    let scale_y = ctx.sy * look.pop;
    let scaled = (scale_x - 1.0).abs() > 1e-4 || (scale_y - 1.0).abs() > 1e-4;
    if scaled {
        pill = pill.scale_xy(scale_x, scale_y);
    }
    if ctx.angle_rad.abs() > 1e-4 {
        pill = pill.rotate(ctx.angle_rad);
    }
    if scaled || ctx.angle_rad.abs() > 1e-4 {
        pill = pill.origin(ctx.origin_x, 0.5);
    }
    if look.fade {
        pill = pill.layer_opacity(0.88);
    }
    pill
}

#[derive(PartialEq)]
struct SubtitleBitmapKey {
    start_ms: i64,
    end_ms: i64,
    main: String,
    translation: Option<String>,
    is_music: bool,
    track: BurnTrackMode,
    style: AssStyleConfig,
    wrap: usize,
    size: (i32, i32),
    time: i64,
    max_words_per_line: usize,
}

impl SubtitleBitmapKey {
    fn matches(
        &self,
        cue: &PreviewCue,
        end_ms: i64,
        track: BurnTrackMode,
        style: &AssStyleConfig,
        wrap: usize,
        size: (i32, i32),
        time: i64,
        max_words_per_line: usize,
    ) -> bool {
        self.start_ms == cue.start_ms
            && self.end_ms == end_ms
            && self.is_music == cue.is_music
            && self.track == track
            && self.wrap == wrap
            && self.size == size
            && self.time == time
            && self.max_words_per_line == max_words_per_line
            && self.main == cue.main
            && self.translation == cue.translation
            && self.style == *style
    }
}

struct SubtitleBitmap {
    key: SubtitleBitmapKey,
    result: Option<(Pixels, [i32; 4])>,
}

thread_local! {
    static SUBTITLE_BITMAP: RefCell<Option<SubtitleBitmap>> = const { RefCell::new(None) };
}

fn subtitle_bitmap_overlay(
    s: &State,
    cfg: &SubtitleOverlayCfg,
    style: &AssStyleConfig,
    cue: &PreviewCue,
    track: BurnTrackMode,
    wrap: usize,
) -> Result<Option<El>, ()> {
    // Rasterize the same generated ASS document the MP4 burns. Only the current cue is
    // needed while editing, and static cues reuse the texture throughout playback.
    let (width, height) = s.video_size;
    let aspect = if width == 0 || height == 0 || s.player_audio_only {
        16.0 / 9.0
    } else {
        (width as f32 / height as f32).clamp(0.4, 3.5)
    };
    let size = ((540.0 * aspect).round() as i32, 540);
    let playing = s.player.as_ref().is_some_and(|player| player.is_playing());
    let playhead = (s.player_time_s * 1000.0).round() as i64;
    let end_ms = cue.end_ms.max(cue.start_ms + 10);
    let middle = cue.start_ms + (end_ms - cue.start_ms) / 2;
    let mut time = if playing && style.effect != AssEffect::None {
        ((playhead / 33) * 33).clamp(cue.start_ms, end_ms - 1)
    } else {
        middle
    };
    if playing
        && matches!(
            style.effect,
            AssEffect::Fade | AssEffect::BlurGlow | AssEffect::PopIn | AssEffect::SlideUp
        )
        && time - cue.start_ms >= style.fade_in_ms.max(180) as i64
        && end_ms - time >= style.fade_out_ms.max(180) as i64
    {
        time = middle;
    }
    let max_words_per_line = s.settings.max_words_per_line;

    SUBTITLE_BITMAP.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.as_ref().is_none_or(|cached| {
            !cached.key.matches(
                cue,
                end_ms,
                track,
                style,
                wrap,
                size,
                time,
                max_words_per_line,
            )
        }) {
            let segment = TranscriptSegment {
                index: 1,
                start_ms: cue.start_ms,
                end_ms,
                text: cue.main.clone(),
                translation: cue.translation.clone(),
                actor: None,
                is_music: cue.is_music,
                no_speech_prob: 0.0,
                words: Vec::new(),
            };
            let result = vellum_core::subtitle::render_ass_overlay(
                &[segment],
                track,
                wrap,
                style,
                size,
                time,
            )
            .map_err(|_| ())?
            .map(|(rgba, rect)| {
                (
                    Pixels::from_rgba(rect[2] as u32, rect[3] as u32, rgba),
                    rect,
                )
            });
            *cache = Some(SubtitleBitmap {
                key: SubtitleBitmapKey {
                    start_ms: cue.start_ms,
                    end_ms,
                    main: cue.main.clone(),
                    translation: cue.translation.clone(),
                    is_music: cue.is_music,
                    track,
                    style: style.clone(),
                    wrap,
                    size,
                    time,
                    max_words_per_line,
                },
                result,
            });
        }
        Ok(cache
            .as_ref()
            .and_then(|cached| cached.result.as_ref())
            .map(|(bitmap, rect)| {
                let [x, y, w, h] = rect.map(|n| n as f32);
                let (frame_w, frame_h) = (size.0 as f32, size.1 as f32);
                let bounds = [x / frame_w, y / frame_h, w / frame_w, h / frame_h];
                let [left, top, width, height] = bounds;
                let bitmap = el()
                    .key("subtitle-bitmap")
                    .w_full()
                    .h_full()
                    .pixels_fit(bitmap, SurfaceFit::Fill);
                let overlay = el()
                    .key(cfg.key)
                    .pin_frac(
                        Some(left),
                        Some(top),
                        Some(1.0 - left - width),
                        Some(1.0 - top - height),
                    )
                    .child(bitmap);
                if let Some(accent) = cfg.canvas_accent {
                    subtitle_arrange_target(overlay, accent, s, bounds)
                } else {
                    overlay
                }
            }))
    })
}

pub(crate) fn subtitle_overlay(s: &State, cfg: &SubtitleOverlayCfg) -> SubtitleOverlayOut {
    let style = s.live_ass_style();
    let track_mode = s.settings.burn_track_mode;
    let show_bilingual = cfg
        .preview_bilingual_override
        .unwrap_or(track_mode == BurnTrackMode::Bilingual);
    let override_music = cfg.preview_music_override;

    let font_name = if style.font_name.trim().is_empty() {
        "DejaVu Sans"
    } else {
        style.font_name.trim()
    };
    let font_lower = font_name.to_ascii_lowercase();
    let is_nastaleeq = font_lower.contains("nastaleeq") || font_lower.contains("nastaliq");
    let font_stack =
        if font_name.eq_ignore_ascii_case(vellum_core::subtitle::JAMEEL_NOORI_NASTALEEQ) {
            format!("{font_name}, Noto Nastaliq Urdu, Noto Naskh Arabic, Inter")
        } else {
            format!("{font_name}, Noto Naskh Arabic, Inter")
        };
    let family = rune::tok::Family::intern(&font_stack);

    let fsize = style.font_size;
    let msize = fsize
        .saturating_sub(2)
        .max(*vellum_core::subtitle::ass_limits::FONT_SIZE.start());
    let tsize = fsize
        .saturating_sub(6)
        .max(*vellum_core::subtitle::ass_limits::FONT_SIZE.start());
    let unit = cfg.unit.clamp(0.05, 1.0);
    let sx = style.scale_x as f32 / 100.0;
    let sy = style.scale_y as f32 / 100.0;
    let spacing_pt = style.spacing * unit;
    let angle_rad = style.angle.to_radians();
    let wrap_c = s.settings.max_wrap_chars.clamp(24, 96);
    let max_words = s.settings.max_words_per_line.max(3);

    // 1. Pick the cue to preview: custom sample override (in ASSA Designer) takes priority,
    //    then the cue at the playhead (or selected cue while paused), then a language sample.
    let custom_sample = if cfg.sample_when_empty {
        let t = s.ass_sample_text_input.text.trim();
        (!t.is_empty()).then(|| t.to_string())
    } else {
        None
    };
    let active = s.active_cue_at_playhead();
    let cue: Option<PreviewCue> = if let Some(sample) = custom_sample {
        Some(PreviewCue {
            main: sample.clone(),
            translation: Some(sample),
            is_music: override_music.unwrap_or(false),
            start_ms: 0,
            end_ms: 3000,
        })
    } else if let Some(seg) = active {
        let live = s.selected_index == Some(seg.index);
        let (main, translation) = if live {
            // Same-frame editor text (even before the next poll copies it into the cue).
            let tr = s.translation_editor.text.replace('\n', " ");
            (
                s.cue_editor.text.replace('\n', " "),
                if tr.trim().is_empty() { None } else { Some(tr) },
            )
        } else {
            (
                seg.text.clone(),
                seg.translation.clone().filter(|t| !t.trim().is_empty()),
            )
        };
        Some(PreviewCue {
            main,
            translation,
            is_music: override_music.unwrap_or(seg.is_music),
            start_ms: seg.start_ms,
            end_ms: seg.end_ms,
        })
    } else if s.segments.is_empty() && cfg.sample_when_empty {
        let is_music = override_music.unwrap_or(false);
        let is_urdu =
            is_nastaleeq || s.settings.target_lang == vellum_core::translate::TargetLanguage::Urdu;
        let default_tr = if is_urdu {
            if is_music {
                "رات کے سناٹے میں ایک مدھم سی دھن گونج رہی ہے۔"
            } else {
                "رات خاموش ہے، لیکن صبح ہوتے ہی سب کچھ بدل جائے گا۔"
            }
        } else if s.settings.target_lang == vellum_core::translate::TargetLanguage::Arabic {
            if is_music {
                "في سكون الليل، يتردد صدى لحن بعيد."
            } else {
                "الليل هادئ، لكن كل شيء سيتغير عند الفجر."
            }
        } else if s.settings.target_lang == vellum_core::translate::TargetLanguage::Spanish {
            if is_music {
                "En la lluvia de medianoche, una melodía lejana se desvanece."
            } else {
                "La noche está tranquila, pero todo cambiará al amanecer."
            }
        } else if s.settings.target_lang == vellum_core::translate::TargetLanguage::French {
            if is_music {
                "Sous la pluie de minuit, une mélodie lointaine s'efface."
            } else {
                "La nuit est calme, mais tout changera à l'aube."
            }
        } else if is_music {
            "Through the midnight rain, a distant melody fades."
        } else {
            "The night is quiet, but everything changes at dawn."
        };
        let sample_main = if is_music {
            "Through the midnight rain, a distant melody fades."
        } else {
            "The night is quiet, but everything changes at dawn."
        };
        Some(PreviewCue {
            main: sample_main.to_string(),
            translation: Some(default_tr.to_string()),
            is_music,
            start_ms: 0,
            end_ms: 3000,
        })
    } else {
        None
    };
    let Some(cue) = cue else {
        return SubtitleOverlayOut {
            overlay: None,
            fx_badge: None,
        };
    };

    let is_music = cue.is_music;
    let tr_text = cue
        .translation
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty());
    let main_body = if track_mode == BurnTrackMode::TranslatedOnly {
        tr_text
            .map(str::to_string)
            .unwrap_or_else(|| cue.main.trim().to_string())
    } else {
        cue.main.clone()
    };
    let main_line_raw = if is_music {
        format!("♪ {} ♪", main_body.trim_matches(|c| c == '♪' || c == ' '))
    } else {
        main_body
    };
    let format_line = |raw: &str, chars| {
        if style.single_line {
            raw.replace(r"\N", " ")
                .replace(r"\n", " ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        } else {
            vellum_core::subtitle::wrap_subtitle_words(raw, chars, max_words)
        }
    };
    let main_wrapped = format_line(&main_line_raw, wrap_c);
    let tr_wrapped = if show_bilingual {
        tr_text.map(|t| {
            let raw = if is_music {
                format!("♪ {} ♪", t.trim_matches(|c| c == '♪' || c == ' '))
            } else {
                t.to_string()
            };
            format_line(&raw, (wrap_c + 4).min(100))
        })
    } else {
        None
    };

    // 2. Override effect state (`\fad`, `\blur`, Pop-In t-scale, `\k` karaoke progress)
    let dur_ms = (cue.end_ms - cue.start_ms).max(200);
    let is_playing = s.player.as_ref().is_some_and(|pl| pl.is_playing());
    let progress = if is_playing && cue.end_ms > cue.start_ms {
        ((s.player_time_s * 1000.0 - cue.start_ms as f64) / (cue.end_ms - cue.start_ms) as f64)
            .clamp(0.0, 1.0)
    } else {
        0.5
    };
    let main_word_count = main_wrapped.split(' ').count().max(1);
    let karaoke_per_cs = ((dur_ms / 10) / main_word_count as i64).max(8);
    let fx_badge = if cfg.show_fx_badge {
        let fi = style.fade_in_ms;
        let fo = style.fade_out_ms;
        match style.effect {
            AssEffect::None => None,
            AssEffect::Fade => Some(format!("FX Fade · {{\\fad({fi},{fo})}}")),
            AssEffect::BlurGlow => Some(format!(
                "FX Glow · {{\\blur{:.1}\\fad({fi},{fo})}}",
                style.blur.max(2.0)
            )),
            AssEffect::PopIn => Some(format!(
                "FX Pop-In · {{\\fscx86\\t(0,{},\\fscx100)\\fad({},{fo})}}",
                fi.clamp(80, 320),
                fi.min(120)
            )),
            AssEffect::SlideUp => Some(format!(
                "FX Slide Up · {{\\move(+26y→0,{}ms)\\fad({fi},{fo})}}",
                fi.clamp(120, 420)
            )),
            AssEffect::Typewriter => {
                Some(format!("FX Typewriter · word alpha reveal · \\fad(0,{fo})"))
            }
            AssEffect::Karaoke => Some(format!(
                "FX Karaoke · {{\\{}{karaoke_per_cs}}} per word",
                if style.karaoke_smooth { "kf" } else { "k" }
            )),
        }
    } else {
        None
    };

    let preview_track = if show_bilingual {
        BurnTrackMode::Bilingual
    } else if track_mode == BurnTrackMode::TranslatedOnly {
        BurnTrackMode::TranslatedOnly
    } else {
        BurnTrackMode::OriginalOnly
    };
    if let Ok(overlay) = subtitle_bitmap_overlay(s, cfg, &style, &cue, preview_track, wrap_c) {
        return SubtitleOverlayOut { overlay, fx_badge };
    }

    // 3. Shared style chrome (colors, border, box/outline, shadow)
    let (pr, pg, pb) = style.resolved_primary_rgb();
    let (or, og, ob) = style.resolved_outline_rgb();
    let (br, bg, bb) = style.resolved_back_rgb();
    let (sr, sg, sb) = style.resolved_shadow_rgb();
    let is_box = style.border_style.is_box();
    let box_alpha = if is_box {
        (style.back_opacity_pct as f32 / 100.0).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let box_fill = if is_box && box_alpha > 0.005 {
        ui::rgba(br, bg, bb, box_alpha)
    } else {
        Color::TRANSPARENT
    };
    let shadow_alpha = (style.shadow_opacity_pct as f32 / 100.0).clamp(0.0, 1.0);
    let has_shadow = shadow_alpha > 0.01
        && (style.shadow_depth > 0.05
            || style.shadow_x.abs() > 0.05
            || style.shadow_y.abs() > 0.05);
    let custom_shadow_xy = style.shadow_x.abs() > 0.05 || style.shadow_y.abs() > 0.05;
    let shadow_off = if custom_shadow_xy {
        (style.shadow_x * unit, style.shadow_y * unit)
    } else {
        (0.0, style.shadow_depth * unit)
    };
    let shadow_blur_pt = ((style.blur * 2.2 + style.shadow_depth * 1.8) * unit).clamp(0.5, 28.0);
    let align = match style.alignment {
        AssAlignment::TopLeft | AssAlignment::MiddleLeft | AssAlignment::BottomLeft => {
            rune::Align::Start
        }
        AssAlignment::TopRight | AssAlignment::MiddleRight | AssAlignment::BottomRight => {
            rune::Align::End
        }
        AssAlignment::TopCenter | AssAlignment::MiddleCenter | AssAlignment::BottomCenter => {
            rune::Align::Center
        }
    };
    let origin_x = match style.alignment {
        AssAlignment::TopLeft | AssAlignment::MiddleLeft | AssAlignment::BottomLeft => 0.0,
        AssAlignment::TopRight | AssAlignment::MiddleRight | AssAlignment::BottomRight => 1.0,
        _ => 0.5,
    };
    let pad_x = if is_box {
        (style.box_pad_x as f32 * unit).max(2.0)
    } else {
        0.0
    };
    let pad_y = if is_box {
        (style.box_pad_y as f32 * unit).max(1.0) + if is_nastaleeq { 1.0 } else { 0.0 }
    } else {
        0.0
    };
    let radius = if is_box {
        (style.box_radius as f32 * unit * 2.4).clamp(0.0, 22.0)
    } else {
        0.0
    };
    let box_border = if is_box && style.box_border_px > 0.05 {
        Some((style.box_border_px * unit, ui::rgb(or, og, ob)))
    } else {
        None
    };

    let ctx = AssPreviewCtx {
        single_line: style.single_line,
        family,
        is_nastaleeq,
        align,
        origin_x,
        unit,
        spacing_pt,
        sx,
        sy,
        angle_rad,
        is_box,
        box_fill,
        box_border,
        pad_x,
        pad_y,
        radius,
        has_shadow,
        shadow_off_pt: shadow_off,
        shadow_blur_pt,
        shadow_rgb: (sr, sg, sb),
        shadow_alpha,
        outline_rgb: (or, og, ob),
        outline_px: style.outline_width,
        blur_px: style.blur,
    };

    // 4. Main event: Default / Music style (or the designated style when TranslatedOnly).
    //    Music style is Bold=0; Nastaleeq is forced Bold=0 by the writer.
    let main_color = if is_music && style.music_italic_gold {
        (255u8, 208u8, 56u8)
    } else {
        (pr, pg, pb)
    };
    let main_look = AssLineLook {
        font_px: if is_music { msize } else { fsize },
        weight: if !is_music && style.bold && !is_nastaleeq {
            700.0
        } else {
            400.0
        },
        italic: if is_music {
            style.music_italic_gold || style.italic
        } else {
            style.italic
        },
        underline: style.underline,
        strikeout: style.strikeout,
        color: main_color,
        outline_scale: 1.0,
        pop: if style.effect == AssEffect::PopIn {
            0.93
        } else {
            1.0
        },
        fade: style.effect == AssEffect::Fade,
        glow: style.effect == AssEffect::BlurGlow,
    };
    let main_spans = if style.effect == AssEffect::Karaoke {
        let elapsed_cs = (progress * dur_ms as f64 / 10.0).floor() as i64;
        let filled = ((elapsed_cs / karaoke_per_cs).clamp(0, main_word_count as i64)) as usize;
        karaoke_spans(&main_wrapped, filled, main_color, (255, 0, 0))
    } else {
        Vec::new()
    };
    let main_pill = build_ass_pill(&ctx, &main_look, main_wrapped, main_spans);

    // 5. Translation event (Bilingual only): fixed cyan, Bold/Italic/Underline/StrikeOut off,
    //    Outline ×0.9, smaller font — matching the generated Translation style line.
    let tr_look = AssLineLook {
        font_px: tsize,
        weight: 400.0,
        italic: false,
        underline: false,
        strikeout: false,
        color: (160, 224, 248),
        outline_scale: 0.9,
        pop: 1.0,
        fade: style.effect == AssEffect::Fade,
        glow: style.effect == AssEffect::BlurGlow,
    };
    let tr_pill = tr_wrapped.map(|tw| build_ass_pill(&ctx, &tr_look, tw, Vec::new()));

    // 6. Compose + pin with the same alignment / margins as the ASS writer.
    let gap = (4.0 * unit).clamp(1.0, 6.0);
    let mut stack = col().center().gap(gap);
    let is_bottom = matches!(
        style.alignment,
        AssAlignment::BottomLeft | AssAlignment::BottomCenter | AssAlignment::BottomRight
    );
    if is_bottom {
        // Translation MarginV = mv + fsize + 18 → sits ABOVE the main line for bottom alignments.
        if let Some(tp) = tr_pill {
            stack = stack.child(tp);
        }
        stack = stack.child(main_pill);
    } else {
        stack = stack.child(main_pill);
        if let Some(tp) = tr_pill {
            stack = stack.child(tp);
        }
    }

    let ml = (style.margin_l as f32 / 1920.0).clamp(0.0, 0.6);
    let mr = (style.margin_r as f32 / 1920.0).clamp(0.0, 0.6);
    let mv = (style.margin_v as f32 / 1080.0).clamp(0.0, 0.6);
    let overlay = match style.alignment {
        AssAlignment::TopLeft => el()
            .key(cfg.key)
            .pin_frac(Some(ml), Some(mv), Some(mr), None)
            .child(stack),
        AssAlignment::TopCenter => el()
            .key(cfg.key)
            .pin_frac(Some(ml), Some(mv), Some(mr), None)
            .center()
            .child(stack),
        AssAlignment::TopRight => row()
            .key(cfg.key)
            .pin_frac(Some(ml), Some(mv), Some(mr), None)
            .child(spacer())
            .child(stack),
        AssAlignment::MiddleLeft => row()
            .key(cfg.key)
            .pin_frac(Some(ml), Some(0.0), Some(mr), Some(0.0))
            .center_y()
            .child(stack),
        AssAlignment::MiddleCenter => el()
            .key(cfg.key)
            .pin_frac(Some(ml), Some(0.0), Some(mr), Some(0.0))
            .center()
            .child(stack),
        AssAlignment::MiddleRight => row()
            .key(cfg.key)
            .pin_frac(Some(ml), Some(0.0), Some(mr), Some(0.0))
            .center_y()
            .child(spacer())
            .child(stack),
        AssAlignment::BottomLeft => el()
            .key(cfg.key)
            .pin_frac(Some(ml), None, Some(mr), Some(mv))
            .child(stack),
        AssAlignment::BottomCenter => el()
            .key(cfg.key)
            .pin_frac(Some(ml), None, Some(mr), Some(mv))
            .center()
            .child(stack),
        AssAlignment::BottomRight => row()
            .key(cfg.key)
            .pin_frac(Some(ml), None, Some(mr), Some(mv))
            .child(spacer())
            .child(stack),
    };
    SubtitleOverlayOut {
        overlay: Some(overlay),
        fx_badge,
    }
}

pub(super) fn wysiwyg_stage_sized(
    s: &State,
    p: &Palette,
    key_prefix: &str,
    show_logo_border: bool,
    show_fx_badge: bool,
    preview_music_override: Option<bool>,
    preview_bilingual_override: Option<bool>,
    base_height: f32,
) -> El {
    let (vw, vh) = s.video_size;
    let vw_f = vw.max(16) as f32;
    let vh_f = vh.max(16) as f32;
    let aspect = (vw_f / vh_f).clamp(0.4, 3.5);
    let stage_bg = ui::rgb(6, 6, 10);

    let bg_mode = if key_prefix == "assa-pv" {
        s.assa_bg_mode
    } else {
        crate::state::AssaBgMode::Video
    };
    let frame_bg = match bg_mode {
        crate::state::AssaBgMode::BrightSnow => ui::rgb(236, 240, 246),
        crate::state::AssaBgMode::DarkNight => ui::rgb(7, 9, 15),
        _ => ui::rgb(13, 14, 20),
    };
    let mut frame = el()
        .key(format!("{key_prefix}-video-frame"))
        .aspect_fit(aspect)
        .fill(frame_bg)
        .border(1.0, ui::rgba(255, 255, 255, 0.10))
        .clip_rounded(0.0);

    if bg_mode == crate::state::AssaBgMode::SplitDay {
        frame = frame
            .child(
                el().pin_frac(Some(0.0), Some(0.0), Some(0.5), Some(0.0))
                    .fill(ui::rgb(10, 12, 18)),
            )
            .child(
                el().pin_frac(Some(0.5), Some(0.0), Some(0.0), Some(0.0))
                    .fill(ui::rgb(236, 240, 246)),
            );
    } else if bg_mode != crate::state::AssaBgMode::Video {
        frame = frame.child(
            col().w_full().h_full().center().pb(40.0).child(
                text(match bg_mode {
                    crate::state::AssaBgMode::BrightSnow => "Bright Snow Contrast Test",
                    crate::state::AssaBgMode::DarkNight => "Dark Night Contrast Test",
                    _ => "",
                })
                .font(p.font_micro())
                .color(if bg_mode == crate::state::AssaBgMode::BrightSnow {
                    ui::rgb(100, 116, 139)
                } else {
                    ui::rgb(100, 110, 130)
                }),
            ),
        );
    } else if !s.player_audio_only {
        if let Some(ref player) = s.player {
            frame = frame.child(
                el().key(format!("{key_prefix}-vid"))
                    .w_full()
                    .h_full()
                    .video(player, SurfaceFit::Fit),
            );
        } else {
            frame = frame.child(
                col()
                    .w_full()
                    .h_full()
                    .center()
                    .gap(5.0)
                    .pb(36.0)
                    .child(
                        text("16:9 Cinema WYSIWYG Canvas")
                            .font(p.font_label())
                            .color(ui::rgb(175, 178, 190)),
                    )
                    .child(
                        text(format!("{vw}×{vh} · Live 1:1 FFmpeg Coordinates"))
                            .font(p.font_mono_sm())
                            .color(ui::rgb(113, 115, 128)),
                    ),
            );
        }
    } else {
        frame = frame.child(
            col()
                .w_full()
                .h_full()
                .center()
                .gap(6.0)
                .pb(36.0)
                .child(ui::badge(p, "♪ AUDIO CANVAS", BadgeVariant::Accent))
                .child(
                    text(format!("{vw}×{vh}"))
                        .font(p.font_mono_sm())
                        .color(ui::rgb(160, 162, 174)),
                ),
        );
    }

    let live_logo_op = s
        .settings
        .logo
        .opacity_at(s.player_time_s, s.effective_duration_s());
    if s.settings.logo.visible_at(s.player_time_s)
        && live_logo_op > 0.01
        && let Some(pixels) = &s.logo_pixels
    {
        let rect @ (x, y, w, h) = s.settings.logo.resolve_rect(vw, vh, s.logo_aspect);
        let mut target = el().key(format!("{key_prefix}-logo")).pin_frac(
            Some(x as f32 / vw_f),
            Some(y as f32 / vh_f),
            Some(1.0 - (x + w as i32) as f32 / vw_f),
            Some(1.0 - (y + h as i32) as f32 / vh_f),
        );
        if let Some((r, g, b)) = s.settings.logo.resolved_backing_rgb() {
            target = target
                .layer_opacity(
                    s.settings
                        .logo
                        .fade_multiplier_at(s.player_time_s, s.effective_duration_s()),
                )
                .fill(ui::rgb(r, g, b))
                .rotate(s.settings.logo.rotation_deg.to_radians())
                .child(
                    el().key("logo-image")
                        .w_full()
                        .h_full()
                        .layer_opacity(s.settings.logo.base_opacity())
                        .pixels_fit(pixels, SurfaceFit::Fill),
                );
        } else {
            target = target.child(
                el().key("logo-image")
                    .w_full()
                    .h_full()
                    .layer_opacity(live_logo_op.clamp(0.05, 1.0))
                    .rotate(s.settings.logo.rotation_deg.to_radians())
                    .pixels_fit(pixels, SurfaceFit::Fill),
            );
        }
        let target = if show_logo_border {
            logo_target(target, rect, p.accent)
        } else {
            target
        };
        frame = frame.child(target);
    }

    // Secondary / Extra Watermark Layers (L2, L3, ...) rendered live in exact FFmpeg coordinates!
    let stage_dur = s.effective_duration_s();
    for (ei, ex) in s.settings.extra_logos.iter().enumerate() {
        let ex_op = ex.opacity_at(s.player_time_s, stage_dur);
        if !ex.visible_at(s.player_time_s) || ex_op <= 0.01 {
            continue;
        }
        let ex_path = ex.logo_path.trim();
        let px_pair: Option<(&rune::Pixels, f32)> = s
            .extra_logo_pixels
            .get(ex_path)
            .map(|(px, asp)| (px, *asp))
            .or_else(|| {
                if ex_path == s.settings.logo.logo_path.trim() {
                    s.logo_pixels.as_ref().map(|px| (px, s.logo_aspect))
                } else {
                    None
                }
            });
        if let Some((pixels, asp)) = px_pair {
            let (x, y, w, h) = ex.resolve_rect(vw, vh, asp);
            let mut layer = el().key(format!("{key_prefix}-extra-logo-{ei}")).pin_frac(
                Some((x as f32 / vw_f).clamp(0.0, 0.985)),
                Some((y as f32 / vh_f).clamp(0.0, 0.985)),
                Some((1.0 - (x + w as i32) as f32 / vw_f).clamp(0.0, 0.985)),
                Some((1.0 - (y + h as i32) as f32 / vh_f).clamp(0.0, 0.985)),
            );
            if let Some((r, g, b)) = ex.resolved_backing_rgb() {
                layer = layer
                    .layer_opacity(ex.fade_multiplier_at(s.player_time_s, stage_dur))
                    .fill(ui::rgb(r, g, b))
                    .rotate(ex.rotation_deg.to_radians())
                    .child(
                        el().w_full()
                            .h_full()
                            .layer_opacity(ex.base_opacity())
                            .pixels_fit(pixels, SurfaceFit::Fill),
                    );
            } else {
                layer = layer.child(
                    el().w_full()
                        .h_full()
                        .layer_opacity(ex_op.clamp(0.05, 1.0))
                        .rotate(ex.rotation_deg.to_radians())
                        .pixels_fit(pixels, SurfaceFit::Fill),
                );
            }
            frame = frame.child(layer);
        }
    }

    // Live .ASS Subtitle Preview Overlay (shared with the Studio Monitor; parity with the
    // burned `write_ass_for_track` output — style, words, live editor text & effects).
    let preview_unit = ((p.sz(base_height) - 20.0).max(60.0) / 1080.0).max(0.05);
    let canvas_accent = (show_fx_badge && s.ass_canvas_tool.is_some()).then_some(p.accent);
    if let Some(accent) = canvas_accent
        && let Some(gesture) = &s.ass_canvas_drag
    {
        if gesture.snap[0] {
            frame = frame.child(
                el().key("subtitle-guide-x")
                    .pin_frac(Some(0.5), Some(0.0), None, Some(0.0))
                    .w(1.0)
                    .fill(accent),
            );
        }
        if gesture.snap[1] {
            frame = frame.child(
                el().key("subtitle-guide-y")
                    .pin_frac(Some(0.0), Some(0.5), Some(0.0), None)
                    .h(1.0)
                    .fill(accent),
            );
        }
    }
    let sub_overlay = subtitle_overlay(
        s,
        &SubtitleOverlayCfg {
            key: "wysiwyg-sub-overlay",
            unit: preview_unit,
            preview_music_override,
            preview_bilingual_override,
            sample_when_empty: show_fx_badge,
            show_fx_badge,
            canvas_accent,
        },
    );
    if show_fx_badge && s.ass_show_safe_guides {
        // Broadcast Action Safe (90% / 5% inset) & Title Safe (80% / 10% inset) + Center Crosshair
        frame = frame
            .child(
                el().key("safe-action-box")
                    .pin_frac(Some(0.05), Some(0.05), Some(0.05), Some(0.05))
                    .border(1.0, ui::rgba(56, 189, 248, 0.45)),
            )
            .child(
                el().key("safe-title-box")
                    .pin_frac(Some(0.10), Some(0.10), Some(0.10), Some(0.10))
                    .border(1.0, ui::rgba(250, 204, 21, 0.55)),
            )
            .child(
                el().key("safe-center-x")
                    .pin_frac(Some(0.5), Some(0.0), None, Some(0.0))
                    .w(1.0)
                    .fill(ui::rgba(255, 255, 255, 0.16)),
            )
            .child(
                el().key("safe-center-y")
                    .pin_frac(Some(0.0), Some(0.5), Some(0.0), None)
                    .h(1.0)
                    .fill(ui::rgba(255, 255, 255, 0.16)),
            );
    }
    if let Some(pinned_sub) = sub_overlay.overlay {
        frame = frame.child(pinned_sub);
    }
    if let Some(label) = sub_overlay.fx_badge {
        frame = frame.child(
            el().key(format!("{key_prefix}-fx-badge"))
                .pin_frac(Some(0.012), Some(0.02), None, None)
                .child(ui::badge(p, label, BadgeVariant::Accent)),
        );
    }

    el().key(format!("{key_prefix}-stage"))
        .w_full()
        .h(p.sz(base_height))
        .padding(10.0)
        .center()
        .radius(p.r_md)
        .fill(stage_bg)
        .border(1.0, p.border)
        .clip_rounded(p.r_md)
        .child(frame)
}
