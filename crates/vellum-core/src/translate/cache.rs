use super::config::{ProofreadScope, TargetLanguage, TranslateConfig, detect_agent_protocol};
use super::pipeline::parse_combined_batch_json;
use super::transport::MAX_WARM_SESSION_TURNS;
use crate::glossary::{SeriesPreset, normalize_turkish_text};
use crate::subtitle::TranscriptSegment;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

// ─── Calibrated Token Estimator, Scene-Aware Batcher & Cost Telemetry ────────

/// Calibrated BPE token estimator for mixed Latin/Turkish + Urdu/Arabic scripts.
/// Latin/ASCII averages ~3.8 chars/token; Arabic/Urdu UTF-8 script averages ~1.9 chars/token.
pub fn estimate_bpe_tokens(text: &str) -> u64 {
    let mut latin_chars = 0u64;
    let mut non_latin_chars = 0u64;
    for ch in text.chars() {
        if ch.is_ascii() || ('\u{00C0}'..='\u{024F}').contains(&ch) {
            latin_chars += 1;
        } else {
            non_latin_chars += 1;
        }
    }
    ((latin_chars as f64 / 3.8) + (non_latin_chars as f64 / 1.9)).ceil() as u64
}

/// Splits episode cues into coherent scene-aware batches (never cutting mid-dialogue when a
/// natural scene pause `>= 2.5s` or Music↔Voice transition exists near `target_size`).
pub fn split_into_scene_batches(
    segments: &[TranscriptSegment],
    target_size: usize,
) -> Vec<&[TranscriptSegment]> {
    let target = target_size.clamp(5, 60);
    if segments.len() <= target {
        return if segments.is_empty() {
            Vec::new()
        } else {
            vec![segments]
        };
    }
    let min_sz = (target * 65 / 100).max(5);
    let max_sz = (target * 125 / 100).min(64);
    let mut out = Vec::new();
    let mut start = 0usize;
    while start < segments.len() {
        let remaining = segments.len() - start;
        if remaining <= max_sz {
            out.push(&segments[start..]);
            break;
        }
        let search_lo = start + min_sz;
        let search_hi = (start + max_sz).min(segments.len() - 1);
        let mut best_cut = start + target;
        let mut best_score = -1.0_f64;

        for cut in search_lo..=search_hi {
            let prev = &segments[cut - 1];
            let next = &segments[cut];
            let gap_s = ((next.start_ms - prev.end_ms).max(0) as f64) / 1000.0;
            let music_flip = prev.is_music != next.is_music;
            let dist_penalty = ((cut as isize - (start + target) as isize).abs() as f64) * 0.12;
            let mut score = 0.0;
            if gap_s >= 2.5 {
                score += 6.0 + gap_s.min(10.0) * 0.4;
            } else if gap_s >= 1.2 {
                score += 2.5;
            }
            if music_flip {
                score += 3.5;
            }
            score -= dist_penalty;
            if score > best_score {
                best_score = score;
                best_cut = cut;
            }
        }
        out.push(&segments[start..best_cut]);
        start = best_cut;
    }
    out
}

/// Pre-run or post-run token & cost estimate across popular cheap LLM tiers.
#[derive(Clone, Debug, Default)]
pub struct AiTokenEstimate {
    pub total_cues: usize,
    pub unique_llm_cues: usize,
    pub tm_cache_hits: usize,
    pub deduped_cues: usize,
    pub scene_batches: usize,
    pub context_tokens: u64,
    pub est_input_tokens: u64,
    pub est_output_tokens: u64,
    pub usd_gpt41_nano: f64,
    pub usd_gemini_flash_lite: f64,
    pub usd_gpt41_mini: f64,
    pub usd_gpt5_mini: f64,
}

impl AiTokenEstimate {
    pub fn total_tokens(&self) -> u64 {
        self.est_input_tokens + self.est_output_tokens
    }
}

