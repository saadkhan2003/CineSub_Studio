use crate::glossary::normalize_turkish_text;
use crate::subtitle::{
    TranscriptSegment, format_segment_text, parse_any_subtitle, wrap_subtitle, write_srt,
};
use anyhow::{Context, Result, bail};
use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

// ─── Subtitle Edit Full Tools Suite ──────────────────────────────────────────

#[derive(Copy, Clone, Debug, Default)]
pub struct FixSummary {
    pub removed_empty: usize,
    pub fixed_overlaps: usize,
    pub bridged_gaps: usize,
    pub extended_short: usize,
    pub trimmed_long: usize,
    pub normalized_text: usize,
}

/// Subtitle Edit 1-click "Fix Common Errors" (12 rules: empty/duplicates, overlaps,
/// Turkish Ottoman normalization, punctuation spacing, micro-gaps, sub-900ms flashes).
pub fn fix_common_errors(segments: &mut Vec<TranscriptSegment>) -> FixSummary {
    let mut sum = FixSummary::default();

    segments.sort_by_key(|s| (s.start_ms, s.end_ms));
    let before = segments.len();
    segments.retain(|s| !s.review_text(false).is_empty() && s.end_ms > s.start_ms);
    sum.removed_empty = before.saturating_sub(segments.len());

    let re_multi_sp = Regex::new(r"\s{2,}").unwrap();
    let re_punct_sp = Regex::new(r"([,;:!?])([^\s0-9.,!?\x22'\)\]])").unwrap();

    for seg in segments.iter_mut() {
        let mut t = normalize_turkish_text(&seg.text);
        t = re_multi_sp.replace_all(&t, " ").trim().to_string();
        t = re_punct_sp.replace_all(&t, "$1 $2").to_string();
        t = crate::subtitle::clean_cue_punctuation(&t);
        if t != seg.text {
            seg.text = t;
            sum.normalized_text += 1;
        }
        if let Some(ref mut tr) = seg.translation {
            let clean = crate::subtitle::clean_cue_punctuation(tr);
            if clean != *tr {
                *tr = clean;
            }
        }
    }
    sum.normalized_text += crate::subtitle::clean_segments_punctuation(segments);

    let len = segments.len();
    for i in 0..len {
        let next_start = segments.get(i + 1).map(|n| n.start_ms);
        let seg = &mut segments[i];
        if let Some(ns) = next_start {
            if seg.end_ms > ns {
                let target = (ns - 40).max(seg.start_ms + 300);
                seg.end_ms = target;
                sum.fixed_overlaps += 1;
            } else {
                let gap = ns - seg.end_ms;
                if gap > 0 && gap <= 160 {
                    seg.end_ms = (ns - 20).max(seg.end_ms);
                    sum.bridged_gaps += 1;
                }
            }
            if seg.end_ms - seg.start_ms < 900 {
                let max_end = (ns - 40).max(seg.end_ms);
                let wanted = (seg.start_ms + 950).min(max_end);
                if wanted > seg.end_ms {
                    seg.end_ms = wanted;
                    sum.extended_short += 1;
                }
            }
        } else if seg.end_ms - seg.start_ms < 900 {
            seg.end_ms = seg.start_ms + 950;
            sum.extended_short += 1;
        }
    }

    reindex_segments(segments);
    sum
}

/// Strict Subtitle Edit "Fix Netflix Errors" spec:
/// - Min duration: 833 ms, Max duration: 7000 ms (non-music)
/// - Min gap: 84 ms (2 frames @ 23.976 fps)
/// - Target <= 20 CPS (auto-extends end time into available gap)
/// - Zero overlaps & clean punctuation
pub fn fix_netflix_errors(segments: &mut Vec<TranscriptSegment>) -> FixSummary {
    fix_netflix_errors_with_cps(segments, 19.5, false)
}

/// Language-accurate Netflix QC fixer obeying official per-language reading speeds
/// (20 CPS English/Spanish, 17 CPS Urdu/Arabic/Hindi, 12 CPS Korean/Chinese, 4 CPS Japanese).
pub fn fix_netflix_errors_for_lang(
    segments: &mut Vec<TranscriptSegment>,
    target: crate::languages::TargetLanguage,
    check_translation: bool,
) -> FixSummary {
    fix_netflix_errors_with_cps(
        segments,
        (target.netflix_max_cps() - 0.5).max(3.5),
        check_translation,
    )
}

