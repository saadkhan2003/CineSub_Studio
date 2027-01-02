use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SeriesPreset {
    HollywoodCinema,
    AnimeJapanese,
    KDramaKorean,
    DocumentaryYouTube,
    Ottoman,
    KurulusOsman,
    DirilisErtugrul,
    Mehmed,
    Selahaddin,
    Alparslan,
    MuhtesemYuzyil,
    None,
}

impl SeriesPreset {
    pub const ALL: &'static [SeriesPreset] = &[
        Self::HollywoodCinema,
        Self::AnimeJapanese,
        Self::KDramaKorean,
        Self::DocumentaryYouTube,
        Self::KurulusOsman,
        Self::Mehmed,
        Self::DirilisErtugrul,
        Self::Selahaddin,
        Self::Alparslan,
        Self::MuhtesemYuzyil,
        Self::Ottoman,
        Self::None,
    ];

    pub const GLOBAL: &'static [SeriesPreset] = &[
        Self::HollywoodCinema,
        Self::AnimeJapanese,
        Self::KDramaKorean,
        Self::DocumentaryYouTube,
        Self::None,
    ];

    pub const TURKISH_HISTORICAL: &'static [SeriesPreset] = &[
        Self::KurulusOsman,
        Self::Mehmed,
        Self::DirilisErtugrul,
        Self::Selahaddin,
        Self::Alparslan,
        Self::MuhtesemYuzyil,
        Self::Ottoman,
    ];

    pub fn is_turkish_historical(self) -> bool {
        matches!(
            self,
            Self::Ottoman
                | Self::KurulusOsman
                | Self::DirilisErtugrul
                | Self::Mehmed
                | Self::Selahaddin
                | Self::Alparslan
                | Self::MuhtesemYuzyil
        )
    }

    pub fn default_genre(self) -> crate::languages::GenreTone {
        use crate::languages::GenreTone;
        match self {
            Self::HollywoodCinema => GenreTone::HollywoodCinema,
            Self::AnimeJapanese | Self::KDramaKorean => GenreTone::AnimeKDrama,
            Self::DocumentaryYouTube => GenreTone::DocumentaryYouTube,
            Self::None => GenreTone::HollywoodCinema,
            _ => GenreTone::OttomanHistorical,
        }
    }

    pub fn default_source_lang(self) -> crate::languages::SourceLanguage {
        use crate::languages::SourceLanguage;
        match self {
            Self::HollywoodCinema => SourceLanguage::English,
            Self::AnimeJapanese => SourceLanguage::Japanese,
            Self::KDramaKorean => SourceLanguage::Korean,
            Self::DocumentaryYouTube | Self::None => SourceLanguage::Auto,
            _ => SourceLanguage::Turkish,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::HollywoodCinema => "Hollywood / Modern Cinema",
            Self::AnimeJapanese => "Anime / Japanese Series",
            Self::KDramaKorean => "K-Drama / Korean Series",
            Self::DocumentaryYouTube => "Documentary / YouTube",
            Self::Ottoman => "General Ottoman",
            Self::KurulusOsman => "Kuruluş: Osman",
            Self::DirilisErtugrul => "Diriliş: Ertuğrul",
            Self::Mehmed => "Mehmed: Fetihler Sultanı",
            Self::Selahaddin => "Selahaddin Eyyubi",
            Self::Alparslan => "Alparslan: Büyük Selçuklu",
            Self::MuhtesemYuzyil => "Muhteşem Yüzyıl",
            Self::None => "Custom / No Glossary",
        }
    }

    pub fn cli_slug(self) -> &'static str {
        match self {
            Self::HollywoodCinema => "hollywood-cinema",
            Self::AnimeJapanese => "anime-japanese",
            Self::KDramaKorean => "kdrama-korean",
            Self::DocumentaryYouTube => "documentary-youtube",
            Self::Ottoman => "ottoman",
            Self::KurulusOsman => "kurulus-osman",
            Self::DirilisErtugrul => "dirilis-ertugrul",
            Self::Mehmed => "mehmed",
            Self::Selahaddin => "selahaddin",
            Self::Alparslan => "alparslan",
            Self::MuhtesemYuzyil => "muhtesem-yuzyil",
            Self::None => "none",
        }
    }

    pub fn initial_prompt(self) -> Option<&'static str> {
        match self {
            Self::HollywoodCinema
            | Self::AnimeJapanese
            | Self::KDramaKorean
            | Self::DocumentaryYouTube => None,
            Self::Ottoman => Some(
                "Destur, Eyvallah, İnşallah, Maşallah, Allahuekber, Bismillah, Beyim, Hatun, Alplar, Sancak, Oba, Tekfur, Sultan, Şeyh, Gaziler, Fetih, Kılıç, Devlet-i Aliyye.",
            ),
            Self::KurulusOsman => Some(
                "Kuruluş Osman, Osman Bey, Bala Hatun, Malhun Hatun, Orhan Bey, Alaeddin Bey, Ertuğrul Gazi, Şeyh Edebali, Kayı Obası, Söğüt, İnegöl, Yenişehir, Bursa, Bizans, Tekfur, Konur Alp, Boran Alp, Cerkutay, Alplar, Sancak, Destur, Eyvallah, İnşallah.",
            ),
            Self::DirilisErtugrul => Some(
                "Diriliş Ertuğrul, Ertuğrul Gazi, Halime Hatun, Hayme Ana, Süleyman Şah, Turgut Alp, Bamsı Beyrek, Doğan Alp, Gündoğdu, Sungurtekin, İbn-i Arabi, Kayı Obası, Dodurga, Çavdar, Söğüt, Karacahisar, Noyan, Sadettin Köpek, Tekfur, Alplar, Destur, Eyvallah.",
            ),
            Self::Mehmed => Some(
                "Sultan Mehmed Han, Fatih Sultan Mehmed, Çandarlı Halil Paşa, Zağanos Paşa, Akşemseddin, Şehabettin Paşa, Kurtçu Doğan, Yeniçeri, Konstantiniyye, Bizans, İmparator Konstantinos, Edirne, Payitaht, Divan-ı Hümayun, Hünkarım, Ferman, Fetih, Destur, Eyvallah.",
            ),
            Self::Selahaddin => Some(
                "Selahaddin Eyyubi, Nureddin Zengi, Necmeddin Eyyub, Şirkuh, Kudüs, Mescid-i Aksa, Şam, Halep, Gazze, Askalan, Haçlılar, Tapınak Şövalyeleri, Kral Baldwin, Emir, Sultan, Destur, Eyvallah, İnşallah.",
            ),
            Self::Alparslan => Some(
                "Sultan Alparslan, Büyük Selçuklu, Çağrı Bey, Tuğrul Bey, Nizamülmülk, Akça Hatun, Süleyman, Vaspurakan, Ani, Malazgirt, Bizans, Kekavmenos, Diyojen, Tekfur, Alplar, Sancak, Destur, Eyvallah.",
            ),
            Self::MuhtesemYuzyil => Some(
                "Sultan Süleyman Han, Hürrem Sultan, Pargalı İbrahim Paşa, Valide Sultan, Mahidevran Sultan, Şehzade Mustafa, Şehzade Mehmed, Şehzade Selim, Şehzade Bayezid, Mihrimah Sultan, Malkoçoğlu Bali Bey, Hünkarım, Divan, Payitaht, Topkapı, Destur.",
            ),
            Self::None => None,
        }
    }

    /// Rich Series & Character Bible sent to the LLM for accurate Turkish ASR proofreading
    /// and consistent historical localization (character names, court titles, places, idioms).
    pub fn llm_context_bible(self, target_code: &str) -> String {
        let is_ur = target_code == "ur";
        match self {
            Self::Mehmed => {
                if is_ur {
                    "Series: Mehmed: Fetihler Sultanı (15th-century Ottoman Empire — Sultan Mehmed II the Conqueror, TRT 1 historical drama).\n\
                     Canonical Names & Places (Turkish => Exact Urdu):\n\
                     - Mehmed: Fetihler Sultanı => سلطان محمد فاتح (یا محمد: سلطانِ فتوحات)\n\
                     - Sultan Mehmed / Fatih / Hünkarım / Padişahım => سلطان محمد / حضور / عالی جاہ / سلطانِ معظم (NEVER ہنکارم)\n\
                     - Çandarlı Halil Paşa => چاندارلی خلیل پاشا (وزیرِ اعظم)\n\
                     - Zağanos Paşa => زاغانوس پاشا | Şehabettin Paşa => شہاب الدین پاشا | İshak Paşa => اسحاق پاشا\n\
                     - Akşemseddin => آق شمس الدین | Molla Gürani => ملا گورانی | Kurtçu Doğan => قورچو دوغان\n\
                     - Bali Bey => بالی بے | Evrenosoğlu => اورنوس اوغلو | Malkoçoğlu => مالکوچ اوغلو\n\
                     - Bahar Hatun => بہار خاتون | Gülşah Hatun => گلشاہ خاتون | Mara Hatun => مارا خاتون | Hala Sultan => ہالہ سلطان\n\
                     - İmparator Konstantinos => شہنشاہ قسطنطین | Notaras => نوتاراس | Giustiniani => جستینیانی | Demetrios => دیمتریوس\n\
                     - Vlad / Kazıklı Voyvoda => ولاد / قازقلی وویوودا | Radu => رادو | Papa => پوپ | Ferrante / Ferdinand => فرنانڈینو\n\
                     - Konstantiniyye => قسطنطنیہ | Edirne => ادرنہ | Payitaht => دارالحکومت / پایہ تخت | Roma => روم | Bizans => بازنطینی\n\
                     - Yeniçeri => ینی چری | Divan-ı Hümayun => دیوانِ ہمایوں | Devlet-i Aliyye => سلطنتِ عثمانیہ | Ferman => فرمان\n\
                     - Sarıyer Kola => ساریئر کولا (Sponsor) | TRT 1 => ٹی آر ٹی ۱"
                        .to_string()
                } else {
                    "Series: Mehmed: Fetihler Sultanı (15th-century Ottoman Empire — Sultan Mehmed II the Conqueror).\n\
                     Canonical Characters & Terms: Sultan Mehmed Han, Fatih Sultan Mehmed, Çandarlı Halil Paşa (Grand Vizier), Zağanos Paşa, Akşemseddin, Şehabettin Paşa, İshak Paşa, Kurtçu Doğan, Bali Bey, Evrenosoğlu, Bahar Hatun, Gülşah Hatun, Mara Hatun, Emperor Konstantinos, Notaras, Giustiniani, Vlad (Kazıklı Voyvoda), Radu, Konstantiniyye, Edirne, Payitaht, Yeniçeri (Janissaries), Divan-ı Hümayun, Devlet-i Aliyye, Sarıyer Kola (TRT 1 sponsor)."
                        .to_string()
                }
            }
            Self::KurulusOsman => {
                if is_ur {
                    "Series: Kuruluş: Osman (Founding of the Ottoman Empire — Osman Gazi, Kayı Tribe).\n\
                     Canonical Names & Places (Turkish => Exact Urdu):\n\
                     - Osman Bey / Osman Gazi => عثمان بے / عثمان غازی | Bala Hatun => بالا خاتون | Malhun Hatun => مالحون خاتون\n\
                     - Orhan Bey => اورحان بے | Alaeddin Bey => علاؤالدین بے | Fatma Hatun => فاطمہ خاتون | Holofira / Nilüfer => ہولوفیرا / نیلوفر\n\
                     - Gonca Hatun => غنچہ خاتون | Ertuğrul Gazi => ارطغرل غازی | Şeyh Edebali => شیخ ادبالی\n\
                     - Boran Bey / Alp => بوران بے | Cerkutay => جرکوتائے | Konur Alp => کونور الپ | Turgut Bey => ترگت بے | Baysungur => بایسنغر\n\
                     - Kayı Obası => قائی قبیلہ | Söğüt => سوغوت | Yenişehir => ینی شہر | Bursa => برصہ | İnegöl => اینہ گول | Bizans => بازنطینی | Tekfur => تکفور\n\
                     - Bey / Beyim => سردار / بے | Alplar => سپاہی / جانباز | Oba => قبیلہ | Sancak => پرچم / سنجق"
                        .to_string()
                } else {
                    "Series: Kuruluş: Osman (Founding of the Ottoman Empire — Osman Gazi & Kayı Tribe).\n\
                     Canonical Characters & Terms: Osman Bey, Bala Hatun, Malhun Hatun, Orhan Bey, Alaeddin Bey, Fatma Hatun, Holofira/Nilüfer, Gonca Hatun, Ertuğrul Gazi, Şeyh Edebali, Boran Alp, Cerkutay, Konur Alp, Turgut Bey, Kayı Obası, Söğüt, Yenişehir, Bursa, İnegöl, Tekfur, Alplar, Sancak."
                        .to_string()
                }
            }
            Self::DirilisErtugrul => {
                if is_ur {
                    "Series: Diriliş: Ertuğrul (13th-century Seljuk/Anatolia — Ertuğrul Gazi, Kayı Tribe).\n\
                     Canonical Names & Places (Turkish => Exact Urdu):\n\
                     - Ertuğrul Gazi / Bey => ارطغرل غازی / بے | Halime Sultan / Hatun => حلیمہ سلطان | Hayme Ana => حائمہ انا | Süleyman Şah => سلیمان شاہ\n\
                     - Turgut Alp => ترگت الپ | Bamsı Beyrek => بامسی بیرک | Doğan Alp => دوغان الپ | Abdurrahman => عبدالرحمٰن\n\
                     - Gündoğdu => گندوگدو | Sungurtekin => سنگورتکین | Dündar => دندار | İbn-i Arabi => ابنِ عربی\n\
                     - Noyan => نویان | Sadettin Köpek => سعدالدین کوپیک | Kayı Obası => قائی قبیلہ | Dodurga => دودورگا | Çavdar => چاودار | Söğüt => سوغوت | Karacahisar => قراجہ حصار"
                        .to_string()
                } else {
                    "Series: Diriliş: Ertuğrul (13th-century Anatolia — Ertuğrul Gazi & Kayı Tribe).\n\
                     Canonical Characters & Terms: Ertuğrul Gazi, Halime Hatun, Hayme Ana, Süleyman Şah, Turgut Alp, Bamsı Beyrek, Doğan Alp, Gündoğdu, Sungurtekin, Dündar, İbn-i Arabi, Noyan, Sadettin Köpek, Kayı Obası, Dodurga, Çavdar, Söğüt, Karacahisar, Tekfur."
                        .to_string()
                }
            }
            Self::Selahaddin => {
                if is_ur {
                    "Series: Kudüs Fatihi Selahaddin Eyyubi (12th-century Ayyubid/Zengid era — Conquest of Jerusalem).\n\
                     Canonical Names & Places (Turkish => Exact Urdu):\n\
                     - Selahaddin Eyyubi => صلاح الدین ایوبی | Nureddin Zengi => نورالدین زنگی | Necmeddin Eyyub => نجم الدین ایوب | Şirkuh => شیرکوہ\n\
                     - Turanşah => توران شاہ | Süreyya Hatun => ثریا خاتون | Kral Baldwin => شاہ بالڈون | Bernard => برنارڈ\n\
                     - Kudüs => بیت المقدس / قدس | Mescid-i Aksa => مسجدِ اقصیٰ | Şam => دمشق | Halep => حلب | Gazze => غزہ | Askalan => عسقلان | Haçlılar => صلیبی | Tapınak Şövalyeleri => نائٹس ٹیمپلر"
                        .to_string()
                } else {
                    "Series: Kudüs Fatihi Selahaddin Eyyubi (12th-century Zengid/Ayyubid era).\n\
                     Canonical Characters & Terms: Selahaddin Eyyubi, Nureddin Zengi, Necmeddin Eyyub, Şirkuh, Turanşah, Kudüs (Jerusalem), Mescid-i Aksa, Şam (Damascus), Halep (Aleppo), Gazze, Askalan, Haçlılar (Crusaders), Tapınak Şövalyeleri (Templars), King Baldwin."
                        .to_string()
                }
            }
            Self::Alparslan => {
                if is_ur {
                    "Series: Alparslan: Büyük Selçuklu (11th-century Great Seljuk Empire).\n\
                     Canonical Names & Places (Turkish => Exact Urdu):\n\
                     - Sultan Alparslan => سلطان الپ ارسلان | Çağrı Bey => چغری بے | Tuğrul Bey => طغرل بے | Nizamülmülk => نظام الملک\n\
                     - Akça Hatun => آقچا خاتون | Seferiye Hatun => سفریہ خاتون | Süleyman => سلیمان | Atsız => آتسز | Batur => باتور\n\
                     - Vaspurakan => واسپوراکان | Ani => آنی | Malazgirt => ملازگرد | Diyojen => دیوجینس | Kekavmenos => کیکاومینوس | Bizans => بازنطینی"
                        .to_string()
                } else {
                    "Series: Alparslan: Büyük Selçuklu (11th-century Great Seljuk Empire).\n\
                     Canonical Characters & Terms: Sultan Alparslan, Çağrı Bey, Tuğrul Bey, Nizamülmülk, Akça Hatun, Seferiye Hatun, Süleyman, Vaspurakan, Ani, Malazgirt, Byzantium, Kekavmenos, Diogenes."
                        .to_string()
                }
            }
            Self::MuhtesemYuzyil => {
                if is_ur {
                    "Series: Muhteşem Yüzyıl (16th-century Ottoman Empire — Sultan Suleiman the Magnificent).\n\
                     Canonical Names & Places (Turkish => Exact Urdu):\n\
                     - Sultan Süleyman => سلطان سلیمان | Hürrem Sultan => خرم سلطان | Pargalı İbrahim Paşa => ابراہیم پاشا\n\
                     - Valide Sultan => والدہ سلطان | Mahidevran Sultan => ماہِ دوراں سلطان | Mihrimah Sultan => مہرِ ماہ سلطان\n\
                     - Şehzade Mustafa / Mehmed / Selim / Bayezid => شہزادہ مصطفیٰ / محمد / سلیم / بایزید | Malkoçoğlu Bali Bey => مالکوچ اوغلو بالی بے | Topkapı => توپ قاپی"
                        .to_string()
                } else {
                    "Series: Muhteşem Yüzyıl (16th-century Ottoman Empire — Sultan Suleiman).\n\
                     Canonical Characters & Terms: Sultan Süleyman Han, Hürrem Sultan, Pargalı İbrahim Paşa, Valide Sultan, Mahidevran Sultan, Şehzade Mustafa, Şehzade Mehmed, Şehzade Selim, Şehzade Bayezid, Mihrimah Sultan, Malkoçoğlu Bali Bey, Topkapı, Payitaht."
                        .to_string()
                }
            }
            Self::Ottoman => {
                if is_ur {
                    "Genre: Turkish Historical Ottoman/Islamic Drama.\n\
                     Canonical Terms (Turkish => Exact Urdu):\n\
                     - Hünkarım / Padişahım => حضور / عالی جاہ / سلطانِ معظم | Bey / Beyim => سردار / بے | Hatun => خاتون | Alplar => جانباز / سپاہی\n\
                     - Devlet-i Aliyye => سلطنتِ عثمانیہ | Payitaht => دارالحکومت | Divan => دیوان | Ferman => فرمان | Töre => روایت / دستور\n\
                     - Gaza => غزوہ / جہاد | Fetih => فتح | Sancak => پرچم | Tekfur => تکفور | Destur => اجازت | Eyvallah => جی حضور / بے شک"
                        .to_string()
                } else {
                    "Genre: Turkish Historical Ottoman/Islamic Drama.\n\
                     Canonical Terms: Hünkarım (My Sultan), Beyim (My Bey), Hatun, Alplar (Alps), Oba (Tribe), Sancak (Banner), Tekfur, Devlet-i Aliyye (Sublime State), Payitaht (Capital), Divan, Ferman, Töre, Gaza, Fetih, Destur, Eyvallah."
                        .to_string()
                }
            }
            Self::HollywoodCinema => {
                "Genre: Modern Hollywood / International Cinema. Preserve character names, locations, and cinematic pacing cleanly.".to_string()
            }
            Self::AnimeJapanese => {
                "Genre: Japanese Anime / Series. Preserve character names, technique/location names, and natural emotional tone.".to_string()
            }
            Self::KDramaKorean => {
                "Genre: Korean Drama / Cinema. Preserve character names, relationships, and natural polite/casual speech levels.".to_string()
            }
            Self::DocumentaryYouTube => {
                "Genre: Documentary / YouTube / Podcast. Prioritize factual clarity, technical terms, and crisp readable subtitles.".to_string()
            }
            Self::None => String::new(),
        }
    }
}

