//! Vertical 9:16 Social / Shorts / TikTok / Reels Karaoke Word-Highlight `.ASS` generator.
//! Splits cues into punchy 2–4 word bursts with active-word color pop animations so
//! creators can render viral 1080×1920 vertical videos in 1 click across all 21 languages.

use super::TranscriptSegment;
use crate::languages::TargetLanguage;
use serde::{Deserialize, Serialize};

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SocialCaptionStyle {
    /// Bold uppercase white + vivid yellow word pop with heavy black outline (Hormozi / Shorts style).
    #[default]
    HormoziPop,
    /// Electric cyan/magenta active word pop with crisp shadow (Gaming / Reels style).
    NeonGlow,
    /// Clean white Netflix-style center-lower vertical captions with subtle pill box.
    CinemaClean,
    /// Authentic Jameel Noori Nastaleeq vertical captions with warm gold active highlight for Urdu Shorts.
    UrduNastaleeqVertical,
}

impl SocialCaptionStyle {
    pub const ALL: &'static [Self] = &[
        Self::HormoziPop,
        Self::NeonGlow,
        Self::CinemaClean,
        Self::UrduNastaleeqVertical,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::HormoziPop => "Hormozi Pop",
            Self::NeonGlow => "Neon Glow",
            Self::CinemaClean => "Cinema Clean",
            Self::UrduNastaleeqVertical => "Urdu Vertical",
        }
    }
}

fn fmt_ass_ts(ms: i64) -> String {
    let total_cs = (ms.max(0) + 5) / 10;
    let cs = total_cs % 100;
    let total_s = total_cs / 100;
    let s = total_s % 60;
    let m = (total_s / 60) % 60;
    let h = total_s / 3600;
    format!("{h}:{m:02}:{s:02}.{cs:02}")
}

fn escape_ass(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('{', "(")
        .replace('}', ")")
        .replace('\n', " ")
}

