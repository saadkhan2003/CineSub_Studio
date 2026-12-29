use super::cache::{TranslationMemory, flatten_cue_line, normalize_urdu_subtitle};
use crate::acp::{AgentProtocolKind, resolve_binary};
use crate::glossary::{
    SeriesPreset, compact_series_bible_for_episode, episode_has_religious_markers,
    extract_episode_entities, normalize_turkish_text,
};
use crate::subtitle::TranscriptSegment;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TargetLanguage {
    English,
    Urdu,
    Arabic,
    Indonesian,
    Spanish,
}

impl TargetLanguage {
    pub const ALL: &'static [TargetLanguage] = &[
        Self::English,
        Self::Urdu,
        Self::Arabic,
        Self::Indonesian,
        Self::Spanish,
    ];

    pub fn display_name(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::Urdu => "Urdu (اردو)",
            Self::Arabic => "Arabic (العربية)",
            Self::Indonesian => "Indonesian",
            Self::Spanish => "Spanish",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::Urdu => "Urdu",
            Self::Arabic => "Arabic",
            Self::Indonesian => "Indonesian",
            Self::Spanish => "Spanish",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Urdu => "ur",
            Self::Arabic => "ar",
            Self::Indonesian => "id",
            Self::Spanish => "es",
        }
    }

    pub(super) fn style_guidance(self) -> &'static str {
        match self {
            Self::English => {
                "Natural, dignified historical English (e.g. 'My Sultan', 'My Bey', 'Alps', 'Tekfur', 'Destur', 'Eyvallah' where fitting). Avoid modern slang."
            }
            Self::Urdu => {
                "Authentic, eloquent Pakistani broadcast Urdu (اردو) matching top Ottoman drama subtitling studios (VidTower / MakkiTV).\n\
                 - Write NATURAL, IDIOMATIC Urdu sentences — NEVER translate Turkish word-for-word literally (e.g. 'Ömrüm yolunuza feda olsun hünkarım' => 'حضور، میری جان آپ کی راہ میں قربان ہو۔'; 'Ben töre bilirim' => 'میں رسم و رواج کا پابند ہوں۔'; 'Senin padişahının dindaşına ettiğini ben kâfire dahi etmem' => 'تمہارے سلطان نے اپنے ہم مذہب کے ساتھ جو سلوک کیا، میں کسی کافر کے ساتھ بھی نہ کروں۔').\n\
                 - Use proper classical Urdu court & Islamic vocabulary: Hünkarım/Padişahım => حضور / عالی جاہ / سلطانِ معظم (NEVER ہنکارم), Bey/Beyim => سردار / بے, Alp/Alpler => جانباز / سپاہی, Devlet-i Aliyye => سلطنتِ عثمانیہ, Kostantiniyye => قسطنطنیہ, Roma => روم, Bizans => بازنطینی, Tekfur => تکفور, Yeniçeri => ینی چری, Vezir-i Azam => وزیرِ اعظم, Şehzade => شہزادہ, Hatun => خاتون, Töre => روایت / رسم و رواج, Gaza => غزوہ / جہاد, Fetih => فتح, Eyvallah => جی حضور / بے شک, Destur => اجازت, İnşallah => ان شاء اللہ, Maşallah => ما شاء اللہ.\n\
                 - CRITICAL ORTHOGRAPHY: Use 100% pure Pakistani Urdu script ONLY (NO Hindi/Devanagari words, NO Roman Urdu, NO English words). Always use standard Urdu Unicode letters: ک (U+06A9, not ك), ی (U+06CC, not ي), ہ (U+06C1), ے (U+06D2), ں (U+06BA), ھ (U+06BE), full stop '۔' (U+06D4), question mark '؟', comma '،'. Keep every subtitle concise (ideal 6–10 words per cue) so it reads cleanly in Jameel Noori Nastaleeq without overflowing the screen.\n\
                 - SPEAKER GENDER & HONORIFICS: Turkish is gender-neutral; OBEY speaker tags strictly! `[Name (M)]` = MALE speaker (use masculine Urdu verbs: آیا، گیا، کرتا ہوں، رہا ہوں); `[Name (F)]` = FEMALE speaker (use feminine Urdu verbs: آئی، گئی، کرتی ہوں، رہی ہوں). Royal speakers (`Sultan`, `Şehzade`, `Hatun`, `Valide`) use dignified court Urdu. NEVER include `[Name (M)]` tags in the output subtitle."
            }
            Self::Arabic => {
                "Eloquent Modern Standard Arabic (العربية الفصحى) fitting historical Islamic/Ottoman epics (e.g. مولاي السلطان، سيدي، الألب، القبيلة، بإذن الله). Obey speaker gender tags `[Name (M)]` (masculine) and `[Name (F)]` (feminine) strictly; never echo tags in output. Natural subtitle cadence."
            }
            Self::Indonesian => {
                "Natural, dignified historical Indonesian (Bahasa Indonesia) suitable for Ottoman historical dramas. Keep concise for subtitles."
            }
            Self::Spanish => {
                "Natural, dignified historical Spanish suitable for Ottoman historical dramas. Keep concise for subtitles."
            }
        }
    }

}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProviderPreset {
    OpenCodeAcp,
    AntigravityAcp,
    CodexCli,
    OllamaLocal,
    Gemini,
    OpenAI,
    Groq,
    OpenRouter,
    Custom,
}