/// Extracts clean source-language terms from glossary text lines (`Term => Target`,
/// `Term -> Target`, or plain `Term`), skipping blanks and `#` comments.
pub fn extract_glossary_source_terms(raw: &str) -> Vec<String> {
    raw.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .flat_map(|line| {
            let lhs = line
                .split_once("=>")
                .or_else(|| line.split_once("->"))
                .map(|(left, _)| left)
                .unwrap_or(line);
            lhs.trim_start_matches('-').split([',', '|'])
        })
        .map(|term| term.trim().trim_end_matches('.').trim())
        .filter(|term| !term.is_empty())
        .map(str::to_string)
        .collect()
}

/// Builds a Whisper `initial_prompt` from the active preset or custom bible prompt,
/// optional glossary file, extra terms, and Living Series Memory additions.
/// Terms are deduplicated case-insensitively and truncated safely on a UTF-8 boundary.
pub fn build_initial_prompt_with_options(
    preset: SeriesPreset,
    custom_prompt: Option<&str>,
    glossary_file: Option<&Path>,
    extra_prompt: Option<&str>,
    memory_additions: Option<&str>,
) -> Result<Option<String>> {
    let mut terms: Vec<String> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut push_terms = |items: Vec<String>| {
        for item in items {
            let trimmed = item.trim();
            if trimmed.is_empty() {
                continue;
            }
            let key = trimmed.to_lowercase();
            if seen.insert(key) {
                terms.push(trimmed.to_string());
            }
        }
    };

    if let Some(custom) = custom_prompt.filter(|p| !p.trim().is_empty()) {
        push_terms(extract_glossary_source_terms(custom));
    } else if let Some(preset_prompt) = preset.initial_prompt() {
        push_terms(extract_glossary_source_terms(preset_prompt));
    }

    if let Some(path) = glossary_file {
        let raw = std::fs::read_to_string(path)
            .with_context(|| format!("Failed to read glossary file: {}", path.display()))?;
        push_terms(extract_glossary_source_terms(&raw));
    }

    if let Some(extra) = extra_prompt {
        push_terms(extract_glossary_source_terms(extra));
    }

    if let Some(mem) = memory_additions {
        push_terms(extract_glossary_source_terms(mem));
    }

    if terms.is_empty() {
        return Ok(None);
    }

    let mut combined = format!("{}.", terms.join(", "));
    const MAX_BYTES: usize = 800;
    if combined.len() > MAX_BYTES {
        let cut = combined.floor_char_boundary(MAX_BYTES);
        let prefix = &combined[..cut];
        let trimmed = prefix
            .rsplit_once(", ")
            .map(|(head, _)| head)
            .unwrap_or(prefix)
            .trim_end_matches(|c: char| c.is_whitespace() || c == ',' || c == '.');
        combined = if trimmed.is_empty() {
            prefix.trim().to_string()
        } else {
            format!("{trimmed}.")
        };
    }
    Ok(Some(combined))
}

