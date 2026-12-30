//! Global source languages (99-language Whisper Auto-Detect + 20 quick picks),
//! 21 global target translation languages with authentic Netflix CPS / RTL / CJK
//! standards, and Genre/Tone localization presets for worldwide movies & series.

use serde::{Deserialize, Serialize};

/// Source audio language passed to Whisper (`Auto` uses Whisper Large-v3's 99-language detector).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SourceLanguage {
    #[default]
    Auto,
    English,
    Turkish,
    Spanish,
    French,
    German,
    Arabic,
    Urdu,
    Hindi,
    Korean,
    Japanese,
    Chinese,
    Russian,
    Portuguese,
    Italian,
    Persian,
    Indonesian,
    Dutch,
    Polish,
    Bengali,
    Ukrainian,
}

impl SourceLanguage {
    pub const ALL: &'static [Self] = &[
        Self::Auto,
        Self::English,
        Self::Turkish,
        Self::Spanish,
        Self::French,
        Self::German,
        Self::Arabic,
        Self::Urdu,
        Self::Hindi,
        Self::Korean,
        Self::Japanese,
        Self::Chinese,
        Self::Russian,
        Self::Portuguese,
        Self::Italian,
        Self::Persian,
        Self::Indonesian,
        Self::Dutch,
        Self::Polish,
        Self::Bengali,
        Self::Ukrainian,
    ];

    /// Compact quick-pick list for header/translator pills.
    pub const QUICK: &'static [Self] = &[
        Self::Auto,
        Self::English,
        Self::Turkish,
        Self::Spanish,
        Self::Arabic,
        Self::Korean,
        Self::Japanese,
        Self::Hindi,
        Self::French,
        Self::German,
        Self::Chinese,
        Self::Russian,
    ];

    /// ISO-639-1 code for Whisper (`None` = Whisper 99-language auto-detection).
    pub fn whisper_code(self) -> Option<&'static str> {
        match self {
            Self::Auto => None,
            Self::English => Some("en"),
            Self::Turkish => Some("tr"),
            Self::Spanish => Some("es"),
            Self::French => Some("fr"),
            Self::German => Some("de"),
            Self::Arabic => Some("ar"),
            Self::Urdu => Some("ur"),
            Self::Hindi => Some("hi"),
            Self::Korean => Some("ko"),
            Self::Japanese => Some("ja"),
            Self::Chinese => Some("zh"),
            Self::Russian => Some("ru"),
            Self::Portuguese => Some("pt"),
            Self::Italian => Some("it"),
            Self::Persian => Some("fa"),
            Self::Indonesian => Some("id"),
            Self::Dutch => Some("nl"),
            Self::Polish => Some("pl"),
            Self::Bengali => Some("bn"),
            Self::Ukrainian => Some("uk"),
        }
    }

    pub fn from_code(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "auto" | "" => Self::Auto,
            "en" | "eng" | "english" => Self::English,
            "tr" | "tur" | "turkish" => Self::Turkish,
            "es" | "spa" | "spanish" => Self::Spanish,
            "fr" | "fra" | "french" => Self::French,
            "de" | "deu" | "german" => Self::German,
            "ar" | "ara" | "arabic" => Self::Arabic,
            "ur" | "urd" | "urdu" => Self::Urdu,
            "hi" | "hin" | "hindi" => Self::Hindi,
            "ko" | "kor" | "korean" => Self::Korean,
            "ja" | "jpn" | "japanese" => Self::Japanese,
            "zh" | "zho" | "chinese" => Self::Chinese,
            "ru" | "rus" | "russian" => Self::Russian,
            "pt" | "por" | "portuguese" => Self::Portuguese,
            "it" | "ita" | "italian" => Self::Italian,
            "fa" | "fas" | "persian" => Self::Persian,
            "id" | "ind" | "indonesian" => Self::Indonesian,
            "nl" | "nld" | "dutch" => Self::Dutch,
            "pl" | "pol" | "polish" => Self::Polish,
            "bn" | "ben" | "bengali" => Self::Bengali,
            "uk" | "ukr" | "ukrainian" => Self::Ukrainian,
            _ => Self::Auto,
        }
    }

    pub fn short_code(self) -> &'static str {
        match self {
            Self::Auto => "AUTO",
            Self::English => "EN",
            Self::Turkish => "TR",
            Self::Spanish => "ES",
            Self::French => "FR",
            Self::German => "DE",
            Self::Arabic => "AR",
            Self::Urdu => "UR",
            Self::Hindi => "HI",
            Self::Korean => "KO",
            Self::Japanese => "JA",
            Self::Chinese => "ZH",
            Self::Russian => "RU",
            Self::Portuguese => "PT",
            Self::Italian => "IT",
            Self::Persian => "FA",
            Self::Indonesian => "ID",
            Self::Dutch => "NL",
            Self::Polish => "PL",
            Self::Bengali => "BN",
            Self::Ukrainian => "UK",
        }
    }

    pub fn label(self) -> &'static str {
        self.display_name()
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Auto => "Auto (99 Languages)",
            Self::English => "English",
            Self::Turkish => "Turkish",
            Self::Spanish => "Spanish",
            Self::French => "French",
            Self::German => "German",
            Self::Arabic => "Arabic",
            Self::Urdu => "Urdu",
            Self::Hindi => "Hindi",
            Self::Korean => "Korean",
            Self::Japanese => "Japanese",
            Self::Chinese => "Chinese",
            Self::Russian => "Russian",
            Self::Portuguese => "Portuguese",
            Self::Italian => "Italian",
            Self::Persian => "Persian",
            Self::Indonesian => "Indonesian",
            Self::Dutch => "Dutch",
            Self::Polish => "Polish",
            Self::Bengali => "Bengali",
            Self::Ukrainian => "Ukrainian",
        }
    }

    /// Preferred Wikipedia subdomain for Entity Grounding of unknown names/places.
    pub fn wiki_subdomain(self) -> &'static str {
        match self {
            Self::Auto | Self::English => "en",
            Self::Turkish => "tr",
            Self::Spanish => "es",
            Self::French => "fr",
            Self::German => "de",
            Self::Arabic => "ar",
            Self::Urdu => "ur",
            Self::Hindi => "hi",
            Self::Korean => "ko",
            Self::Japanese => "ja",
            Self::Chinese => "zh",
            Self::Russian => "ru",
            Self::Portuguese => "pt",
            Self::Italian => "it",
            Self::Persian => "fa",
            Self::Indonesian => "id",
            Self::Dutch => "nl",
            Self::Polish => "pl",
            Self::Bengali => "bn",
            Self::Ukrainian => "uk",
        }
    }
}