impl ProviderPreset {
    pub const ALL: &'static [ProviderPreset] = &[
        Self::OpenCodeAcp,
        Self::AntigravityAcp,
        Self::CodexCli,
        Self::OllamaLocal,
        Self::Gemini,
        Self::OpenAI,
        Self::Groq,
        Self::OpenRouter,
        Self::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::OpenCodeAcp => "OpenCode (ACP)",
            Self::AntigravityAcp => "Antigravity (ACP)",
            Self::CodexCli => "Codex (App-Server)",
            Self::OllamaLocal => "Ollama (Local)",
            Self::Gemini => "Gemini API",
            Self::OpenAI => "OpenAI API",
            Self::Groq => "Groq API",
            Self::OpenRouter => "OpenRouter",
            Self::Custom => "Custom",
        }
    }

    pub fn default_endpoint(self) -> &'static str {
        match self {
            Self::OpenCodeAcp => "opencode-acp",
            Self::AntigravityAcp => "antigravity-acp",
            Self::CodexCli => "codex-app-server",
            Self::OllamaLocal => "http://localhost:11434/v1/chat/completions",
            Self::Gemini => "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions",
            Self::OpenAI => "https://api.openai.com/v1/chat/completions",
            Self::Groq => "https://api.groq.com/openai/v1/chat/completions",
            Self::OpenRouter => "https://openrouter.ai/api/v1/chat/completions",
            Self::Custom => "http://localhost:8080/v1/chat/completions",
        }
    }

    pub fn default_model(self) -> &'static str {
        match self {
            Self::OpenCodeAcp => "default",
            Self::AntigravityAcp => "default",
            Self::CodexCli => "default",
            Self::OllamaLocal => "qwen2.5:7b",
            Self::Gemini => "gemini-2.5-flash",
            Self::OpenAI => "gpt-4.1-mini",
            Self::Groq => "llama-3.3-70b-versatile",
            Self::OpenRouter => "google/gemini-2.5-flash",
            Self::Custom => "local-model",
        }
    }

    pub fn requires_api_key(self) -> bool {
        !matches!(
            self,
            Self::OpenCodeAcp
                | Self::AntigravityAcp
                | Self::CodexCli
                | Self::OllamaLocal
                | Self::Custom
        )
    }

    pub fn protocol_kind(self) -> Option<AgentProtocolKind> {
        match self {
            Self::OpenCodeAcp => Some(AgentProtocolKind::OpenCodeAcp),
            Self::AntigravityAcp => Some(AgentProtocolKind::AntigravityAcp),
            Self::CodexCli => Some(AgentProtocolKind::CodexAppServer),
            _ => None,
        }
    }

}