pub fn build_initial_prompt(
    preset: SeriesPreset,
    glossary_file: Option<&Path>,
    extra_prompt: Option<&str>,
) -> Result<Option<String>> {
    build_initial_prompt_with_options(preset, None, glossary_file, extra_prompt, None)
}

pub fn normalize_turkish_text(input: &str) -> String {
    let text = input
        .replace("  ", " ")
        .replace(" ,", ",")
        .replace(" .", ".")
        .replace(" ?", "?")
        .replace(" !", "!");

    let replacements = [
        ("Kayi Obası", "Kayı Obası"),
        ("Kayi obası", "Kayı obası"),
        ("Kayı obasi", "Kayı Obası"),
        ("kayı obasi", "Kayı Obası"),
        ("Ertugrul", "Ertuğrul"),
        ("Tekfür", "Tekfur"),
        ("tekfür", "tekfur"),
        ("Inşallah", "İnşallah"),
        ("EyvAllah", "Eyvallah"),
        ("Yükârım", "Hünkarım"),
        ("yükârım", "hünkarım"),
        ("Hükârım", "Hünkarım"),
        ("hükârım", "hünkarım"),
        ("Hükarım", "Hünkarım"),
        ("hükarım", "hünkarım"),
        ("Hünkarim", "Hünkarım"),
        ("hünkarim", "hünkarım"),
        ("hücarım", "hünkarım"),
        ("Hücarım", "Hünkarım"),
        ("Fethiler", "Fetihler"),
        ("fethiler", "fetihler"),
        ("Fatihler Sultanı", "Fetihler Sultanı"),
        ("Fetihler Sultanımı", "Fetihler Sultanı'nı"),
        ("Eyvalah", "Eyvallah"),
        ("eyvalah", "eyvallah"),
        ("törebilirim", "töre bilirim"),
        ("Sarı Yerkola", "Sarıyer Kola"),
        ("Sarı Yelkola", "Sarıyer Kola"),
        ("Sariyer Kola", "Sarıyer Kola"),
        ("binanayr", "rinanay"),
        ("Binanayr", "Rinanay"),
        ("rinanayr", "rinanay"),
        ("Çandarlo", "Çandarlı"),
        ("Çandarli", "Çandarlı"),
        ("Zağnos", "Zağanos"),
        ("Zaganos", "Zağanos"),
        ("Akşemsettin", "Akşemseddin"),
        ("Akşemsedin", "Akşemseddin"),
        ("Şehabedin", "Şehabettin"),
        ("Şehabeddin", "Şehabettin"),
        ("Kurtcu Doğan", "Kurtçu Doğan"),
        ("Konstantiniye", "Konstantiniyye"),
        ("yeni çeri", "Yeniçeri"),
        ("Yeni çeri", "Yeniçeri"),
        ("Divanı Hümayun", "Divan-ı Hümayun"),
        ("Devleti Aliyye", "Devlet-i Aliyye"),
        ("Devleti Aliye", "Devlet-i Aliyye"),
        ("Selahattin Eyyubi", "Selahaddin Eyyubi"),
        ("Alpaslan", "Alparslan"),
        ("Nizamül Mülk", "Nizamülmülk"),
    ];

    let mut out = text;
    for (from, to) in replacements {
        if out.contains(from) {
            out = out.replace(from, to);
        }
    }
    out.trim().to_string()
}

