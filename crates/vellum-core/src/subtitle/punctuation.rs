use super::TranscriptSegment;
use std::sync::atomic::{AtomicBool, Ordering};

const DANGLING_END_PUNCT: &[char] = &[',', '،', ';', '؛', ':'];
const ORPHAN_START_PUNCT: &[char] = &[',', '،', ';', '؛', ':'];
const SENTENCE_END_PUNCT: &[char] = &['.', '?', '!', '۔', '؟'];

static STRIP_TRAILING_COMMAS: AtomicBool = AtomicBool::new(true);

/// Controls whether dangling trailing commas/semicolons/colons at cue ends are stripped
/// automatically (enabled by default per modern broadcast subtitle guidelines).
pub fn set_strip_trailing_commas(enabled: bool) {
    STRIP_TRAILING_COMMAS.store(enabled, Ordering::Relaxed);
}

pub fn strip_trailing_commas_enabled() -> bool {
    STRIP_TRAILING_COMMAS.load(Ordering::Relaxed)
}

/// Broadcast-grade single-cue punctuation hygiene (0 ms, 100% offline):
/// - Preserves leading/trailing `♪` music markers while cleaning the interior text.
/// - Strips dangling trailing commas/semicolons/colons (`,`, `،`, `;`, `؛`, `:`) at cue ends
///   (and right before a closing `♪`, e.g. `"♪ ey canım, ♪"` -> `"♪ ey canım ♪"`).
/// - Strips orphaned leading punctuation left behind by manual or automatic splits
///   while preserving intentional ellipses (`...`, `…`) and dialogue dashes (`- `, `– `, `— `).
/// - Collapses accidental duplicate punctuation (`,,`, `،،`, `;;`, `؛؛`) and fixes
///   bad whitespace before punctuation (`word , next` -> `word, next`) without breaking
///   numbers (`1,500`, `12:30`, `3.5`) or ASS/HTML tags.
pub fn clean_cue_punctuation(input: &str) -> String {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    // Preserve surrounding music markers (`♪ ... ♪`) while cleaning interior lines
    let has_lead_music = trimmed.starts_with('♪');
    let has_trail_music = trimmed.ends_with('♪') && trimmed.chars().count() > 1;
    let core = if has_lead_music || has_trail_music {
        trimmed
            .trim_start_matches('♪')
            .trim_end_matches('♪')
            .trim()
    } else {
        trimmed
    };
    if core.is_empty() {
        return trimmed.to_string();
    }

    let cleaned_lines: Vec<String> = core
        .split('\n')
        .map(clean_line_internal)
        .filter(|l| !l.is_empty())
        .collect();
    let mut joined = cleaned_lines.join("\n");

    // Strip orphaned leading punctuation (not ellipses or dialogue dashes)
    joined = strip_orphan_leading_punct(&joined);

    // Strip dangling trailing comma/semicolon/colon at the end of the cue (when enabled)
    if strip_trailing_commas_enabled() {
        joined = strip_dangling_trailing_punct(&joined);
    }

    if joined.is_empty() {
        return String::new();
    }

    if has_lead_music && has_trail_music {
        format!("♪ {joined} ♪")
    } else if has_lead_music {
        format!("♪ {joined}")
    } else if has_trail_music {
        format!("{joined} ♪")
    } else {
        joined
    }
}

/// Cleans both halves of a freshly split subtitle cue:
/// - Strips dangling trailing `,` / `،` / `;` / `؛` / `:` from `left`.
/// - Strips orphaned leading punctuation from `right`.
/// - If `left` ends with sentence-terminating punctuation (`.` / `?` / `!` / `۔` / `؟`),
///   ensures the first alphabetic character of `right` is capitalized.
pub fn clean_split_pair(left: &str, right: &str) -> (String, String) {
    let l = clean_cue_punctuation(left);
    let mut r = clean_cue_punctuation(right);
    if ends_with_sentence_terminator(&l) {
        r = capitalize_first_letter(&r);
    }
    (l, r)
}

