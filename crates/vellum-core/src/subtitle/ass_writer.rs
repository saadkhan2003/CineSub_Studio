use super::ass_render;
use super::parsers::strip_ass_tags;
use super::{
    ASS_LINE_CHAR_TOLERANCE, AssBorderStyle, AssEffect, AssStyleConfig, AssTextTransform,
    BurnTrackMode, TranscriptSegment, active_max_words_per_line, ass_limits, format_ass_ts,
};
use anyhow::{Context, Result};
use std::io::Write;
use std::path::Path;

pub fn write_ass(
    segments: &[TranscriptSegment],
    path: &Path,
    bilingual: bool,
    max_chars: usize,
) -> Result<()> {
    write_ass_styled(
        segments,
        path,
        bilingual,
        max_chars,
        &AssStyleConfig::default(),
    )
}

/// Writes cinema-styled SubStation Alpha (`.ass`) subtitles with full ASSA styling,
/// 9-point alignment, Opaque Box or Outline border style, Actor tags, and override effects.
pub fn write_ass_styled(
    segments: &[TranscriptSegment],
    path: &Path,
    bilingual: bool,
    max_chars: usize,
    style: &AssStyleConfig,
) -> Result<()> {
    let track = if bilingual {
        BurnTrackMode::Bilingual
    } else {
        BurnTrackMode::OriginalOnly
    };
    write_ass_for_track(segments, path, track, max_chars, style)
}

/// Writes styled `.ass` subtitles for an explicit track (`OriginalOnly`, `TranslatedOnly`, or `Bilingual`).
pub fn write_ass_for_track(
    segments: &[TranscriptSegment],
    path: &Path,
    track: BurnTrackMode,
    max_chars: usize,
    style: &AssStyleConfig,
) -> Result<()> {
    let script = build_ass_script(segments, track, max_chars, style)?;
    crate::platform::atomic_write(path, script)
        .with_context(|| format!("Cannot write {}", path.display()))
}

struct AssEvent {
    cue_id: usize,
    box_group_id: usize,
    start: i64,
    end: i64,
    style: &'static str,
    actor: String,
    text: String,
    balanced: Option<String>,
    fitted_scale: Option<f32>,
    effect: AssEffect,
    line_offset_y: i32,
}

pub(super) fn build_ass_script(
    segments: &[TranscriptSegment],
    track: BurnTrackMode,
    max_chars: usize,
    style: &AssStyleConfig,
) -> Result<Vec<u8>> {
    build_ass_script_with_words(
        segments,
        track,
        max_chars,
        active_max_words_per_line(),
        style,
    )
}