/// Checks whether any cue in an episode likely contains Quranic Ayahs, Prophetic Hadith,
/// Azan, or Arabic religious invocations that warrant dedicated translation instructions.
pub fn episode_has_religious_markers(texts: &[&str]) -> bool {
    const HINTS: &[&str] = &[
        "bismillah",
        "fetahna",
        "nasrun",
        "hasbunallah",
        "hasbünallah",
        "inna lillah",
        "rameyte",
        "sabirin",
        "eşhedü",
        "hayye ales",
        "letüftehannel",
        "kostantiniyye elbette",
        "la havle",
        "ayet",
        "hadis",
        "sure",
        "kuran",
        "kur'an",
        "resulullah",
        "peygamber",
        "subhaneke",
        "elhamdülillah",
        "allahuekber",
        "allahu ekber",
        "inşallah",
    ];
    for &t in texts {
        if is_quran_or_religious_recitation(t) {
            return true;
        }
        // Any Arabic Unicode block character in Turkish cues is a strong recitation indicator
        if t.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c)) {
            return true;
        }
        let low = t.to_lowercase();
        if HINTS.iter().any(|h| low.contains(h)) {
            return true;
        }
    }
    false
}

/// Zero-token Rust entity scanner: discovers recurring proper names (characters, forts, tribes,
/// and tagged speakers) across an entire episode so even newly introduced characters keep 100%
/// consistent spelling & localization across every batch.
pub fn extract_episode_entities(texts: &[&str], actors: &[Option<&str>]) -> Vec<String> {
    use std::collections::HashMap;
    const STOP: &[&str] = &[
        "Ve", "Ama", "Fakat", "Ancak", "Eğer", "Çünkü", "Ben", "Sen", "Biz", "Siz", "Onlar", "Bu",
        "Şu", "Bir", "Her", "Hiç", "Ne", "Kim", "Neden", "Nasıl", "Nerede", "Evet", "Hayır", "Yok",
        "Var", "Artık", "Şimdi", "Sonra", "Önce", "Burada", "Orada", "Tüm", "Bütün", "Lakin",
        "Hadi", "İşte", "Beni", "Seni", "Bana", "Sana", "Bizi", "Sizi", "Allah", "Ey", "Ah", "Oh",
        "Bak", "Gel", "Git", "Dur", "Sus", "İyi", "Kötü",
    ];
    let mut counts: HashMap<String, usize> = HashMap::new();

    for a in actors.iter().flatten() {
        let trimmed = a.trim();
        if !trimmed.is_empty() {
            *counts.entry(trimmed.to_string()).or_default() += 10;
        }
    }

    for &line in texts {
        let words: Vec<&str> = line
            .split_whitespace()
            .map(|w| {
                w.trim_matches(|c: char| !c.is_alphabetic() && c != '\'' && c != '’' && c != '-')
            })
            .filter(|w| !w.is_empty())
            .collect();

        for (wi, &w) in words.iter().enumerate() {
            let base = w.split(['\'', '’']).next().unwrap_or(w);
            let mut chars = base.chars();
            let Some(first) = chars.next() else { continue };
            if !first.is_uppercase() || base.chars().count() < 3 {
                continue;
            }
            if STOP.contains(&base) {
                continue;
            }
            // Prefer mid-sentence capitalized proper nouns OR title bigrams (`Osman Bey`, `Halil Paşa`)
            let next_title = words.get(wi + 1).copied().unwrap_or("");
            let is_title_bigram = matches!(
                next_title.split(['\'', '’']).next().unwrap_or(""),
                "Bey"
                    | "Paşa"
                    | "Hatun"
                    | "Sultan"
                    | "Han"
                    | "Alp"
                    | "Gazi"
                    | "Şah"
                    | "Ağa"
                    | "Efendi"
                    | "Hoca"
                    | "Şeyh"
                    | "Kral"
                    | "İmparator"
                    | "Obası"
                    | "Kalesi"
            );
            if is_title_bigram {
                let nt = next_title.split(['\'', '’']).next().unwrap_or(next_title);
                *counts.entry(format!("{base} {nt}")).or_default() += 3;
            } else if wi > 0 {
                *counts.entry(base.to_string()).or_default() += 1;
            }
        }
    }

    let mut ranked: Vec<(String, usize)> = counts.into_iter().filter(|(_, c)| *c >= 2).collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    ranked.into_iter().take(18).map(|(k, _)| k).collect()
}

