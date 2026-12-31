use super::TranscriptSegment;
use std::sync::atomic::{AtomicUsize, Ordering};

pub const DEFAULT_MAX_WORDS_PER_LINE: usize = 7;
pub const DEFAULT_MAX_WORDS_PER_CUE: usize = 14;

/// ASS Auto can keep a line just over the character target if its shaped glyphs fit.
pub const ASS_LINE_CHAR_TOLERANCE: usize = 4;

static ACTIVE_MAX_WORDS_PER_LINE: AtomicUsize = AtomicUsize::new(DEFAULT_MAX_WORDS_PER_LINE);

/// Updates the active max-words-per-line used by all subtitle exporters (`.SRT`, `.ASS`,
/// `.VTT`, `.TTML`, burn-in MP4, Source View, and live preview).
pub fn set_active_max_words_per_line(words: usize) {
    ACTIVE_MAX_WORDS_PER_LINE.store(words.clamp(3, 20), Ordering::Relaxed);
}

pub fn active_max_words_per_line() -> usize {
    ACTIVE_MAX_WORDS_PER_LINE
        .load(Ordering::Relaxed)
        .clamp(3, 20)
}

/// Splits any subtitle cue exceeding `max_words_per_cue` words (industry default: 14 words = 2 lines)
/// into balanced sequential cues with proportional timestamps, checking BOTH original text and
/// translation (so longer Urdu translations never overflow the user's chosen sentence limit) and
/// preferring natural punctuation breaks (`.`, `?`, `!`, `;`, `,`, `،`, `؛`, `۔`).
/// If `max_words_per_cue == 0`, returns unchanged.
pub fn split_segments_by_max_words(
    segments: Vec<TranscriptSegment>,
    max_words_per_cue: usize,
) -> Vec<TranscriptSegment> {
    if max_words_per_cue < 3 {
        return segments;
    }
    let mut out: Vec<TranscriptSegment> = Vec::with_capacity(segments.len());

    for seg in segments {
        let words: Vec<&str> = seg.text.split_whitespace().collect();
        let tr_words: Option<Vec<&str>> = seg
            .translation
            .as_deref()
            .map(|t| t.split_whitespace().collect::<Vec<_>>())
            .filter(|v| !v.is_empty());
        let max_track_words = words
            .len()
            .max(tr_words.as_ref().map(|v| v.len()).unwrap_or(0));
        if max_track_words <= max_words_per_cue || words.len() < 2 {
            out.push(seg);
            continue;
        }
        // Compute balanced chunk ranges so BOTH original & translation stay <= max_words_per_cue
        let num_chunks = max_track_words.div_ceil(max_words_per_cue).min(words.len());
        let mut ranges: Vec<(usize, usize)> = Vec::with_capacity(num_chunks);
        let mut cursor = 0usize;
        for c_idx in 0..num_chunks {
            let rem_chunks = num_chunks - c_idx;
            let rem_words = words.len() - cursor;
            if rem_chunks == 1 {
                ranges.push((cursor, words.len()));
                break;
            }
            let target = rem_words.div_ceil(rem_chunks).min(max_words_per_cue);
            let lo = (cursor + (target * 6 / 10).max(1)).min(words.len() - (rem_chunks - 1));
            let hi = (cursor + max_words_per_cue).min(words.len() - (rem_chunks - 1));
            let mut split_at = (cursor + target).clamp(lo, hi.max(lo));
            // Prefer splitting right after natural sentence/clause punctuation near target
            let mut best_dist = usize::MAX;
            for pos in lo..=hi.max(lo) {
                let prev_w = words[pos.saturating_sub(1)];
                if prev_w.ends_with(['.', '?', '!', ';', ',', '،', '؛', '۔', '؟']) {
                    let dist = pos.abs_diff(cursor + target);
                    if dist < best_dist {
                        best_dist = dist;
                        split_at = pos;
                    }
                }
            }
            ranges.push((cursor, split_at));
            cursor = split_at;
        }

        let total_chars: usize = ranges
            .iter()
            .map(|&(a, b)| {
                words[a..b]
                    .iter()
                    .map(|w| w.chars().count() + 1)
                    .sum::<usize>()
            })
            .sum::<usize>()
            .max(1);
        let total_dur = (seg.end_ms - seg.start_ms).max(400);

        let start_out_idx = out.len();
        let mut t_cur = seg.start_ms;
        let mut tr_cursor = 0usize;
        for (ri, &(a, b)) in ranges.iter().enumerate() {
            let piece_text = super::clean_cue_punctuation(&words[a..b].join(" "));
            let piece_chars: usize = words[a..b].iter().map(|w| w.chars().count() + 1).sum();
            let aligned_words: Vec<super::WordTimestamp> = if seg.words.len() == words.len() {
                seg.words[a..b].to_vec()
            } else {
                Vec::new()
            };
            let piece_end = if ri + 1 == ranges.len() {
                seg.end_ms
            } else if let Some(last_w) = aligned_words.last() {
                last_w.end_ms.clamp(t_cur + 250, seg.end_ms - 200)
            } else {
                let share =
                    ((total_dur as f64) * (piece_chars as f64 / total_chars as f64)).round() as i64;
                (t_cur + share.max(500))
                    .min(seg.end_ms - 250)
                    .max(t_cur + 250)
            };
            let piece_tr = tr_words.as_ref().map(|tw| {
                let raw_tr = if ri + 1 == ranges.len() {
                    tw[tr_cursor..].join(" ")
                } else {
                    let rem_tr = tw.len().saturating_sub(tr_cursor);
                    let rem_c = ranges.len() - ri;
                    let target_tr = ((tw.len() as f64) * (piece_chars as f64 / total_chars as f64))
                        .round()
                        .max(1.0) as usize;
                    let take = target_tr
                        .min(max_words_per_cue)
                        .min(rem_tr.saturating_sub(rem_c - 1).max(1));
                    let end_tr = (tr_cursor + take).min(tw.len());
                    let s = tw[tr_cursor..end_tr].join(" ");
                    tr_cursor = end_tr;
                    s
                };
                super::clean_cue_punctuation(&raw_tr)
            });
            out.push(TranscriptSegment {
                index: out.len() + 1,
                start_ms: t_cur,
                end_ms: piece_end,
                text: piece_text,
                translation: piece_tr.filter(|s| !s.trim().is_empty()),
                actor: seg.actor.clone(),
                is_music: seg.is_music,
                no_speech_prob: seg.no_speech_prob,
                words: aligned_words,
            });
            t_cur = piece_end;
        }
        super::clean_segments_punctuation(&mut out[start_out_idx..]);
    }

    for (i, seg) in out.iter_mut().enumerate() {
        seg.index = i + 1;
    }
    out
}

