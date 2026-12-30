use crate::subtitle::TranscriptSegment;

// ─── Quality Control (Netflix / Broadcast QC) & Statistics ───────────────────

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum QcIssueKind {
    Overlap,
    HighCps,
    TooShort,
    TooLong,
    LineTooLong,
    EmptyText,
    MissingTranslation,
}

impl QcIssueKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Overlap => "OVERLAP",
            Self::HighCps => "FAST CPS",
            Self::TooShort => "SHORT",
            Self::TooLong => "LONG",
            Self::LineTooLong => "WIDE",
            Self::EmptyText => "EMPTY",
            Self::MissingTranslation => "NO TR",
        }
    }
}

#[derive(Clone, Debug)]
pub struct QcReport {
    pub total_issues: usize,
    pub overlaps: usize,
    pub high_cps: usize,
    pub too_short: usize,
    pub too_long: usize,
    pub wide_lines: usize,
    pub cue_issues: Vec<(usize, Vec<QcIssueKind>)>,
}

impl QcReport {
    pub fn issues_for(&self, cue_index: usize) -> &[QcIssueKind] {
        self.cue_issues
            .iter()
            .find(|(idx, _)| *idx == cue_index)
            .map(|(_, v)| v.as_slice())
            .unwrap_or(&[])
    }

    pub fn has_issue(&self, cue_index: usize) -> bool {
        !self.issues_for(cue_index).is_empty()
    }
}

pub fn analyze_qc(segments: &[TranscriptSegment], max_wrap_chars: usize) -> QcReport {
    analyze_qc_with_limits(segments, max_wrap_chars, 20.5, false)
}

/// Language-accurate Netflix Timed Text QC audit using official per-language CPS
/// (20 CPS Latin, 17 CPS Urdu/Arabic/Hindi/Russian, 12 CPS Korean/Chinese, 4 CPS Japanese)
/// and per-language line width limits (42 / 16 / 13 chars).
pub fn analyze_qc_for_lang(
    segments: &[TranscriptSegment],
    target: crate::languages::TargetLanguage,
    check_translation: bool,
) -> QcReport {
    analyze_qc_with_limits(
        segments,
        target.netflix_max_chars_per_line(),
        target.netflix_max_cps() + 0.5,
        check_translation,
    )
}

pub fn analyze_qc_with_limits(
    segments: &[TranscriptSegment],
    max_wrap_chars: usize,
    max_cps: f64,
    check_translation: bool,
) -> QcReport {
    let mut overlaps = 0usize;
    let mut high_cps = 0usize;
    let mut too_short = 0usize;
    let mut too_long = 0usize;
    let mut wide_lines = 0usize;
    let mut total_issues = 0usize;
    let mut cue_issues = Vec::new();
    let max_two_lines = max_wrap_chars.saturating_mul(2).saturating_add(4);

    for (i, seg) in segments.iter().enumerate() {
        let mut issues = Vec::new();
        let dur_ms = seg.end_ms - seg.start_ms;
        let dur_s = dur_ms.max(1) as f64 / 1000.0;
        let body = if check_translation {
            seg.translation
                .as_deref()
                .filter(|t| !t.trim().is_empty())
                .unwrap_or(&seg.text)
        } else {
            &seg.text
        };
        let chars = body.trim().chars().count();

        if chars == 0 {
            issues.push(QcIssueKind::EmptyText);
        }
        if let Some(next) = segments.get(i + 1) {
            if seg.end_ms > next.start_ms {
                issues.push(QcIssueKind::Overlap);
                overlaps += 1;
            }
        }
        if dur_ms < 833 {
            issues.push(QcIssueKind::TooShort);
            too_short += 1;
        }
        if dur_ms > 7_000 && !seg.is_music {
            issues.push(QcIssueKind::TooLong);
            too_long += 1;
        }
        if (chars as f64 / dur_s) > max_cps {
            issues.push(QcIssueKind::HighCps);
            high_cps += 1;
        }
        if chars > max_two_lines {
            issues.push(QcIssueKind::LineTooLong);
            wide_lines += 1;
        }

        if !issues.is_empty() {
            total_issues += issues.len();
            cue_issues.push((seg.index, issues));
        }
    }

    QcReport {
        total_issues,
        overlaps,
        high_cps,
        too_short,
        too_long,
        wide_lines,
        cue_issues,
    }
}

#[derive(Clone, Debug, Default)]
pub struct SubtitleStats {
    pub total_cues: usize,
    pub dialogue_cues: usize,
    pub music_cues: usize,
    pub translated_cues: usize,
    pub total_words: usize,
    pub total_chars: usize,
    pub avg_dur_s: f64,
    pub min_dur_s: f64,
    pub max_dur_s: f64,
    pub avg_cps: f64,
    pub max_cps: f64,
    pub total_span_s: f64,
    pub netflix_pass_pct: f64,
}

pub fn compute_stats(segments: &[TranscriptSegment], max_wrap_chars: usize) -> SubtitleStats {
    if segments.is_empty() {
        return SubtitleStats::default();
    }
    let mut sum_dur = 0.0f64;
    let mut min_dur = f64::MAX;
    let mut max_dur = 0.0f64;
    let mut sum_cps = 0.0f64;
    let mut max_cps = 0.0f64;
    let mut total_words = 0usize;
    let mut total_chars = 0usize;
    let mut music_cues = 0usize;
    let mut translated_cues = 0usize;
    let mut max_end_ms = 0i64;

    for s in segments {
        let d = ((s.end_ms - s.start_ms).max(1) as f64) / 1000.0;
        let chars = s.text.trim().chars().count();
        let cps = chars as f64 / d;
        sum_dur += d;
        if d < min_dur {
            min_dur = d;
        }
        if d > max_dur {
            max_dur = d;
        }
        sum_cps += cps;
        if cps > max_cps {
            max_cps = cps;
        }
        total_words += s.text.split_whitespace().count();
        total_chars += chars;
        if s.is_music {
            music_cues += 1;
        }
        if s.translation
            .as_deref()
            .is_some_and(|t| !t.trim().is_empty())
        {
            translated_cues += 1;
        }
        if s.end_ms > max_end_ms {
            max_end_ms = s.end_ms;
        }
    }

    let n = segments.len();
    let qc = analyze_qc(segments, max_wrap_chars);
    let clean_cues = n.saturating_sub(qc.cue_issues.len());

    SubtitleStats {
        total_cues: n,
        dialogue_cues: n - music_cues,
        music_cues,
        translated_cues,
        total_words,
        total_chars,
        avg_dur_s: sum_dur / n as f64,
        min_dur_s: if min_dur == f64::MAX { 0.0 } else { min_dur },
        max_dur_s: max_dur,
        avg_cps: sum_cps / n as f64,
        max_cps,
        total_span_s: max_end_ms as f64 / 1000.0,
        netflix_pass_pct: (clean_cues as f64 / n as f64) * 100.0,
    }
}