/// Token-smart Series Bible pruner: always keeps the Series header + core court honorifics,
/// and filters individual character/place entries down to those actually mentioned (or
/// phonetically overlapping) in the active episode — cutting ~30-45% prompt bloat on focused scenes!
pub fn compact_series_bible_for_episode(
    series: SeriesPreset,
    target_code: &str,
    episode_texts: &[&str],
) -> String {
    let full = series.llm_context_bible(target_code);
    if full.is_empty() || episode_texts.is_empty() {
        return full;
    }
    let joined_low = episode_texts.join(" ").to_lowercase();
    let mut kept_lines: Vec<String> = Vec::new();
    for (li, line) in full.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        // Always keep Series header, intro line, and primary Sultan/Court honorifics line
        if li <= 2 || !trimmed.starts_with('-') {
            kept_lines.push(trimmed.to_string());
            continue;
        }
        // Split `- A => X | B => Y` entries and keep only entries whose Turkish stem appears in episode
        let body = trimmed.trim_start_matches('-').trim();
        let kept_entries: Vec<&str> = body
            .split('|')
            .map(str::trim)
            .filter(|entry| {
                let lhs = entry.split("=>").next().unwrap_or(entry);
                lhs.split(['/', ',', '(', ')'])
                    .flat_map(|p| p.split_whitespace())
                    .map(|w| w.trim().to_lowercase())
                    .filter(|w| w.chars().count() >= 4)
                    .any(|stem| {
                        let prefix: String = stem.chars().take(5).collect();
                        joined_low.contains(&prefix)
                    })
            })
            .collect();
        if !kept_entries.is_empty() {
            kept_lines.push(format!("- {}", kept_entries.join(" | ")));
        }
    }
    kept_lines.join("\n")
}

