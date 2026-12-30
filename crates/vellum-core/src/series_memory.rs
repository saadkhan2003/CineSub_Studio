use crate::glossary::SeriesPreset;
use crate::subtitle::TranscriptSegment;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

// ─── Living Series Memory & Unknown Entity / ASR Typo Discovery ──────────────

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum EntityKind {
    #[default]
    Person,
    Place,
    Title,
    Term,
    AsrTypo,
}

impl EntityKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Person => "Person",
            Self::Place => "Place",
            Self::Title => "Title",
            Self::Term => "Term",
            Self::AsrTypo => "ASR Fix",
        }
    }

    pub fn from_token(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "place" | "city" | "fort" | "location" | "castle" => Self::Place,
            "title" | "honorific" | "rank" => Self::Title,
            "term" | "org" | "sponsor" | "religion" => Self::Term,
            "typo" | "asr" | "misspelling" | "asr_typo" | "asrtypo" | "asr fix" => Self::AsrTypo,
            _ => Self::Person,
        }
    }
}

/// A permanently learned character, place, historical term, or Whisper ASR correction for a series.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LearnedEntity {
    /// Exact canonical source spelling (e.g. `"Kastamonu"`, `"Elena Vance"`, `"Zağanos Paşa"`).
    pub canonical_tr: String,
    /// Known Whisper ASR mishearings / variants (e.g. `["Zaganus", "Zağanus"]`).
    pub aliases_tr: Vec<String>,
    /// Exact authentic Urdu Nastaleeq spelling (legacy direct field; synced with `translations["ur"]`).
    pub urdu: String,
    /// Exact English spelling (legacy direct field; synced with `translations["en"]`).
    pub english: String,
    /// Multi-language canonical spellings keyed by ISO code (`"es"`, `"ar"`, `"fr"`, `"hi"`, `"ja"`, `"ko"`, `"de"`, `"ur"`, `"en"`, etc.).
    #[serde(default)]
    pub translations: BTreeMap<String, String>,
    pub kind: EntityKind,
    /// Optional grammatical gender (`"M"`, `"F"`, or `""`) for accurate Urdu verb agreement!
    pub gender: String,
    /// Short 1-line role/context note sent to the LLM.
    pub note: String,
    pub occurrences: usize,
    /// `true` when an unseen low-occurrence name was inferred purely phonetically without
    /// web/cast verification so the UI highlights it with a `Verify?` review badge.
    #[serde(default)]
    pub needs_review: bool,
    /// Origin label (e.g. `"Web Verified"`, `"Cast Hint"`, `"ASR Fuzzy"`, `"User Verified"`, `"AI Inferred"`).
    #[serde(default)]
    pub source_note: String,
}

impl LearnedEntity {
    pub fn set_translation(&mut self, target_code: &str, spelling: impl Into<String>) {
        let code = target_code.trim().to_ascii_lowercase();
        let val = spelling.into().trim().to_string();
        if code.is_empty() || val.is_empty() {
            return;
        }
        if code == "ur" {
            self.urdu = val.clone();
        } else if code == "en" {
            self.english = val.clone();
        }
        self.translations.insert(code, val);
    }

    pub fn target_spelling(&self, target_code: &str) -> &str {
        let code = target_code.trim().to_ascii_lowercase();
        if let Some(v) = self.translations.get(&code) {
            if !v.trim().is_empty() {
                return v.trim();
            }
        }
        if code == "ur" {
            if !self.urdu.trim().is_empty() {
                return self.urdu.trim();
            }
        } else if code == "en" {
            if !self.english.trim().is_empty() {
                return self.english.trim();
            }
        } else if !self.english.trim().is_empty() {
            return self.english.trim();
        }
        self.canonical_tr.trim()
    }
}

/// Persistent per-series memory stored at `~/.config/vellum/series_memory/<slug>.json`.
/// Automatically feeds Whisper `initial_prompt`, LLM Series Bible, and Episode Consistency Auditor!
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SeriesMemory {
    pub series_slug: String,
    pub entities: Vec<LearnedEntity>,
}

pub fn series_memory_dir() -> PathBuf {
    crate::platform::config_dir().join("series_memory")
}

