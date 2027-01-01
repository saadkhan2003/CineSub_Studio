mod ass_render;
mod ass_style;
mod ass_writer;
mod parsers;
mod punctuation;
pub mod quran;
mod social_karaoke;
mod wrap;
mod writers;

pub use ass_style::*;
pub use ass_writer::*;
pub use parsers::*;
pub use punctuation::*;
pub use social_karaoke::*;
pub use wrap::*;
pub use writers::*;

use serde::{Deserialize, Serialize};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OutputFormat {
    Srt,
    Vtt,
    Ass,
    Sbv,
    Ttml,
    Csv,
    Txt,
    Json,
    All,
}

impl OutputFormat {
    pub const ALL: &'static [OutputFormat] = &[
        Self::All,
        Self::Srt,
        Self::Ass,
        Self::Vtt,
        Self::Sbv,
        Self::Ttml,
        Self::Csv,
        Self::Txt,
        Self::Json,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All (SRT + ASS + TXT + JSON)",
            Self::Srt => "SRT (.srt)",
            Self::Ass => "Styled ASS (.ass)",
            Self::Vtt => "WebVTT (.vtt)",
            Self::Sbv => "YouTube (.sbv)",
            Self::Ttml => "Netflix TTML (.ttml)",
            Self::Csv => "Spreadsheet (.csv)",
            Self::Txt => "Plain Text (.txt)",
            Self::Json => "JSON (.json)",
        }
    }
}

/// Frame-accurate per-word timestamp extracted from Whisper token timestamps
/// (used for kinetic 9:16 karaoke highlights and word-accurate cue splitting).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WordTimestamp {
    pub start_ms: i64,
    pub end_ms: i64,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TranscriptSegment {
    pub index: usize,
    pub start_ms: i64,
    pub end_ms: i64,
    pub text: String,
    #[serde(default)]
    pub translation: Option<String>,
    #[serde(default)]
    pub actor: Option<String>,
    pub is_music: bool,
    pub no_speech_prob: f32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<WordTimestamp>,
}

impl TranscriptSegment {
    /// Text to review when either language track may be missing.
    pub fn review_text(&self, prefer_translation: bool) -> &str {
        let original = self.text.trim();
        let translation = self.translation.as_deref().unwrap_or("").trim();
        if original.is_empty() || (prefer_translation && !translation.is_empty()) {
            translation
        } else {
            original
        }
    }
}

pub fn clean_segments(raw: Vec<TranscriptSegment>) -> Vec<TranscriptSegment> {
    const HALLUCINATION_BLACKLIST: &[&str] = &[
        "altyazı m.k.",
        "altyazı mk",
        "abone olmayı unutmayın",
        "izlediğiniz için teşekkürler",
        "izlediğiniz için teşekkür ederim",
        "beğenmeyi unutmayın",
        "kanalıma abone olun",
        "müzik",
        "[müzik]",
        "(müzik)",
        "♪",
    ];

    let mut cleaned: Vec<TranscriptSegment> = Vec::with_capacity(raw.len());
    let mut last_lower = String::new();
    let mut repeat_count = 0usize;

    for mut seg in raw {
        let trimmed = seg.text.trim();
        if trimmed.is_empty() || seg.end_ms <= seg.start_ms {
            continue;
        }

        let lower = trimmed.to_lowercase();
        if HALLUCINATION_BLACKLIST.iter().any(|b| lower == *b) {
            continue;
        }

        if lower == last_lower {
            repeat_count += 1;
            if repeat_count >= 2 {
                continue;
            }
        } else {
            last_lower = lower;
            repeat_count = 0;
        }

        seg.text = clean_cue_punctuation(&seg.text);
        if seg.text.trim().is_empty() {
            continue;
        }
        seg.index = cleaned.len() + 1;
        cleaned.push(seg);
    }

    clean_segments_punctuation(&mut cleaned);
    cleaned
}

pub fn format_segment_text(seg: &TranscriptSegment, max_chars: usize) -> String {
    let body = if seg.is_music {
        format!("♪ {} ♪", seg.text.trim_matches(|c| c == '♪' || c == ' '))
    } else {
        seg.text.clone()
    };
    wrap_subtitle(&body, max_chars)
}

/// Exports translated subtitles (`.en.srt`, `.ur.srt`, `.ar.srt`, etc.),
/// optionally stacking Turkish + Translated lines in bilingual mode.

pub fn format_ts(ms: i64, sep: char) -> String {
    let clamped = ms.max(0);
    let hours = clamped / 3_600_000;
    let minutes = (clamped % 3_600_000) / 60_000;
    let seconds = (clamped % 60_000) / 1_000;
    let millis = clamped % 1_000;
    format!("{hours:02}:{minutes:02}:{seconds:02}{sep}{millis:03}")
}

pub fn format_short_ts(ms: i64) -> String {
    let clamped = ms.max(0);
    let hours = clamped / 3_600_000;
    let minutes = (clamped % 3_600_000) / 60_000;
    let seconds = (clamped % 60_000) / 1_000;
    let hundredths = (clamped % 1_000) / 10;
    if hours > 0 {
        format!("{hours:02}:{minutes:02}:{seconds:02}.{hundredths:02}")
    } else {
        format!("{minutes:02}:{seconds:02}.{hundredths:02}")
    }
}

pub fn format_sbv_ts(ms: i64) -> String {
    let clamped = ms.max(0);
    let hours = clamped / 3_600_000;
    let minutes = (clamped % 3_600_000) / 60_000;
    let seconds = (clamped % 60_000) / 1_000;
    let millis = clamped % 1_000;
    format!("{hours}:{minutes:02}:{seconds:02}.{millis:03}")
}