/// Estimates exact scene batches, TM cache hits, dedupe savings, input/output tokens, and USD cost
/// BEFORE clicking Run — using the real pruned context block & disk Translation Memory cache!
pub fn estimate_ai_job_tokens(
    segments: &[TranscriptSegment],
    cfg: &TranslateConfig,
    scope: ProofreadScope,
) -> AiTokenEstimate {
    if segments.is_empty() {
        return AiTokenEstimate::default();
    }
    let tm = TranslationMemory::load();
    let batches = split_into_scene_batches(segments, cfg.batch_size);
    let ctx_block = cfg.smart_context_block_for(segments);
    let ctx_tok = estimate_bpe_tokens(&ctx_block);
    let mut sys_tokens = ctx_tok + 95;
    if scope != ProofreadScope::Original {
        sys_tokens += estimate_bpe_tokens(&cfg.style_guidance())
            + cfg
                .single_line_chars
                .map_or(0, |_| estimate_bpe_tokens(&cfg.translation_line_guidance()));
    }
    if scope != ProofreadScope::Translation && cfg.single_line_chars.is_some() {
        sys_tokens += estimate_bpe_tokens(cfg.source_line_guidance());
    }

    let mut seen_ep: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut tm_hits = 0usize;
    let mut deduped = 0usize;
    let mut unique_cues = 0usize;
    let mut input_tokens = 0u64;
    let mut output_tokens = 0u64;
    let mut active_batches = 0usize;
    let is_agent = detect_agent_protocol(&cfg.endpoint).is_some();

    for (bi, chunk) in batches.iter().enumerate() {
        let mut batch_cues = 0usize;
        let mut batch_chars = 0usize;
        for s in *chunk {
            let pre = normalize_turkish_text(&s.text);
            if is_trivial_non_speech(&pre) {
                continue;
            }
            let key = cfg.cache_key(scope, s.is_music, &pre);
            if scope != ProofreadScope::Original && tm.get(&key).is_some() {
                tm_hits += 1;
                continue;
            }
            if !seen_ep.insert(key) {
                deduped += 1;
                continue;
            }
            batch_cues += 1;
            unique_cues += 1;
            batch_chars += pre.chars().count() + 10;
        }
        if batch_cues == 0 {
            continue;
        }
        active_batches += 1;
        // Warm ACP/Codex session sends system prompt once per 8 batches; HTTP API sends it each batch
        let send_sys = !is_agent || (bi % MAX_WARM_SESSION_TURNS == 0);
        if send_sys {
            input_tokens += sys_tokens;
        } else {
            input_tokens += 18;
        }
        let payload_tok = ((batch_chars as f64) / 3.8).ceil() as u64 + 110;
        input_tokens += payload_tok;

        let out_per_cue: f64 = match scope {
            ProofreadScope::Original => 5.0,
            ProofreadScope::Translation => {
                if cfg.target == TargetLanguage::Urdu {
                    14.0
                } else {
                    9.0
                }
            }
            ProofreadScope::OriginalAndTranslate => {
                if cfg.target == TargetLanguage::Urdu {
                    20.0
                } else {
                    14.0
                }
            }
        };
        output_tokens += ((batch_cues as f64) * out_per_cue).ceil() as u64;
    }

    let in_m = input_tokens as f64 / 1_000_000.0;
    let out_m = output_tokens as f64 / 1_000_000.0;

    AiTokenEstimate {
        total_cues: segments.len(),
        unique_llm_cues: unique_cues,
        tm_cache_hits: tm_hits,
        deduped_cues: deduped,
        scene_batches: active_batches.max(1),
        context_tokens: ctx_tok,
        est_input_tokens: input_tokens,
        est_output_tokens: output_tokens,
        usd_gpt41_nano: in_m * 0.10 + out_m * 0.40,
        usd_gemini_flash_lite: in_m * 0.10 + out_m * 0.40,
        usd_gpt41_mini: in_m * 0.40 + out_m * 1.60,
        usd_gpt5_mini: in_m * 0.25 + out_m * 2.00,
    }
}