/// Genre & Localization Tone preset — decouples content style from language so
/// Hollywood films, Anime, K-Dramas, Documentaries, and Ottoman Epics each get
/// authentic idiomatic translation guidance!
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GenreTone {
    #[default]
    HollywoodCinema,
    TvDramaThriller,
    OttomanHistorical,
    AnimeKDrama,
    DocumentaryYouTube,
    ComedyModern,
    FormalReligious,
}

impl GenreTone {
    pub const ALL: &'static [Self] = &[
        Self::HollywoodCinema,
        Self::TvDramaThriller,
        Self::OttomanHistorical,
        Self::AnimeKDrama,
        Self::DocumentaryYouTube,
        Self::ComedyModern,
        Self::FormalReligious,
    ];

    pub fn short_label(self) -> &'static str {
        match self {
            Self::HollywoodCinema => "film",
            Self::TvDramaThriller => "drama",
            Self::OttomanHistorical => "ottoman",
            Self::AnimeKDrama => "anime",
            Self::DocumentaryYouTube => "doc",
            Self::ComedyModern => "comedy",
            Self::FormalReligious => "formal",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::HollywoodCinema => "Hollywood / Film",
            Self::TvDramaThriller => "Drama / Thriller",
            Self::OttomanHistorical => "Ottoman / Historical",
            Self::AnimeKDrama => "Anime / K-Drama",
            Self::DocumentaryYouTube => "Documentary / YouTube",
            Self::ComedyModern => "Comedy / Casual",
            Self::FormalReligious => "Formal / Religious",
        }
    }

    pub fn guidance(self) -> &'static str {
        match self {
            Self::HollywoodCinema => {
                "Modern cinematic film dialogue: crisp, punchy, natural spoken rhythm matching theatrical/Netflix subtitles. Preserve character voice, idioms, and emotional subtext without stiff literal translation."
            }
            Self::TvDramaThriller => {
                "Tense modern TV drama/thriller dialogue: sharp, concise, natural conversational phrasing. Preserve investigative/legal/tactical terminology accurately."
            }
            Self::OttomanHistorical => {
                "Dignified historical epic register (Ottoman / medieval court & battlefield dialogue): preserve royal honorifics, noble titles, classical vocabulary, and authentic religious/historical terms. Avoid modern slang."
            }
            Self::AnimeKDrama => {
                "Expressive Anime / K-Drama subtitle style: natural emotional cadence, respect social hierarchy & honorifics (-san/-sama/-nim/hyung/oppa where natural in context), keep punchy for fast dialogue."
            }
            Self::DocumentaryYouTube => {
                "Clear, informative Documentary / YouTube / Podcast style: prioritize factual accuracy, technical/scientific terminology, clean readability, and crisp sentence structure."
            }
            Self::ComedyModern => {
                "Witty modern comedy/casual dialogue: adapt jokes, sarcasm, and everyday expressions into natural equivalent humor in the target language rather than stiff word-for-word rendering."
            }
            Self::FormalReligious => {
                "Reverent, accurate formal & religious register: translate Quranic verses, Hadith, prayers, and scholarly discourse with utmost precision and respectful classical wording."
            }
        }
    }
}