fn memory_file_for(slug: &str) -> PathBuf {
    let safe: String = slug
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let name = if safe.is_empty() {
        "default".to_string()
    } else {
        safe
    };
    series_memory_dir().join(format!("{name}.json"))
}

impl SeriesMemory {
    pub fn load_for_series(slug: &str) -> Self {
        let path = memory_file_for(slug);
        if let Ok(raw) = std::fs::read_to_string(&path) {
            if let Ok(mut mem) = serde_json::from_str::<Self>(&raw) {
                if mem.series_slug.is_empty() {
                    mem.series_slug = slug.to_string();
                }
                return mem;
            }
        }
        Self {
            series_slug: slug.to_string(),
            entities: Vec::new(),
        }
    }

    pub fn save(&self) -> Result<()> {
        let path = memory_file_for(&self.series_slug);
        let json = serde_json::to_string_pretty(self)?;
        crate::platform::atomic_write(&path, json)
            .with_context(|| format!("Failed saving series memory {}", path.display()))
    }

    pub fn upsert_entity(&mut self, incoming: LearnedEntity) {
        let canon = incoming.canonical_tr.trim().to_string();
        if canon.is_empty() {
            return;
        }
        if let Some(existing) = self
            .entities
            .iter_mut()
            .find(|e| e.canonical_tr.eq_ignore_ascii_case(&canon))
        {
            for al in incoming.aliases_tr {
                let a = al.trim();
                if !a.is_empty()
                    && !a.eq_ignore_ascii_case(&existing.canonical_tr)
                    && !existing
                        .aliases_tr
                        .iter()
                        .any(|x| x.eq_ignore_ascii_case(a))
                {
                    existing.aliases_tr.push(a.to_string());
                }
            }
            if !incoming.urdu.trim().is_empty() {
                existing.urdu = incoming.urdu.trim().to_string();
                existing
                    .translations
                    .insert("ur".to_string(), existing.urdu.clone());
            }
            if !incoming.english.trim().is_empty() {
                existing.english = incoming.english.trim().to_string();
                existing
                    .translations
                    .insert("en".to_string(), existing.english.clone());
            }
            for (code, val) in incoming.translations {
                let c = code.trim().to_ascii_lowercase();
                let v = val.trim().to_string();
                if !c.is_empty() && !v.is_empty() {
                    if c == "ur" {
                        existing.urdu = v.clone();
                    } else if c == "en" {
                        existing.english = v.clone();
                    }
                    existing.translations.insert(c, v);
                }
            }
            if !incoming.gender.trim().is_empty() {
                existing.gender = incoming.gender.trim().to_string();
            }
            if !incoming.note.trim().is_empty() {
                existing.note = incoming.note.trim().to_string();
            }
            existing.kind = incoming.kind;
            existing.occurrences = existing.occurrences.max(incoming.occurrences);
            if !incoming.needs_review {
                existing.needs_review = false;
            }
            if !incoming.source_note.trim().is_empty() && existing.source_note != "User Verified" {
                existing.source_note = incoming.source_note.trim().to_string();
            }
        } else {
            let mut clean = incoming;
            clean.canonical_tr = canon;
            clean.urdu = clean.urdu.trim().to_string();
            clean.english = clean.english.trim().to_string();
            clean.gender = clean.gender.trim().to_string();
            clean.note = clean.note.trim().to_string();
            clean.source_note = clean.source_note.trim().to_string();
            self.entities.push(clean);
        }
    }

    pub fn verify_entity(&mut self, canonical_tr: &str) -> bool {
        if let Some(e) = self
            .entities
            .iter_mut()
            .find(|e| e.canonical_tr.eq_ignore_ascii_case(canonical_tr))
        {
            e.needs_review = false;
            e.source_note = "User Verified".to_string();
            return true;
        }
        false
    }

    pub fn remove_entity(&mut self, canonical_tr: &str) -> bool {
        let before = self.entities.len();
        self.entities
            .retain(|e| !e.canonical_tr.eq_ignore_ascii_case(canonical_tr));
        self.entities.len() != before
    }

