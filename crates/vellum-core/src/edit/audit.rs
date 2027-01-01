use crate::glossary::is_quran_or_religious_recitation;
use crate::subtitle::TranscriptSegment;
use crate::subtitle::quran::{AyahMatch, inspect_ayah};
use crate::translate::{TargetLanguage, normalize_urdu_subtitle};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AuditIssueKind {
    /// Arabic Kaf/Yeh (`ك`/`ي`), ASCII `.`/`?`/`,`, or non-standard Urdu phrasing (`ہنکارم`).
    UrduScript,
    /// Leftover Latin/Turkish/English or Hindi/Devanagari words inside an Urdu translation.
    ForeignLeak,
    /// Music cue missing note markers.
    MusicNotes,
    /// Religious recitation with an incorrect cue tag or note marker.
    RecitationTag,
    /// Religious wording that needs human review of the reference or translation.
    AyahReview,
    /// Custom glossary rule (`TR => UR`) violated or inconsistent character spelling across cues.
    GlossaryDrift,
    /// Translation missing on a cue while other cues in the episode are translated.
    MissingTranslation,
}

impl AuditIssueKind {
    pub fn badge(self) -> &'static str {
        match self {
            Self::UrduScript => "SCRIPT",
            Self::ForeignLeak => "LEAK",
            Self::MusicNotes => "MUSIC",
            Self::RecitationTag => "RECITATION",
            Self::AyahReview => "AYAH REVIEW",
            Self::GlossaryDrift => "GLOSSARY",
            Self::MissingTranslation => "MISSING",
        }
    }
}

#[derive(Clone, Debug)]
pub struct AuditIssue {
    pub cue_index: usize,
    pub kind: AuditIssueKind,
    pub message: String,
    pub auto_fixable: bool,
}

#[derive(Clone, Debug, Default)]
pub struct ConsistencyAuditReport {
    pub total_cues: usize,
    pub urdu_script_count: usize,
    pub foreign_leak_count: usize,
    pub music_issue_count: usize,
    pub ayah_matches: Vec<(usize, AyahMatch)>,
    pub glossary_drift_count: usize,
    pub missing_translation_count: usize,
    pub issues: Vec<AuditIssue>,
}

impl ConsistencyAuditReport {
    pub fn total_issues(&self) -> usize {
        self.issues.len()
    }

    pub fn auto_fixable_count(&self) -> usize {
        self.issues.iter().filter(|i| i.auto_fixable).count()
    }

    pub fn health_pct(&self) -> u8 {
        if self.total_cues == 0 {
            return 100;
        }
        let mut flagged: Vec<usize> = self.issues.iter().map(|i| i.cue_index).collect();
        flagged.sort_unstable();
        flagged.dedup();
        let clean = self.total_cues.saturating_sub(flagged.len());
        ((clean * 100) / self.total_cues.max(1)).min(100) as u8
    }
}

#[derive(Clone, Debug, Default)]
pub struct ConsistencyFixSummary {
    pub urdu_script_fixed: usize,
    pub music_cues_fixed: usize,
    pub recitation_tags_removed: usize,
    pub glossary_fixed: usize,
}

impl ConsistencyFixSummary {
    pub fn total(&self) -> usize {
        self.urdu_script_fixed
            + self.music_cues_fixed
            + self.recitation_tags_removed
            + self.glossary_fixed
    }
}

/// Parses `Source => Target` pairs from the user's custom glossary editor.
fn parse_custom_glossary_pairs(custom_glossary: &str) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    for line in custom_glossary.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let split = trimmed
            .split_once("=>")
            .or_else(|| trimmed.split_once("->"))
            .or_else(|| trimmed.split_once('='));
        if let Some((lhs, rhs)) = split {
            let src = lhs.trim();
            let dst = rhs.trim();
            if src.chars().count() >= 2 && !dst.is_empty() {
                pairs.push((src.to_string(), dst.to_string()));
            }
        }
    }
    pairs
}