#[derive(Serialize)]
pub(super) struct ChatRequest<'a> {
    pub(super) model: &'a str,
    pub(super) temperature: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) max_tokens: Option<u32>,
    pub(super) messages: Vec<ChatMessage>,
}

#[derive(Serialize)]
pub(super) struct ChatMessage {
    pub(super) role: &'static str,
    pub(super) content: String,
}

#[derive(Deserialize)]
pub(super) struct ChatResponse {
    pub(super) choices: Vec<ChatChoice>,
    #[serde(default)]
    pub(super) usage: Option<ChatUsage>,
}

#[derive(Deserialize, Default)]
pub(super) struct ChatUsage {
    #[serde(default)]
    pub(super) prompt_tokens: u64,
    #[serde(default)]
    pub(super) completion_tokens: u64,
    #[serde(default)]
    pub(super) prompt_tokens_details: Option<PromptTokensDetails>,
}

#[derive(Deserialize, Default)]
pub(super) struct PromptTokensDetails {
    #[serde(default)]
    pub(super) cached_tokens: u64,
}

#[derive(Deserialize)]
pub(super) struct ChatChoice {
    pub(super) message: ChatReplyMessage,
}

#[derive(Deserialize)]
pub(super) struct ChatReplyMessage {
    pub(super) content: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct BatchItem {
    index: usize,
    pub(super) text: String,
}

#[derive(Clone)]
pub(super) struct ContextCue {
    pub(super) index: usize,
    pub(super) music: bool,
    pub(super) speaker: Option<String>,
    pub(super) text: String,
    pub(super) translation: Option<String>,
}

pub(super) fn build_lookahead_context(
    segments: &[TranscriptSegment],
    next_start: usize,
) -> Vec<ContextCue> {
    segments
        .iter()
        .skip(next_start)
        .take(2)
        .map(|s| ContextCue {
            index: s.index,
            music: s.is_music,
            speaker: s.actor.clone(),
            text: s.text.clone(),
            translation: s.translation.clone(),
        })
        .collect()
}

// ─── Zero-Token Local Translation Memory & Deduplication Cache ───────────────

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct TmEntry {
    #[serde(default)]
    pub fixed_tr: String,
    #[serde(default)]
    pub translation: String,
    /// Unix epoch seconds of last write/use for deterministic LRU eviction.
    #[serde(default)]
    pub last_used_s: u64,
}

#[derive(Default)]
pub struct TranslationMemory {
    path: Option<PathBuf>,
    map: std::collections::HashMap<String, TmEntry>,
    dirty: bool,
}

impl TranslationMemory {
    fn cache_path() -> Option<PathBuf> {
        Some(crate::storage::tm_cache_path())
    }