fn build_ass_script_with_words(
    segments: &[TranscriptSegment],
    track: BurnTrackMode,
    max_chars: usize,
    max_words: usize,
    style: &AssStyleConfig,
) -> Result<Vec<u8>> {
    let mut normalized = style.clone();
    normalized.clamp_numbers();
    let style = &normalized;
    let wrap = max_chars.clamp(24, 96);
    let mut events = Vec::with_capacity(segments.len());
    for (cue_id, seg) in segments.iter().enumerate() {
        let actor = seg
            .actor
            .as_deref()
            .unwrap_or("")
            .replace([',', '\n', '\r'], " ");
        let body = match track {
            BurnTrackMode::TranslatedOnly => {
                let Some(translation) = seg
                    .translation
                    .as_deref()
                    .filter(|text| !text.trim().is_empty())
                else {
                    continue;
                };
                translation
            }
            _ => &seg.text,
        };
        let (text, balanced) = ass_event_text(
            body,
            wrap,
            max_words,
            seg.is_music && style.music_notes_wrap,
            style.single_line,
            style.text_transform,
        );
        let group_orig = events.len();
        events.push(AssEvent {
            cue_id,
            box_group_id: group_orig,
            start: seg.start_ms,
            end: seg.end_ms,
            style: if seg.is_music { "Music" } else { "Default" },
            actor: actor.clone(),
            text,
            balanced,
            fitted_scale: None,
            effect: style.effect,
            line_offset_y: 0,
        });
        if track == BurnTrackMode::Bilingual {
            if let Some(tr) = seg.translation.as_deref().filter(|t| !t.trim().is_empty()) {
                let (text, balanced) = ass_event_text(
                    tr,
                    (wrap + 4).min(100),
                    max_words,
                    seg.is_music && style.music_notes_wrap,
                    style.single_line,
                    style.text_transform,
                );
                let group_tr = events.len();
                events.push(AssEvent {
                    cue_id,
                    box_group_id: group_tr,
                    start: seg.start_ms,
                    end: seg.end_ms,
                    style: "Translation",
                    actor,
                    text,
                    balanced,
                    fitted_scale: None,
                    effect: if matches!(
                        style.effect,
                        AssEffect::Fade | AssEffect::BlurGlow | AssEffect::SlideUp
                    ) {
                        style.effect
                    } else {
                        AssEffect::None
                    },
                    line_offset_y: 0,
                });
            }
        }
    }

    // Music glyphs have a taller silhouette than the connected Nastaleeq text.
    // Size the glyphs independently before measuring so the box fits the final line.
    if is_nastaleeq_font(&style.font_name) {
        for event in &mut events {
            if !segments[event.cue_id].is_music {
                continue;
            }
            let font_size = ass_event_font_size(style, event.style);
            let note_size = (font_size * 72 / 100).max(1);
            let note = format!(r"{{\fs{note_size}}}♪{{\fs}}");
            event.text = event.text.replace('♪', &note);
            if let Some(text) = &mut event.balanced {
                *text = text.replace('♪', &note);
            }
        }
    }

    let layout_fitted = fit_ass_event_widths(&mut events, style)?;
    let wrap_tag = if layout_fitted || style.single_line {
        r"\q2"
    } else {
        ""
    };

    // Apply custom multi-line spacing (`line_spacing_px != 0`) by measuring libass's exact
    // native line advance and splitting wrapped cues into positioned single-line sub-events.
    if style.line_spacing_px != 0 && !style.single_line {
        apply_custom_line_spacing(&mut events, style, wrap_tag)?;
    }

    let has_box = style.border_style.is_box();
    let offset = style.position_offset();
    if has_box
        || offset != (0, 0)
        || style.line_spacing_px != 0
        || style.effect == AssEffect::SlideUp
    {
        let mut measuring = box_text_style(style);
        measuring.angle = 0.0;
        let mut layout = ass_header(&measuring)?;
        for (i, event) in events.iter().enumerate() {
            let position = box_text_position(style, event, (0, 0));
            let scale = ass_scale_tag(event);
            ass_dialogue(
                &mut layout,
                0,
                i as i64 * 1000,
                (i as i64 + 1) * 1000,
                event.style,
                "",
                &format!("{position}{{{wrap_tag}{scale}}}"),
                &event.text,
            )?;
        }
        if let Ok(bounds) =
            ass_render::measure(layout, (0..events.len()).map(|i| i as i64 * 1000), ASS_SIZE)
        {
            let mut script = if has_box {
                ass_header(&box_text_style(style))?
            } else {
                ass_header(style)?
            };
            let extra_tags = if has_box {
                let mut t = style.transform_override_tags();
                if style.edge_blur > 0 {
                    t.push_str(&format!("\\be{}", style.edge_blur));
                }
                if style.text_outline_in_box
                    && (style.shadow_x.abs() > 0.05 || style.shadow_y.abs() > 0.05)
                {
                    t.push_str(&format!(
                        "\\xshad{:.1}\\yshad{:.1}",
                        style.shadow_x, style.shadow_y
                    ));
                }
                t
            } else {
                style.style_override_tags()
            };
            let mut i = 0;
            while i < events.len() {
                let first = &events[i];
                let mut end = i + 1;
                let mut rect = bounds[i];
                while let Some(next) = events.get(end) {
                    let same_group = next.box_group_id == first.box_group_id
                        || (style.border_style == AssBorderStyle::UnifiedBox
                            && next.cue_id == first.cue_id);
                    if !same_group {
                        break;
                    }
                    if let Some(second) = bounds[end] {
                        if let Some(total) = &mut rect {
                            total.include(second);
                        } else {
                            rect = Some(second);
                        }
                    }
                    end += 1;
                }
                let correction = rect.map_or((0, 0), |mut rect| {
                    rect.left += offset.0;
                    rect.right += offset.0;
                    rect.top += offset.1;
                    rect.bottom += offset.1;
                    keep_subtitle_on_screen(rect, style)
                });
                let shift = (offset.0 + correction.0, offset.1 + correction.1);
                if has_box && let Some(rect) = rect {
                    write_box_art(&mut script, style, first, rect, shift)?;
                }
                for event in &events[i..end] {
                    let pos_tag = ass_event_position(style, event, shift);
                    write_ass_text(
                        &mut script,
                        style,
                        event,
                        &format!("{pos_tag}{{{wrap_tag}{extra_tags}}}"),
                        if has_box { 3 } else { 0 },
                    )?;
                }
                i = end;
            }
            return Ok(script);
        }
    }

    let mut script = ass_header(style)?;
    let tags = format!("{wrap_tag}{}", style.style_override_tags());
    let overrides = if tags.is_empty() {
        String::new()
    } else {
        format!("{{{tags}}}")
    };
    for event in &events {
        // Keep the animation when libass is unavailable to measure cue bounds.
        let position = if event.effect == AssEffect::SlideUp || offset != (0, 0) {
            ass_event_position(style, event, offset)
        } else {
            String::new()
        };
        write_ass_text(
            &mut script,
            style,
            event,
            &format!("{position}{overrides}"),
            0,
        )?;
    }
    Ok(script)
}

const ASS_SIZE: (i32, i32) = (1920, 1080);

fn ass_event_position(style: &AssStyleConfig, event: &AssEvent, shift: (i32, i32)) -> String {
    if event.effect == AssEffect::SlideUp {
        let (ax, ay) = box_text_anchor(style, event);
        let (tx, ty) = (ax + shift.0, ay + shift.1);
        let slide_ms = style.fade_in_ms.clamp(120, 420);
        format!("{{\\move({tx},{},{tx},{ty},0,{slide_ms})}}", ty + 26)
    } else {
        box_text_position(style, event, shift)
    }
}