/// Runs broadcast punctuation hygiene across all cues (original + translation) and
/// ensures cues starting right after a sentence terminator (`.`, `?`, `!`) begin capitalized.
/// Returns the number of cues modified.
pub fn clean_segments_punctuation(segments: &mut [TranscriptSegment]) -> usize {
    let mut changed = 0usize;
    let mut prev_text_ended_sentence = false;
    let mut prev_tr_ended_sentence = false;

    for seg in segments.iter_mut() {
        let mut cue_changed = false;

        let mut new_text = clean_cue_punctuation(&seg.text);
        if prev_text_ended_sentence && !seg.is_music {
            new_text = capitalize_first_letter(&new_text);
        }
        prev_text_ended_sentence = ends_with_sentence_terminator(&new_text);
        if new_text != seg.text {
            seg.text = new_text;
            cue_changed = true;
        }

        if let Some(ref mut tr) = seg.translation {
            let mut new_tr = clean_cue_punctuation(tr);
            if prev_tr_ended_sentence && !seg.is_music {
                new_tr = capitalize_first_letter(&new_tr);
            }
            prev_tr_ended_sentence = ends_with_sentence_terminator(&new_tr);
            if new_tr != *tr {
                *tr = new_tr;
                cue_changed = true;
            }
        } else {
            prev_tr_ended_sentence = false;
        }

        if cue_changed {
            changed += 1;
        }
    }

    changed
}

fn clean_line_internal(line: &str) -> String {
    // Collapse consecutive spaces/tabs
    let collapsed = line.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() {
        return String::new();
    }

    // 1. Remove stray space BEFORE punctuation (except ellipses/dashes/opening quotes)
    let chars: Vec<char> = collapsed.chars().collect();
    let mut no_space_before = String::with_capacity(collapsed.len());
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == ' ' && i + 1 < chars.len() {
            let next = chars[i + 1];
            let is_ellipsis = next == '.' && i + 2 < chars.len() && chars[i + 2] == '.';
            if matches!(next, ',' | '،' | ';' | '؛' | '!' | '?' | '؟' | '۔')
                || (next == '.' && !is_ellipsis)
            {
                i += 1;
                continue;
            }
        }
        no_space_before.push(chars[i]);
        i += 1;
    }

    // 2. Collapse accidental duplicate commas/semicolons and mixed comma+period typos
    let mut deduped = no_space_before;
    for (bad, good) in [
        (",,", ","),
        ("،،", "،"),
        (";;", ";"),
        ("؛؛", "؛"),
        (",.", "."),
        (".,", "."),
        ("،۔", "۔"),
        ("۔،", "۔"),
    ] {
        while deduped.contains(bad) {
            deduped = deduped.replace(bad, good);
        }
    }

    // 3. Ensure a space after `,` / `;` / `،` / `؛` when followed directly by a letter
    //    (preserves digits like `1,500`, decimals `3.5`, times `12:30`, closing quotes/brackets, and tags)
    let dchars: Vec<char> = deduped.chars().collect();
    let mut spaced = String::with_capacity(deduped.len() + 4);
    let mut in_tag = false;
    for idx in 0..dchars.len() {
        let c = dchars[idx];
        if c == '{' || c == '<' {
            in_tag = true;
        } else if c == '}' || c == '>' {
            in_tag = false;
        }
        spaced.push(c);
        if !in_tag && matches!(c, ',' | ';' | '،' | '؛') {
            if let Some(&next) = dchars.get(idx + 1) {
                if next.is_alphabetic() {
                    spaced.push(' ');
                }
            }
        }
    }

    spaced.trim().to_string()
}

fn strip_orphan_leading_punct(s: &str) -> String {
    let mut cur = s.trim_start();
    while let Some(first) = cur.chars().next() {
        if ORPHAN_START_PUNCT.contains(&first) {
            cur = cur[first.len_utf8()..].trim_start();
        } else {
            break;
        }
    }
    cur.to_string()
}

fn strip_dangling_trailing_punct(s: &str) -> String {
    let mut cur = s.trim_end();
    while let Some(last) = cur.chars().next_back() {
        if DANGLING_END_PUNCT.contains(&last) {
            cur = cur[..cur.len() - last.len_utf8()].trim_end();
        } else {
            break;
        }
    }
    cur.to_string()
}

fn ends_with_sentence_terminator(s: &str) -> bool {
    let trimmed = s
        .trim_end()
        .trim_end_matches(|c| matches!(c, '♪' | '"' | '\'' | '”' | '’' | ')' | ']'))
        .trim_end();
    if trimmed.ends_with("...") || trimmed.ends_with('…') {
        return false;
    }
    trimmed
        .chars()
        .next_back()
        .is_some_and(|c| SENTENCE_END_PUNCT.contains(&c))
}