fn fix_netflix_errors_with_cps(
    segments: &mut Vec<TranscriptSegment>,
    target_cps: f64,
    check_translation: bool,
) -> FixSummary {
    let mut sum = fix_common_errors(segments);
    let min_gap = 84i64;
    let min_dur = 833i64;
    let max_dur = 7000i64;

    let len = segments.len();
    for i in 0..len {
        let next_start = segments.get(i + 1).map(|n| n.start_ms);
        let seg = &mut segments[i];
        let chars = seg.review_text(check_translation).chars().count();
        let cps_needed_ms = ((chars as f64 / target_cps) * 1000.0).ceil() as i64;
        let desired_dur = cps_needed_ms.clamp(min_dur, max_dur);

        // Enforce max duration on dialogue
        if !seg.is_music && (seg.end_ms - seg.start_ms) > max_dur {
            seg.end_ms = seg.start_ms + max_dur;
            sum.trimmed_long += 1;
        }

        if let Some(ns) = next_start {
            let max_allowed_end = (ns - min_gap).max(seg.start_ms + 300);
            if seg.end_ms > max_allowed_end {
                seg.end_ms = max_allowed_end;
                sum.fixed_overlaps += 1;
            } else if (seg.end_ms - seg.start_ms) < desired_dur {
                let target = (seg.start_ms + desired_dur).min(max_allowed_end);
                if target > seg.end_ms {
                    seg.end_ms = target;
                    sum.extended_short += 1;
                }
            }
        } else if (seg.end_ms - seg.start_ms) < desired_dur {
            seg.end_ms = seg.start_ms + desired_dur;
            sum.extended_short += 1;
        }
    }

    reindex_segments(segments);
    sum
}

/// Adjusts duration of every cue by a fixed `delta_ms` without creating overlaps.
pub fn adjust_duration_ms(segments: &mut [TranscriptSegment], delta_ms: i64) -> usize {
    let len = segments.len();
    let mut count = 0usize;
    for i in 0..len {
        let next_start = segments.get(i + 1).map(|n| n.start_ms);
        let seg = &mut segments[i];
        let mut next_end = (seg.end_ms + delta_ms).max(seg.start_ms + 300);
        if let Some(ns) = next_start {
            next_end = next_end.min((ns - 40).max(seg.start_ms + 300));
        }
        if next_end != seg.end_ms {
            seg.end_ms = next_end;
            count += 1;
        }
    }
    count
}

/// Recalculates optimal cue durations based on target reading speed (CPS),
/// bounded by `[min_ms, max_ms]` and respecting `min_gap_ms` before the next cue.
pub fn recalculate_optimal_duration(
    segments: &mut [TranscriptSegment],
    target_cps: f64,
    min_ms: i64,
    max_ms: i64,
    min_gap_ms: i64,
) -> usize {
    let cps = target_cps.clamp(8.0, 30.0);
    let len = segments.len();
    let mut changed = 0usize;
    for i in 0..len {
        let next_start = segments.get(i + 1).map(|n| n.start_ms);
        let seg = &mut segments[i];
        let chars = seg.text.trim().chars().count().max(1);
        let ideal = ((chars as f64 / cps) * 1000.0).round() as i64;
        let clamped = ideal.clamp(min_ms.max(400), max_ms.max(min_ms));
        let mut target_end = seg.start_ms + clamped;
        if let Some(ns) = next_start {
            target_end = target_end.min((ns - min_gap_ms).max(seg.start_ms + 350));
        }
        if target_end != seg.end_ms {
            seg.end_ms = target_end;
            changed += 1;
        }
    }
    changed
}

/// Applies strict `[min_ms, max_ms]` duration limits to all cues.
pub fn apply_duration_limits(
    segments: &mut [TranscriptSegment],
    min_ms: i64,
    max_ms: i64,
) -> usize {
    let len = segments.len();
    let mut changed = 0usize;
    for i in 0..len {
        let next_start = segments.get(i + 1).map(|n| n.start_ms);
        let seg = &mut segments[i];
        let dur = seg.end_ms - seg.start_ms;
        let mut next_end = if dur < min_ms {
            seg.start_ms + min_ms
        } else if dur > max_ms {
            seg.start_ms + max_ms
        } else {
            seg.end_ms
        };
        if let Some(ns) = next_start {
            next_end = next_end.min((ns - 40).max(seg.start_ms + 300));
        }
        if next_end != seg.end_ms {
            seg.end_ms = next_end;
            changed += 1;
        }
    }
    changed
}

/// Enforces a minimum gap (e.g., 84ms or 100ms) between consecutive cues.
pub fn apply_min_gap(segments: &mut [TranscriptSegment], min_gap_ms: i64) -> usize {
    let mut fixed = 0usize;
    for i in 0..segments.len().saturating_sub(1) {
        let next_start = segments[i + 1].start_ms;
        let max_end = (next_start - min_gap_ms).max(segments[i].start_ms + 300);
        if segments[i].end_ms > max_end {
            segments[i].end_ms = max_end;
            fixed += 1;
        }
    }
    fixed
}