    /// Comma-separated learned names/places appended automatically to Whisper `initial_prompt`.
    pub fn whisper_prompt_additions(&self) -> String {
        let names: Vec<&str> = self
            .entities
            .iter()
            .map(|e| e.canonical_tr.as_str())
            .filter(|s| !s.is_empty())
            .take(40)
            .collect();
        names.join(", ")
    }

    /// Compact LLM prompt block containing learned entities relevant to `episode_texts`
    /// (or all learned entities if `episode_texts` is empty), guaranteeing 100% consistency!
    pub fn llm_bible_block(&self, target_code: &str, episode_texts: &[&str]) -> String {
        if self.entities.is_empty() {
            return String::new();
        }
        let joined = episode_texts.join(" ").to_lowercase();
        let filter_active = !joined.is_empty();
        let mut lines = Vec::new();
        for ent in &self.entities {
            if filter_active {
                let c_low = ent.canonical_tr.to_lowercase();
                let first_tok = c_low.split_whitespace().next().unwrap_or("");
                let hit_canon = joined.contains(&c_low)
                    || (first_tok.chars().count() >= 4 && joined.contains(first_tok));
                let hit_alias = ent
                    .aliases_tr
                    .iter()
                    .any(|a| !a.is_empty() && joined.contains(&a.to_lowercase()));
                if !hit_canon && !hit_alias {
                    continue;
                }
            }
            let target = ent.target_spelling(target_code);
            let alias_str = if ent.aliases_tr.is_empty() {
                String::new()
            } else {
                format!(" [ASR aliases: {}]", ent.aliases_tr.join("/"))
            };
            let g_str = if ent.gender.is_empty() {
                String::new()
            } else {
                format!(" ({})", ent.gender)
            };
            let note_str = if ent.note.is_empty() {
                String::new()
            } else {
                format!(" — {}", ent.note)
            };
            lines.push(format!(
                "- {}{alias_str} => {target} [{}]{g_str}{note_str}",
                ent.canonical_tr,
                ent.kind.label()
            ));
        }
        if lines.is_empty() {
            String::new()
        } else {
            format!(
                "Learned Series Memory (OBEY 100% — new episode characters, places & ASR fixes):\n{}",
                lines.join("\n")
            )
        }
    }

    /// Returns `(turkish_canonical, target_spelling)` pairs for the Episode Consistency Auditor.
    pub fn glossary_pairs(&self, target_code: &str) -> Vec<(String, String)> {
        self.entities
            .iter()
            .filter_map(|e| {
                let dst = e.target_spelling(target_code);
                if e.canonical_tr.chars().count() >= 2 && !dst.is_empty() {
                    Some((e.canonical_tr.clone(), dst.to_string()))
                } else {
                    None
                }
            })
            .collect()
    }

    /// Replaces confirmed Whisper ASR mishearing aliases (`aliases_tr`) with `canonical_tr`
    /// across all cues in the active episode. Returns number of cues fixed.
    pub fn apply_asr_alias_fixes(&self, segments: &mut [TranscriptSegment]) -> usize {
        let mut fixed = 0usize;
        for seg in segments.iter_mut() {
            let mut next = seg.text.clone();
            for ent in &self.entities {
                for alias in &ent.aliases_tr {
                    let a = alias.trim();
                    if a.chars().count() >= 3 && !a.eq_ignore_ascii_case(&ent.canonical_tr) {
                        if next.contains(a) {
                            next = next.replace(a, &ent.canonical_tr);
                        }
                    }
                }
            }
            if next != seg.text {
                seg.text = next;
                fixed += 1;
            }
        }
        fixed
    }
}

pub fn load_all_series_memories() -> BTreeMap<String, SeriesMemory> {
    let mut out = BTreeMap::new();
    let dir = series_memory_dir();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        if let Ok(raw) = std::fs::read_to_string(&p) {
            if let Ok(mem) = serde_json::from_str::<SeriesMemory>(&raw) {
                if !mem.series_slug.is_empty() {
                    out.insert(mem.series_slug.clone(), mem);
                }
            }
        }
    }
    out
}

pub fn import_all_series_memories(map: &BTreeMap<String, SeriesMemory>) {
    for (slug, mem) in map {
        let mut merged = SeriesMemory::load_for_series(slug);
        for ent in &mem.entities {
            merged.upsert_entity(ent.clone());
        }
        let _ = merged.save();
    }
}