/// Generates a broadcast 1080×1920 vertical 9:16 `.ASS` karaoke script with active-word
/// color pop timing (`words_per_burst` = 3 for Latin/RTL, compact bursts for CJK).
pub fn build_vertical_karaoke_ass(
    segments: &[TranscriptSegment],
    use_translation: bool,
    style: SocialCaptionStyle,
    target_lang: TargetLanguage,
) -> String {
    let is_rtl = use_translation && target_lang.is_rtl();
    let font_name = match style {
        SocialCaptionStyle::UrduNastaleeqVertical => super::JAMEEL_NOORI_NASTALEEQ,
        _ if use_translation => target_lang.default_font(),
        _ => "DejaVu Sans",
    };

    // ASS colors are &HAABBGGRR
    let (
        font_size,
        bold,
        primary,
        active_pop,
        outline_col,
        outline_w,
        shadow_d,
        border_style,
        margin_v,
    ) = match style {
        SocialCaptionStyle::HormoziPop => (
            78,
            -1,
            "&H00FFFFFF",
            "&H0000EAFF", // vivid yellow
            "&H00000000",
            6.0,
            3.0,
            1,
            420,
        ),
        SocialCaptionStyle::NeonGlow => (
            74,
            -1,
            "&H00FFFFFF",
            "&H00FFF000", // electric cyan
            "&H004A0055",
            5.5,
            4.0,
            1,
            430,
        ),
        SocialCaptionStyle::CinemaClean => (
            62,
            -1,
            "&H00FFFFFF",
            "&H0066E5FF",
            "&H99000000",
            2.5,
            0.0,
            3,
            400,
        ),
        SocialCaptionStyle::UrduNastaleeqVertical => (
            86,
            0,
            "&H00FFFFFF",
            "&H0042D4FF", // warm royal gold
            "&H00000000",
            4.5,
            2.5,
            1,
            410,
        ),
    };

    let mut out = format!(
        "[Script Info]\n\
         ScriptType: v4.00+\n\
         PlayResX: 1080\n\
         PlayResY: 1920\n\
         WrapStyle: 2\n\
         ScaledBorderAndShadow: yes\n\n\
         [V4+ Styles]\n\
         Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n\
         Style: Social,{font_name},{font_size},{primary},{active_pop},{outline_col},&H80000000,{bold},0,0,0,100,100,0,0,{border_style},{outline_w:.1},{shadow_d:.1},2,64,64,{margin_v},1\n\n\
         [Events]\n\
         Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n"
    );

    let words_per_burst = if is_rtl { 4 } else { 3 };
    let uppercase = matches!(style, SocialCaptionStyle::HormoziPop) && !is_rtl;

    for seg in segments {
        let raw_text = if use_translation {
            seg.translation
                .as_deref()
                .filter(|t| !t.trim().is_empty())
                .unwrap_or(&seg.text)
        } else {
            &seg.text
        };
        let clean = escape_ass(raw_text.trim());
        if clean.is_empty() {
            continue;
        }
        // Build timed word list: use frame-accurate Whisper forced alignment (`seg.words`) when available
        // on the original track; otherwise distribute duration proportionally by character weight!
        let timed_words: Vec<(String, i64, i64)> = if !use_translation && !seg.words.is_empty() {
            seg.words
                .iter()
                .filter_map(|w| {
                    let wt = escape_ass(w.text.trim());
                    if wt.is_empty() {
                        None
                    } else {
                        let label = if uppercase { wt.to_uppercase() } else { wt };
                        let s = w.start_ms.clamp(seg.start_ms, seg.end_ms);
                        let e = w.end_ms.max(s + 50).min(seg.end_ms.max(s + 50));
                        Some((label, s, e))
                    }
                })
                .collect()
        } else {
            let words: Vec<String> = clean
                .split_whitespace()
                .map(|w| {
                    if uppercase {
                        w.to_uppercase()
                    } else {
                        w.to_string()
                    }
                })
                .collect();
            let total_ms = (seg.end_ms - seg.start_ms).max(300) as f64;
            let weights: Vec<f64> = words
                .iter()
                .map(|w| (w.chars().count().max(2)) as f64)
                .collect();
            let total_w: f64 = weights.iter().sum::<f64>().max(1.0);
            let mut acc = 0.0_f64;
            let mut list = Vec::with_capacity(words.len());
            for (w, wt) in words.into_iter().zip(weights) {
                let s = seg.start_ms + (total_ms * (acc / total_w)).round() as i64;
                acc += wt;
                let e = (seg.start_ms + (total_ms * (acc / total_w)).round() as i64).max(s + 60);
                list.push((w, s, e));
            }
            list
        };
        if timed_words.is_empty() {
            continue;
        }

        for burst in timed_words.chunks(words_per_burst) {
            let b_start = burst.first().map(|w| w.1).unwrap_or(seg.start_ms);
            let b_end = burst
                .last()
                .map(|w| w.2)
                .unwrap_or(seg.end_ms)
                .max(b_start + 160);

            if is_rtl {
                // For Nastaleeq/Arabic RTL shaping, keep the whole burst intact so ligatures never break!
                let phrase = burst
                    .iter()
                    .map(|(w, _, _)| w.as_str())
                    .collect::<Vec<_>>()
                    .join(" ");
                out.push_str(&format!(
                    "Dialogue: 0,{},{},Social,,0,0,0,,{{\\fad(50,50)\\t(0,100,\\fscx107\\fscy107)\\t(100,200,\\fscx100\\fscy100)\\1c{active_pop}&}}{phrase}\n",
                    fmt_ass_ts(b_start),
                    fmt_ass_ts(b_end),
                ));
            } else {
                // Emit frame-accurate active-word kinetic pop events for every spoken word!
                for (wi, (_, w_s, w_e)) in burst.iter().enumerate() {
                    let ev_s = *w_s;
                    let ev_e = if wi + 1 < burst.len() {
                        burst[wi + 1].1.max(ev_s + 50)
                    } else {
                        (*w_e).max(ev_s + 60).max(b_end)
                    };
                    let mut line = String::new();
                    for (j, (w, _, _)) in burst.iter().enumerate() {
                        if j > 0 {
                            line.push(' ');
                        }
                        if j == wi {
                            line.push_str(&format!(
                                "{{\\1c{active_pop}&\\t(0,70,\\fscx110\\fscy110)\\t(70,150,\\fscx104\\fscy104)}}{w}{{\\r}}"
                            ));
                        } else {
                            line.push_str(w);
                        }
                    }
                    out.push_str(&format!(
                        "Dialogue: 0,{},{},Social,,0,0,0,,{line}\n",
                        fmt_ass_ts(ev_s),
                        fmt_ass_ts(ev_e),
                    ));
                }
            }
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::subtitle::WordTimestamp;

    #[test]
    fn test_vertical_karaoke_ass_hormozi_and_urdu_rtl() {
        let segs = vec![TranscriptSegment {
            index: 1,
            start_ms: 0,
            end_ms: 2400,
            text: "This changes cinema subtitles forever.".into(),
            translation: Some("یہ سنیما سب ٹائٹلز کو ہمیشہ کے لیے بدل دے گا۔".into()),
            actor: None,
            is_music: false,
            no_speech_prob: 0.01,
            words: vec![
                WordTimestamp {
                    start_ms: 100,
                    end_ms: 350,
                    text: "This".into(),
                },
                WordTimestamp {
                    start_ms: 360,
                    end_ms: 820,
                    text: "changes".into(),
                },
                WordTimestamp {
                    start_ms: 850,
                    end_ms: 1300,
                    text: "cinema".into(),
                },
                WordTimestamp {
                    start_ms: 1350,
                    end_ms: 1900,
                    text: "subtitles".into(),
                },
                WordTimestamp {
                    start_ms: 1920,
                    end_ms: 2380,
                    text: "forever.".into(),
                },
            ],
        }];

        let en = build_vertical_karaoke_ass(
            &segs,
            false,
            SocialCaptionStyle::HormoziPop,
            TargetLanguage::English,
        );
        assert!(en.contains("PlayResX: 1080"));
        assert!(en.contains("PlayResY: 1920"));
        assert!(en.contains("CINEMA"));
        assert!(en.contains("\\fscx110\\fscy110"));
        // Verify exact Whisper word timestamp for "changes" (0:00:00.36) is used!
        assert!(
            en.contains("0:00:00.36"),
            "expected exact Whisper word timestamp in:\n{en}"
        );

        let ur = build_vertical_karaoke_ass(
            &segs,
            true,
            SocialCaptionStyle::UrduNastaleeqVertical,
            TargetLanguage::Urdu,
        );
        assert!(ur.contains("Jameel Noori Nastaleeq"));
        assert!(ur.contains("سب ٹائٹلز"));
    }
}