/// Shifts timestamps by `delta_ms` for either all cues (`from_index = None`)
/// or from `from_index` onward.
pub fn shift_timestamps(
    segments: &mut [TranscriptSegment],
    delta_ms: i64,
    from_index: Option<usize>,
) -> usize {
    let mut count = 0usize;
    for seg in segments.iter_mut() {
        if let Some(min_idx) = from_index {
            if seg.index < min_idx {
                continue;
            }
        }
        let dur = (seg.end_ms - seg.start_ms).max(200);
        let new_start = (seg.start_ms + delta_ms).max(0);
        seg.start_ms = new_start;
        seg.end_ms = (seg.end_ms + delta_ms).max(new_start + dur.min(200));
        count += 1;
    }
    count
}

/// Subtitle Edit Visual / 2-Point Sync:
/// Solves linear transform `t' = a * t + b` mapping `src1 -> dst1` and `src2 -> dst2`,
/// fixing both constant offset AND progressive speed drift across an entire episode!
pub fn two_point_sync(
    segments: &mut [TranscriptSegment],
    src1_ms: i64,
    dst1_ms: i64,
    src2_ms: i64,
    dst2_ms: i64,
) -> Result<(f64, f64)> {
    let span_src = (src2_ms - src1_ms) as f64;
    if span_src.abs() < 500.0 {
        bail!("Point 1 and Point 2 must be at least 0.5s apart.");
    }
    let span_dst = (dst2_ms - dst1_ms) as f64;
    if span_dst <= 0.0 {
        bail!("Target Point 2 must be after Target Point 1.");
    }
    let scale = span_dst / span_src;
    let offset = dst1_ms as f64 - scale * (src1_ms as f64);

    for seg in segments.iter_mut() {
        let s = (scale * seg.start_ms as f64 + offset).round().max(0.0) as i64;
        let e = (scale * seg.end_ms as f64 + offset).round().max(0.0) as i64;
        seg.start_ms = s;
        seg.end_ms = e.max(s + 200);
    }
    Ok((scale, offset))
}

/// Converts subtitle timing between frame rates (e.g., 25.0 PAL TV ↔ 23.976 Web/YouTube).
pub fn convert_framerate(segments: &mut [TranscriptSegment], from_fps: f64, to_fps: f64) {
    if from_fps <= 0.0 || to_fps <= 0.0 {
        return;
    }
    scale_timestamps(segments, from_fps / to_fps);
}

/// Changes subtitle playback speed by percentage (`100.0` = unchanged, `104.27` = faster/shorter).
pub fn change_speed_percent(segments: &mut [TranscriptSegment], speed_pct: f64) {
    if speed_pct <= 10.0 || speed_pct > 500.0 {
        return;
    }
    scale_timestamps(segments, 100.0 / speed_pct);
}

pub fn scale_timestamps(segments: &mut [TranscriptSegment], factor: f64) {
    if !factor.is_finite() || factor <= 0.0 {
        return;
    }
    for seg in segments.iter_mut() {
        let s = ((seg.start_ms as f64) * factor).round().max(0.0) as i64;
        let e = ((seg.end_ms as f64) * factor).round().max(0.0) as i64;
        seg.start_ms = s;
        seg.end_ms = e.max(s + 200);
    }
}

pub fn bridge_gaps(segments: &mut [TranscriptSegment], max_gap_ms: i64) -> usize {
    let mut bridged = 0usize;
    for i in 0..segments.len().saturating_sub(1) {
        let next_start = segments[i + 1].start_ms;
        let gap = next_start - segments[i].end_ms;
        if gap > 20 && gap <= max_gap_ms {
            segments[i].end_ms = next_start - 20;
            bridged += 1;
        }
    }
    bridged
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CasingMode {
    Sentence,
    Title,
    Upper,
    Lower,
}

impl CasingMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Sentence => "Sentence",
            Self::Title => "Title",
            Self::Upper => "UPPER",
            Self::Lower => "lower",
        }
    }
}

/// Language-aware UTF-8 casing converter.
/// Automatically applies Turkish dotted/dotless I rules (`i` ↔ `İ`, `ı` ↔ `I`) only when
/// Turkish orthography is detected across the segments; uses standard Unicode casing for
/// English, European, and all other global languages so `"i"` never becomes `"İ"`.
pub fn change_casing(segments: &mut [TranscriptSegment], mode: CasingMode) -> usize {
    let is_turkish = segments.iter().any(|s| {
        s.text
            .chars()
            .any(|c| matches!(c, 'ğ' | 'Ğ' | 'ş' | 'Ş' | 'ı' | 'İ'))
    });
    change_casing_with_locale(segments, mode, is_turkish)
}