pub fn wrap_subtitle(text: &str, max_chars: usize) -> String {
    wrap_subtitle_words(text, max_chars, active_max_words_per_line())
}

/// Broadcast-grade balanced subtitle line wrapper enforcing BOTH `max_chars` AND `max_words`
/// per line (e.g. max 8 words / 42 chars). Balances 2-line wraps evenly (e.g. 6+6 instead of 8+4)
/// and prefers breaking after clause punctuation (`,`, `;`, `،`, `؛`, `.`, `۔`, `?`, `؟`, `!`).
pub fn wrap_subtitle_words(text: &str, max_chars: usize, max_words: usize) -> String {
    let max_c = max_chars.max(16);
    let max_w = max_words.max(3);

    text.split('\n')
        .map(|para| wrap_single_paragraph(para.trim(), max_c, max_w))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Returns `true` when the text is predominantly CJK (Japanese/Chinese/Korean)
/// where spaces between words are absent or rare and character-based wrapping is required.
pub fn is_cjk_dominant(text: &str) -> bool {
    let mut cjk = 0usize;
    let mut total = 0usize;
    for ch in text.chars() {
        if ch.is_whitespace() {
            continue;
        }
        total += 1;
        let cp = ch as u32;
        if (0x3040..=0x30FF).contains(&cp) // Hiragana / Katakana
            || (0x4E00..=0x9FFF).contains(&cp) // CJK Unified Ideographs
            || (0x3400..=0x4DBF).contains(&cp)
            || (0xAC00..=0xD7AF).contains(&cp)
        // Hangul
        {
            cjk += 1;
        }
    }
    total >= 4 && cjk * 3 >= total
}

fn wrap_cjk_paragraph(text: &str, max_chars: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    // Respect Netflix CJK line widths (<=16 chars; <=13 if Japanese kana present)
    let has_kana = chars
        .iter()
        .any(|&c| (0x3040..=0x30FF).contains(&(c as u32)));
    let limit = if has_kana {
        max_chars.clamp(8, 13)
    } else {
        max_chars.clamp(10, 16)
    };
    if chars.len() <= limit {
        return text.to_string();
    }
    // Balanced 2-line split preferring CJK punctuation breaks (。、！？，；)
    if chars.len() <= limit * 2 {
        let mid = chars.len() / 2;
        let lo = chars.len().saturating_sub(limit).max(1);
        let hi = limit.min(chars.len() - 1);
        let mut best = mid.clamp(lo, hi);
        let mut best_score = i64::MAX;
        for pos in lo..=hi {
            let diff = (pos as i64 - mid as i64).abs() * 2;
            let punct_bonus = if matches!(
                chars[pos - 1],
                '。' | '、' | '！' | '？' | '，' | '；' | ',' | '.' | '!' | '?' | ' '
            ) {
                -10
            } else {
                0
            };
            let score = diff + punct_bonus;
            if score < best_score {
                best_score = score;
                best = pos;
            }
        }
        let left: String = chars[..best].iter().collect();
        let right: String = chars[best..].iter().collect();
        return format!("{}\n{}", left.trim(), right.trim());
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let end = (i + limit).min(chars.len());
        let chunk: String = chars[i..end].iter().collect();
        out.push(chunk.trim().to_string());
        i = end;
    }
    out.join("\n")
}

fn wrap_single_paragraph(text: &str, max_chars: usize, max_words: usize) -> String {
    if is_cjk_dominant(text) {
        return wrap_cjk_paragraph(text, max_chars);
    }
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.len() <= 1 {
        return text.to_string();
    }
    let total_chars = text.chars().count();
    if words.len() <= max_words && total_chars <= max_chars {
        return words.join(" ");
    }

    // Try a balanced 2-line broadcast wrap first (looks way cleaner centered on video!)
    if words.len() <= max_words * 2 {
        let mut best_split: Option<(usize, i64)> = None;
        for split in 1..words.len() {
            let left_w = split;
            let right_w = words.len() - split;
            if left_w > max_words || right_w > max_words {
                continue;
            }
            let left_c: usize = words[..split]
                .iter()
                .map(|w| w.chars().count())
                .sum::<usize>()
                + split.saturating_sub(1);
            let right_c: usize = words[split..]
                .iter()
                .map(|w| w.chars().count())
                .sum::<usize>()
                + right_w.saturating_sub(1);
            if left_c > max_chars + 4 || right_c > max_chars + 4 {
                continue;
            }
            // Lower score = better balance; give strong bonus for punctuation break
            let diff =
                (left_c as i64 - right_c as i64).abs() + (left_w as i64 - right_w as i64).abs() * 3;
            let punct_bonus =
                if words[split - 1].ends_with([',', ';', '،', '؛', '.', '۔', '?', '؟', '!']) {
                    -10
                } else {
                    0
                };
            let overflow_pen = ((left_c.saturating_sub(max_chars)
                + right_c.saturating_sub(max_chars)) as i64)
                * 15;
            let score = diff + punct_bonus + overflow_pen;
            if best_split.is_none_or(|(_, bs)| score < bs) {
                best_split = Some((split, score));
            }
        }
        if let Some((split, _)) = best_split {
            return format!("{}\n{}", words[..split].join(" "), words[split..].join(" "));
        }
    }

    // Fallback for 3+ lines: greedy wrap respecting both max_words and max_chars
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut cur_words = 0usize;
    for word in words {
        let next_len = if current.is_empty() {
            word.chars().count()
        } else {
            current.chars().count() + 1 + word.chars().count()
        };
        if !current.is_empty() && (cur_words >= max_words || next_len > max_chars) {
            lines.push(current);
            current = word.to_string();
            cur_words = 1;
        } else {
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(word);
            cur_words += 1;
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines.join("\n")
}

#[cfg(test)]
mod wrap_tests {
    use super::*;
    use crate::subtitle::{AssStyleConfig, BurnTrackMode, ass_writer::build_ass_script};

    #[test]
    fn ass_auto_keeps_a_fitting_cue_slightly_over_the_character_target() {
        let short = "Welcome, everyone! Consider yourselves home.";
        let long = "Welcome, everyone! Consider yourselves officially home.";
        assert_eq!(short.chars().count(), 44);
        let cue = TranscriptSegment {
            index: 1,
            start_ms: 0,
            end_ms: 2000,
            text: long.to_string(),
            translation: Some(short.to_string()),
            actor: None,
            is_music: false,
            no_speech_prob: 0.0,
            words: Vec::new(),
        };
        let style = AssStyleConfig {
            font_size: 52,
            font_name: "DejaVu Sans".to_string(),
            effect: crate::subtitle::AssEffect::None,
            ..AssStyleConfig::default()
        };
        for (track, should_wrap) in [
            (BurnTrackMode::TranslatedOnly, false),
            (BurnTrackMode::OriginalOnly, true),
        ] {
            let script = build_ass_script(std::slice::from_ref(&cue), track, 42, &style).unwrap();
            let ass = String::from_utf8(script).unwrap();
            let dialogue = ass
                .lines()
                .find(|line| line.starts_with("Dialogue:"))
                .unwrap();
            assert_eq!(dialogue.contains(r"\N"), should_wrap, "{dialogue}");
        }
    }

    #[test]
    fn one_line_disables_wrapping_for_both_styled_tracks() {
        let body = "These words and the imported break\nwould usually need to wrap.";
        let cue = TranscriptSegment {
            index: 1,
            start_ms: 0,
            end_ms: 1800,
            text: body.to_string(),
            translation: Some("یہ ایک لمبی سطر ہے جس میں\\Nدرآمد شدہ وقفہ بھی ہے۔".to_string()),
            actor: None,
            is_music: false,
            no_speech_prob: 0.0,
            words: Vec::new(),
        };
        let style = AssStyleConfig {
            single_line: true,
            font_size: 170,
            ..AssStyleConfig::default()
        };
        let ass = build_ass_script(&[cue], BurnTrackMode::Bilingual, 24, &style).unwrap();
        let script = String::from_utf8(ass).unwrap();
        let events: Vec<_> = script
            .lines()
            .filter(|line| line.starts_with("Dialogue:"))
            .collect();
        assert_eq!(events.len(), 2);
        assert!(
            events
                .iter()
                .all(|line| line.contains(r"\q2") && !line.contains(r"\N"))
        );
        assert!(events[0].contains("break would"));
        assert!(events[1].contains("میں درآمد"));
    }

    #[test]
    fn test_wrap_subtitle_words_balanced_8_words_and_cue_split() {
        let long_ur =
            "میں رسم و رواج کا پابند ہوں؛ تمہارے سلطان نے اپنے ہم مذہب کے ساتھ جو سلوک کیا...";
        let wrapped = wrap_subtitle_words(long_ur, 42, 8);
        let lines: Vec<&str> = wrapped.lines().collect();
        assert!(lines.len() >= 2, "18-word Urdu line should wrap: {wrapped}");
        assert!(lines.iter().all(|l| l.split_whitespace().count() <= 8));

        let med_ur = "تمہارے سلطان نے اپنے ہم مذہب کے ساتھ جو سلوک کیا وہ ناقابلِ معافی ہے۔";
        let med_wrapped = wrap_subtitle_words(med_ur, 42, 8);
        let med_lines: Vec<&str> = med_wrapped.lines().collect();
        assert_eq!(
            med_lines.len(),
            2,
            "14-word Urdu line should balance into 2 lines: {med_wrapped}"
        );
        assert!(med_lines.iter().all(|l| l.split_whitespace().count() <= 8));

        // 15-word transcription cue should auto-split into 2 cues of <= 10 words each
        let segs = vec![TranscriptSegment {
            index: 1,
            start_ms: 1000,
            end_ms: 7000,
            text: "Ben töre bilirim; senin padişahının dindaşına ettiğini ben kâfire dahi etmem, bunu herkes bilsin.".to_string(),
            translation: Some(long_ur.to_string()),
            actor: None,
            is_music: false,
            no_speech_prob: 0.01,
            words: Vec::new(),
        }];
        let split = split_segments_by_max_words(segs, 10);
        assert_eq!(split.len(), 2);
        assert!(split[0].text.split_whitespace().count() <= 10);
        assert!(split[1].text.split_whitespace().count() <= 10);
        assert_eq!(split[0].start_ms, 1000);
        assert_eq!(split[1].end_ms, 7000);

        // Industry defaults (Netflix/BBC: 7 words/line, 14 words/cue) & active runtime setting
        assert_eq!(DEFAULT_MAX_WORDS_PER_LINE, 7);
        assert_eq!(DEFAULT_MAX_WORDS_PER_CUE, 14);
        set_active_max_words_per_line(5);
        let reels_wrap = wrap_subtitle("One two three four five six seven eight nine ten", 60);
        assert_eq!(reels_wrap.lines().count(), 2);
        assert!(
            reels_wrap
                .lines()
                .all(|l| l.split_whitespace().count() <= 5)
        );
        set_active_max_words_per_line(DEFAULT_MAX_WORDS_PER_LINE);
    }

    #[test]
    fn test_cjk_wrapping_japanese_and_chinese() {
        assert!(is_cjk_dominant(
            "これは日本語の字幕テストです。長すぎる行を自動で折り返します。"
        ));
        assert!(!is_cjk_dominant("Hello world this is an English subtitle."));

        let jp = "これは日本語の字幕テストです。長すぎる行を折り返します";
        let wrapped_jp = wrap_subtitle_words(jp, 42, 7);
        let lines: Vec<&str> = wrapped_jp.lines().collect();
        assert!(
            lines.len() >= 2,
            "Japanese line should wrap by CJK char limit: {wrapped_jp}"
        );
        assert!(lines.iter().all(|l| l.chars().count() <= 13));

        let zh = "这是一个用于测试中文字幕自动换行功能的长句子例子";
        let wrapped_zh = wrap_subtitle_words(zh, 42, 7);
        let zh_lines: Vec<&str> = wrapped_zh.lines().collect();
        assert_eq!(
            zh_lines.len(),
            2,
            "Chinese line should balance into 2 lines: {wrapped_zh}"
        );
        assert!(zh_lines.iter().all(|l| l.chars().count() <= 16));
    }
}