/// Instructions for handling religious quotations without inventing source text or citations.
pub fn quran_and_hadith_protocol(target_code: &str) -> &'static str {
    if target_code == "ur" {
        "RELIGIOUS QUOTATIONS: Preserve the transcribed wording of a possible Qur’anic verse, Hadith, Azan, or Du’a. Do not reconstruct an Arabic original from phonetics or a translation. Translate the words present faithfully into Urdu. Do not invent references, quote an edition from memory, or label your output as verified. Preserve any existing editorial citation verbatim. Never mark recitation as music."
    } else {
        "RELIGIOUS QUOTATIONS: Preserve the transcribed wording of a possible Qur’anic verse, Hadith, Azan, or Du’a. Do not reconstruct an Arabic original from phonetics or a translation. Translate the words present faithfully. Do not invent references, quote an edition from memory, or label your output as verified. Preserve any existing editorial citation verbatim. Never mark recitation as music."
    }
}

/// Detects Quranic recitations, Azan, Shahada, and well-known Hadith phrases (in Turkish ASR
/// phonetics, Arabic, or Urdu) so they are NEVER falsely tagged with a `♪` music icon.
pub fn is_quran_or_religious_recitation(text: &str) -> bool {
    let low = text.to_lowercase();
    const MARKERS: &[&str] = &[
        "bismillahirrahmanirrahim",
        "bismillâhirrahmânirrahîm",
        "inna fetahna",
        "innâ fetahnâ",
        "fethan mübina",
        "fethan mübînâ",
        "nasrun minallah",
        "nasrun minallâh",
        "fethun karib",
        "fethun karîb",
        "hasbunallah",
        "hasbünallah",
        "ni'mel vekil",
        "nimel vekil",
        "inna lillahi",
        "innâ lillâhi",
        "ileyhi raciun",
        "ileyhi râciûn",
        "ve ma rameyte",
        "ve mâ rameyte",
        "fe inne meal usri",
        "innallahe meas sabirin",
        "eşhedü en la ilahe",
        "eşhedü en lâ ilâhe",
        "hayye ales salah",
        "hayye alel felah",
        "es-salatu hayrun",
        "letüftehannel",
        "kostantiniyye elbette fetholunacaktır",
        "la havle vela kuvvete",
        "lâ havle velâ kuvvete",
        "subhaneke",
        "elhamdülillahi rabbil alemin",
        "errahmanirrahim",
        "maliki yevmiddin",
        "iyyake na'büdü",
        "بسم اللہ الرحمن الرحیم",
        "إنا فتحنا",
        "نصر من الله",
        "حسبنا الله",
        "إنا لله وإنا إليه راجعون",
        "بے شک ہم نے آپ کو کھلی فتح",
        "قسطنطنیہ ضرور فتح ہوگا",
    ];
    MARKERS.iter().any(|m| low.contains(m))
        || matches!(
            crate::subtitle::quran::inspect_ayah(text, ""),
            Some(
                crate::subtitle::quran::AyahMatch::ArabicText(_)
                    | crate::subtitle::quran::AyahMatch::Possible(_)
            )
        )
}