/// Explicit-locale UTF-8 casing converter (`turkish_locale = true` enables `i ↔ İ`, `ı ↔ I`).
pub fn change_casing_with_locale(
    segments: &mut [TranscriptSegment],
    mode: CasingMode,
    turkish_locale: bool,
) -> usize {
    let to_up = |s: &str| {
        if turkish_locale {
            turkish_upper(s)
        } else {
            s.to_uppercase()
        }
    };
    let to_lo = |s: &str| {
        if turkish_locale {
            turkish_lower(s)
        } else {
            s.to_lowercase()
        }
    };
    let mut changed = 0usize;
    for seg in segments.iter_mut() {
        let next = match mode {
            CasingMode::Upper => to_up(&seg.text),
            CasingMode::Lower => to_lo(&seg.text),
            CasingMode::Title => seg
                .text
                .split_whitespace()
                .map(|w| {
                    let mut chars = w.chars();
                    match chars.next() {
                        Some(first) => {
                            let rest: String = chars.collect();
                            format!("{}{}", to_up(&first.to_string()), to_lo(&rest))
                        }
                        None => String::new(),
                    }
                })
                .collect::<Vec<_>>()
                .join(" "),
            CasingMode::Sentence => {
                let lower = to_lo(&seg.text);
                let mut out = String::with_capacity(lower.len());
                let mut cap_next = true;
                for ch in lower.chars() {
                    if cap_next && ch.is_alphabetic() {
                        out.push_str(&to_up(&ch.to_string()));
                        cap_next = false;
                    } else {
                        out.push(ch);
                        if matches!(ch, '.' | '!' | '?') {
                            cap_next = true;
                        }
                    }
                }
                out
            }
        };
        if next != seg.text {
            seg.text = next;
            changed += 1;
        }
    }
    changed
}

fn turkish_upper(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            'i' => out.push('İ'),
            'ı' => out.push('I'),
            _ => out.push_str(&ch.to_uppercase().to_string()),
        }
    }
    out
}

fn turkish_lower(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            'I' => out.push('ı'),
            'İ' => out.push('i'),
            _ => out.push_str(&ch.to_lowercase().to_string()),
        }
    }
    out
}

/// Subtitle Edit "Remove Text for Hearing Impaired (HI / SDH)":
/// Strips `[sound effects]`, `(laughs)`, `SPEAKER:` prefixes, and drops now-empty cues.
pub fn remove_hearing_impaired(segments: &mut Vec<TranscriptSegment>) -> usize {
    let re_brackets = Regex::new(r"\[[^\]]*\]|\([^\)]*\)").unwrap();
    let re_speaker = Regex::new(r"^[A-ZÇĞİÖŞÜ][A-ZÇĞİÖŞÜ0-9\s]{1,22}:\s*").unwrap();
    let re_ws = Regex::new(r"\s{2,}").unwrap();
    let mut modified = 0usize;

    for seg in segments.iter_mut() {
        let orig = seg.text.clone();
        let mut t = re_brackets.replace_all(&seg.text, "").to_string();
        t = re_speaker.replace(&t, "").to_string();
        t = re_ws.replace_all(&t, " ").trim().to_string();
        if t != orig {
            seg.text = t;
            modified += 1;
        }
    }
    let before = segments.len();
    segments.retain(|s| !s.review_text(false).is_empty());
    modified += before.saturating_sub(segments.len());
    reindex_segments(segments);
    modified
}

/// Strips HTML formatting tags (`<i>`, `<b>`, `<font ...>`) and ASS override blocks (`{...}`).
pub fn remove_formatting_tags(segments: &mut [TranscriptSegment]) -> usize {
    let re_html = Regex::new(r"</?[^>]+>").unwrap();
    let re_ass = Regex::new(r"\{[^}]*\}").unwrap();
    let re_ws = Regex::new(r"\s{2,}").unwrap();
    let mut modified = 0usize;

    for seg in segments.iter_mut() {
        let orig = seg.text.clone();
        let t = re_html.replace_all(&seg.text, "");
        let t = re_ass.replace_all(&t, "");
        let t = re_ws.replace_all(&t, " ").trim().to_string();
        if t != orig {
            seg.text = t;
            modified += 1;
        }
    }
    modified
}