/// Normalizes Arabic script punctuation (`?` -> `؟`, `,` -> `،`, `;` -> `؛`) & trims stray spaces.
fn normalize_arabic_punctuation(raw: &str) -> String {
    raw.replace('?', "؟")
        .replace(',', "،")
        .replace(';', "؛")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Checks if a non-Latin target script (Arabic, Hindi, Japanese, Korean, Chinese, Russian)
/// contains unintended leftover Latin words (e.g. untranslated source fragments).
fn find_foreign_leak_for_lang(tr: &str, target_lang: TargetLanguage) -> Option<String> {
    match target_lang {
        TargetLanguage::Urdu => find_foreign_leak_in_urdu(tr),
        TargetLanguage::Arabic => {
            if tr.chars().any(|c| ('\u{0900}'..='\u{097F}').contains(&c)) {
                return Some("Unexpected Devanagari script in Arabic cue".to_string());
            }
            find_leftover_latin_word(tr)
        }
        TargetLanguage::Hindi => {
            if tr.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c)) {
                return Some("Unexpected Arabic/Urdu script in Hindi cue".to_string());
            }
            find_leftover_latin_word(tr)
        }
        TargetLanguage::Japanese
        | TargetLanguage::Korean
        | TargetLanguage::ChineseSimplified
        | TargetLanguage::ChineseTraditional
        | TargetLanguage::Russian => {
            // Flag cues with 3+ consecutive Latin words (likely untranslated source line)
            let latin_words = tr
                .split_whitespace()
                .filter(|w| {
                    let c = w.trim_matches(|ch: char| !ch.is_alphabetic());
                    c.len() >= 3 && c.chars().all(|ch| ch.is_ascii_alphabetic())
                })
                .count();
            if latin_words >= 3 {
                Some(format!("Untranslated Latin phrase ({latin_words} words)"))
            } else {
                None
            }
        }
        _ => None,
    }
}

fn find_leftover_latin_word(tr: &str) -> Option<String> {
    for raw_word in tr.split_whitespace() {
        let clean = raw_word.trim_matches(|c: char| !c.is_alphabetic());
        if clean.len() < 3 {
            continue;
        }
        let is_latin = clean
            .chars()
            .all(|c| c.is_ascii_alphabetic() || "çğıöşüÇĞİÖŞÜâîûÂÎÛ".contains(c));
        if is_latin {
            let up = clean.to_ascii_uppercase();
            if matches!(
                up.as_str(),
                "TRT"
                    | "ATV"
                    | "FOX"
                    | "NOW"
                    | "VIP"
                    | "HD"
                    | "UHD"
                    | "FBI"
                    | "CIA"
                    | "DNA"
                    | "USA"
                    | "CEO"
            ) {
                continue;
            }
            return Some(format!("Leftover Latin word \"{clean}\""));
        }
    }
    None
}

/// Checks if an Urdu subtitle contains unintended Latin/Turkish/English words or Devanagari Hindi.
fn find_foreign_leak_in_urdu(tr: &str) -> Option<String> {
    // Check Devanagari (Hindi) Unicode range U+0900..=U+097F
    if tr.chars().any(|c| ('\u{0900}'..='\u{097F}').contains(&c)) {
        return Some("Devanagari/Hindi script detected".to_string());
    }
    find_leftover_latin_word(tr)
}

/// Known Ottoman Turkish → Urdu canonical spelling checks (bad variant -> canonical Urdu).
const URDU_DRIFT_FIXES: &[(&str, &str)] = &[
    ("ہنکارم", "حضور"),
    ("سلطان مہمد", "سلطان محمد"),
    ("بالی بیگ", "بالی بے"),
    ("شہزادہ مہمد", "شہزادہ محمد"),
    ("قسطنطنیه", "قسطنطنیہ"),
    ("عثمانیه", "عثمانیہ"),
    ("انشاءاللہ", "ان شاء اللہ"),
    ("ماشاءاللہ", "ما شاء اللہ"),
];