/// Detects whether an endpoint targets an official local JSON-RPC agent protocol
/// (`opencode acp`, `agy acp --stdio`, or `codex app-server --stdio`).
pub fn detect_agent_protocol(endpoint: &str) -> Option<AgentProtocolKind> {
    let e = endpoint.trim().to_ascii_lowercase();
    if e == "opencode-acp" || e == "opencode" || e.ends_with("/opencode") {
        Some(AgentProtocolKind::OpenCodeAcp)
    } else if e == "antigravity-acp"
        || e == "agy-acp"
        || e == "agy"
        || e.ends_with("/agy")
    {
        Some(AgentProtocolKind::AntigravityAcp)
    } else if e == "codex-app-server"
        || e == "codex-acp"
        || e == "codex-cli"
        || e == "codex"
        || e.ends_with("/codex")
        || e.ends_with("\\codex.exe")
    {
        Some(AgentProtocolKind::CodexAppServer)
    } else {
        None
    }
}

/// Checks whether a translation endpoint targets any local official agent protocol (ACP / Codex App-Server).
pub fn is_codex_cli_endpoint(endpoint: &str) -> bool {
    detect_agent_protocol(endpoint).is_some()
}

/// Locates the local `codex` executable.
pub fn resolve_codex_binary(hint: &str) -> Option<PathBuf> {
    resolve_binary(hint, "codex")
}

/// Locates the local `opencode` executable.
pub fn resolve_opencode_binary(hint: &str) -> Option<PathBuf> {
    resolve_binary(hint, "opencode")
}

/// Locates the local `agy` (Antigravity) executable.
pub fn resolve_antigravity_binary(hint: &str) -> Option<PathBuf> {
    resolve_binary(hint, "agy")
}

fn derive_models_url(endpoint: &str) -> String {
    let trimmed = endpoint.trim().trim_end_matches('/');
    if let Some(base) = trimmed.strip_suffix("/chat/completions") {
        format!("{base}/models")
    } else if let Some(base) = trimmed.strip_suffix("/completions") {
        format!("{base}/models")
    } else if trimmed.ends_with("/models") {
        trimmed.to_string()
    } else {
        format!("{trimmed}/models")
    }
}

fn derive_ollama_tags_url(endpoint: &str) -> String {
    let trimmed = endpoint.trim().trim_end_matches('/');
    if let Some(idx) = trimmed.find("/v1/") {
        format!("{}/api/tags", &trimmed[..idx])
    } else if let Some(base) = trimmed.strip_suffix("/v1") {
        format!("{base}/api/tags")
    } else if trimmed.ends_with("/api/tags") {
        trimmed.to_string()
    } else {
        format!("{trimmed}/api/tags")
    }
}

fn dedupe_models(models: Vec<crate::acp::DiscoveredModel>) -> Vec<crate::acp::DiscoveredModel> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::with_capacity(models.len());
    for m in models {
        let key = m.id.trim().to_ascii_lowercase();
        if key.is_empty() || !seen.insert(key) {
            continue;
        }
        out.push(m);
    }
    out
}

