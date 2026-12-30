use super::tools::reindex_segments;
use crate::subtitle::TranscriptSegment;

// ─── Subtitle Edit Feature #3: Side-by-Side Subtitle Compare & Merge by Timecode ───

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DiffStatus {
    Same,
    TextChanged,
    TimingChanged,
    BothChanged,
    OnlyInLeft,
    OnlyInRight,
}

impl DiffStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Same => "Same",
            Self::TextChanged => "Text Diff",
            Self::TimingChanged => "Time Diff",
            Self::BothChanged => "Text+Time",
            Self::OnlyInLeft => "Left Only",
            Self::OnlyInRight => "Right Only",
        }
    }

    pub fn is_diff(self) -> bool {
        self != Self::Same
    }
}

#[derive(Clone, Debug)]
pub struct CompareRow {
    pub row_num: usize,
    pub left: Option<TranscriptSegment>,
    pub right: Option<TranscriptSegment>,
    pub status: DiffStatus,
    pub start_diff_ms: i64,
    pub end_diff_ms: i64,
}

#[derive(Clone, Debug, Default)]
pub struct CompareReport {
    pub rows: Vec<CompareRow>,
    pub same_count: usize,
    pub text_diff_count: usize,
    pub timing_diff_count: usize,
    pub left_only_count: usize,
    pub right_only_count: usize,
}

impl CompareReport {
    pub fn total_diffs(&self) -> usize {
        self.rows.iter().filter(|r| r.status.is_diff()).count()
    }
}