    pub fn load() -> Self {
        let path = Self::cache_path();
        let map = path
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default();
        Self {
            path,
            map,
            dirty: false,
        }
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// Returns `(key, fixed_tr, translation)` entries filtered by optional search query, sorted by key.
    pub fn list_entries(&self, query: &str, limit: usize) -> Vec<(String, String, String)> {
        let q = query.trim().to_lowercase();
        let mut out: Vec<(String, String, String)> = self
            .map
            .iter()
            .filter(|(k, v)| {
                q.is_empty()
                    || k.to_lowercase().contains(&q)
                    || v.fixed_tr.to_lowercase().contains(&q)
                    || v.translation.to_lowercase().contains(&q)
            })
            .map(|(k, v)| (k.clone(), v.fixed_tr.clone(), v.translation.clone()))
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out.truncate(limit);
        out
    }

    pub fn remove_entry(&mut self, key: &str) -> bool {
        if self.map.remove(key).is_some() {
            self.dirty = true;
            self.save_if_dirty();
            true
        } else {
            false
        }
    }

    pub fn clear_all(&mut self) -> usize {
        let n = self.map.len();
        self.map.clear();
        self.dirty = true;
        self.save_if_dirty();
        n
    }

    pub fn put_manual(
        &mut self,
        series: SeriesPreset,
        target: TargetLanguage,
        is_music: bool,
        src_tr: &str,
        translation: &str,
    ) {
        let key = Self::make_key(series, target, is_music, src_tr);
        self.put(
            key,
            src_tr.trim().to_string(),
            translation.trim().to_string(),
        );
        self.save_if_dirty();
    }

    pub(super) fn make_key(
        series: SeriesPreset,
        target: TargetLanguage,
        is_music: bool,
        tr_text: &str,
    ) -> String {
        let norm: String = tr_text
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        format!(
            "{}|{}|{}|{}",
            series.cli_slug(),
            target.code(),
            if is_music { 'M' } else { 'V' },
            norm
        )
    }

    pub(super) fn get(&self, key: &str) -> Option<&TmEntry> {
        self.map.get(key)
    }

    pub(super) fn put(&mut self, key: String, fixed_tr: String, translation: String) {
        if key.is_empty() || translation.trim().is_empty() {
            return;
        }
        let now_s = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        if self.map.len() > 20_000 {
            // Deterministic LRU eviction: remove the 2,000 oldest-used entries
            let mut entries: Vec<(u64, String)> = self
                .map
                .iter()
                .map(|(k, v)| (v.last_used_s, k.clone()))
                .collect();
            entries.sort_by_key(|(ts, _)| *ts);
            for (_, k) in entries.into_iter().take(2_000) {
                self.map.remove(&k);
            }
        }
        self.map.insert(
            key,
            TmEntry {
                fixed_tr,
                translation,
                last_used_s: now_s,
            },
        );
        self.dirty = true;
    }

    pub(super) fn save_if_dirty(&mut self) {
        if !self.dirty {
            return;
        }
        if let Some(ref p) = self.path {
            if let Some(parent) = p.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let tmp = p.with_extension("json.tmp");
            if let Ok(json) = serde_json::to_string(&self.map) {
                if std::fs::write(&tmp, json).is_ok() {
                    let _ = std::fs::rename(&tmp, p);
                    self.dirty = false;
                }
            }
        }
    }
}

pub(super) fn is_trivial_non_speech(text: &str) -> bool {
    !text.chars().any(|c| c.is_alphanumeric())
}

pub(super) fn flatten_cue_line(text: &str) -> String {
    text.replace(r"\N", " ")
        .replace(r"\n", " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub(super) fn sanitize_pipe_field(s: &str) -> String {
    s.replace('|', " / ")
        .replace(['\n', '\r'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub(super) fn format_cue_tag(music: bool, speaker: Option<&str>) -> String {
    match (music, speaker.map(str::trim).filter(|s| !s.is_empty())) {
        (true, Some(sp)) => format!("[M,{sp}] "),
        (true, None) => "[M] ".to_string(),
        (false, Some(sp)) => format!("[{sp}] "),
        (false, None) => String::new(),
    }
}

/// Ultra-compact pipe payload (`PREV:`, `NEXT:`, `DO:`) — uses ~70% fewer tokens than pretty JSON.
pub(super) fn format_compact_payload(
    prev: &[ContextCue],
    next: &[ContextCue],
    cues: &[(usize, bool, Option<&str>, String, Option<&str>)],
) -> String {
    let mut out = String::with_capacity(cues.len() * 64 + 256);
    if !prev.is_empty() {
        out.push_str("PREV:\n");
        for c in prev.iter().rev().take(4).rev() {
            let tag = format_cue_tag(c.music, c.speaker.as_deref());
            out.push_str(&format!(
                "{}|{tag}{}",
                c.index,
                sanitize_pipe_field(&c.text)
            ));
            if let Some(ref tr) = c.translation {
                if !tr.trim().is_empty() {
                    out.push_str(" => ");
                    out.push_str(&sanitize_pipe_field(tr));
                }
            }
            out.push('\n');
        }
    }
    if !next.is_empty() {
        out.push_str("NEXT:\n");
        for c in next {
            let tag = format_cue_tag(c.music, c.speaker.as_deref());
            out.push_str(&format!(
                "{}|{tag}{}\n",
                c.index,
                sanitize_pipe_field(&c.text)
            ));
        }
    }
    out.push_str("DO:\n");
    for (idx, music, sp, text, cur_tr) in cues {
        let tag = format_cue_tag(*music, *sp);
        out.push_str(&format!("{idx}|{tag}{}", sanitize_pipe_field(text)));
        if let Some(tr) = cur_tr {
            out.push_str(" || ");
            out.push_str(&sanitize_pipe_field(tr));
        }
        out.push('\n');
    }
    out
}

pub(super) fn strip_code_fences(raw: &str) -> &str {
    let t = raw.trim();
    if let Some(rest) = t.strip_prefix("```") {
        let body = rest.find('\n').map(|i| &rest[i + 1..]).unwrap_or(rest);
        body.strip_suffix("```").unwrap_or(body).trim()
    } else {
        t
    }
}

/// Parses ultra-compact 2-column pipe lines (`INDEX|TEXT`) with automatic JSON array fallback.
pub(super) fn parse_pipe_or_json_pairs(raw: &str) -> Result<Vec<(usize, String)>> {
    let body = strip_code_fences(raw);
    if body.eq_ignore_ascii_case("NONE") || body.eq_ignore_ascii_case("OK") || body == "[]" {
        return Ok(Vec::new());
    }
    if body.starts_with('[') {
        if let Ok(items) = parse_batch_json(body) {
            return Ok(items.into_iter().map(|i| (i.index, i.text)).collect());
        }
    }
    let mut out = Vec::new();
    for line in body.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with("```") {
            continue;
        }
        if let Some((lhs, rhs)) = l.split_once('|') {
            let idx_str = lhs.trim().trim_start_matches('#');
            if let Ok(idx) = idx_str.parse::<usize>() {
                out.push((idx, rhs.trim().to_string()));
            }
        }
    }
    if !out.is_empty() {
        return Ok(out);
    }
    // Fallback to JSON array extraction if model ignored pipe format
    let items = parse_batch_json(raw)?;
    Ok(items.into_iter().map(|i| (i.index, i.text)).collect())
}

/// Parses ultra-compact 3-column delta lines (`INDEX|FIXED_OR_=|TRANSLATION`) with automatic JSON fallback.
pub(super) fn parse_pipe_or_json_combined(raw: &str) -> Result<Vec<(usize, String, String)>> {
    let body = strip_code_fences(raw);
    if body.starts_with('[') {
        if let Ok(items) = parse_combined_batch_json(body) {
            return Ok(items
                .into_iter()
                .map(|i| (i.index, i.original, i.translation))
                .collect());
        }
    }
    let mut out = Vec::new();
    for line in body.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with("```") {
            continue;
        }
        let mut parts = l.splitn(3, '|');
        let (Some(a), Some(b), Some(c)) = (parts.next(), parts.next(), parts.next()) else {
            continue;
        };
        let idx_str = a.trim().trim_start_matches('#');
        if let Ok(idx) = idx_str.parse::<usize>() {
            out.push((idx, b.trim().to_string(), c.trim().to_string()));
        }
    }
    if !out.is_empty() {
        return Ok(out);
    }
    let items = parse_combined_batch_json(raw)?;
    Ok(items
        .into_iter()
        .map(|i| (i.index, i.original, i.translation))
        .collect())
}

pub(super) fn parse_batch_json(raw: &str) -> Result<Vec<BatchItem>> {
    // Direct JSON array
    if let Ok(v) = serde_json::from_str::<Vec<BatchItem>>(raw) {
        return Ok(v);
    }
    // Strip markdown code fences or surrounding prose to find the JSON array `[ ... ]`
    let start = raw
        .find('[')
        .ok_or_else(|| anyhow::anyhow!("No JSON array '[' found in model output"))?;
    let end = raw
        .rfind(']')
        .ok_or_else(|| anyhow::anyhow!("No JSON array ']' found in model output"))?;
    if end <= start {
        bail!("Invalid JSON array slice");
    }
    let slice = &raw[start..=end];
    serde_json::from_str::<Vec<BatchItem>>(slice).context("Failed to deserialize JSON batch array")
}

/// Deterministic Urdu Nastaleeq script & historical word normalizer:
/// - Replaces Arabic Kaf (`ك` U+0643) -> Urdu Keheh (`ک` U+06A9) and Arabic Yeh (`ي`/`ى`) -> Urdu Yeh (`ی` U+06CC)
///   so `Jameel Noori Nastaleeq` shapes every ligature cleanly with zero broken glyphs or double dots.
/// - Converts ASCII punctuation (`.`, `?`, `,`) into Urdu punctuation (`۔`, `؟`, `،`).
/// - Fixes frequent LLM spelling mistakes in Turkish historical Urdu subtitles.
pub fn normalize_urdu_subtitle(input: &str) -> String {
    let mut s = String::with_capacity(input.len() + 8);
    for ch in input.chars() {
        match ch {
            '\u{0643}' => s.push('\u{06A9}'),              // ك -> ک
            '\u{064A}' | '\u{0649}' => s.push('\u{06CC}'), // ي / ى -> ی
            '?' => s.push('؟'),
            ',' => s.push('،'),
            '\u{200B}' | '\u{FEFF}' => {}
            _ => s.push(ch),
        }
    }

    // Common historical / Islamic Urdu spelling fixes
    const REPLACEMENTS: &[(&str, &str)] = &[
        ("انشاءاللہ", "ان شاء اللہ"),
        ("انشااللہ", "ان شاء اللہ"),
        ("انشاء اللہ", "ان شاء اللہ"),
        ("ماشاءاللہ", "ما شاء اللہ"),
        ("ماشااللہ", "ما شاء اللہ"),
        ("ماشاء اللہ", "ما شاء اللہ"),
        ("الحمدللہ", "الحمد للہ"),
        ("بسمہ اللہ", "بسم اللہ"),
        ("ہنکارم", "حضور"),
        ("ہنکار", "سلطانِ معظم"),
        ("پادشاہ سلامت", "بادشاہ سلامت"),
        ("پادشاہ", "بادشاہ"),
        ("کونستنتینیہ", "قسطنطنیہ"),
        ("قسطنطینیہ", "قسطنطنیہ"),
        ("سلطنت عثمانیہ", "سلطنتِ عثمانیہ"),
        ("سلطان معظم", "سلطانِ معظم"),
        ("وزیر اعظم", "وزیرِ اعظم"),
        ("عالیجاہ", "عالی جاہ"),
        ("۔.", "۔"),
        ("..", "۔"),
    ];
    for &(from, to) in REPLACEMENTS {
        if s.contains(from) {
            s = s.replace(from, to);
        }
    }

    // Replace trailing ASCII period with Urdu full stop '۔' when Urdu characters are present
    let trimmed = s.trim();
    let has_urdu = trimmed
        .chars()
        .any(|c| ('\u{0600}'..='\u{06FF}').contains(&c));
    let mut out = trimmed.split_whitespace().collect::<Vec<_>>().join(" ");
    if has_urdu {
        if out.ends_with('.') && !out.ends_with("...") {
            out.pop();
            out.push('۔');
        }
        out = out.replace(". ", "۔ ");
    }
    out
}