fn capitalize_first_letter(s: &str) -> String {
    if s.is_empty() {
        return String::new();
    }
    // Skip leading tags (`<i>`, `{\an8}`), music marker `♪`, quotes, or dialogue dash `- `
    let mut chars = s.char_indices().peekable();
    let mut in_brace = false;
    let mut in_angle = false;
    while let Some((byte_idx, ch)) = chars.next() {
        if ch == '{' {
            in_brace = true;
            continue;
        }
        if in_brace {
            if ch == '}' {
                in_brace = false;
            }
            continue;
        }
        if ch == '<' {
            in_angle = true;
            continue;
        }
        if in_angle {
            if ch == '>' {
                in_angle = false;
            }
            continue;
        }
        if ch.is_whitespace() || matches!(ch, '♪' | '-' | '–' | '—' | '"' | '\'' | '“' | '‘' | '(') {
            continue;
        }
        if ch.is_lowercase() {
            let up: String = ch.to_uppercase().collect();
            let mut out = String::with_capacity(s.len() + up.len());
            out.push_str(&s[..byte_idx]);
            out.push_str(&up);
            out.push_str(&s[byte_idx + ch.len_utf8()..]);
            return out;
        }
        break;
    }
    s.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_dangling_commas_and_preserves_internal_grammar_and_music() {
        assert_eq!(
            clean_cue_punctuation("Ben töre bilirim,"),
            "Ben töre bilirim"
        );
        assert_eq!(
            clean_cue_punctuation("♪ ey canım, ♪"),
            "♪ ey canım ♪"
        );
        assert_eq!(
            clean_cue_punctuation("یہ دیکھو،"),
            "یہ دیکھو"
        );
        assert_eq!(
            clean_cue_punctuation("Mehmed, Fetihler Sultanı;"),
            "Mehmed, Fetihler Sultanı"
        );
        assert_eq!(
            clean_cue_punctuation(", sen kimsin , dostum ?"),
            "sen kimsin, dostum?"
        );
        // Preserves numbers, times, ellipses, and internal commas
        assert_eq!(
            clean_cue_punctuation("At 12:30, we had 1,500 men..."),
            "At 12:30, we had 1,500 men..."
        );
    }

    #[test]
    fn clean_split_pair_handles_commas_and_sentence_capitalization() {
        let (l, r) = clean_split_pair("Ben töre bilirim,", ", senin padişahın.");
        assert_eq!(l, "Ben töre bilirim");
        assert_eq!(r, "senin padişahın.");

        let (l2, r2) = clean_split_pair("Who are you?", "tell me now.");
        assert_eq!(l2, "Who are you?");
        assert_eq!(r2, "Tell me now.");

        let (l3, r3) = clean_split_pair("Wait...", "don't go.");
        assert_eq!(l3, "Wait...");
        assert_eq!(r3, "don't go.");
    }

    #[test]
    fn clean_segments_punctuation_cleans_both_tracks_and_cross_cue_casing() {
        let mut segs = vec![
            TranscriptSegment {
                index: 1,
                start_ms: 0,
                end_ms: 2000,
                text: "Hello, world,".into(),
                translation: Some("سلام، دنیا،".into()),
                actor: None,
                is_music: false,
                no_speech_prob: 0.0,
                words: Vec::new(),
            },
            TranscriptSegment {
                index: 2,
                start_ms: 2100,
                end_ms: 4000,
                text: "where are we going?".into(),
                translation: Some("ہم کہاں جا رہے ہیں؟".into()),
                actor: None,
                is_music: false,
                no_speech_prob: 0.0,
                words: Vec::new(),
            },
            TranscriptSegment {
                index: 3,
                start_ms: 4100,
                end_ms: 6000,
                text: "to the castle.".into(),
                translation: Some("قلعے کی طرف۔".into()),
                actor: None,
                is_music: false,
                no_speech_prob: 0.0,
                words: Vec::new(),
            },
        ];
        let fixed = clean_segments_punctuation(&mut segs);
        assert_eq!(fixed, 2);
        assert_eq!(segs[0].text, "Hello, world");
        assert_eq!(segs[0].translation.as_deref(), Some("سلام، دنیا"));
        assert_eq!(segs[1].text, "where are we going?");
        assert_eq!(segs[2].text, "To the castle.");
    }
}