/// Runs a full pre-publish Consistency Audit across an entire episode (<5ms for 1,500 cues).
pub fn audit_episode_consistency(
    segments: &[TranscriptSegment],
    target_lang: TargetLanguage,
    custom_glossary: &str,
) -> ConsistencyAuditReport {
    audit_episode_consistency_with_memory(segments, target_lang, custom_glossary, None)
}

pub fn audit_episode_consistency_with_memory(
    segments: &[TranscriptSegment],
    target_lang: TargetLanguage,
    custom_glossary: &str,
    memory: Option<&crate::series_memory::SeriesMemory>,
) -> ConsistencyAuditReport {
    let mut rep = ConsistencyAuditReport {
        total_cues: segments.len(),
        ..Default::default()
    };
    if segments.is_empty() {
        return rep;
    }

    let any_translated = segments.iter().any(|s| {
        s.translation
            .as_deref()
            .is_some_and(|t| !t.trim().is_empty())
    });
    let mut glossary_pairs = parse_custom_glossary_pairs(custom_glossary);
    if let Some(mem) = memory {
        for pair in mem.glossary_pairs(target_lang.code()) {
            if !glossary_pairs
                .iter()
                .any(|(s, _)| s.eq_ignore_ascii_case(&pair.0))
            {
                glossary_pairs.push(pair);
            }
        }
    }
    let is_urdu = target_lang == TargetLanguage::Urdu;

    for seg in segments {
        let tr = seg.translation.as_deref().map(str::trim).unwrap_or("");
        let orig_lower = seg.text.to_lowercase();

        // 1. Missing translation when the episode is otherwise translated
        if any_translated && tr.is_empty() && !seg.text.trim().is_empty() {
            rep.missing_translation_count += 1;
            rep.issues.push(AuditIssue {
                cue_index: seg.index,
                kind: AuditIssueKind::MissingTranslation,
                message: format!("Missing {} translation", target_lang.short_label()),
                auto_fixable: false,
            });
        }

        let ayah = inspect_ayah(&seg.text, tr);
        if let Some(ayah) = ayah {
            rep.ayah_matches.push((seg.index, ayah));
            if !matches!(ayah, AyahMatch::ArabicText(_)) {
                rep.issues.push(AuditIssue {
                    cue_index: seg.index,
                    kind: AuditIssueKind::AyahReview,
                    message: ayah.label(),
                    auto_fixable: false,
                });
            }
        }

        // 2. Music icon ♪ & Quranic recitation check
        let is_quran = ayah.and_then(AyahMatch::reference).is_some()
            || is_quran_or_religious_recitation(&seg.text)
            || (!tr.is_empty() && is_quran_or_religious_recitation(tr));
        if is_quran && (seg.is_music || seg.text.contains(['♪', '♫']) || tr.contains(['♪', '♫']))
        {
            rep.issues.push(AuditIssue {
                cue_index: seg.index,
                kind: AuditIssueKind::RecitationTag,
                message: "Remove the incorrect tag from this recitation".to_string(),
                auto_fixable: true,
            });
        } else if seg.is_music && ayah.is_none() {
            let orig_missing = !seg.text.contains('♪') && !seg.text.contains('♫');
            let tr_missing = !tr.is_empty() && !tr.contains('♪') && !tr.contains('♫');
            if orig_missing || tr_missing {
                rep.music_issue_count += 1;
                rep.issues.push(AuditIssue {
                    cue_index: seg.index,
                    kind: AuditIssueKind::MusicNotes,
                    message: "Music cue is missing ♪ icons".to_string(),
                    auto_fixable: true,
                });
            }
        }

        // Preserve the wording of a potential quotation for review.
        if ayah.is_some() {
            continue;
        }

        if !tr.is_empty() {
            if is_urdu {
                // 3. Urdu Nastaleeq script & orthography check
                let normalized = normalize_urdu_subtitle(tr);
                if normalized != tr {
                    rep.urdu_script_count += 1;
                    rep.issues.push(AuditIssue {
                        cue_index: seg.index,
                        kind: AuditIssueKind::UrduScript,
                        message: "Non-standard Urdu script/punctuation (ك/ي/./?)".to_string(),
                        auto_fixable: true,
                    });
                }
                // 5. Known Urdu spelling drift check
                for &(bad, good) in URDU_DRIFT_FIXES {
                    if tr.contains(bad) {
                        rep.glossary_drift_count += 1;
                        rep.issues.push(AuditIssue {
                            cue_index: seg.index,
                            kind: AuditIssueKind::GlossaryDrift,
                            message: format!("Spelling drift: \"{bad}\" → \"{good}\""),
                            auto_fixable: true,
                        });
                        break;
                    }
                }
            } else if target_lang == TargetLanguage::Arabic {
                let normalized = normalize_arabic_punctuation(tr);
                if normalized != tr {
                    rep.urdu_script_count += 1;
                    rep.issues.push(AuditIssue {
                        cue_index: seg.index,
                        kind: AuditIssueKind::UrduScript,
                        message: "Non-standard Arabic punctuation (?/,/;)".to_string(),
                        auto_fixable: true,
                    });
                }
            } else if tr.contains("  ") {
                rep.urdu_script_count += 1;
                rep.issues.push(AuditIssue {
                    cue_index: seg.index,
                    kind: AuditIssueKind::UrduScript,
                    message: "Double whitespace in subtitle cue".to_string(),
                    auto_fixable: true,
                });
            }

            // 4. Global Foreign / Script leak check across Urdu, Arabic, Hindi, CJK & Russian
            if let Some(leak_msg) = find_foreign_leak_for_lang(tr, target_lang) {
                rep.foreign_leak_count += 1;
                rep.issues.push(AuditIssue {
                    cue_index: seg.index,
                    kind: AuditIssueKind::ForeignLeak,
                    message: leak_msg,
                    auto_fixable: false,
                });
            }
        }

        // 6. Custom Glossary enforcement (`Source => Target`)
        if !tr.is_empty() && !glossary_pairs.is_empty() {
            for (src, dst) in &glossary_pairs {
                if orig_lower.contains(&src.to_lowercase()) && !tr.contains(dst.as_str()) {
                    rep.glossary_drift_count += 1;
                    rep.issues.push(AuditIssue {
                        cue_index: seg.index,
                        kind: AuditIssueKind::GlossaryDrift,
                        message: format!("Glossary term \"{src}\" should use \"{dst}\""),
                        auto_fixable: false,
                    });
                    break;
                }
            }
        }
    }

    rep
}