// ─── Stage 1: Zero-Token Episode Candidate & Fuzzy ASR Typo Scanner ──────────

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScoutedCandidate {
    pub raw_term: String,
    pub occurrences: usize,
    pub sample_context: String,
    /// When non-empty, fuzzy Levenshtein matching suspects `raw_term` is a Whisper typo of this known name!
    pub fuzzy_match_known: Option<String>,
    pub likely_kind: EntityKind,
}

fn levenshtein(a: &str, b: &str) -> usize {
    let av: Vec<char> = a.chars().collect();
    let bv: Vec<char> = b.chars().collect();
    let (n, m) = (av.len(), bv.len());
    if n == 0 {
        return m;
    }
    if m == 0 {
        return n;
    }
    let mut prev: Vec<usize> = (0..=m).collect();
    let mut curr = vec![0usize; m + 1];
    for i in 1..=n {
        curr[0] = i;
        for j in 1..=m {
            let cost = usize::from(av[i - 1] != bv[j - 1]);
            curr[j] = (prev[j] + 1).min(curr[j - 1] + 1).min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[m]
}

fn fold_turkish_ascii(s: &str) -> String {
    s.to_lowercase()
        .replace('ğ', "g")
        .replace('ü', "u")
        .replace('ş', "s")
        .replace(['ı', 'İ'], "i")
        .replace('ö', "o")
        .replace('ç', "c")
        .replace('â', "a")
        .replace('î', "i")
        .replace('û', "u")
}

/// Collects known canonical Turkish names from the built-in preset, custom glossary, and SeriesMemory.
fn collect_known_canonical_terms(
    series: SeriesPreset,
    existing_bible: &str,
    existing_custom: &str,
    memory: &SeriesMemory,
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if let Some(prompt) = series.initial_prompt() {
        for part in prompt.split(',') {
            let t = part.trim().trim_end_matches('.');
            if t.chars().count() >= 4 {
                out.push(t.to_string());
            }
        }
    }
    for ent in &memory.entities {
        if ent.canonical_tr.chars().count() >= 4 {
            out.push(ent.canonical_tr.clone());
        }
    }
    for line in existing_bible.lines().chain(existing_custom.lines()) {
        if let Some((lhs, _)) = line.split_once("=>").or_else(|| line.split_once("->")) {
            for part in lhs.trim_start_matches('-').split(['/', '|']) {
                let t = part.trim();
                if t.chars().count() >= 4 && t.chars().count() <= 32 {
                    out.push(t.to_string());
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Scans episode dialogue lines AND optional pasted episode synopsis/cast list for:
/// 1. Brand-new unknown character names, forts, castles, cities, and historical titles
/// 2. Probable Whisper ASR misspellings of known Series Bible names (via fuzzy Levenshtein matching)
/// Includes 1 real dialogue context sentence per candidate for ultra-accurate AI resolution!
pub fn scout_episode_candidates(
    lines: &[&str],
    synopsis: &str,
    series: SeriesPreset,
    existing_bible: &str,
    existing_custom: &str,
    memory: &SeriesMemory,
) -> Vec<ScoutedCandidate> {
    const PERSON_HONORIFICS: &[&str] = &[
        // Turkish / Ottoman / Islamic
        "Paşa",
        "Bey",
        "Hatun",
        "Sultan",
        "Ağa",
        "Efendi",
        "Han",
        "Gazi",
        "Şah",
        "İmparator",
        "Kral",
        "Kraliçe",
        "Şeyh",
        "Molla",
        "Alp",
        "Voyvoda",
        "Tekfur",
        "Beyi",
        "Prens",
        "Dük",
        "Kardinal",
        "Papa",
        "Komutan",
        // Global Cinema / Anime / K-Drama
        "San",
        "Sama",
        "Sensei",
        "Kun",
        "Chan",
        "Nim",
        "Ssi",
        "Hyung",
        "Oppa",
        "Noona",
        "Junior",
        "Senior",
    ];
    const PREFIX_TITLES: &[&str] = &[
        "Sultan",
        "Şehzade",
        "Prens",
        "Prenses",
        "Kral",
        "Kraliçe",
        "İmparator",
        "Tekfur",
        "Şeyh",
        "Molla",
        "Kardinal",
        "Papa",
        "Komutan",
        "Dük",
        "Voyvoda",
        "Gazi",
        "Emir",
        "Dr.",
        "Doctor",
        "Professor",
        "Captain",
        "Agent",
        "Detective",
        "Inspector",
        "Lieutenant",
        "General",
        "Admiral",
        "Colonel",
        "Sergeant",
        "President",
        "Senator",
        "Lord",
        "Lady",
        "King",
        "Queen",
        "Prince",
        "Princess",
        "Sir",
        "Sheikh",
        "Imam",
        "Chief",
        "Director",
    ];
    const PLACE_SUFFIXES: &[&str] = &[
        "Kalesi",
        "Hisarı",
        "Şehri",
        "Sarayı",
        "Obası",
        "Boğazı",
        "Denizi",
        "Dağı",
        "Köprüsü",
        "Kapısı",
        "Ovası",
        "Limanı",
        "Adası",
        "Krallığı",
        "Prensliği",
        "İmparatorluğu",
        "Castle",
        "Fort",
        "Fortress",
        "City",
        "Tower",
        "Island",
        "Valley",
        "Mountain",
        "Station",
        "Palace",
        "Kingdom",
        "Empire",
        "Harbor",
        "Bridge",
        "Street",
        "Avenue",
        "District",
    ];
    const STOP: &[&str] = &[
        // Turkish common sentence-starters
        "Ama",
        "Ancak",
        "Artık",
        "Bana",
        "Ben",
        "Beni",
        "Benim",
        "Bir",
        "Biz",
        "Bize",
        "Bizi",
        "Bu",
        "Bunu",
        "Burada",
        "Çok",
        "Daha",
        "Değil",
        "Eğer",
        "Evet",
        "Fakat",
        "Gel",
        "Hayır",
        "Hem",
        "Hep",
        "Her",
        "Hiç",
        "İçin",
        "İle",
        "İşte",
        "Kadar",
        "Kim",
        "Lakin",
        "Müzik",
        "Nasıl",
        "Ne",
        "Neden",
        "Nerede",
        "O",
        "Olan",
        "Olsun",
        "Ona",
        "Onlar",
        "Onu",
        "Öyle",
        "Peki",
        "Sadece",
        "Sana",
        "Sen",
        "Seni",
        "Senin",
        "Siz",
        "Size",
        "Sonra",
        "Şimdi",
        "Şu",
        "Tamam",
        "Tabii",
        "Tüm",
        "Var",
        "Ve",
        "Veya",
        "Ya",
        "Yani",
        "Yok",
        "Zaten",
        "Eyvallah",
        "Destur",
        "Allah",
        "İnşallah",
        "Maşallah",
        "Bismillah",
        "Bölüm",
        "Fragman",
        "Yeni",
        "Salı",
        "Çarşamba",
        "Perşembe",
        "Cuma",
        "Cumartesi",
        "Pazar",
        "Pazartesi",
        "Saat",
        // English common sentence-starters (Hollywood / YouTube)
        "The",
        "This",
        "That",
        "These",
        "Those",
        "There",
        "Here",
        "What",
        "When",
        "Where",
        "Which",
        "Who",
        "Why",
        "How",
        "Yes",
        "Yeah",
        "Nope",
        "Wait",
        "Stop",
        "Come",
        "Look",
        "Listen",
        "Please",
        "Sorry",
        "Thank",
        "Thanks",
        "Hello",
        "Hey",
        "Well",
        "Just",
        "Now",
        "Then",
        "Maybe",
        "Never",
        "Always",
        "Everyone",
        "Someone",
        "Nothing",
        "Everything",
        "Because",
        "Before",
        "After",
        "While",
        "Where",
        "Would",
        "Could",
        "Should",
        "Don't",
        "Can't",
        "Won't",
        "Didn't",
        "Isn't",
        "Aren't",
        "You",
        "Your",
        "They",
        "Their",
        "We",
        "Our",
        "She",
        "Her",
        "His",
        "Him",
        "And",
        "But",
        "For",
        "Not",
        "All",
        "Any",
        "Can",
    ];

    let known_terms =
        collect_known_canonical_terms(series, existing_bible, existing_custom, memory);
    let known_folded: Vec<(String, String)> = known_terms
        .iter()
        .map(|k| (fold_turkish_ascii(k), k.clone()))
        .collect();

    let mut existing_low = format!("{existing_bible}\n{existing_custom}\n").to_lowercase();
    for ent in &memory.entities {
        existing_low.push_str(&ent.canonical_tr.to_lowercase());
        existing_low.push('\n');
        for al in &ent.aliases_tr {
            existing_low.push_str(&al.to_lowercase());
            existing_low.push('\n');
        }
    }

    let mut all_lines: Vec<&str> = lines.to_vec();
    for sline in synopsis.lines() {
        let t = sline.trim();
        if !t.is_empty() {
            all_lines.push(t);
        }
    }

    let mut map: HashMap<String, (usize, String, EntityKind)> = HashMap::new();
    for line in all_lines {
        let words: Vec<&str> = line.split_whitespace().collect();
        let mut i = 0usize;
        while i < words.len() {
            let clean = words[i]
                .trim_matches(|c: char| !c.is_alphabetic() && c != '\'' && c != '’' && c != '-');
            let base = clean.split(['\'', '’']).next().unwrap_or(clean);
            let is_cap = base.chars().next().is_some_and(|c| c.is_uppercase());
            if !is_cap || base.chars().count() < 3 {
                i += 1;
                continue;
            }
            if i + 1 < words.len() {
                let next_clean = words[i + 1]
                    .trim_matches(|c: char| !c.is_alphabetic() && c != '\'' && c != '’');
                let next_base = next_clean.split(['\'', '’']).next().unwrap_or(next_clean);
                if PERSON_HONORIFICS
                    .iter()
                    .any(|h| h.eq_ignore_ascii_case(next_base))
                {
                    let phrase = format!("{base} {next_base}");
                    if !existing_low.contains(&phrase.to_lowercase()) {
                        let entry = map.entry(phrase).or_insert_with(|| {
                            (0, line.chars().take(120).collect(), EntityKind::Person)
                        });
                        entry.0 += 2;
                    }
                    i += 2;
                    continue;
                }
                if PREFIX_TITLES.iter().any(|t| t.eq_ignore_ascii_case(base))
                    && next_base.chars().next().is_some_and(|c| c.is_uppercase())
                    && next_base.chars().count() >= 3
                {
                    let phrase = format!("{base} {next_base}");
                    if !existing_low.contains(&phrase.to_lowercase()) {
                        let entry = map.entry(phrase).or_insert_with(|| {
                            (0, line.chars().take(120).collect(), EntityKind::Person)
                        });
                        entry.0 += 2;
                    }
                    i += 2;
                    continue;
                }
                if PLACE_SUFFIXES
                    .iter()
                    .any(|h| h.eq_ignore_ascii_case(next_base))
                {
                    let phrase = format!("{base} {next_base}");
                    if !existing_low.contains(&phrase.to_lowercase()) {
                        let entry = map.entry(phrase).or_insert_with(|| {
                            (0, line.chars().take(120).collect(), EntityKind::Place)
                        });
                        entry.0 += 2;
                    }
                    i += 2;
                    continue;
                }
            }
            let prev_ends_sent = i == 0
                || words[i - 1].ends_with('.')
                || words[i - 1].ends_with('?')
                || words[i - 1].ends_with('!')
                || words[i - 1].ends_with('…')
                || words[i - 1].ends_with(':');
            if !STOP.iter().any(|s| s.eq_ignore_ascii_case(base))
                && !existing_low.contains(&base.to_lowercase())
            {
                let is_sentence_start_fuzzy_typo = if prev_ends_sent {
                    let bf = fold_turkish_ascii(base);
                    let max_d = if bf.chars().count() >= 8 { 2 } else { 1 };
                    bf.chars().count() >= 5
                        && known_folded.iter().any(|(kf, _)| {
                            (kf != &bf && levenshtein(&bf, kf) <= max_d)
                                || kf.split_whitespace().next().is_some_and(|fk| {
                                    fk.chars().count() >= 5
                                        && fk != bf
                                        && levenshtein(&bf, fk) <= max_d
                                })
                        })
                } else {
                    false
                };
                if !prev_ends_sent || is_sentence_start_fuzzy_typo {
                    let entry = map.entry(base.to_string()).or_insert_with(|| {
                        (
                            0,
                            line.chars().take(120).collect(),
                            if is_sentence_start_fuzzy_typo {
                                EntityKind::AsrTypo
                            } else {
                                EntityKind::Person
                            },
                        )
                    });
                    entry.0 += 1;
                }
            }
            i += 1;
        }
    }

    let mut out: Vec<ScoutedCandidate> = map
        .into_iter()
        .map(|(term, (occurrences, sample_context, mut likely_kind))| {
            let folded = fold_turkish_ascii(&term);
            let mut fuzzy_match = None;
            if folded.chars().count() >= 5 {
                let mut best_dist = usize::MAX;
                for (kf, orig_k) in &known_folded {
                    if kf == &folded {
                        continue;
                    }
                    let max_d = if folded.chars().count() >= 8 { 2 } else { 1 };
                    let d = levenshtein(&folded, kf);
                    if d > 0 && d <= max_d && d < best_dist {
                        best_dist = d;
                        fuzzy_match = Some(orig_k.clone());
                    }
                    // Also check first word of multi-word known names (e.g. "Zaganus" vs "Zağanos Paşa")
                    if let Some(first_k) = kf.split_whitespace().next() {
                        if first_k.chars().count() >= 5 && first_k != folded {
                            let d1 = levenshtein(&folded, first_k);
                            if d1 > 0 && d1 <= max_d && d1 < best_dist {
                                best_dist = d1;
                                fuzzy_match = Some(orig_k.clone());
                            }
                        }
                    }
                }
            }
            if fuzzy_match.is_some() {
                likely_kind = EntityKind::AsrTypo;
            }
            ScoutedCandidate {
                raw_term: term,
                occurrences,
                sample_context,
                fuzzy_match_known: fuzzy_match,
                likely_kind,
            }
        })
        .collect();

    out.sort_by(|a, b| {
        b.fuzzy_match_known
            .is_some()
            .cmp(&a.fuzzy_match_known.is_some())
            .then_with(|| b.occurrences.cmp(&a.occurrences))
            .then_with(|| a.raw_term.cmp(&b.raw_term))
    });
    out.truncate(28);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::audit_episode_consistency_with_memory;
    use crate::subtitle::TranscriptSegment;
    use crate::translate::TargetLanguage;

    #[test]
    fn test_scout_candidates_detects_new_people_places_synopsis_and_asr_typos() {
        let memory = SeriesMemory {
            series_slug: "mehmed".into(),
            entities: Vec::new(),
        };
        let bible = SeriesPreset::Mehmed.llm_context_bible("ur");
        let lines = [
            "Yeni gelen Karaman Bey hemen Belgrad Kalesi önüne yürüsün.",
            "Zaganus geldi ve Karaman Bey ile görüştü.",
            "Belgrad Kalesi kuşatması yarın başlayacak.",
        ];
        let synopsis = "Bölüm 99: Yeni düşman Prens Radu ortaya çıkıyor.";

        let cands =
            scout_episode_candidates(&lines, synopsis, SeriesPreset::Mehmed, &bible, "", &memory);

        let karaman = cands
            .iter()
            .find(|c| c.raw_term == "Karaman Bey")
            .expect("should detect unknown Person with honorific");
        assert_eq!(karaman.likely_kind, EntityKind::Person);
        assert!(karaman.occurrences >= 4);

        let place = cands
            .iter()
            .find(|c| c.raw_term == "Belgrad Kalesi")
            .expect("should detect unknown Place with Kalesi suffix");
        assert_eq!(place.likely_kind, EntityKind::Place);

        assert!(
            cands.iter().any(|c| c.raw_term == "Prens Radu"),
            "should extract new characters from pasted episode synopsis"
        );

        let typo = cands
            .iter()
            .find(|c| c.raw_term == "Zaganus")
            .expect("should detect fuzzy Whisper ASR typo");
        assert_eq!(typo.likely_kind, EntityKind::AsrTypo);
        assert!(
            typo.fuzzy_match_known
                .as_deref()
                .is_some_and(|k| k.contains("Zağanos")),
            "expected Zaganus to fuzzy-match Zağanos Paşa, got {:?}",
            typo.fuzzy_match_known
        );
    }

    #[test]
    fn test_series_memory_upsert_prompt_bible_asr_fixes_and_audit() {
        let mut mem = SeriesMemory {
            series_slug: "mehmed".into(),
            entities: Vec::new(),
        };
        mem.upsert_entity(LearnedEntity {
            canonical_tr: "Belgrad Kalesi".into(),
            aliases_tr: vec!["Belgrat Kalesi".into()],
            urdu: "بلغراد قلعہ".into(),
            english: "Belgrade Fortress".into(),
            translations: BTreeMap::from([("es".into(), "Fortaleza de Belgrado".into())]),
            kind: EntityKind::Place,
            gender: String::new(),
            note: "Danube fortress".into(),
            occurrences: 3,
            needs_review: false,
            source_note: "Cast Hint".into(),
        });
        // Re-upserting merges aliases & multi-language translations without duplicating canonical entry
        mem.upsert_entity(LearnedEntity {
            canonical_tr: "Belgrad Kalesi".into(),
            aliases_tr: vec!["Belgrat Kalesi".into(), "Belgarad Kalesi".into()],
            urdu: "بلغراد قلعہ".into(),
            english: "Belgrade Fortress".into(),
            translations: BTreeMap::from([("ar".into(), "قلعة بلغراد".into())]),
            kind: EntityKind::Place,
            gender: String::new(),
            note: "Danube fortress".into(),
            occurrences: 2,
            needs_review: false,
            source_note: String::new(),
        });
        assert_eq!(mem.entities.len(), 1);
        assert_eq!(mem.entities[0].aliases_tr.len(), 2);
        assert_eq!(
            mem.entities[0].target_spelling("es"),
            "Fortaleza de Belgrado"
        );
        assert_eq!(mem.entities[0].target_spelling("ar"), "قلعة بلغراد");

        let whisper_hint = mem.whisper_prompt_additions();
        assert!(whisper_hint.contains("Belgrad Kalesi"));

        let ur_bible = mem.llm_bible_block("ur", &[]);
        assert!(ur_bible.contains("Belgrad Kalesi") && ur_bible.contains("=> بلغراد قلعہ"));
        assert!(ur_bible.contains("Belgrat Kalesi"));

        let en_bible = mem.llm_bible_block("en", &[]);
        assert!(en_bible.contains("Belgrad Kalesi") && en_bible.contains("=> Belgrade Fortress"));

        let pairs = mem.glossary_pairs("ur");
        assert!(
            pairs
                .iter()
                .any(|(k, v)| k == "Belgrad Kalesi" && v == "بلغراد قلعہ")
        );

        let mut segs = vec![TranscriptSegment {
            index: 1,
            start_ms: 1000,
            end_ms: 4000,
            text: "Ordumuz Belgrat Kalesi önüne ulaştı.".into(),
            translation: Some("ہماری فوج قلعے کے سامنے پہنچ گئی۔".into()),
            is_music: false,
            no_speech_prob: 0.0,
            actor: None,
            words: Vec::new(),
        }];
        let fixed = mem.apply_asr_alias_fixes(&mut segs);
        assert_eq!(fixed, 1);
        assert_eq!(segs[0].text, "Ordumuz Belgrad Kalesi önüne ulaştı.");

        // Audit should now flag missing "بلغراد قلعہ" in the Urdu translation
        let report =
            audit_episode_consistency_with_memory(&segs, TargetLanguage::Urdu, "", Some(&mem));
        assert!(
            report
                .issues
                .iter()
                .any(|iss| iss.cue_index == 1 && iss.message.contains("Belgrad Kalesi")),
            "expected episode consistency audit to enforce Living Series Memory term, got {:?}",
            report.issues
        );
    }
}