/// Subtitle Edit's side-by-side Subtitle Compare engine:
/// Aligns `left` and `right` cue tracks by index (or best timecode match when lengths diverge),
/// flagging text differences, timing shifts (>40 ms), and added/removed cues.
pub fn compare_subtitles(left: &[TranscriptSegment], right: &[TranscriptSegment]) -> CompareReport {
    let mut report = CompareReport::default();
    let max_len = left.len().max(right.len());

    // When both tracks have identical cue counts (e.g. before vs after AI proofread, or two translations),
    // index-aligned comparison shows exact 1:1 diffs even if timings shifted slightly.
    if left.len() == right.len() {
        for i in 0..max_len {
            let l = &left[i];
            let r = &right[i];
            let text_same = l.text.trim() == r.text.trim() && l.is_music == r.is_music;
            let start_diff = r.start_ms - l.start_ms;
            let end_diff = r.end_ms - l.end_ms;
            let timing_same = start_diff.abs() <= 40 && end_diff.abs() <= 40;
            let status = match (text_same, timing_same) {
                (true, true) => {
                    report.same_count += 1;
                    DiffStatus::Same
                }
                (false, true) => {
                    report.text_diff_count += 1;
                    DiffStatus::TextChanged
                }
                (true, false) => {
                    report.timing_diff_count += 1;
                    DiffStatus::TimingChanged
                }
                (false, false) => {
                    report.text_diff_count += 1;
                    report.timing_diff_count += 1;
                    DiffStatus::BothChanged
                }
            };
            report.rows.push(CompareRow {
                row_num: i + 1,
                left: Some(l.clone()),
                right: Some(r.clone()),
                status,
                start_diff_ms: start_diff,
                end_diff_ms: end_diff,
            });
        }
        return report;
    }

    // Different lengths: greedy chronological alignment by timecode overlap / proximity (<= 2000ms)
    let mut li = 0usize;
    let mut ri = 0usize;
    let mut row_num = 1usize;

    while li < left.len() || ri < right.len() {
        match (left.get(li), right.get(ri)) {
            (Some(l), Some(r)) => {
                let overlap = (l.end_ms.min(r.end_ms) - l.start_ms.max(r.start_ms)).max(0);
                let dist = (l.start_ms - r.start_ms).abs();
                if overlap > 0 || dist <= 1200 {
                    let text_same = l.text.trim() == r.text.trim() && l.is_music == r.is_music;
                    let start_diff = r.start_ms - l.start_ms;
                    let end_diff = r.end_ms - l.end_ms;
                    let timing_same = start_diff.abs() <= 40 && end_diff.abs() <= 40;
                    let status = match (text_same, timing_same) {
                        (true, true) => {
                            report.same_count += 1;
                            DiffStatus::Same
                        }
                        (false, true) => {
                            report.text_diff_count += 1;
                            DiffStatus::TextChanged
                        }
                        (true, false) => {
                            report.timing_diff_count += 1;
                            DiffStatus::TimingChanged
                        }
                        (false, false) => {
                            report.text_diff_count += 1;
                            report.timing_diff_count += 1;
                            DiffStatus::BothChanged
                        }
                    };
                    report.rows.push(CompareRow {
                        row_num,
                        left: Some(l.clone()),
                        right: Some(r.clone()),
                        status,
                        start_diff_ms: start_diff,
                        end_diff_ms: end_diff,
                    });
                    li += 1;
                    ri += 1;
                } else if l.start_ms < r.start_ms {
                    report.left_only_count += 1;
                    report.rows.push(CompareRow {
                        row_num,
                        left: Some(l.clone()),
                        right: None,
                        status: DiffStatus::OnlyInLeft,
                        start_diff_ms: 0,
                        end_diff_ms: 0,
                    });
                    li += 1;
                } else {
                    report.right_only_count += 1;
                    report.rows.push(CompareRow {
                        row_num,
                        left: None,
                        right: Some(r.clone()),
                        status: DiffStatus::OnlyInRight,
                        start_diff_ms: 0,
                        end_diff_ms: 0,
                    });
                    ri += 1;
                }
            }
            (Some(l), None) => {
                report.left_only_count += 1;
                report.rows.push(CompareRow {
                    row_num,
                    left: Some(l.clone()),
                    right: None,
                    status: DiffStatus::OnlyInLeft,
                    start_diff_ms: 0,
                    end_diff_ms: 0,
                });
                li += 1;
            }
            (None, Some(r)) => {
                report.right_only_count += 1;
                report.rows.push(CompareRow {
                    row_num,
                    left: None,
                    right: Some(r.clone()),
                    status: DiffStatus::OnlyInRight,
                    start_diff_ms: 0,
                    end_diff_ms: 0,
                });
                ri += 1;
            }
            (None, None) => break,
        }
        row_num += 1;
    }

    report
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MergeSubMode {
    /// Matches each secondary cue to the best overlapping base cue and populates `seg.translation`.
    AttachAsTranslation,
    /// Combines both subtitle files chronologically into one unified, reindexed cue list.
    CombineChronological,
    /// Keeps base timestamps exact while adopting text from the best-matching secondary cues.
    ReplaceTextKeepTiming,
}

/// Subtitle Edit's Merge Two Subtitles by Timecode engine.
/// Returns `(merged_segments, matched_or_added_count)`.
pub fn merge_subtitles_by_timecode(
    base: &[TranscriptSegment],
    secondary: &[TranscriptSegment],
    mode: MergeSubMode,
) -> (Vec<TranscriptSegment>, usize) {
    if secondary.is_empty() {
        return (base.to_vec(), 0);
    }
    match mode {
        MergeSubMode::CombineChronological => {
            let mut out = base.to_vec();
            let added = secondary.len();
            out.extend(secondary.iter().cloned());
            out.sort_by_key(|s| (s.start_ms, s.end_ms));
            reindex_segments(&mut out);
            (out, added)
        }
        MergeSubMode::AttachAsTranslation | MergeSubMode::ReplaceTextKeepTiming => {
            let mut out = base.to_vec();
            let mut used = vec![false; secondary.len()];
            let mut matched = 0usize;
            for (i, seg) in out.iter_mut().enumerate() {
                // Find unused secondary cue with strongest timecode overlap (>=150ms or >=25% of cue)
                // or nearest midpoint within 1200ms
                let seg_mid = (seg.start_ms + seg.end_ms) / 2;
                let seg_dur = (seg.end_ms - seg.start_ms).max(1);
                let best_idx = secondary
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| !used[*j])
                    .filter_map(|(j, cand)| {
                        let overlap =
                            (seg.end_ms.min(cand.end_ms) - seg.start_ms.max(cand.start_ms)).max(0);
                        let cand_mid = (cand.start_ms + cand.end_ms) / 2;
                        let dist = (seg_mid - cand_mid).abs();
                        if overlap >= 150 || (overlap > 0 && overlap * 4 >= seg_dur) {
                            Some((overlap * 10 - dist / 10, j))
                        } else if dist <= 1200 {
                            Some((-dist, j))
                        } else {
                            None
                        }
                    })
                    .max_by_key(|(score, _)| *score)
                    .map(|(_, j)| j)
                    .or_else(|| {
                        if base.len() == secondary.len() && !used[i] {
                            Some(i)
                        } else {
                            None
                        }
                    });

                if let Some(j) = best_idx {
                    let clean = secondary[j].text.trim();
                    if !clean.is_empty() {
                        used[j] = true;
                        if mode == MergeSubMode::AttachAsTranslation {
                            seg.translation = Some(clean.to_string());
                        } else {
                            seg.text = clean.to_string();
                        }
                        matched += 1;
                    }
                }
            }
            (out, matched)
        }
    }
}