/// Automatically repairs all safe, deterministic consistency issues across an episode:
/// - Normalizes Urdu Nastaleeq script (`ک`, `ی`, `۔`, `؟`, `،`)
/// - Fixes known Ottoman Urdu spelling drifts (`ہنکارم → حضور`, `بالی بیگ → بالی بے`, etc.)
/// - Adds missing `♪ ... ♪` on true music cues and strips `♪` / `is_music` from Quranic recitations
pub fn auto_fix_episode_consistency(
    segments: &mut [TranscriptSegment],
    target_lang: TargetLanguage,
) -> ConsistencyFixSummary {
    let mut sum = ConsistencyFixSummary::default();
    let is_urdu = target_lang == TargetLanguage::Urdu;

    for seg in segments.iter_mut() {
        // 1. Quranic vs Music ♪ repair
        let tr_ref = seg.translation.as_deref().unwrap_or("");
        let ayah = inspect_ayah(&seg.text, tr_ref);
        let is_quran = ayah.and_then(AyahMatch::reference).is_some()
            || is_quran_or_religious_recitation(&seg.text)
            || (!tr_ref.trim().is_empty() && is_quran_or_religious_recitation(tr_ref));
        if is_quran
            && (seg.is_music || seg.text.contains(['♪', '♫']) || tr_ref.contains(['♪', '♫']))
        {
            seg.is_music = false;
            seg.text = seg.text.replace(['♪', '♫'], "").trim().to_string();
            if let Some(ref mut tr) = seg.translation {
                *tr = tr.replace(['♪', '♫'], "").trim().to_string();
            }
            sum.recitation_tags_removed += 1;
        } else if seg.is_music && ayah.is_none() {
            let mut touched = false;
            if !seg.text.trim().is_empty() && !seg.text.contains('♪') && !seg.text.contains('♫')
            {
                seg.text = format!("♪ {} ♪", seg.text.trim());
                touched = true;
            }
            if let Some(ref mut tr) = seg.translation {
                let t = tr.trim();
                if !t.is_empty() && !t.contains('♪') && !t.contains('♫') {
                    *tr = format!("♪ {t} ♪");
                    touched = true;
                }
            }
            if touched {
                sum.music_cues_fixed += 1;
            }
        }

        if ayah.is_some() {
            continue;
        }

        // 2. Global Script & Punctuation Repair (Urdu, Arabic, and universal whitespace)
        if let Some(ref mut tr) = seg.translation {
            let mut cur = tr.trim().to_string();
            if !cur.is_empty() {
                if is_urdu {
                    let mut drifted = false;
                    for &(bad, good) in URDU_DRIFT_FIXES {
                        if cur.contains(bad) {
                            cur = cur.replace(bad, good);
                            drifted = true;
                        }
                    }
                    if drifted {
                        sum.glossary_fixed += 1;
                    }
                    let norm = normalize_urdu_subtitle(&cur);
                    if norm != *tr {
                        if !drifted {
                            sum.urdu_script_fixed += 1;
                        }
                        *tr = norm;
                    } else if drifted {
                        *tr = cur;
                    }
                } else if target_lang == TargetLanguage::Arabic {
                    let norm = normalize_arabic_punctuation(&cur);
                    if norm != *tr {
                        sum.urdu_script_fixed += 1;
                        *tr = norm;
                    }
                } else if cur.contains("  ") {
                    let norm = cur.split_whitespace().collect::<Vec<_>>().join(" ");
                    if norm != *tr {
                        sum.urdu_script_fixed += 1;
                        *tr = norm;
                    }
                }
            }
        }
    }

    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_episode_consistency_audit_and_autofix() {
        let mut segs = vec![
            TranscriptSegment {
                index: 1,
                start_ms: 0,
                end_ms: 3000,
                text: "Ömrüm yolunuza feda olsun hünkarım.".to_string(),
                translation: Some("ہنکارم، میری جان قربان ہو.".to_string()),
                actor: None,
                is_music: false,
                no_speech_prob: 0.01,
                words: Vec::new(),
            },
            TranscriptSegment {
                index: 2,
                start_ms: 3500,
                end_ms: 7000,
                text: "Ne destanlar yazılır".to_string(),
                translation: Some("کیا کیا داستانیں رقم ہوتی ہیں".to_string()),
                actor: None,
                is_music: true,
                no_speech_prob: 0.02,
                words: Vec::new(),
            },
            TranscriptSegment {
                index: 3,
                start_ms: 8000,
                end_ms: 11000,
                text: "Bali Bey geldi.".to_string(),
                translation: Some("My Sultan Bali Bey arrived.".to_string()),
                actor: None,
                is_music: false,
                no_speech_prob: 0.01,
                words: Vec::new(),
            },
        ];

        let verse = "ومكروا ومكر الله والله خير الماكرين";
        segs.push(TranscriptSegment {
            index: 4,
            start_ms: 12000,
            end_ms: 15000,
            text: verse.to_string(),
            translation: None,
            actor: None,
            is_music: true,
            no_speech_prob: 0.0,
            words: Vec::new(),
        });
        let rep = audit_episode_consistency(&segs, TargetLanguage::Urdu, "Bali Bey => بالی بے");
        assert!(rep.urdu_script_count >= 1);
        assert_eq!(rep.music_issue_count, 1);
        assert_eq!(rep.ayah_matches.len(), 1);
        assert!(
            rep.issues
                .iter()
                .any(|issue| issue.cue_index == 4 && issue.kind == AuditIssueKind::RecitationTag)
        );
        assert!(
            !rep.issues
                .iter()
                .any(|issue| issue.cue_index == 4 && issue.kind == AuditIssueKind::MusicNotes)
        );
        assert!(rep.foreign_leak_count >= 1);
        assert!(rep.glossary_drift_count >= 1);

        let fixed = auto_fix_episode_consistency(&mut segs, TargetLanguage::Urdu);
        assert!(fixed.total() >= 2);
        assert!(segs[0].translation.as_deref().unwrap().contains("حضور"));
        assert!(segs[0].translation.as_deref().unwrap().ends_with('۔'));
        assert!(segs[1].text.contains('♪'));
        assert!(segs[1].translation.as_deref().unwrap().contains('♪'));
        assert_eq!(fixed.music_cues_fixed, 1);
        assert_eq!(fixed.recitation_tags_removed, 1);
        assert!(!segs[3].is_music);
        assert_eq!(segs[3].text, verse);
    }

    #[test]
    fn test_global_multilang_audit_and_autofix() {
        // Arabic punctuation normalization + Latin leak detection
        let mut ar_segs = vec![
            TranscriptSegment {
                index: 1,
                start_ms: 0,
                end_ms: 2500,
                text: "Hello, how are you?".to_string(),
                translation: Some("مرحبا, كيف حالك?".to_string()),
                actor: None,
                is_music: false,
                no_speech_prob: 0.01,
                words: Vec::new(),
            },
            TranscriptSegment {
                index: 2,
                start_ms: 2600,
                end_ms: 5000,
                text: "The detective left.".to_string(),
                translation: Some("غادر detective مبكرا".to_string()),
                actor: None,
                is_music: false,
                no_speech_prob: 0.01,
                words: Vec::new(),
            },
        ];
        let ar_rep = audit_episode_consistency(&ar_segs, TargetLanguage::Arabic, "");
        assert!(
            ar_rep.urdu_script_count >= 1,
            "expected Arabic punctuation issue"
        );
        assert!(
            ar_rep.foreign_leak_count >= 1,
            "expected Latin leak in Arabic"
        );
        let ar_fix = auto_fix_episode_consistency(&mut ar_segs, TargetLanguage::Arabic);
        assert!(ar_fix.urdu_script_fixed >= 1);
        assert_eq!(ar_segs[0].translation.as_deref(), Some("مرحبا، كيف حالك؟"));

        // Hindi foreign-script leak detection
        let hi_segs = vec![TranscriptSegment {
            index: 1,
            start_ms: 0,
            end_ms: 2500,
            text: "Wait for me.".to_string(),
            translation: Some("मेरे लिए wait करो।".to_string()),
            actor: None,
            is_music: false,
            no_speech_prob: 0.01,
            words: Vec::new(),
        }];
        let hi_rep = audit_episode_consistency(&hi_segs, TargetLanguage::Hindi, "");
        assert!(
            hi_rep.foreign_leak_count >= 1,
            "expected Latin leak in Hindi"
        );

        // Universal English double-whitespace cleanup
        let mut en_segs = vec![TranscriptSegment {
            index: 1,
            start_ms: 0,
            end_ms: 2500,
            text: "Bonjour tout le monde.".to_string(),
            translation: Some("Hello   everyone  here.".to_string()),
            actor: None,
            is_music: false,
            no_speech_prob: 0.01,
            words: Vec::new(),
        }];
        let en_rep = audit_episode_consistency(&en_segs, TargetLanguage::English, "");
        assert!(en_rep.urdu_script_count >= 1, "expected double-space issue");
        let en_fix = auto_fix_episode_consistency(&mut en_segs, TargetLanguage::English);
        assert!(en_fix.urdu_script_fixed >= 1);
        assert_eq!(
            en_segs[0].translation.as_deref(),
            Some("Hello everyone here.")
        );
    }
}