/// Auto-splits oversized cues (and any long multi-phrase ♪ music cues) into balanced timed slices.
pub fn split_long_cues(segments: &mut Vec<TranscriptSegment>, max_chars: usize) -> usize {
    let orig_len = segments.len();
    // First slice any long multi-phrase music cues cleanly on sentences/commas/words
    let pre_sliced =
        crate::music::slice_music_segments(std::mem::take(segments), None, 0, max_chars);
    let music_splits = pre_sliced.len().saturating_sub(orig_len);
    let limit = max_chars.clamp(24, 96) * 2;
    let mut out = Vec::with_capacity(pre_sliced.len());
    let mut splits = music_splits;

    for seg in pre_sliced {
        if seg.text.chars().count() <= limit {
            out.push(seg);
            continue;
        }
        let words: Vec<&str> = seg.text.split_whitespace().collect();
        if words.len() < 4 {
            out.push(seg);
            continue;
        }
        let mid_w = words.len() / 2;
        let (p1, p2) =
            crate::subtitle::clean_split_pair(&words[..mid_w].join(" "), &words[mid_w..].join(" "));
        let ratio =
            (p1.chars().count() as f64) / (p1.chars().count() + p2.chars().count()).max(1) as f64;
        let dur = (seg.end_ms - seg.start_ms).max(600);
        let mid_ms = seg.start_ms + ((dur as f64) * ratio).round() as i64;
        let first = TranscriptSegment {
            index: 0,
            start_ms: seg.start_ms,
            end_ms: (mid_ms - 20).max(seg.start_ms + 300),
            text: p1,
            translation: seg.translation.clone(),
            actor: seg.actor.clone(),
            is_music: seg.is_music,
            no_speech_prob: seg.no_speech_prob,
            words: Vec::new(),
        };
        let second = TranscriptSegment {
            index: 0,
            start_ms: mid_ms.max(first.end_ms + 20),
            end_ms: seg.end_ms.max(mid_ms + 400),
            text: p2,
            translation: None,
            actor: seg.actor.clone(),
            is_music: seg.is_music,
            no_speech_prob: seg.no_speech_prob,
            words: Vec::new(),
        };
        out.push(first);
        out.push(second);
        splits += 1;
    }

    *segments = out;
    reindex_segments(segments);
    splits
}

/// Unbreaks internal newlines back into single clean lines.
pub fn unbreak_lines(segments: &mut [TranscriptSegment]) -> usize {
    let mut n = 0usize;
    for seg in segments.iter_mut() {
        let clean = seg.text.split_whitespace().collect::<Vec<_>>().join(" ");
        if clean != seg.text {
            seg.text = clean;
            n += 1;
        }
    }
    n
}

/// Merges consecutive short cues whose combined text fits within `max_chars` and gap <= `max_gap_ms`.
pub fn merge_short_lines(
    segments: &mut Vec<TranscriptSegment>,
    max_chars: usize,
    max_gap_ms: i64,
) -> usize {
    if segments.len() < 2 {
        return 0;
    }
    let mut out: Vec<TranscriptSegment> = Vec::with_capacity(segments.len());
    let mut merged = 0usize;

    for seg in segments.drain(..) {
        if let Some(prev) = out.last_mut() {
            let gap = seg.start_ms - prev.end_ms;
            let combined_len = prev.text.chars().count() + 1 + seg.text.chars().count();
            let combined_dur = seg.end_ms - prev.start_ms;
            if prev.is_music == seg.is_music
                && gap >= -100
                && gap <= max_gap_ms
                && combined_len <= max_chars
                && combined_dur <= 6000
            {
                prev.end_ms = prev.end_ms.max(seg.end_ms);
                prev.text.push(' ');
                prev.text.push_str(seg.text.trim());
                if let Some(nt) = seg.translation {
                    if !nt.trim().is_empty() {
                        prev.translation = Some(match prev.translation.take() {
                            Some(mut ct) if !ct.trim().is_empty() => {
                                ct.push(' ');
                                ct.push_str(nt.trim());
                                ct
                            }
                            _ => nt,
                        });
                    }
                }
                merged += 1;
                continue;
            }
        }
        out.push(seg);
    }

    *segments = out;
    reindex_segments(segments);
    merged
}

/// Merges consecutive cues with identical text (extends duration cleanly).
pub fn merge_same_text(segments: &mut Vec<TranscriptSegment>, max_gap_ms: i64) -> usize {
    if segments.len() < 2 {
        return 0;
    }
    let mut out: Vec<TranscriptSegment> = Vec::with_capacity(segments.len());
    let mut merged = 0usize;

    for seg in segments.drain(..) {
        if let Some(prev) = out.last_mut() {
            let gap = seg.start_ms - prev.end_ms;
            let same_source = prev.text.trim().eq_ignore_ascii_case(seg.text.trim());
            let same_review_text = prev
                .review_text(false)
                .eq_ignore_ascii_case(seg.review_text(false));
            if same_source && same_review_text && gap <= max_gap_ms {
                prev.end_ms = prev.end_ms.max(seg.end_ms);
                merged += 1;
                continue;
            }
        }
        out.push(seg);
    }

    *segments = out;
    reindex_segments(segments);
    merged
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SortCriteria {
    StartTime,
    Duration,
    Cps,
    CharLength,
}

impl SortCriteria {
    pub fn label(self) -> &'static str {
        match self {
            Self::StartTime => "Time",
            Self::Duration => "Dur",
            Self::Cps => "CPS",
            Self::CharLength => "Len",
        }
    }
}