/// Word-level inline diff token kind for side-by-side Compare & Merge highlighting.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DiffTokenKind {
    Equal,
    Removed,
    Added,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffToken {
    pub text: String,
    pub kind: DiffTokenKind,
}

/// Computes an exact word-level LCS diff between `left` and `right`, returning highlighted
/// token lists for both columns so editors immediately spot changed words.
pub fn word_diff(left: &str, right: &str) -> (Vec<DiffToken>, Vec<DiffToken>) {
    let lw: Vec<&str> = left.split_whitespace().collect();
    let rw: Vec<&str> = right.split_whitespace().collect();
    let n = lw.len();
    let m = rw.len();
    if n == 0 && m == 0 {
        return (Vec::new(), Vec::new());
    }
    if n > 80 || m > 80 {
        let l_out = lw
            .into_iter()
            .map(|w| DiffToken {
                text: w.to_string(),
                kind: if left.trim() == right.trim() {
                    DiffTokenKind::Equal
                } else {
                    DiffTokenKind::Removed
                },
            })
            .collect();
        let r_out = rw
            .into_iter()
            .map(|w| DiffToken {
                text: w.to_string(),
                kind: if left.trim() == right.trim() {
                    DiffTokenKind::Equal
                } else {
                    DiffTokenKind::Added
                },
            })
            .collect();
        return (l_out, r_out);
    }

    let mut dp = vec![vec![0usize; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            if lw[i] == rw[j] {
                dp[i][j] = dp[i + 1][j + 1] + 1;
            } else {
                dp[i][j] = dp[i + 1][j].max(dp[i][j + 1]);
            }
        }
    }

    let mut left_tokens = Vec::with_capacity(n);
    let mut right_tokens = Vec::with_capacity(m);
    let (mut i, mut j) = (0usize, 0usize);
    while i < n && j < m {
        if lw[i] == rw[j] {
            left_tokens.push(DiffToken {
                text: lw[i].to_string(),
                kind: DiffTokenKind::Equal,
            });
            right_tokens.push(DiffToken {
                text: rw[j].to_string(),
                kind: DiffTokenKind::Equal,
            });
            i += 1;
            j += 1;
        } else if dp[i + 1][j] >= dp[i][j + 1] {
            left_tokens.push(DiffToken {
                text: lw[i].to_string(),
                kind: DiffTokenKind::Removed,
            });
            i += 1;
        } else {
            right_tokens.push(DiffToken {
                text: rw[j].to_string(),
                kind: DiffTokenKind::Added,
            });
            j += 1;
        }
    }
    while i < n {
        left_tokens.push(DiffToken {
            text: lw[i].to_string(),
            kind: DiffTokenKind::Removed,
        });
        i += 1;
    }
    while j < m {
        right_tokens.push(DiffToken {
            text: rw[j].to_string(),
            kind: DiffTokenKind::Added,
        });
        j += 1;
    }
    (left_tokens, right_tokens)
}