// ─── Custom Series Bibles (Create / Edit / Import / Export) & Name Extractor ──

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomSeriesBible {
    pub id: String,
    pub name: String,
    pub whisper_prompt: String,
    pub bible_text: String,
    pub custom_terms: String,
}

impl Default for CustomSeriesBible {
    fn default() -> Self {
        Self {
            id: "custom-1".to_string(),
            name: "My Custom Series".to_string(),
            whisper_prompt: String::new(),
            bible_text:
                "Series: Custom Historical Drama\nCanonical Names (Turkish => Exact Urdu):\n- "
                    .to_string(),
            custom_terms: String::new(),
        }
    }
}

pub fn custom_bibles_path() -> std::path::PathBuf {
    crate::platform::config_dir().join("custom_bibles.json")
}

pub fn load_custom_bibles() -> Vec<CustomSeriesBible> {
    let Ok(raw) = std::fs::read_to_string(custom_bibles_path()) else {
        return Vec::new();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_custom_bibles(bibles: &[CustomSeriesBible]) -> Result<()> {
    let path = custom_bibles_path();
    let json = serde_json::to_string_pretty(bibles)?;
    crate::platform::atomic_write(&path, json)
        .with_context(|| format!("Failed writing {}", path.display()))
}

pub fn export_bible_json(bible: &CustomSeriesBible, path: &Path) -> Result<()> {
    let json = serde_json::to_string_pretty(bible)?;
    std::fs::write(path, json).with_context(|| format!("Failed exporting {}", path.display()))
}

pub fn import_bible_json(path: &Path) -> Result<CustomSeriesBible> {
    let raw = std::fs::read_to_string(path)
        .with_context(|| format!("Failed reading {}", path.display()))?;
    serde_json::from_str(&raw).context("Invalid Series Bible JSON format")
}

/// Scans episode cues for proper names, titles, and honorific phrases (`... Paşa`, `... Bey`,
/// `... Hatun`, `... Sultan`, `... Ağa`, `... Efendi`, `... Han`) not already present in the
/// active Series Bible or custom terms. Returns `(term, frequency)` sorted by frequency desc.
pub fn extract_candidate_names(
    texts: &[&str],
    existing_bible: &str,
    existing_custom: &str,
) -> Vec<(String, usize)> {
    const HONORIFICS: &[&str] = &[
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
        "Şeyh",
        "Molla",
        "Alp",
        "Voyvoda",
        "Tekfur",
    ];
    const STOP: &[&str] = &[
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
    ];

    let existing_low = format!("{existing_bible}\n{existing_custom}").to_lowercase();
    let mut counts: std::collections::HashMap<String, usize> = std::collections::HashMap::new();

    for line in texts {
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
            // Check 2-word honorific phrase first (e.g. "Zağanos Paşa", "Bali Bey", "Mara Hatun")
            if i + 1 < words.len() {
                let next_clean = words[i + 1]
                    .trim_matches(|c: char| !c.is_alphabetic() && c != '\'' && c != '’');
                let next_base = next_clean.split(['\'', '’']).next().unwrap_or(next_clean);
                if HONORIFICS.iter().any(|h| h.eq_ignore_ascii_case(next_base)) {
                    let phrase = format!("{base} {next_base}");
                    if !existing_low.contains(&phrase.to_lowercase()) {
                        *counts.entry(phrase).or_insert(0) += 2;
                    }
                    i += 2;
                    continue;
                }
            }
            // Non-sentence-initial capitalized proper noun
            let prev_ends_sent = i == 0
                || words[i - 1].ends_with('.')
                || words[i - 1].ends_with('?')
                || words[i - 1].ends_with('!')
                || words[i - 1].ends_with('…');
            if !prev_ends_sent
                && !STOP.iter().any(|s| s.eq_ignore_ascii_case(base))
                && !existing_low.contains(&base.to_lowercase())
            {
                *counts.entry(base.to_string()).or_insert(0) += 1;
            }
            i += 1;
        }
    }

    let mut out: Vec<(String, usize)> = counts.into_iter().collect();
    out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    out.truncate(24);
    out
}

#[cfg(test)]
mod prompt_tests {
    use super::*;

    #[test]
    fn extracts_source_terms_without_targets_or_comments() {
        let raw = "# Characters\nOsman Bey => عثمان بے\n- Bala Hatun -> بالا خاتون\nSöğüt, İnegöl\n";
        assert_eq!(
            extract_glossary_source_terms(raw),
            vec!["Osman Bey", "Bala Hatun", "Söğüt", "İnegöl"]
        );
    }

    #[test]
    fn builds_deduplicated_prompt_with_custom_override_and_memory() {
        let prompt = build_initial_prompt_with_options(
            SeriesPreset::KurulusOsman,
            Some("Sultan Mehmed, Çandarlı Halil Paşa"),
            None,
            Some("Çandarlı Halil Paşa => چاندارلی خلیل پاشا\nZağanos Paşa"),
            Some("Akşemseddin, Sultan Mehmed"),
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            prompt,
            "Sultan Mehmed, Çandarlı Halil Paşa, Zağanos Paşa, Akşemseddin."
        );
    }

    #[test]
    fn truncates_multibyte_prompts_on_utf8_boundaries() {
        let long_terms = std::iter::repeat_n("Şehzade Öğretmen Çağrı", 60)
            .enumerate()
            .map(|(i, s)| format!("{s} {i}"))
            .collect::<Vec<_>>()
            .join(", ");
        let prompt = build_initial_prompt_with_options(
            SeriesPreset::None,
            None,
            None,
            Some(&long_terms),
            None,
        )
        .unwrap()
        .unwrap();
        assert!(prompt.len() <= 800);
        assert!(prompt.ends_with('.'));
    }
}