pub fn sort_segments(segments: &mut [TranscriptSegment], by: SortCriteria) {
    match by {
        SortCriteria::StartTime => segments.sort_by_key(|s| (s.start_ms, s.end_ms)),
        SortCriteria::Duration => {
            segments.sort_by_key(|s| std::cmp::Reverse(s.end_ms - s.start_ms))
        }
        SortCriteria::CharLength => {
            segments.sort_by_key(|s| std::cmp::Reverse(s.text.chars().count()))
        }
        SortCriteria::Cps => segments.sort_by(|a, b| {
            let ca = a.text.chars().count() as f64 / ((a.end_ms - a.start_ms).max(1) as f64);
            let cb = b.text.chars().count() as f64 / ((b.end_ms - b.start_ms).max(1) as f64);
            cb.partial_cmp(&ca).unwrap_or(std::cmp::Ordering::Equal)
        }),
    }
    reindex_segments(segments);
}

/// Find & Replace supporting plain UTF-8 Turkish search OR full Rust Regular Expressions!
pub fn find_and_replace_regex(
    segments: &mut [TranscriptSegment],
    find: &str,
    replace: &str,
    use_regex: bool,
    case_sensitive: bool,
    include_translations: bool,
) -> Result<usize> {
    if find.is_empty() {
        return Ok(0);
    }
    if !use_regex {
        return Ok(find_and_replace(
            segments,
            find,
            replace,
            case_sensitive,
            include_translations,
        ));
    }

    let re = RegexBuilder::new(find)
        .case_insensitive(!case_sensitive)
        .build()
        .with_context(|| format!("Invalid regex pattern: {find}"))?;

    let mut total = 0usize;
    for seg in segments.iter_mut() {
        let count1 = re.find_iter(&seg.text).count();
        if count1 > 0 {
            seg.text = re.replace_all(&seg.text, replace).into_owned();
            total += count1;
        }
        if include_translations {
            if let Some(ref tr) = seg.translation {
                let count2 = re.find_iter(tr).count();
                if count2 > 0 {
                    seg.translation = Some(re.replace_all(tr, replace).into_owned());
                    total += count2;
                }
            }
        }
    }
    Ok(total)
}

pub fn find_and_replace(
    segments: &mut [TranscriptSegment],
    find: &str,
    replace: &str,
    case_sensitive: bool,
    include_translations: bool,
) -> usize {
    if find.is_empty() {
        return 0;
    }
    let mut total = 0usize;
    for seg in segments.iter_mut() {
        let (next_txt, n1) = replace_str(&seg.text, find, replace, case_sensitive);
        if n1 > 0 {
            seg.text = next_txt;
            total += n1;
        }
        if include_translations {
            if let Some(ref tr) = seg.translation {
                let (next_tr, n2) = replace_str(tr, find, replace, case_sensitive);
                if n2 > 0 {
                    seg.translation = Some(next_tr);
                    total += n2;
                }
            }
        }
    }
    total
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MultipleReplaceRule {
    pub find: String,
    pub replace: String,
    pub use_regex: bool,
    pub case_sensitive: bool,
}

/// Parses lines of `find => replace` (or `re:pattern => replace`) and runs batch Multiple Replace.
pub fn apply_multiple_replace_script(
    segments: &mut [TranscriptSegment],
    script: &str,
    include_translations: bool,
) -> Result<(usize, usize)> {
    let mut rules_run = 0usize;
    let mut total_hits = 0usize;
    for line in script.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((lhs, rhs)) = trimmed.split_once("=>") else {
            continue;
        };
        let lhs = lhs.trim();
        let rhs = rhs.trim();
        let (use_regex, pat) = if let Some(p) = lhs.strip_prefix("re:") {
            (true, p.trim())
        } else {
            (false, lhs)
        };
        if pat.is_empty() {
            continue;
        }
        total_hits +=
            find_and_replace_regex(segments, pat, rhs, use_regex, false, include_translations)?;
        rules_run += 1;
    }
    Ok((rules_run, total_hits))
}

fn replace_str(
    haystack: &str,
    needle: &str,
    replacement: &str,
    case_sensitive: bool,
) -> (String, usize) {
    if case_sensitive {
        let count = haystack.matches(needle).count();
        if count == 0 {
            return (haystack.to_string(), 0);
        }
        return (haystack.replace(needle, replacement), count);
    }
    let lower_h = haystack.to_lowercase();
    let lower_n = needle.to_lowercase();
    if !lower_h.contains(&lower_n) {
        return (haystack.to_string(), 0);
    }
    let mut out = String::with_capacity(haystack.len());
    let mut count = 0usize;
    let h_chars: Vec<char> = haystack.chars().collect();
    let n_chars: Vec<char> = lower_n.chars().collect();
    let mut i = 0usize;
    while i < h_chars.len() {
        if i + n_chars.len() <= h_chars.len() {
            let slice_lower: String = h_chars[i..i + n_chars.len()]
                .iter()
                .collect::<String>()
                .to_lowercase();
            if slice_lower == lower_n {
                out.push_str(replacement);
                i += n_chars.len();
                count += 1;
                continue;
            }
        }
        out.push(h_chars[i]);
        i += 1;
    }
    (out, count)
}