fn apply_text_transform_preserving_tags(input: &str, tf: AssTextTransform) -> String {
    if tf == AssTextTransform::None {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let mut in_brace = false;
    let mut in_angle = false;
    let mut word_start = true;
    for ch in input.chars() {
        match ch {
            '{' => {
                in_brace = true;
                out.push(ch);
            }
            '}' => {
                in_brace = false;
                out.push(ch);
            }
            '<' if !in_brace => {
                in_angle = true;
                out.push(ch);
            }
            '>' if in_angle => {
                in_angle = false;
                out.push(ch);
            }
            _ if in_brace || in_angle => out.push(ch),
            _ => match tf {
                AssTextTransform::None => out.push(ch),
                AssTextTransform::Uppercase => {
                    for u in ch.to_uppercase() {
                        out.push(u);
                    }
                }
                AssTextTransform::Lowercase => {
                    for l in ch.to_lowercase() {
                        out.push(l);
                    }
                }
                AssTextTransform::TitleCase => {
                    if ch.is_whitespace() || matches!(ch, '-' | '"' | '“' | '(' | '[') {
                        word_start = true;
                        out.push(ch);
                    } else if word_start {
                        for u in ch.to_uppercase() {
                            out.push(u);
                        }
                        word_start = false;
                    } else {
                        for l in ch.to_lowercase() {
                            out.push(l);
                        }
                    }
                }
            },
        }
    }
    out
}

fn ass_event_text(
    body: &str,
    max_chars: usize,
    max_words: usize,
    music: bool,
    single_line: bool,
    transform: AssTextTransform,
) -> (String, Option<String>) {
    // Vellum lays out at most two rows per language track. Words/chars guide the break
    // instead of forcing extra rows if a sentence exceeds those targets.
    let body = body
        .replace(['\r', '\n'], " ")
        .replace(r"\N", " ")
        .replace(r"\n", " ");
    let body = apply_text_transform_preserving_tags(&body, transform);
    let decorated = if music {
        format!("♪ {} ♪", body.trim_matches(|c| c == '♪' || c == ' '))
    } else {
        body
    };
    let words: Vec<&str> = decorated.split_whitespace().collect();
    let unwrapped = words.join(" ");
    let encode = |text: &str| {
        embed_rtl_if_needed(
            &text
                .replace('\n', r"\N")
                .replace("<i>", r"{\i1}")
                .replace("</i>", r"{\i}")
                .replace("<b>", r"{\b1}")
                .replace("</b>", r"{\b}")
                .replace("<u>", r"{\u1}")
                .replace("</u>", r"{\u}"),
        )
    };
    if single_line {
        return (encode(&unwrapped), None);
    }
    let display_width = |word: &str| {
        strip_ass_tags(word)
            .replace("<i>", "")
            .replace("</i>", "")
            .replace("<b>", "")
            .replace("</b>", "")
            .replace("<u>", "")
            .replace("</u>", "")
            .chars()
            .count()
    };
    let lengths: Vec<usize> = words.iter().map(|word| display_width(word)).collect();
    let total: usize = lengths.iter().sum::<usize>() + words.len().saturating_sub(1);
    let mut left = 0usize;
    let split = (1..words.len())
        .map(|i| {
            left += lengths[i - 1] + usize::from(i > 1);
            let right = total - left - 1;
            let score = left.abs_diff(right) * 4 + i.abs_diff(words.len() - i) * 2;
            let overflow = (left.saturating_sub(max_chars) + right.saturating_sub(max_chars)) * 3
                + (i.saturating_sub(max_words) + (words.len() - i).saturating_sub(max_words)) * 2;
            let after_pause = words[i - 1]
                .trim_end_matches(['>', '"', '»'])
                .ends_with([',', ';', '،', '؛', '.', '۔', '?', '؟', '!']);
            let score = score as i64 + overflow as i64 - if after_pause { 8 } else { 0 };
            (i, score)
        })
        .min_by_key(|&(_, score)| score)
        .map(|(i, _)| i);
    let balanced = split.map(|i| {
        encode(&format!(
            "{}\n{}",
            words[..i].join(" "),
            words[i..].join(" ")
        ))
    });
    // Let the libass width probe decide close calls. Longer lines still wrap at
    // the user's reading targets even when a small font could fit them onscreen.
    if (total > max_chars + ASS_LINE_CHAR_TOLERANCE || words.len() > max_words)
        && let Some(two_lines) = balanced
    {
        (two_lines, None)
    } else {
        (encode(&unwrapped), balanced)
    }
}

fn ass_scale_tag(event: &AssEvent) -> String {
    event
        .fitted_scale
        .map_or_else(String::new, |scale| format!(r"\fscx{scale:.2}"))
}

fn fit_ass_event_widths(events: &mut [AssEvent], style: &AssStyleConfig) -> Result<bool> {
    if events.is_empty() {
        return Ok(true);
    }
    // The probe shares libass's font shaping with the actual burn. A wide canvas prevents
    // normal-sized text from clipping while its unwrapped width is being measured.
    const PROBE_SIZE: (i32, i32) = (8192, ASS_SIZE.1);
    let mut measuring = box_text_style(style);
    measuring.angle = 0.0;
    let decoration = if style.border_style.is_box() {
        style.box_pad_x as f32 + style.box_border_px
    } else {
        style.outline_width
    };
    let available =
        (ASS_SIZE.0 as f32 - (style.margin_l + style.margin_r) as f32 - decoration * 2.0 - 8.0)
            .max(64.0);

    let probe = |texts: &[(usize, &str)]| -> Result<Vec<f32>> {
        let mut script = ass_header_at_width(&measuring, PROBE_SIZE.0)?;
        let mut factors = Vec::with_capacity(texts.len());
        for (i, (event_id, text)) in texts.iter().enumerate() {
            // Downscale unusually long inputs on the probe only, then recover native width.
            let estimate =
                text.chars().count() as f32 * style.font_size as f32 * 2.0 * style.scale_x as f32
                    / 100.0;
            let factor = (7200.0 / estimate.max(1.0)).min(1.0);
            factors.push(factor);
            let center = PROBE_SIZE.0 / 2;
            let tags = format!(
                r"{{\q2\an8\pos({center},0)\fscx{:.3}}}",
                style.scale_x as f32 * factor
            );
            ass_dialogue(
                &mut script,
                0,
                i as i64 * 1000,
                (i as i64 + 1) * 1000,
                events[*event_id].style,
                "",
                &tags,
                text,
            )?;
        }
        let measured = ass_render::measure(
            script,
            (0..texts.len()).map(|i| i as i64 * 1000),
            PROBE_SIZE,
        )?;
        Ok(measured
            .into_iter()
            .zip(factors)
            .map(|(rect, factor)| rect.map_or(0.0, |r| (r.right - r.left) as f32 / factor))
            .collect())
    };

    let text: Vec<_> = events
        .iter()
        .enumerate()
        .map(|(i, event)| (i, event.text.as_str()))
        .collect();
    let Ok(mut widths) = probe(&text) else {
        // Leave native word wrapping enabled when there is no local libass to measure glyphs.
        return Ok(false);
    };
    let alternatives: Vec<_> = events
        .iter()
        .enumerate()
        .filter_map(|(i, event)| {
            (widths[i] > available)
                .then(|| event.balanced.as_deref().map(|text| (i, text)))
                .flatten()
        })
        .collect();
    if !alternatives.is_empty()
        && let Ok(alternative_widths) = probe(&alternatives)
    {
        let better: Vec<_> = alternatives
            .iter()
            .zip(alternative_widths)
            .filter_map(|(&(i, _), width)| (width > 0.0 && width < widths[i]).then_some((i, width)))
            .collect();
        for (i, width) in better {
            if let Some(text) = events[i].balanced.take() {
                events[i].text = text;
                widths[i] = width;
            }
        }
    }
    for (event, width) in events.iter_mut().zip(widths) {
        if width > available {
            event.fitted_scale = Some(style.scale_x as f32 * available / (width + 3.0));
        }
    }
    Ok(true)
}

pub(super) fn box_text_style(style: &AssStyleConfig) -> AssStyleConfig {
    if style.text_outline_in_box {
        AssStyleConfig {
            border_style: AssBorderStyle::OutlineAndShadow,
            ..style.clone()
        }
    } else {
        AssStyleConfig {
            border_style: AssBorderStyle::OutlineAndShadow,
            outline_width: 0.0,
            shadow_depth: 0.0,
            shadow_x: 0.0,
            shadow_y: 0.0,
            blur: 0.0,
            ..style.clone()
        }
    }
}

fn box_text_anchor(style: &AssStyleConfig, event: &AssEvent) -> (i32, i32) {
    // Cue-level Top (and other ASS alignment overrides) change the drawing anchor too.
    let alignment = event
        .text
        .split('{')
        .skip(1)
        .filter_map(|block| block.split_once('}').map(|(tags, _)| tags))
        .find_map(|tags| tags.split(r"\an").nth(1)?.chars().next()?.to_digit(10))
        .filter(|alignment| (1..=9).contains(alignment))
        .unwrap_or(u32::from(style.alignment.ass_num())) as i32
        - 1;
    let ml = style.margin_l as i32;
    let mr = style.margin_r as i32;
    let mut mv = style.margin_v as i32;
    let track_step = (style.font_size as i32 + style.bilingual_gap_px).max(12);
    let tr_step =
        (ass_event_font_size(style, "Translation") as i32 + style.bilingual_gap_px).max(12);
    if event.style == "Translation" && !style.translation_below {
        mv += track_step;
    } else if event.style != "Translation" && style.translation_below && event.style != "Box" {
        // When user flips Translation below Original, lift Original only when bilingual is active
        // (handled cleanly via MarginV below when bilingual; keep single-track anchored normally).
    }
    let x = match alignment % 3 {
        0 => ml,
        1 => ASS_SIZE.0 / 2 + (ml - mr) / 2,
        _ => ASS_SIZE.0 - mr,
    };
    let y = match alignment / 3 {
        0 => {
            if event.style == "Translation" && style.translation_below {
                (ASS_SIZE.1 - style.margin_v as i32 + tr_step).min(ASS_SIZE.1 - 8)
            } else {
                ASS_SIZE.1 - mv
            }
        }
        1 if event.style == "Translation" => {
            if style.translation_below {
                ASS_SIZE.1 / 2 + track_step
            } else {
                ASS_SIZE.1 / 2 - tr_step
            }
        }
        1 => ASS_SIZE.1 / 2,
        _ => {
            if event.style == "Translation" && style.translation_below {
                (style.margin_v as i32 - tr_step).max(8)
            } else {
                mv
            }
        }
    } + event.line_offset_y;
    (x, y)
}

/// Splits multi-line (`\N`) events into individually positioned lines whose vertical step
/// equals `(libass_native_step + style.line_spacing_px).max(16)`. Negative values cleanly
/// tighten the wide inter-line gap of Nastaleeq / tall script fonts with zero jump at 0.
fn apply_custom_line_spacing(
    events: &mut Vec<AssEvent>,
    style: &AssStyleConfig,
    wrap_tag: &str,
) -> Result<()> {
    let multiline_indices: Vec<usize> = events
        .iter()
        .enumerate()
        .filter(|(_, ev)| ev.text.contains(r"\N"))
        .map(|(i, _)| i)
        .collect();
    if multiline_indices.is_empty() {
        return Ok(());
    }

    // Measure (combined, first_line, last_line) per multi-line event in one libass pass
    let mut measuring = box_text_style(style);
    measuring.angle = 0.0;
    let mut probe = ass_header(&measuring)?;
    let mut probe_count = 0usize;
    for &idx in &multiline_indices {
        let ev = &events[idx];
        let lines: Vec<&str> = ev.text.split(r"\N").collect();
        let first_line = lines.first().copied().unwrap_or("");
        let last_line = lines.last().copied().unwrap_or("");
        let pos = box_text_position(style, ev, (0, 0));
        let scale = ass_scale_tag(ev);
        let tags = format!("{pos}{{{wrap_tag}{scale}}}");
        for sample in [ev.text.as_str(), first_line, last_line] {
            ass_dialogue(
                &mut probe,
                0,
                probe_count as i64 * 1000,
                (probe_count as i64 + 1) * 1000,
                ev.style,
                "",
                &tags,
                sample,
            )?;
            probe_count += 1;
        }
    }
    let measured =
        ass_render::measure(probe, (0..probe_count).map(|i| i as i64 * 1000), ASS_SIZE).ok();

    let fallback_step = ((style.font_size as f32) * 0.85).round().max(24.0) as i32;
    let mut steps: std::collections::HashMap<usize, i32> = std::collections::HashMap::new();
    for (mi, &ev_idx) in multiline_indices.iter().enumerate() {
        let ev = &events[ev_idx];
        let lines: Vec<&str> = ev.text.split(r"\N").collect();
        let gaps = (lines.len().saturating_sub(1)).max(1) as i32;
        let v_align = (style.alignment.ass_num().saturating_sub(1)) / 3;
        let natural = measured.as_ref().and_then(|b| {
            let comb = b[mi * 3]?;
            let first = b[mi * 3 + 1]?;
            let last = b[mi * 3 + 2]?;
            let raw = match v_align {
                0 => (first.top - comb.top) / gaps,
                2 => (comb.bottom - last.bottom) / gaps,
                _ => ((comb.bottom - comb.top) - (first.bottom - first.top)) / gaps,
            };
            (raw > 12).then_some(raw)
        });
        let step = (natural.unwrap_or(fallback_step) + style.line_spacing_px).max(16);
        steps.insert(ev_idx, step);
    }

    let mut expanded = Vec::with_capacity(events.len() + multiline_indices.len());
    for (idx, ev) in std::mem::take(events).into_iter().enumerate() {
        let Some(&step) = steps.get(&idx) else {
            expanded.push(ev);
            continue;
        };
        let lines: Vec<String> = ev.text.split(r"\N").map(|s| s.to_string()).collect();
        let n = lines.len();
        let v_align = (style.alignment.ass_num().saturating_sub(1)) / 3;
        for (li, line_text) in lines.into_iter().enumerate() {
            let dy = match v_align {
                0 => -((n - 1 - li) as i32 * step),
                2 => (li as i32) * step,
                _ => ((li as f32 - (n as f32 - 1.0) * 0.5) * step as f32).round() as i32,
            };
            expanded.push(AssEvent {
                cue_id: ev.cue_id,
                box_group_id: ev.box_group_id,
                start: ev.start,
                end: ev.end,
                style: ev.style,
                actor: ev.actor.clone(),
                text: line_text,
                balanced: None,
                fitted_scale: ev.fitted_scale,
                effect: ev.effect,
                line_offset_y: ev.line_offset_y + dy,
            });
        }
    }
    *events = expanded;
    Ok(())
}

fn box_text_position(style: &AssStyleConfig, event: &AssEvent, (dx, dy): (i32, i32)) -> String {
    let (x, y) = box_text_anchor(style, event);
    format!("{{\\pos({},{})}}", x + dx, y + dy)
}

fn keep_subtitle_on_screen(rect: ass_render::Bounds, style: &AssStyleConfig) -> (i32, i32) {
    fn shift(start: i32, end: i32, limit: i32) -> i32 {
        if end - start > limit {
            0
        } else if start < 0 {
            -start
        } else {
            (limit - end).min(0)
        }
    }
    let (px, py) = if style.border_style.is_box() {
        let border = style.box_border_px.ceil() as i32;
        (
            style.box_pad_x as i32 + border,
            style.box_pad_y as i32 + border,
        )
    } else {
        let outline = style.outline_width.ceil() as i32;
        (outline, outline)
    };
    (
        shift(rect.left - px, rect.right + px, ASS_SIZE.0),
        shift(rect.top - py, rect.bottom + py, ASS_SIZE.1),
    )
}

fn write_ass_text(
    w: &mut Vec<u8>,
    style: &AssStyleConfig,
    event: &AssEvent,
    tags: &str,
    base_layer: u8,
) -> Result<()> {
    let layer = base_layer + u8::from(event.style == "Translation");
    let duration = event.end - event.start;
    let fi = style.fade_in_ms;
    let fo = style.fade_out_ms;
    let text = if event.effect == AssEffect::PopIn {
        let x = event.fitted_scale.unwrap_or(style.scale_x as f32);
        let y = style.scale_y as f32;
        let pop_ms = fi.clamp(80, 320);
        format!(
            "{{\\fscx{:.2}\\fscy{:.2}\\t(0,{pop_ms},\\fscx{x}\\fscy{y})\\fad({},{fo})}}{}",
            x * 0.86,
            y * 0.86,
            fi.min(120),
            event.text
        )
    } else if event.effect == AssEffect::BlurGlow {
        let blur = style.blur.max(2.0);
        format!("{{\\blur{blur:.1}\\fad({fi},{fo})}}{}", event.text)
    } else if event.effect == AssEffect::SlideUp {
        format!("{{\\fad({fi},{fo})}}{}", event.text)
    } else {
        apply_ass_effect(&event.text, duration, event.effect, style)
    };
    let scale = ass_scale_tag(event);
    let scale = if event.effect == AssEffect::PopIn || scale.is_empty() {
        String::new()
    } else {
        format!("{{{scale}}}")
    };
    let blur = if base_layer != 0 && style.blur > 0.05 && event.effect != AssEffect::BlurGlow {
        format!("{{\\blur{:.1}}}", style.blur)
    } else {
        String::new()
    };
    let speaker_color =
        if style.color_code_speakers && event.style != "Music" && !event.actor.trim().is_empty() {
            crate::speaker::speaker_ass_color_tag(&event.actor)
        } else {
            String::new()
        };
    ass_dialogue(
        w,
        layer,
        event.start,
        event.end,
        event.style,
        &event.actor,
        tags,
        &format!("{scale}{blur}{speaker_color}{text}"),
    )
}

#[allow(clippy::too_many_arguments)]
fn ass_dialogue(
    w: &mut Vec<u8>,
    layer: u8,
    start: i64,
    end: i64,
    style: &str,
    actor: &str,
    tags: &str,
    text: &str,
) -> Result<()> {
    writeln!(
        w,
        "Dialogue: {layer},{},{},{style},{actor},0,0,0,,{tags}{text}",
        format_ass_ts(start),
        format_ass_ts(end)
    )?;
    Ok(())
}

fn is_nastaleeq_font(font: &str) -> bool {
    let name = font.to_ascii_lowercase();
    name.contains("nastaleeq") || name.contains("nastaliq")
}

fn ass_event_font_size(style: &AssStyleConfig, name: &str) -> u32 {
    match name {
        "Music" => style
            .font_size
            .saturating_sub(2)
            .max(*ass_limits::FONT_SIZE.start()),
        "Translation" => {
            let pct = style.translation_scale_pct.clamp(50, 130);
            ((style.font_size * pct + 50) / 100)
                .clamp(*ass_limits::FONT_SIZE.start(), *ass_limits::FONT_SIZE.end())
        }
        _ => style.font_size,
    }
}

pub(super) fn ass_header(style: &AssStyleConfig) -> Result<Vec<u8>> {
    ass_header_at_width(style, ASS_SIZE.0)
}

fn ass_header_at_width(style: &AssStyleConfig, width: i32) -> Result<Vec<u8>> {
    let mut w = Vec::new();
    let font = if style.font_name.trim().is_empty() {
        "DejaVu Sans"
    } else {
        style.font_name.trim()
    };
    let fsize = style.font_size;
    let msize = ass_event_font_size(style, "Music");
    let tsize = ass_event_font_size(style, "Translation");
    // Jameel Noori Nastaleeq / Noto Nastaliq Urdu ship Regular-only TTFs on Linux; requesting
    // Bold=-1 (weight 700) causes libass/fontconfig to reject Nastaleeq and fall back to NotoSans-Bold!
    let is_nastaleeq = is_nastaleeq_font(font);
    let bold_flag = if style.bold && !is_nastaleeq { -1 } else { 0 };
    let italic_flag = if style.italic { -1 } else { 0 };
    let under_flag = if style.underline { -1 } else { 0 };
    let strike_flag = if style.strikeout { -1 } else { 0 };
    let music_italic = if style.music_italic_gold {
        -1
    } else {
        italic_flag
    };
    let primary_ass = style.resolved_primary_ass();
    let secondary_ass = style.resolved_karaoke_secondary_ass();
    let tr_color = style.resolved_translation_ass();
    let music_color = if style.music_italic_gold {
        style.resolved_music_ass()
    } else {
        primary_ass.clone()
    };
    // Portable fallback for machines with only a standalone FFmpeg binary.
    let (border_style, outline_ass, back_ass) = if style.border_style.is_box() {
        (4, "&HFF000000".to_owned(), style.resolved_back_ass())
    } else {
        (1, style.resolved_outline_ass(), style.resolved_shadow_ass())
    };
    let align = style.alignment.ass_num();
    let ml = style.margin_l;
    let mr = style.margin_r;
    let mv = style.margin_v;
    let tr_mv = (mv as i32 + fsize as i32 + style.bilingual_gap_px).max(0) as u32;
    let sx = style.scale_x;
    let sy = style.scale_y;
    let sp = style.spacing;
    let ang = style.angle;
    let outline = style.outline_width;
    let shadow = style.shadow_depth;

    writeln!(w, "[Script Info]")?;
    writeln!(w, "Title: Vellum Subtitles")?;
    writeln!(w, "ScriptType: v4.00+")?;
    writeln!(w, "PlayResX: {width}")?;
    writeln!(w, "PlayResY: 1080")?;
    writeln!(w, "WrapStyle: 0")?;
    writeln!(w, "ScaledBorderAndShadow: yes\n")?;
    writeln!(w, "[V4+ Styles]")?;
    writeln!(
        w,
        "Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding"
    )?;
    writeln!(
        w,
        "Style: Default,{font},{fsize},{primary_ass},{secondary_ass},{outline_ass},{back_ass},{bold_flag},{italic_flag},{under_flag},{strike_flag},{sx},{sy},{sp:.1},{ang:.1},{border_style},{outline:.1},{shadow:.1},{align},{ml},{mr},{mv},1"
    )?;
    writeln!(
        w,
        "Style: Music,{font},{msize},{music_color},{secondary_ass},{outline_ass},{back_ass},0,{music_italic},{under_flag},{strike_flag},{sx},{sy},{sp:.1},{ang:.1},{border_style},{outline:.1},{shadow:.1},{align},{ml},{mr},{mv},1"
    )?;
    writeln!(
        w,
        "Style: Translation,{font},{tsize},{tr_color},{secondary_ass},{outline_ass},{back_ass},0,0,0,0,{sx},{sy},{sp:.1},{ang:.1},{border_style},{:.1},{shadow:.1},{align},{ml},{mr},{tr_mv},1\n",
        (outline * 0.9).max(0.0),
    )?;
    writeln!(
        w,
        "Style: Box,sans-serif,20,&H00000000,&H00000000,&H00000000,&HFF000000,0,0,0,0,100,100,0,0,1,0,0,7,0,0,0,1"
    )?;
    writeln!(w, "[Events]")?;
    writeln!(
        w,
        "Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text"
    )?;

    Ok(w)
}

fn write_box_art(
    script: &mut Vec<u8>,
    style: &AssStyleConfig,
    event: &AssEvent,
    rect: ass_render::Bounds,
    shift: (i32, i32),
) -> Result<()> {
    let px = style.box_pad_x as i32;
    let py = style.box_pad_y as i32;
    let (x, y, w, h) = if style.box_full_width {
        let bx = style.margin_l as i32 + shift.0;
        let bw = (ASS_SIZE.0 - (style.margin_l + style.margin_r) as i32).max(64);
        let by = rect.top - py + shift.1;
        let bh = rect.bottom - rect.top + py * 2;
        (bx, by, bw, bh)
    } else {
        (
            rect.left - px + shift.0,
            rect.top - py + shift.1,
            rect.right - rect.left + px * 2,
            rect.bottom - rect.top + py * 2,
        )
    };
    let r = (style.box_radius as i32).min(w / 2).min(h / 2);
    let path = rounded_rectangle(w, h, r);
    let (ax, ay) = box_text_anchor(style, event);
    let (ax, ay) = (ax + shift.0, ay + shift.1);
    let angle = style.angle;
    let fi = style.fade_in_ms;
    let fo = style.fade_out_ms;
    let motion = |x: f32, y: f32| match event.effect {
        AssEffect::PopIn => {
            let from_x = ax as f32 + (x - ax as f32) * 0.86;
            let from_y = ay as f32 + (y - ay as f32) * 0.86;
            let pop_ms = fi.clamp(80, 320);
            format!(
                "\\move({from_x:.2},{from_y:.2},{x:.2},{y:.2},0,{pop_ms})\\fscx86\\fscy86\\t(0,{pop_ms},\\fscx100\\fscy100)\\fad({},{fo})",
                fi.min(120)
            )
        }
        AssEffect::SlideUp => {
            let slide_ms = fi.clamp(120, 420);
            format!(
                "\\move({x:.2},{:.2},{x:.2},{y:.2},0,{slide_ms})\\fad({fi},{fo})",
                y + 26.0
            )
        }
        effect => {
            let fade = match effect {
                AssEffect::Fade | AssEffect::BlurGlow => format!("\\fad({fi},{fo})"),
                _ => String::new(),
            };
            format!("\\pos({x:.2},{y:.2}){fade}")
        }
    };
    let rgb = |(r, g, b): (u8, u8, u8)| format!("&H{b:02X}{g:02X}{r:02X}&");
    let alpha = |percent: u32| format!("&H{:02X}&", ((100 - percent.min(100)) * 255 + 50) / 100);
    let (dx, dy) = if style.shadow_x.abs() > 0.05 || style.shadow_y.abs() > 0.05 {
        (style.shadow_x, style.shadow_y)
    } else {
        (0.0, style.shadow_depth)
    };
    // Anchor the drawing to the same point as the text so rotation & 3D tilt stay in sync.
    let tf = style.transform_override_tags();
    let base = format!("\\an7\\org({ax},{ay})\\frz{angle:.1}{tf}\\p1\\shad0");
    let draw = |layer, tags: &str, script: &mut Vec<u8>| {
        ass_dialogue(
            script,
            layer,
            event.start,
            event.end,
            "Box",
            "",
            tags,
            &path,
        )
    };
    if style.shadow_opacity_pct > 0 && (dx.abs() > 0.05 || dy.abs() > 0.05) {
        let pos = motion(x as f32 + dx, y as f32 + dy);
        let blur = (style.blur * 2.2 + style.shadow_depth * 1.8).clamp(0.5, 28.0);
        draw(
            0,
            &format!(
                "{{{base}{pos}\\bord0\\blur{blur:.2}\\1c{}\\1a{}}}",
                rgb(style.resolved_shadow_rgb()),
                alpha(style.shadow_opacity_pct)
            ),
            script,
        )?;
    }
    if style.back_opacity_pct > 0 || style.box_border_px > 0.05 {
        let pos = motion(x as f32, y as f32);
        let border = style.box_border_px;
        draw(
            1,
            &format!(
                "{{{base}{pos}\\bord{border:.2}\\1c{}\\1a{}\\3c{}\\3a{}}}",
                rgb(style.resolved_back_rgb()),
                alpha(style.back_opacity_pct),
                rgb(style.resolved_box_border_rgb()),
                alpha(style.outline_opacity_pct)
            ),
            script,
        )?;
    }
    Ok(())
}

fn rounded_rectangle(w: i32, h: i32, r: i32) -> String {
    if r == 0 {
        return format!("m 0 0 l {w} 0 {w} {h} 0 {h} 0 0");
    }
    let k = (r as f32 * 0.552_284_8).round() as i32;
    let (wr, hr, rk) = (w - r, h - r, r - k);
    format!(
        "m {r} 0 l {wr} 0 b {} 0 {w} {rk} {w} {r} l {w} {hr} b {w} {} {} {h} {wr} {h} l {r} {h} b {rk} {h} 0 {} 0 {hr} l 0 {r} b 0 {rk} {rk} 0 {r} 0",
        wr + k,
        hr + k,
        wr + k,
        hr + k,
    )
}

/// Returns the styled subtitle overlay and its placement on the requested preview canvas.
pub fn render_ass_overlay(
    segments: &[TranscriptSegment],
    track: BurnTrackMode,
    max_chars: usize,
    style: &AssStyleConfig,
    size: (i32, i32),
    time_ms: i64,
) -> Result<Option<(Vec<u8>, [i32; 4])>> {
    let script = build_ass_script(segments, track, max_chars, style)?;
    ass_render::overlay(script, size, time_ms)
}

/// Captures the word limit explicitly for preview jobs queued on a background thread.
pub fn render_ass_overlay_with_words(
    segments: &[TranscriptSegment],
    track: BurnTrackMode,
    max_chars: usize,
    max_words: usize,
    style: &AssStyleConfig,
    size: (i32, i32),
    time_ms: i64,
) -> Result<Option<(Vec<u8>, [i32; 4])>> {
    let script = build_ass_script_with_words(segments, track, max_chars, max_words, style)?;
    ass_render::overlay(script, size, time_ms)
}

/// Wraps Urdu / Arabic RTL lines with Unicode Right-to-Left Embedding (`\u{202B}...\u{202C}`)
/// so libass/HarfBuzz keeps trailing Urdu punctuation (`۔`, `؟`, `!`, `♪`) on the left end!
fn embed_rtl_if_needed(text: &str) -> String {
    let has_rtl = text
        .chars()
        .any(|c| ('\u{0600}'..='\u{06FF}').contains(&c) || ('\u{0750}'..='\u{077F}').contains(&c));
    if !has_rtl {
        return text.to_string();
    }
    text.split("\\N")
        .map(|line| format!("\u{202B}{}\u{202C}", line.trim()))
        .collect::<Vec<_>>()
        .join("\\N")
}

fn apply_ass_effect(text: &str, dur_ms: i64, effect: AssEffect, style: &AssStyleConfig) -> String {
    let fi = style.fade_in_ms;
    let fo = style.fade_out_ms;
    match effect {
        AssEffect::None => text.to_string(),
        AssEffect::Fade => format!("{{\\fad({fi},{fo})}}{text}"),
        AssEffect::BlurGlow => format!("{{\\blur2.0\\fad({fi},{fo})}}{text}"),
        AssEffect::PopIn => format!(
            "{{\\fscx86\\fscy86\\t(0,{},\\fscx100\\fscy100)\\fad({},{fo})}}{text}",
            fi.clamp(80, 320),
            fi.min(120)
        ),
        AssEffect::SlideUp => format!("{{\\fad({fi},{fo})}}{text}"),
        AssEffect::Typewriter => {
            let words: Vec<&str> = text.split(' ').collect();
            if words.len() <= 1 {
                return format!("{{\\fad({fi},{fo})}}{text}");
            }
            let reveal_window = ((dur_ms.max(400) as f32) * 0.65).clamp(240.0, 2600.0) as i64;
            let step = (reveal_window / words.len() as i64).max(35);
            let mut out = String::with_capacity(text.len() + words.len() * 32);
            for (idx, w) in words.into_iter().enumerate() {
                if idx > 0 {
                    out.push(' ');
                }
                let t0 = idx as i64 * step;
                let t1 = t0 + (step / 2).clamp(25, 90);
                out.push_str(&format!("{{\\alpha&HFF&\\t({t0},{t1},\\alpha&H00&)}}{w}"));
            }
            if fo > 0 {
                format!("{{\\fad(0,{fo})}}{out}")
            } else {
                out
            }
        }
        AssEffect::Karaoke => {
            let words: Vec<&str> = text.split(' ').collect();
            if words.is_empty() {
                return text.to_string();
            }
            let per_cs = ((dur_ms.max(200) / 10) / words.len() as i64).max(8);
            let tag = if style.karaoke_smooth { "kf" } else { "k" };
            words
                .into_iter()
                .map(|w| format!("{{\\{tag}{per_cs}}}{w}"))
                .collect::<Vec<_>>()
                .join(" ")
        }
    }
}
