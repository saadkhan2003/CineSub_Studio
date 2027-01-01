//! Matches complete Arabic verses against unmodified Tanzil Project editions.
//! Source and license: https://tanzil.net/download/

use super::parsers::strip_ass_tags;
use std::collections::HashMap;
use std::fmt;
use std::sync::LazyLock;

const SIMPLE_CLEAN: &str = include_str!("../../../../assets/quran/tanzil-simple-clean.txt");
const UTHMANI: &str = include_str!("../../../../assets/quran/tanzil-uthmani.txt");
const CITATION_PREFIX: &str = " [Qur’an ";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AyahReference {
    surah: u16,
    ayah: u16,
}

impl fmt::Display for AyahReference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.surah, self.ayah)
    }
}

impl AyahReference {
    pub fn translation_url(self) -> String {
        format!("https://quran.com/ur/{}/{}", self.surah, self.ayah)
    }

    pub fn tanzil_url(self) -> String {
        format!("https://tanzil.net/#{self}")
    }

    pub fn caption_suffix(self) -> String {
        format!("{CITATION_PREFIX}{self}]")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AyahMatch {
    ArabicText(AyahReference),
    Possible(AyahReference),
    NeedsReview,
}

impl AyahMatch {
    pub fn reference(self) -> Option<AyahReference> {
        match self {
            Self::ArabicText(reference) | Self::Possible(reference) => Some(reference),
            Self::NeedsReview => None,
        }
    }

    pub fn label(self) -> String {
        match self {
            Self::ArabicText(r) => format!("Qur’an {r} · Arabic text match"),
            Self::Possible(r) => format!("Possible Qur’an {r} · Review wording"),
            Self::NeedsReview => "Possible verse · Reference needs review".into(),
        }
    }
}

/// An editorial citation is never evidence for a match. Compare the quote itself.
pub fn strip_ayah_citation(text: &str) -> &str {
    let text = text.trim_end();
    if let Some((body, reference)) = text.rsplit_once(CITATION_PREFIX)
        && let Some((surah, ayah)) = reference.strip_suffix(']').and_then(|r| r.split_once(':'))
        && surah.parse::<u16>().is_ok()
        && ayah.parse::<u16>().is_ok()
    {
        return body;
    }
    text
}

fn normalized_quote(text: &str) -> String {
    let clean = strip_ass_tags(strip_ayah_citation(text));
    let mut out = String::with_capacity(clean.len());
    let mut space = false;
    for ch in clean.chars() {
        match ch {
            // Diacritics, Qur’anic reading marks and width controls are ignored for lookup.
            '\u{0610}'..='\u{061A}'
            | '\u{0640}'
            | '\u{064B}'..='\u{065F}'
            | '\u{0670}'
            | '\u{06D6}'..='\u{06ED}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}' => continue,
            _ if ch.is_alphabetic() => {
                if space {
                    out.push(' ');
                    space = false;
                }
                out.push(match ch {
                    'أ' | 'إ' | 'ٱ' | 'آ' => 'ا',
                    'ی' | 'ى' => 'ي',
                    'ک' => 'ك',
                    'ہ' => 'ه',
                    _ => ch,
                });
            }
            _ => space = !out.is_empty(),
        }
    }
    out
}

static ARABIC_INDEX: LazyLock<HashMap<String, Option<AyahReference>>> = LazyLock::new(|| {
    let mut index = HashMap::new();
    let invocation = normalized_quote("بسم الله الرحمن الرحيم");
    for text in [SIMPLE_CLEAN, UTHMANI] {
        for line in text
            .lines()
            .filter(|line| line.starts_with(|c: char| c.is_ascii_digit()))
        {
            let mut fields = line.splitn(3, '|');
            let surah = fields.next().unwrap().parse().unwrap();
            let ayah = fields.next().unwrap().parse().unwrap();
            let normalized = normalized_quote(fields.next().unwrap());
            let quote = if ayah == 1 && surah != 1 {
                normalized
                    .strip_prefix(&invocation)
                    .and_then(|tail| tail.strip_prefix(' '))
                    .unwrap_or(&normalized)
            } else {
                &normalized
            };
            // Short phrases can also occur in normal speech. Leave those for human review.
            if quote.split_whitespace().count() < 4 {
                continue;
            }
            let reference = AyahReference { surah, ayah };
            index
                .entry(quote.to_string())
                .and_modify(|entry| {
                    if *entry != Some(reference) {
                        *entry = None;
                    }
                })
                .or_insert(Some(reference));
        }
    }
    index
});

/// Confirms an Arabic text match only for a complete, unambiguous verse in the reference.
/// Translated wording can suggest a reference for review; it cannot verify the Arabic or audio.
pub fn inspect_ayah(text: &str, translation: &str) -> Option<AyahMatch> {
    let mut exact = None;
    let mut possible = None;
    let mut verse_marker = false;
    for quote in [text, translation] {
        if !quote
            .chars()
            .any(|c| ('\u{0600}'..='\u{06ff}').contains(&c))
        {
            continue;
        }
        verse_marker |= quote.contains(['﴿', '﴾', '۝']);
        let clean = normalized_quote(quote);
        if let Some(reference) = ARABIC_INDEX.get(&clean).copied().flatten() {
            if exact.is_some_and(|other| other != reference) {
                return Some(AyahMatch::NeedsReview);
            }
            exact = Some(reference);
        }
        // Distinctive Urdu wording for Ali 'Imran 3:54, compared with published translations.
        // Require both clauses, including their order. Common mentions of Allah are insufficient.
        if let Some((_, after_plan)) = clean.split_once("الله نے بھي تدبير كي")
            && after_plan.contains("الله سب سے بهتر تدبير كرنے والا")
        {
            possible = Some(AyahReference { surah: 3, ayah: 54 });
        }
    }
    match (exact, possible) {
        (Some(a), Some(b)) if a != b => Some(AyahMatch::NeedsReview),
        (Some(reference), _) => Some(AyahMatch::ArabicText(reference)),
        (_, Some(reference)) => Some(AyahMatch::Possible(reference)),
        _ if verse_marker => Some(AyahMatch::NeedsReview),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verifies_text_across_arabic_editions_but_only_suggests_the_urdu_reference() {
        let reference = AyahReference { surah: 3, ayah: 54 };
        for quote in [
            "ومكروا ومكر الله والله خير الماكرين",
            "﴿وَمَكَرُوا۟ وَمَكَرَ ٱللَّهُ ۖ وَٱللَّهُ خَيْرُ ٱلْمَـٰكِرِينَ﴾",
        ] {
            assert_eq!(
                inspect_ayah(quote, ""),
                Some(AyahMatch::ArabicText(reference))
            );
        }
        let urdu = "«اور انہوں نے تدبیر کی اور اللہ نے بھی تدبیر کی اور اللہ سب سے بہتر تدبیر کرنے والا ہے۔»";
        assert_eq!(inspect_ayah("", urdu), Some(AyahMatch::Possible(reference)));
        assert_eq!(inspect_ayah("اللہ بہتر جانتا ہے [Qur’an 3:54]", ""), None);
        assert_eq!(
            inspect_ayah("﴿کچھ نامکمل عبارت﴾", ""),
            Some(AyahMatch::NeedsReview)
        );
        assert_eq!(inspect_ayah("الله الصمد", ""), None);
    }
}