pub fn reindex_segments(segments: &mut [TranscriptSegment]) {
    for (i, s) in segments.iter_mut().enumerate() {
        s.index = i + 1;
    }
}

/// Appends another subtitle file (`.srt`/`.ass`/`.vtt`/etc.) onto `segments`,
/// optionally offsetting its timestamps right after the last cue's end time.
pub fn append_subtitle_file(
    segments: &mut Vec<TranscriptSegment>,
    other_path: &Path,
    offset_after_last: bool,
) -> Result<usize> {
    let mut incoming = parse_any_subtitle(other_path)?;
    let added = incoming.len();
    if offset_after_last {
        if let Some(last_end) = segments.iter().map(|s| s.end_ms).max() {
            let offset = last_end + 500;
            shift_timestamps(&mut incoming, offset, None);
        }
    }
    segments.extend(incoming);
    reindex_segments(segments);
    Ok(added)
}

/// Splits the subtitle track at `split_index` (1-based) into `_part1.srt` and `_part2.srt`
/// (with Part 2 timestamps auto-zeroed to start cleanly at 00:00:00).
pub fn split_subtitle_at_index(
    segments: &[TranscriptSegment],
    split_index: usize,
    base_output: &Path,
    max_wrap_chars: usize,
) -> Result<(PathBuf, PathBuf)> {
    let Some(pos) = segments.iter().position(|s| s.index == split_index) else {
        bail!("Select a cue before splitting the subtitle file.");
    };
    if pos == 0 || pos >= segments.len() {
        bail!("Select a cue between #2 and the end to split into two files.");
    }
    let part1 = segments[..pos].to_vec();
    let mut part2 = segments[pos..].to_vec();
    let zero_ms = part2.first().map(|s| s.start_ms).unwrap_or(0);
    for seg in &mut part2 {
        seg.start_ms = (seg.start_ms - zero_ms).max(0);
        seg.end_ms = (seg.end_ms - zero_ms).max(seg.start_ms + 200);
    }

    let stem = base_output
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("subtitles");
    let parent = base_output.parent().unwrap_or_else(|| Path::new("."));
    let p1 = parent.join(format!("{stem}_part1.srt"));
    let p2 = parent.join(format!("{stem}_part2.srt"));
    write_srt(&part1, &p1, max_wrap_chars)?;
    write_srt(&part2, &p2, max_wrap_chars)?;
    Ok((p1, p2))
}

// ─── Local Auto-Backup & Restore ─────────────────────────────────────────────

pub fn backup_dir() -> PathBuf {
    crate::storage::backups_dir()
}

pub fn save_auto_backup(segments: &[TranscriptSegment], label: &str) -> Result<PathBuf> {
    if segments.is_empty() {
        bail!("No cues to back up.");
    }
    let dir = backup_dir();
    std::fs::create_dir_all(&dir)?;
    let safe: String = label
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .take(40)
        .collect();
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let path = dir.join(format!("{secs}_{safe}.json"));
    let json = serde_json::to_string_pretty(segments)?;
    crate::platform::atomic_write(&path, json)?;

    // Prune older backups beyond 20 files
    if let Ok(entries) = std::fs::read_dir(&dir) {
        let mut files: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("json"))
            .collect();
        files.sort();
        if files.len() > 20 {
            for old in &files[..files.len() - 20] {
                let _ = std::fs::remove_file(old);
            }
        }
    }
    Ok(path)
}

pub fn restore_latest_backup() -> Result<(PathBuf, Vec<TranscriptSegment>)> {
    let dir = backup_dir();
    if !dir.exists() {
        bail!("No auto-backups found yet.");
    }
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("json"))
        .collect();
    files.sort();
    let Some(latest) = files.pop() else {
        bail!("No auto-backups found yet.");
    };
    let raw = std::fs::read_to_string(&latest)?;
    let segs: Vec<TranscriptSegment> = serde_json::from_str(&raw)?;
    Ok((latest, segs))
}

#[allow(dead_code)]
pub fn preview_wrapped_cue(seg: &TranscriptSegment, max_chars: usize) -> String {
    format_segment_text(seg, max_chars)
}

#[allow(dead_code)]
pub fn wrap_for_edit(text: &str, max_chars: usize) -> String {
    wrap_subtitle(text, max_chars)
}