/// 21 Global Target Translation Languages with authentic Netflix broadcast QC rules,
/// RTL/CJK script metadata, ISO-639-2 MKV muxing codes, and native typography defaults.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TargetLanguage {
    #[default]
    English,
    Urdu,
    Arabic,
    Hindi,
    Spanish,
    French,
    German,
    Portuguese,
    Turkish,
    Indonesian,
    Russian,
    Japanese,
    Korean,
    ChineseSimplified,
    ChineseTraditional,
    Italian,
    Persian,
    Dutch,
    Polish,
    Bengali,
    Ukrainian,
}

impl TargetLanguage {
    pub const ALL: &'static [Self] = &[
        Self::English,
        Self::Urdu,
        Self::Arabic,
        Self::Hindi,
        Self::Spanish,
        Self::French,
        Self::German,
        Self::Portuguese,
        Self::Turkish,
        Self::Indonesian,
        Self::Russian,
        Self::Japanese,
        Self::Korean,
        Self::ChineseSimplified,
        Self::ChineseTraditional,
        Self::Italian,
        Self::Persian,
        Self::Dutch,
        Self::Polish,
        Self::Bengali,
        Self::Ukrainian,
    ];

    pub fn label(self) -> &'static str {
        self.display_name()
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::Urdu => "Urdu (اردو)",
            Self::Arabic => "Arabic (العربية)",
            Self::Hindi => "Hindi (हिन्दी)",
            Self::Spanish => "Spanish (Español)",
            Self::French => "French (Français)",
            Self::German => "German (Deutsch)",
            Self::Portuguese => "Portuguese (Português)",
            Self::Turkish => "Turkish (Türkçe)",
            Self::Indonesian => "Indonesian",
            Self::Russian => "Russian (Русский)",
            Self::Japanese => "Japanese (日本語)",
            Self::Korean => "Korean (한국어)",
            Self::ChineseSimplified => "Chinese (简体中文)",
            Self::ChineseTraditional => "Chinese (繁體中文)",
            Self::Italian => "Italian (Italiano)",
            Self::Persian => "Persian (فارسی)",
            Self::Dutch => "Dutch (Nederlands)",
            Self::Polish => "Polish (Polski)",
            Self::Bengali => "Bengali (বাংলা)",
            Self::Ukrainian => "Ukrainian (Українська)",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::Urdu => "Urdu",
            Self::Arabic => "Arabic",
            Self::Hindi => "Hindi",
            Self::Spanish => "Spanish",
            Self::French => "French",
            Self::German => "German",
            Self::Portuguese => "Portuguese",
            Self::Turkish => "Turkish",
            Self::Indonesian => "Indonesian",
            Self::Russian => "Russian",
            Self::Japanese => "Japanese",
            Self::Korean => "Korean",
            Self::ChineseSimplified => "Chinese (S)",
            Self::ChineseTraditional => "Chinese (T)",
            Self::Italian => "Italian",
            Self::Persian => "Persian",
            Self::Dutch => "Dutch",
            Self::Polish => "Polish",
            Self::Bengali => "Bengali",
            Self::Ukrainian => "Ukrainian",
        }
    }

    pub fn short_code(self) -> &'static str {
        match self {
            Self::English => "EN",
            Self::Urdu => "UR",
            Self::Arabic => "AR",
            Self::Hindi => "HI",
            Self::Spanish => "ES",
            Self::French => "FR",
            Self::German => "DE",
            Self::Portuguese => "PT",
            Self::Turkish => "TR",
            Self::Indonesian => "ID",
            Self::Russian => "RU",
            Self::Japanese => "JA",
            Self::Korean => "KO",
            Self::ChineseSimplified => "ZH",
            Self::ChineseTraditional => "ZHT",
            Self::Italian => "IT",
            Self::Persian => "FA",
            Self::Dutch => "NL",
            Self::Polish => "PL",
            Self::Bengali => "BN",
            Self::Ukrainian => "UK",
        }
    }

    /// ISO-639-1 / BCP-47 filename & prompt code (`en`, `ur`, `ar`, `zh-Hans`, etc.).
    pub fn code(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Urdu => "ur",
            Self::Arabic => "ar",
            Self::Hindi => "hi",
            Self::Spanish => "es",
            Self::French => "fr",
            Self::German => "de",
            Self::Portuguese => "pt",
            Self::Turkish => "tr",
            Self::Indonesian => "id",
            Self::Russian => "ru",
            Self::Japanese => "ja",
            Self::Korean => "ko",
            Self::ChineseSimplified => "zh-Hans",
            Self::ChineseTraditional => "zh-Hant",
            Self::Italian => "it",
            Self::Persian => "fa",
            Self::Dutch => "nl",
            Self::Polish => "pl",
            Self::Bengali => "bn",
            Self::Ukrainian => "uk",
        }
    }

    /// ISO-639-2 3-letter language tag for commercial MKV/MP4 subtitle streams.
    pub fn iso639_2(self) -> &'static str {
        match self {
            Self::English => "eng",
            Self::Urdu => "urd",
            Self::Arabic => "ara",
            Self::Hindi => "hin",
            Self::Spanish => "spa",
            Self::French => "fra",
            Self::German => "deu",
            Self::Portuguese => "por",
            Self::Turkish => "tur",
            Self::Indonesian => "ind",
            Self::Russian => "rus",
            Self::Japanese => "jpn",
            Self::Korean => "kor",
            Self::ChineseSimplified | Self::ChineseTraditional => "zho",
            Self::Italian => "ita",
            Self::Persian => "fas",
            Self::Dutch => "nld",
            Self::Polish => "pol",
            Self::Bengali => "ben",
            Self::Ukrainian => "ukr",
        }
    }

    pub fn is_rtl(self) -> bool {
        matches!(self, Self::Urdu | Self::Arabic | Self::Persian)
    }

    pub fn is_cjk(self) -> bool {
        matches!(
            self,
            Self::Japanese | Self::Korean | Self::ChineseSimplified | Self::ChineseTraditional
        )
    }

    /// Official Netflix Timed Text Style Guide maximum reading speed (Characters Per Second).
    pub fn netflix_max_cps(self) -> f64 {
        match self {
            Self::Japanese => 4.0,
            Self::Korean | Self::ChineseSimplified | Self::ChineseTraditional => 12.0,
            Self::Urdu
            | Self::Arabic
            | Self::Persian
            | Self::Hindi
            | Self::Bengali
            | Self::Russian
            | Self::Ukrainian => 17.0,
            _ => 20.0,
        }
    }

    /// Official Netflix Timed Text Style Guide maximum characters per line.
    pub fn netflix_max_chars_per_line(self) -> usize {
        match self {
            Self::Japanese => 13,
            Self::Korean | Self::ChineseSimplified | Self::ChineseTraditional => 16,
            _ => 42,
        }
    }

    /// Recommended default broadcast subtitle font for this language.
    pub fn default_font(self) -> &'static str {
        match self {
            Self::Urdu => crate::subtitle::JAMEEL_NOORI_NASTALEEQ,
            Self::Arabic | Self::Persian => "Noto Naskh Arabic",
            Self::Japanese | Self::Korean | Self::ChineseSimplified | Self::ChineseTraditional => {
                "Noto Sans CJK SC"
            }
            Self::Hindi | Self::Bengali => "Noto Sans",
            _ => "DejaVu Sans",
        }
    }

    /// Language + Genre aware translation style guidance sent to the LLM.
    pub fn style_guidance_for_genre(self, genre: GenreTone) -> String {
        let base_genre = genre.guidance();
        let lang_specific = match self {
            Self::Urdu if genre == GenreTone::OttomanHistorical => {
                "Authentic, eloquent Pakistani broadcast Urdu (اردو) matching top Ottoman drama subtitling studios (VidTower / MakkiTV).\n\
                 - Write NATURAL, IDIOMATIC Urdu sentences — NEVER translate literally (e.g. 'Ömrüm yolunuza feda olsun hünkarım' => 'حضور، میری جان آپ کی راہ میں قربان ہو۔').\n\
                 - Use proper classical Urdu court & Islamic vocabulary: Hünkarım/Padişahım => حضور / عالی جاہ / سلطانِ معظم (NEVER ہنکارم), Bey => سردار / بے, Alp => جانباز / سپاہی, Devlet-i Aliyye => سلطنتِ عثمانیہ, Kostantiniyye => قسطنطنیہ, Yeniçeri => ینی چری, Şehzade => شہزادہ, Hatun => خاتون.\n\
                 - CRITICAL ORTHOGRAPHY: 100% pure Pakistani Urdu script ONLY (NO Devanagari, NO Roman Urdu). Use standard Urdu Unicode: ک (U+06A9), ی (U+06CC), ہ (U+06C1), ے (U+06D2), ں (U+06BA), ھ (U+06BE), full stop '۔', question mark '؟', comma '،'.\n\
                 - SPEAKER GENDER: Obey `[Name (M)]` (masculine verbs: آیا، گیا، کرتا ہوں) and `[Name (F)]` (feminine verbs: آئی، گئی، کرتی ہوں). NEVER include speaker tags in output."
            }
            Self::Urdu => {
                "Authentic, natural Pakistani broadcast Urdu (اردو) matching Netflix/cinema subtitle quality.\n\
                 - Write natural, idiomatic Urdu — NEVER translate word-for-word literally.\n\
                 - CRITICAL ORTHOGRAPHY: Pure Urdu script ONLY (NO Devanagari/Hindi, NO Roman Urdu). Use standard Urdu Unicode: ک (U+06A9), ی (U+06CC), ہ (U+06C1), ے (U+06D2), ں (U+06BA), ھ (U+06BE), full stop '۔', question mark '؟', comma '،'.\n\
                 - SPEAKER GENDER: Obey `[Name (M)]` (masculine verbs) and `[Name (F)]` (feminine verbs) strictly. NEVER echo `[Name]` tags in output."
            }
            Self::Arabic => {
                "Eloquent, natural Modern Standard Arabic (العربية الفصحى) suitable for cinema/Netflix subtitles. Obey speaker gender tags `[Name (M)]` (masculine) and `[Name (F)]` (feminine) strictly; never echo tags in output."
            }
            Self::Persian => {
                "Natural, idiomatic Persian (فارسی) subtitle style using proper Persian Unicode (ی/ک) and natural cinema phrasing. Never echo speaker tags."
            }
            Self::Hindi => {
                "Natural, conversational Hindi (हिन्दी in Devanagari script) matching Netflix India subtitle quality. Obey `[Name (M)]` and `[Name (F)]` speaker gender strictly; never echo tags."
            }
            Self::Japanese => {
                "Concise, natural Japanese (日本語) broadcast subtitles (strictly <= 13 chars/line, max 2 lines, Netflix Japan style). Omit filler and never echo speaker tags."
            }
            Self::Korean => {
                "Natural Korean (한국어) cinema subtitles (<= 16 chars/line, proper speech levels polite/informal matching character relationship). Never echo speaker tags."
            }
            Self::ChineseSimplified => {
                "Concise, natural Simplified Chinese (简体中文) broadcast subtitles (<= 16 chars/line, Netflix Chinese punctuation). Never echo speaker tags."
            }
            Self::ChineseTraditional => {
                "Concise, natural Traditional Chinese (繁體中文) broadcast subtitles (<= 16 chars/line, Taiwan/HK cinema phrasing). Never echo speaker tags."
            }
            Self::English if genre == GenreTone::OttomanHistorical => {
                "Natural, dignified historical English (e.g. 'My Sultan', 'My Bey', 'Alps', 'Tekfur', 'Destur', 'Eyvallah' where fitting). Avoid modern slang."
            }
            _ => {
                "Natural, idiomatic cinema subtitles matching Netflix Timed Text standards. Obey `[Name (M)]` / `[Name (F)]` grammatical gender where applicable and NEVER echo speaker tags in output."
            }
        };
        format!("{base_genre}\n{lang_specific}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_global_languages_netflix_rules_and_genre_prompts() {
        assert_eq!(SourceLanguage::Auto.whisper_code(), None);
        assert_eq!(SourceLanguage::English.whisper_code(), Some("en"));
        assert_eq!(SourceLanguage::from_code("ja"), SourceLanguage::Japanese);

        assert!(TargetLanguage::ALL.len() >= 20);
        assert!(TargetLanguage::Urdu.is_rtl());
        assert!(TargetLanguage::Arabic.is_rtl());
        assert!(TargetLanguage::Persian.is_rtl());
        assert!(!TargetLanguage::English.is_rtl());

        assert!(TargetLanguage::Japanese.is_cjk());
        assert!(TargetLanguage::Korean.is_cjk());
        assert!(TargetLanguage::ChineseSimplified.is_cjk());

        assert_eq!(TargetLanguage::English.netflix_max_cps(), 20.0);
        assert_eq!(TargetLanguage::Urdu.netflix_max_cps(), 17.0);
        assert_eq!(TargetLanguage::Korean.netflix_max_cps(), 12.0);
        assert_eq!(TargetLanguage::Japanese.netflix_max_cps(), 4.0);
        assert_eq!(TargetLanguage::Japanese.netflix_max_chars_per_line(), 13);

        // Hollywood Urdu should NOT inject Ottoman "Tekfur/Yeniçeri" vocabulary!
        let hollywood_ur =
            TargetLanguage::Urdu.style_guidance_for_genre(GenreTone::HollywoodCinema);
        assert!(!hollywood_ur.contains("Yeniçeri"));
        assert!(hollywood_ur.contains("U+06A9"));

        let ottoman_ur =
            TargetLanguage::Urdu.style_guidance_for_genre(GenreTone::OttomanHistorical);
        assert!(ottoman_ur.contains("Yeniçeri"));
    }
}