/// Discovers all live available LLM models for ANY provider:
/// - Official ACP / Codex App-Server clients (`opencode acp`, `agy acp --stdio`, `codex app-server --stdio`)
/// - Local Ollama (`/api/tags` + `/v1/models` fallback)
/// - OpenRouter public catalog (`/api/v1/models`, works even without an API key)
/// - OpenAI, Gemini, Groq, and any OpenAI-compatible Custom endpoint (`/models`)
pub fn discover_provider_models(
    provider: ProviderPreset,
    endpoint: &str,
    api_key: &str,
) -> Result<Vec<crate::acp::DiscoveredModel>> {
    if let Some(kind) = detect_agent_protocol(endpoint).or_else(|| provider.protocol_kind()) {
        let list = crate::acp::discover_models(kind, endpoint)?;
        return Ok(dedupe_models(list));
    }

    let ep = if endpoint.trim().is_empty() {
        provider.default_endpoint()
    } else {
        endpoint.trim()
    };

    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .new_agent();

    if provider == ProviderPreset::OllamaLocal {
        let tags_url = derive_ollama_tags_url(ep);
        if let Ok(mut resp) = agent.get(&tags_url).call() {
            if let Ok(val) = resp.body_mut().read_json::<serde_json::Value>() {
                if let Some(arr) = val.get("models").and_then(|v| v.as_array()) {
                    let mut out = Vec::new();
                    for item in arr {
                        let id = item
                            .get("name")
                            .or_else(|| item.get("model"))
                            .and_then(|s| s.as_str())
                            .unwrap_or("")
                            .trim()
                            .to_string();
                        if id.is_empty() {
                            continue;
                        }
                        let param_sz = item
                            .pointer("/details/parameter_size")
                            .and_then(|s| s.as_str())
                            .unwrap_or("");
                        let name = if param_sz.is_empty() {
                            id.clone()
                        } else {
                            format!("{id} ({param_sz})")
                        };
                        out.push(crate::acp::DiscoveredModel { id, name });
                    }
                    let deduped = dedupe_models(out);
                    if !deduped.is_empty() {
                        return Ok(deduped);
                    }
                }
            }
        }
    }

    let key = api_key.trim();
    if provider.requires_api_key() && provider != ProviderPreset::OpenRouter && key.is_empty() {
        bail!(
            "Enter your {} API key above, then click Refresh Models to load all live models.",
            provider.label()
        );
    }

    let models_url = derive_models_url(ep);
    let mut req = agent.get(&models_url).header("Accept", "application/json");
    if !key.is_empty() {
        req = req.header("Authorization", &format!("Bearer {key}"));
    }

    let mut resp = req.call().map_err(|e| {
        anyhow::anyhow!(
            "Could not load models from {}: {e}",
            models_url
        )
    })?;
    let val: serde_json::Value = resp
        .body_mut()
        .read_json()
        .context("Failed to parse provider /models JSON")?;

    let mut out = Vec::new();
    // Standard OpenAI / OpenRouter / Groq / Gemini OpenAI-compat `{ "data": [ { "id", "name" } ] }`
    if let Some(arr) = val.get("data").and_then(|v| v.as_array()) {
        for item in arr {
            let id = item
                .get("id")
                .and_then(|s| s.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            if id.is_empty() {
                continue;
            }
            let clean_id = id.strip_prefix("models/").unwrap_or(&id).to_string();
            let name = item
                .get("name")
                .or_else(|| item.get("displayName"))
                .and_then(|s| s.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| clean_id.clone());
            out.push(crate::acp::DiscoveredModel { id: clean_id, name });
        }
    }
    // Native Gemini `{ "models": [ { "name": "models/...", "displayName": "..." } ] }`
    if out.is_empty() {
        if let Some(arr) = val.get("models").and_then(|v| v.as_array()) {
            for item in arr {
                let raw = item
                    .get("name")
                    .or_else(|| item.get("id"))
                    .and_then(|s| s.as_str())
                    .unwrap_or("")
                    .trim();
                let id = raw.strip_prefix("models/").unwrap_or(raw).to_string();
                if id.is_empty() {
                    continue;
                }
                let name = item
                    .get("displayName")
                    .and_then(|s| s.as_str())
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| id.clone());
                out.push(crate::acp::DiscoveredModel { id, name });
            }
        }
    }

    let mut deduped = dedupe_models(out);
    deduped.sort_by(|a, b| a.id.to_ascii_lowercase().cmp(&b.id.to_ascii_lowercase()));
    Ok(deduped)
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProofreadScope {
    /// AI-proofread and fix ASR errors, Ottoman names, grammar, and punctuation in the original Turkish subtitles across the entire episode.
    Original,
    /// AI-proofread and polish existing translated subtitles against the original Turkish dialogue & glossary across the entire episode.
    Translation,
    /// 2-stage full accuracy pass: first fix all original Turkish cues across the episode, then translate the cleaned cues with episode context.
    OriginalAndTranslate,
}

impl ProofreadScope {
    pub fn label(self) -> &'static str {
        match self {
            Self::Original => "AI Fix Original (Turkish)",
            Self::Translation => "AI Polish Translation",
            Self::OriginalAndTranslate => "AI Fix Original + Translate",
        }
    }

}