/// 1-click Auto-Sync: cross-correlates subtitle activity against decoded audio waveform peaks
/// across `[-max_offset_s, +max_offset_s]` at 50ms resolution and applies the best shift.
/// Returns `(applied_offset_ms, confidence_0_to_1)`.
pub fn auto_sync_subtitles_to_peaks(
    segments: &mut [TranscriptSegment],
    peaks: &[f32],
    duration_s: f64,
    max_offset_s: f64,
) -> (i64, f32) {
    if segments.is_empty() || peaks.len() < 32 || duration_s < 1.0 {
        return (0, 0.0);
    }
    let step_s = 0.05_f64; // 50ms bins
    let bins = ((duration_s / step_s).ceil() as usize).clamp(40, 240_000);
    // Resample peaks into 50ms speech-activity envelope
    let mut audio_env = vec![0.0_f32; bins];
    for (b, slot) in audio_env.iter_mut().enumerate() {
        let frac = (b as f64 + 0.5) / (bins as f64);
        let p_idx = ((frac * peaks.len() as f64) as usize).min(peaks.len() - 1);
        *slot = peaks[p_idx];
    }
    let mut sorted = audio_env.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let p35 = sorted[(sorted.len() * 35 / 100).min(sorted.len() - 1)];
    let p80 = sorted[(sorted.len() * 80 / 100).min(sorted.len() - 1)];
    let thresh = (p35 + (p80 - p35) * 0.35).max(0.08);
    let audio_bin: Vec<f32> = audio_env
        .iter()
        .map(|&v| if v >= thresh { 1.0 } else { -0.35 })
        .collect();

    // Build subtitle active bin indices (speech cues weighted higher than music)
    let mut sub_bins: Vec<(usize, f32)> = Vec::new();
    for seg in segments.iter() {
        let s0 = ((seg.start_ms.max(0) as f64 / 1000.0) / step_s).floor() as usize;
        let s1 = ((seg.end_ms.max(seg.start_ms + 50) as f64 / 1000.0) / step_s).ceil() as usize;
        let w = if seg.is_music { 0.45 } else { 1.0 };
        for b in s0.min(bins)..s1.min(bins) {
            sub_bins.push((b, w));
        }
    }
    if sub_bins.is_empty() {
        return (0, 0.0);
    }

    let max_shift_bins =
        ((max_offset_s.clamp(0.5, 30.0) / step_s).round() as isize).min(bins as isize / 2);
    let mut best_shift: isize = 0;
    let mut best_score = f64::NEG_INFINITY;
    let mut zero_score = 0.0_f64;
    let total_w: f64 = sub_bins
        .iter()
        .map(|(_, w)| *w as f64)
        .sum::<f64>()
        .max(1.0);

    for shift in -max_shift_bins..=max_shift_bins {
        let mut acc = 0.0_f64;
        for &(b, w) in &sub_bins {
            let idx = b as isize + shift;
            if idx >= 0 && (idx as usize) < bins {
                acc += (audio_bin[idx as usize] as f64) * (w as f64);
            }
        }
        let norm = acc / total_w;
        if shift == 0 {
            zero_score = norm;
        }
        if norm > best_score {
            best_score = norm;
            best_shift = shift;
        }
    }

    let offset_ms = (best_shift as i64) * 50;
    let conf =
        ((best_score - zero_score).max(0.0) + best_score.max(0.0) * 0.65).clamp(0.0, 1.0) as f32;
    if offset_ms != 0 {
        for seg in segments.iter_mut() {
            seg.start_ms = (seg.start_ms + offset_ms).max(0);
            seg.end_ms = (seg.end_ms + offset_ms).max(seg.start_ms + 100);
        }
    }
    (offset_ms, conf)
}

#[cfg(test)]
mod casing_tests {
    use super::*;

    #[test]
    fn change_casing_preserves_ascii_i_for_english_and_dotted_i_for_turkish() {
        let mut en = vec![TranscriptSegment {
            index: 1,
            start_ms: 0,
            end_ms: 2000,
            text: "this is incredible".to_string(),
            translation: None,
            is_music: false,
            no_speech_prob: 0.0,
            actor: None,
            words: Vec::new(),
        }];
        change_casing(&mut en, CasingMode::Upper);
        assert_eq!(en[0].text, "THIS IS INCREDIBLE");

        let mut tr = vec![TranscriptSegment {
            index: 1,
            start_ms: 0,
            end_ms: 2000,
            text: "istanbul ve izmir şehrinde".to_string(),
            translation: None,
            is_music: false,
            no_speech_prob: 0.0,
            actor: None,
            words: Vec::new(),
        }];
        change_casing(&mut tr, CasingMode::Upper);
        assert_eq!(tr[0].text, "İSTANBUL VE İZMİR ŞEHRİNDE");
    }
}