#[derive(Clone, Debug)]
pub struct TranslateConfig {
    pub endpoint: String,
    pub api_key: String,
    pub model: String,
    pub target: TargetLanguage,
    pub series: SeriesPreset,
    pub batch_size: usize,
    /// Optional soft character target for translated cues in One Line mode.
    pub single_line_chars: Option<usize>,
    /// Extra glossary names/terms (`Turkish => Urdu/English` or comma/newline list) merged with
    /// the series bible to enforce exact character names & historical terminology across the episode.
    pub custom_glossary: String,
    /// Active episode or trailer title (auto-derived from media filename when loaded).
    pub episode_title: String,
    /// Optional user-written episode plot/speaker notes sent to the LLM as extra context.
    pub episode_notes: String,
}

impl TranslateConfig {
    pub(super) fn translation_line_guidance(&self) -> String {
        self.single_line_chars.map_or_else(String::new, |chars| format!(
            "\nONE LINE: Use one continuous subtitle per cue, without line breaks. Aim for about {chars} visible characters when a faithful shorter phrasing is possible. Prefer natural, concise phrasing and remove filler or repetition only when it carries no meaning. Preserve names, titles, negation, numbers, the scene's intent, and meaningful repetition in lyrics or quotations. Exceed the target whenever shortening would lose meaning. When polishing, revise overly wordy cues even if the grammar is correct."
        ))
    }

    pub(super) fn source_line_guidance(&self) -> &'static str {
        if self.single_line_chars.is_some() {
            "\nKeep corrected Turkish on one line. Preserve what was spoken, including purposeful repetitions. Fix recognition errors and remove only accidental ASR repeats or filler that is clearly a transcription error."
        } else {
            ""
        }
    }

    pub(super) fn cache_key(&self, scope: ProofreadScope, is_music: bool, source: &str) -> String {
        let normal = TranslationMemory::make_key(self.series, self.target, is_music, source);
        match (scope, self.single_line_chars) {
            (ProofreadScope::OriginalAndTranslate, Some(chars)) => format!("combined|one-line-{chars}|{normal}"),
            (ProofreadScope::OriginalAndTranslate, None) => format!("combined|{normal}"),
            (_, Some(chars)) => format!("one-line-{chars}|{normal}"),
            (_, None) => normal,
        }
    }

    pub(super) fn clean_translation(&self, text: &str) -> String {
        let text = if self.single_line_chars.is_some() {
            flatten_cue_line(text)
        } else {
            text.trim().to_owned()
        };
        let text = text.trim_matches(|c: char| c == '♪' || c == '♫' || c.is_whitespace());
        if text == "=" {
            return String::new();
        }
        if self.target == TargetLanguage::Urdu {
            normalize_urdu_subtitle(text)
        } else {
            text.to_owned()
        }
    }

    pub(super) fn clean_source(&self, text: &str) -> String {
        let text = if self.single_line_chars.is_some() {
            flatten_cue_line(text)
        } else {
            text.trim().to_owned()
        };
        normalize_turkish_text(text.trim_matches(|c: char| c == '♪' || c == '♫' || c.is_whitespace()))
    }

    /// Builds a rich, structured context block containing the Series Character Bible, Episode Title,
    /// user Episode Notes, and Custom Character/Name Glossary — sent in full to the LLM on every batch.
    pub fn full_context_block(&self) -> String {
        let mut sections: Vec<String> = Vec::new();
        let bible = self.series.llm_context_bible(self.target.code());
        if !bible.is_empty() {
            sections.push(bible);
        }
        let learned = crate::series_memory::SeriesMemory::load_for_series(self.series.cli_slug())
            .llm_bible_block(self.target.code(), &[]);
        if !learned.is_empty() {
            sections.push(learned);
        }
        if self.series != SeriesPreset::None {
            sections.push(
                crate::glossary::quran_and_hadith_protocol(self.target.code()).to_string(),
            );
        }
        let ep = self.episode_title.trim();
        if !ep.is_empty() {
            sections.push(format!("Episode / Media File: {ep}"));
        }
        let notes = self.episode_notes.trim();
        if !notes.is_empty() {
            sections.push(format!("Episode Plot & Speaker Notes:\n{notes}"));
        }
        let custom: Vec<&str> = self
            .custom_glossary
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .collect();
        if !custom.is_empty() {
            sections.push(format!(
                "Custom Character Names & Glossary Rules (ALWAYS obey exact spellings):\n{}",
                custom.join("\n")
            ));
        }
        if sections.is_empty() {
            String::new()
        } else {
            format!("\n--- SERIES & EPISODE CONTEXT ---\n{}\n--- END CONTEXT ---", sections.join("\n\n"))
        }
    }

    /// Token-smart context builder tailored to the actual `segments` of this video/clip:
    /// - Prunes Series Bible down to core honorifics + characters/places actually referenced
    /// - Auto-discovers recurring episode character names & speakers (0 tokens!)
    /// - Only injects the full Quran/Hadith scholarly table if religious markers appear (saves ~380 tok!)
    /// - Always includes 100% of user Custom Glossary & Episode Plot Notes
    pub fn smart_context_block_for(&self, segments: &[TranscriptSegment]) -> String {
        let mut sections: Vec<String> = Vec::new();
        let texts: Vec<&str> = segments.iter().map(|s| s.text.as_str()).collect();
        let actors: Vec<Option<&str>> = segments.iter().map(|s| s.actor.as_deref()).collect();

        let bible = compact_series_bible_for_episode(self.series, self.target.code(), &texts);
        if !bible.is_empty() {
            sections.push(bible);
        }
        let learned = crate::series_memory::SeriesMemory::load_for_series(self.series.cli_slug())
            .llm_bible_block(self.target.code(), &texts);
        if !learned.is_empty() {
            sections.push(learned);
        }

        let detected_entities = extract_episode_entities(&texts, &actors);
        if !detected_entities.is_empty() {
            sections.push(format!(
                "Recurring Names/Speakers Detected in Episode (keep 100% consistent spelling): {}",
                detected_entities.join(", ")
            ));
        }

        if self.series != SeriesPreset::None {
            if episode_has_religious_markers(&texts) {
                sections.push(
                    crate::glossary::quran_and_hadith_protocol(self.target.code()).to_string(),
                );
            } else {
                sections.push(
                    "Islamic/Quran rule: translate any Ayah/Hadith/Du'a faithfully in «...», never as ♪ music."
                        .to_string(),
                );
            }
        }

        let ep = self.episode_title.trim();
        if !ep.is_empty() {
            sections.push(format!("Episode: {ep}"));
        }
        let notes = self.episode_notes.trim();
        if !notes.is_empty() {
            sections.push(format!("Episode Notes:\n{notes}"));
        }
        let custom: Vec<&str> = self
            .custom_glossary
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .collect();
        if !custom.is_empty() {
            sections.push(format!(
                "Custom Glossary (OBEY EXACTLY):\n{}",
                custom.join("\n")
            ));
        }
        if sections.is_empty() {
            String::new()
        } else {
            format!("\n--- CONTEXT ---\n{}\n--- END ---", sections.join("\n"))
        }
    }

    /// Backwards-compatible concise glossary string.
    pub fn effective_glossary(&self) -> String {
        self.full_context_block()
    }
}

