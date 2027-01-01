use super::cache::{
    ContextCue, TranslationMemory, build_lookahead_context, flatten_cue_line,
    format_compact_payload, format_cue_tag, is_trivial_non_speech, normalize_urdu_subtitle,
    parse_pipe_or_json_combined, parse_pipe_or_json_pairs, sanitize_pipe_field,
    split_into_scene_batches, strip_code_fences,
};
use super::config::{ProofreadScope, TargetLanguage, TranslateConfig};
use super::transport::{call_llm_batch, prepare_provider};
use crate::glossary::normalize_turkish_text;
use crate::subtitle::TranscriptSegment;
use anyhow::{Context, Result, bail};
use serde::Deserialize;
use std::sync::atomic::{AtomicBool, Ordering};

fn is_turkish_mode(cfg: &TranslateConfig) -> bool {
    cfg.source_lang == crate::languages::SourceLanguage::Turkish
        || cfg.series.is_turkish_historical()
}

fn pre_clean_source(cfg: &TranslateConfig, raw: &str) -> String {
    if is_turkish_mode(cfg) {
        normalize_turkish_text(raw)
    } else {
        raw.split_whitespace().collect::<Vec<_>>().join(" ")
    }
}

fn source_lang_prompt_name(cfg: &TranslateConfig) -> &'static str {
    if cfg.source_lang == crate::languages::SourceLanguage::Auto {
        "the original source language"
    } else {
        cfg.source_lang.label()
    }
}

// Keep religious quotations available for source review. A model-supplied citation
// is never carried into the editor as an approved Vellum citation.
fn reviewable_ai_text(current: &str, proposed: String) -> String {
    use crate::subtitle::quran::{inspect_ayah, strip_ayah_citation};

    if inspect_ayah(current, "").is_some() {
        current.to_string()
    } else {
        let text = strip_ayah_citation(&proposed);
        if text.len() == proposed.len() {
            proposed
        } else {
            text.to_string()
        }
    }
}

fn reviewable_ai_source(current: &str, proposed: String) -> String {
    if crate::subtitle::quran::inspect_ayah(&proposed, "").is_some() {
        current.to_string()
    } else {
        reviewable_ai_text(current, proposed)
    }
}

pub fn proofread_original_segments<F>(
    segments: &[TranscriptSegment],
    cfg: &TranslateConfig,
    cancel: Option<&AtomicBool>,
    on_batch: F,
) -> Result<Vec<(usize, String)>>
where
    F: FnMut(usize, usize, &[(usize, String)]),
{
    proofread_original_segments_with_status(segments, cfg, cancel, on_batch, |_| {})
}

pub fn proofread_original_segments_with_status<F, S>(
    segments: &[TranscriptSegment],
    cfg: &TranslateConfig,
    cancel: Option<&AtomicBool>,
    mut on_batch: F,
    mut on_status: S,
) -> Result<Vec<(usize, String)>>
where
    F: FnMut(usize, usize, &[(usize, String)]),
    S: FnMut(&str),
{
    if segments.is_empty() {
        return Ok(Vec::new());
    }
    let mut provider = prepare_provider(cfg)?;
    let batches = split_into_scene_batches(segments, cfg.batch_size);
    let total = segments.len();
    let total_batches = batches.len().max(1);
    let mut all_corrected: Vec<(usize, String)> = Vec::with_capacity(total);
    let mut recent_ctx: Vec<ContextCue> = Vec::with_capacity(6);
    // Within-episode dedupe for identical Turkish lines already proofread
    let mut seen_fixes: std::collections::HashMap<(bool, String), String> =
        std::collections::HashMap::new();

    let glossary_block = cfg.smart_context_block_for(segments);
    let src_name = source_lang_prompt_name(cfg);
    let turkish_extras = if is_turkish_mode(cfg) {
        " Ottoman names, leaked song refrains (`binanayr`/`rinanay` in dialogue), Turkish diacritics (ş,ğ,ı,İ,ö,ü,ç),"
    } else {
        ""
    };

    let mut system_prompt = format!(
        "Broadcast subtitle editor ({} · {} · {}).{}\n\
         Proofread `DO:` cues ({} Whisper ASR) using `PREV:`/`NEXT:` context, `[Speaker]`/`[M]` tags, and glossary:\n\
         - Fix ASR mishearings, character/place names,{turkish_extras} apostrophes, grammar, and punctuation.\n\
         - Keep {} only (never translate). Keep `[M]` cues as clean lyrics without ♪.\n\
         - DELTA OUTPUT (save tokens): output ONLY lines you changed as `INDEX|CORRECTED_TEXT` (one per line). Omit lines that are already correct. If none need changes, output `NONE`.",
        cfg.series.display_name(),
        cfg.genre.label(),
        src_name,
        glossary_block,
        src_name,
        src_name,
    );
    system_prompt.push_str(cfg.source_line_guidance());

    let mut processed_so_far = 0usize;
    for (batch_idx, chunk) in batches.iter().enumerate() {
        let chunk = *chunk;
        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            bail!("AI proofread cancelled by user.");
        }

        // Free local deterministic pre-pass + within-episode dedupe
        let mut pre_map: std::collections::HashMap<usize, String> =
            std::collections::HashMap::with_capacity(chunk.len());
        let mut send_list: Vec<(usize, bool, Option<&str>, String, Option<&str>)> = Vec::new();
        let mut dup_groups: std::collections::HashMap<(bool, String), Vec<usize>> =
            std::collections::HashMap::new();

        for s in chunk {
            let pre = pre_clean_source(cfg, &s.text);
            if is_trivial_non_speech(&pre) {
                pre_map.insert(s.index, pre);
                continue;
            }
            let dkey = (s.is_music, pre.to_lowercase());
            if let Some(prev_fix) = seen_fixes.get(&dkey) {
                pre_map.insert(s.index, prev_fix.clone());
                continue;
            }
            pre_map.insert(s.index, pre.clone());
            let grp = dup_groups.entry(dkey).or_default();
            if grp.is_empty() {
                send_list.push((s.index, s.is_music, s.actor.as_deref(), pre, None));
            }
            grp.push(s.index);
        }

        if !send_list.is_empty() {
            let lookahead = build_lookahead_context(segments, processed_so_far + chunk.len());
            let user_payload = format_compact_payload(&recent_ctx, &lookahead, &send_list);
            let est_out = ((send_list.len() as u32) * 28).clamp(512, 4096);
            let mut batch_status = |msg: &str| {
                on_status(&format!("Batch {}/{total_batches} · {msg}", batch_idx + 1));
            };
            let raw_content = call_llm_batch(
                &mut provider,
                cfg,
                &system_prompt,
                &user_payload,
                est_out,
                cancel,
                Some(&mut batch_status),
            )?;

            let fixed_items = parse_pipe_or_json_pairs(&raw_content).with_context(|| {
                format!(
                    "Model returned unparseable proofread payload: {}",
                    raw_content.chars().take(180).collect::<String>()
                )
            })?;

            let mut llm_fixes: std::collections::HashMap<usize, String> =
                std::collections::HashMap::new();
            for (idx, txt) in fixed_items {
                if txt == "=" || txt.is_empty() {
                    continue;
                }
                let cleaned = cfg.clean_source(&txt);
                if !cleaned.is_empty() {
                    llm_fixes.insert(idx, cleaned);
                }
            }

            // Propagate representative result to any duplicate cues in this batch & cache for episode
            for (dkey, idxs) in dup_groups {
                let rep = idxs[0];
                let final_txt = llm_fixes
                    .get(&rep)
                    .cloned()
                    .or_else(|| pre_map.get(&rep).cloned())
                    .unwrap_or_default();
                if !final_txt.is_empty() {
                    seen_fixes.insert(dkey, final_txt.clone());
                    for id in idxs {
                        pre_map.insert(id, final_txt.clone());
                    }
                }
            }
        }

        let mut batch_pairs = Vec::with_capacity(chunk.len());
        for seg in chunk {
            let text_now = pre_map
                .get(&seg.index)
                .cloned()
                .unwrap_or_else(|| seg.text.clone());
            let text_now = reviewable_ai_source(&seg.text, text_now);
            batch_pairs.push((seg.index, text_now.clone()));
            recent_ctx.push(ContextCue {
                index: seg.index,
                music: seg.is_music,
                speaker: seg.actor.clone(),
                text: text_now,
                translation: None,
            });
        }
        if recent_ctx.len() > 4 {
            let drain_n = recent_ctx.len() - 4;
            recent_ctx.drain(0..drain_n);
        }

        all_corrected.extend(batch_pairs.iter().cloned());
        processed_so_far += chunk.len();
        let done = processed_so_far.min(total);
        on_batch(done, total, &batch_pairs);
    }

    on_status(&format!(
        "Done · {} in / {} out tok ({} total)",
        provider.total_prompt_tokens,
        provider.total_completion_tokens,
        provider.total_prompt_tokens + provider.total_completion_tokens
    ));
    Ok(all_corrected)
}

/// AI-proofreads and polishes existing translated subtitles against the original Turkish cues
/// across the entire episode using sliding context + series glossary for consistent historical style.
pub fn polish_translated_segments<F>(
    segments: &[TranscriptSegment],
    cfg: &TranslateConfig,
    cancel: Option<&AtomicBool>,
    on_batch: F,
) -> Result<Vec<(usize, String)>>
where
    F: FnMut(usize, usize, &[(usize, String)]),
{
    polish_translated_segments_with_status(segments, cfg, cancel, on_batch, |_| {})
}

pub fn polish_translated_segments_with_status<F, S>(
    segments: &[TranscriptSegment],
    cfg: &TranslateConfig,
    cancel: Option<&AtomicBool>,
    mut on_batch: F,
    mut on_status: S,
) -> Result<Vec<(usize, String)>>
where
    F: FnMut(usize, usize, &[(usize, String)]),
    S: FnMut(&str),
{
    if segments.is_empty() {
        return Ok(Vec::new());
    }
    let mut provider = prepare_provider(cfg)?;
    let mut tm = TranslationMemory::load();
    let batches = split_into_scene_batches(segments, cfg.batch_size);
    let total = segments.len();
    let total_batches = batches.len().max(1);
    let mut all_polished: Vec<(usize, String)> = Vec::with_capacity(total);
    let mut recent_ctx: Vec<ContextCue> = Vec::with_capacity(4);

    let glossary_block = cfg.smart_context_block_for(segments);

    let mut system_prompt = format!(
        "Subtitle localization editor ({} -> {}).{}\n\
         Style:\n{}\n\
         Each `DO:` line is `INDEX|TURKISH || CURRENT_TRANSLATION`. Review & polish using `PREV:`/`NEXT:` context, `[Speaker]`/`[M]` tags, and glossary (no ♪ in output).\n\
         DELTA OUTPUT (save tokens): output ONLY lines you improved or filled in as `INDEX|POLISHED_TRANSLATION`. Omit lines that are already great. If all are great, output `NONE`.",
        cfg.series.display_name(),
        cfg.target.display_name(),
        glossary_block,
        cfg.style_guidance()
    );
    system_prompt.push_str(&cfg.translation_line_guidance());

    let mut processed_so_far = 0usize;
    for (batch_idx, chunk) in batches.iter().enumerate() {
        let chunk = *chunk;
        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            tm.save_if_dirty();
            bail!("AI translation polish cancelled by user.");
        }

        let send_list: Vec<(usize, bool, Option<&str>, String, Option<&str>)> = chunk
            .iter()
            .filter(|s| !is_trivial_non_speech(&s.text))
            .map(|s| {
                (
                    s.index,
                    s.is_music,
                    s.actor.as_deref(),
                    s.text.clone(),
                    Some(s.translation.as_deref().unwrap_or("")),
                )
            })
            .collect();

        let mut llm_polished: std::collections::HashMap<usize, String> =
            std::collections::HashMap::new();
        if !send_list.is_empty() {
            let lookahead = build_lookahead_context(segments, processed_so_far + chunk.len());
            let user_payload = format_compact_payload(&recent_ctx, &lookahead, &send_list);
            let est_out = ((send_list.len() as u32) * 34).clamp(512, 4096);
            let mut batch_status = |msg: &str| {
                on_status(&format!("Batch {}/{total_batches} · {msg}", batch_idx + 1));
            };
            let raw_content = call_llm_batch(
                &mut provider,
                cfg,
                &system_prompt,
                &user_payload,
                est_out,
                cancel,
                Some(&mut batch_status),
            )?;

            let polished_items = parse_pipe_or_json_pairs(&raw_content).with_context(|| {
                format!(
                    "Model returned unparseable polish payload: {}",
                    raw_content.chars().take(180).collect::<String>()
                )
            })?;

            for (idx, txt) in polished_items {
                if txt == "=" || txt.is_empty() {
                    continue;
                }
                let cleaned = cfg.clean_translation(&txt);
                if !cleaned.is_empty() {
                    llm_polished.insert(idx, cleaned);
                }
            }
        }

        let mut batch_pairs = Vec::with_capacity(chunk.len());
        for seg in chunk {
            let tr_now = if let Some(p) = llm_polished.get(&seg.index) {
                let p = reviewable_ai_text(seg.translation.as_deref().unwrap_or(""), p.clone());
                let key = cfg.cache_key(
                    ProofreadScope::Translation,
                    seg.is_music,
                    &pre_clean_source(cfg, &seg.text),
                );
                tm.put(key, seg.text.clone(), p.clone());
                batch_pairs.push((seg.index, p.clone()));
                Some(p.clone())
            } else {
                seg.translation.clone()
            };
            recent_ctx.push(ContextCue {
                index: seg.index,
                music: seg.is_music,
                speaker: seg.actor.clone(),
                text: seg.text.clone(),
                translation: tr_now,
            });
        }
        if recent_ctx.len() > 4 {
            let drain_n = recent_ctx.len() - 4;
            recent_ctx.drain(0..drain_n);
        }

        all_polished.extend(batch_pairs.iter().cloned());
        processed_so_far += chunk.len();
        let done = processed_so_far.min(total);
        on_batch(done, total, &batch_pairs);
    }

    tm.save_if_dirty();
    on_status(&format!(
        "Done · {} in / {} out tok ({} total)",
        provider.total_prompt_tokens,
        provider.total_completion_tokens,
        provider.total_prompt_tokens + provider.total_completion_tokens
    ));
    Ok(all_polished)
}

/// Cleans a single-cue LLM output string: strips markdown code fences, accidental leading index
/// prefixes (`1|`, `#06:`, `TRANSLATION:`), surrounding quotes, collapses blank lines, enforces
/// `♪ ... ♪` markers when `is_music` is true, and normalizes Pakistani Urdu script when target is Urdu.
pub fn clean_single_cue_ai_output(raw: &str, is_music: bool, target: TargetLanguage) -> String {
    clean_cue_ai_output(raw, is_music, target, 2)
}

pub(super) fn clean_cue_ai_output(
    raw: &str,
    is_music: bool,
    target: TargetLanguage,
    max_lines: usize,
) -> String {
    let stripped = strip_code_fences(raw).trim();
    // Join substantive response lines without introducing subtitle line breaks.
    let mut cleaned_lines: Vec<String> = Vec::new();
    for line in stripped.lines() {
        let mut l = line.trim();
        if l.is_empty() {
            continue;
        }
        // Strip accidental prefix labels like "1|", "06|", "Translation:", "Urdu:"
        if let Some((lhs, rhs)) = l.split_once('|') {
            if !lhs.is_empty() && lhs.trim().chars().all(|c| c.is_ascii_digit() || c == '#') {
                l = rhs.trim();
            }
        }
        for prefix in [
            "TRANSLATION:",
            "Translation:",
            "FIXED:",
            "Fixed:",
            "OUTPUT:",
            "Output:",
            "URDU:",
            "Urdu:",
        ] {
            if let Some(rest) = l.strip_prefix(prefix) {
                l = rest.trim();
            }
        }
        // Strip outer matching quotes
        if l.len() >= 2
            && ((l.starts_with('"') && l.ends_with('"'))
                || (l.starts_with('\'') && l.ends_with('\'')))
        {
            l = l[1..l.len() - 1].trim();
        }
        if !l.is_empty() {
            cleaned_lines.push(l.to_string());
        }
        if cleaned_lines.len() >= max_lines {
            break;
        }
    }
    let mut out = cleaned_lines.join(" ").trim().to_string();
    if is_music && !out.is_empty() {
        let core = out.trim_matches(|c: char| c == '♪' || c == '♫' || c.is_whitespace());
        if !core.is_empty() {
            out = format!("♪ {core} ♪");
        }
    }
    if target == TargetLanguage::Urdu {
        out = normalize_urdu_subtitle(&out);
    }
    out
}

/// AI-fixes or re-translates ONE specific subtitle cue (`segments[target_idx]`) using ±2 neighboring
/// cues for seamless scene context, the pruned series bible + custom glossary, and an optional
/// user instruction (`extra_prompt`).
///
/// Returns `(fixed_translation, prompt_tokens, completion_tokens)`.
pub fn fix_single_cue_with_ai<S>(
    segments: &[TranscriptSegment],
    target_idx: usize,
    extra_prompt: Option<&str>,
    cfg: &TranslateConfig,
    cancel: Option<&AtomicBool>,
    mut on_status: S,
) -> Result<(String, u64, u64)>
where
    S: FnMut(&str),
{
    let Some(target) = segments.get(target_idx) else {
        bail!(
            "Invalid cue index {} (total cues: {}).",
            target_idx + 1,
            segments.len()
        );
    };
    let mut provider = prepare_provider(cfg)?;

    let win_start = target_idx.saturating_sub(2);
    let win_end = (target_idx + 3).min(segments.len());
    let window = &segments[win_start..win_end];
    let context_block = cfg.smart_context_block_for(window);

    let src_name = source_lang_prompt_name(cfg);
    let mut system_prompt = format!(
        "You are an expert broadcast subtitle editor & localization specialist ({genre} · {series}) translating into {lang}.\n\
         STYLE: {style}\n\
         {ctx}\n\
         STRICT OUTPUT RULES:\n\
         1. Return ONLY the single improved subtitle text in {lang}.\n\
         2. NO explanations, NO quotes, NO markdown, NO numbering, NO labels.\n\
         3. Keep the subtitle concise & broadcast-ready (natural, faithful to {src_name} & scene context).\n\
         4. If the target cue is marked [MUSIC], wrap the output in ♪ ... ♪.",
        genre = cfg.genre.label(),
        series = cfg.series.display_name(),
        lang = cfg.target.display_name(),
        style = cfg.style_guidance(),
        ctx = context_block,
    );
    system_prompt.push_str(&cfg.translation_line_guidance());

    let mut payload = String::new();
    if window.len() > 1 {
        payload
            .push_str("SURROUNDING SCENE CONTEXT (for continuity only — do NOT output these):\n");
        for (i, seg) in segments.iter().enumerate().take(win_end).skip(win_start) {
            if i == target_idx {
                payload.push_str(&format!(">>> [TARGET CUE #{:02}] <<<\n", i + 1));
                continue;
            }
            let tag = format_cue_tag(seg.is_music, seg.actor.as_deref());
            let tr_str = seg
                .translation
                .as_deref()
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .map(|t| format!("  =>  {t}"))
                .unwrap_or_default();
            payload.push_str(&format!(
                "  #{:02}{tag}: {}{tr_str}\n",
                i + 1,
                sanitize_pipe_field(&seg.text)
            ));
        }
        payload.push('\n');
    }

    let target_tag = if target.is_music { " [MUSIC ♪]" } else { "" };
    let speaker_tag = target
        .actor
        .as_deref()
        .map(str::trim)
        .filter(|a| !a.is_empty())
        .map(|a| format!(" (Speaker: {a})"))
        .unwrap_or_default();
    payload.push_str(&format!(
        "TARGET CUE #{:02}{target_tag}{speaker_tag}:\n\
         ORIGINAL (TR): {}\n",
        target_idx + 1,
        sanitize_pipe_field(&target.text)
    ));

    let cur_tr = target.translation.as_deref().map(str::trim).unwrap_or("");
    if !cur_tr.is_empty() {
        payload.push_str(&format!(
            "CURRENT TRANSLATION ({}): {}\n",
            cfg.target.short_label(),
            sanitize_pipe_field(cur_tr)
        ));
    } else {
        payload.push_str(&format!(
            "CURRENT TRANSLATION ({}): (empty — translate fresh)\n",
            cfg.target.short_label()
        ));
    }

    let extra = extra_prompt.map(str::trim).unwrap_or("");
    if !extra.is_empty() {
        payload.push_str(&format!(
            "\nUSER EXTRA INSTRUCTION (OBEY STRICTLY): {extra}\n"
        ));
    } else if !cur_tr.is_empty() {
        payload.push_str(&format!(
            "\nTASK: Fix, improve, and polish ONLY this cue's {} translation for natural phrasing, historical accuracy, and concise broadcast readability.\n",
            cfg.target.short_label()
        ));
    } else {
        payload.push_str(&format!(
            "\nTASK: Translate ONLY this cue into natural, accurate, broadcast-ready {}.\n",
            cfg.target.short_label()
        ));
    }

    on_status(&format!(
        "Fixing Cue #{:02} with {}...",
        target_idx + 1,
        cfg.model.trim()
    ));
    let raw = call_llm_batch(
        &mut provider,
        cfg,
        &system_prompt,
        &payload,
        256,
        cancel,
        Some(&mut on_status),
    )?;
    let fixed = if cfg.single_line_chars.is_some() {
        flatten_cue_line(&clean_cue_ai_output(
            &raw,
            target.is_music,
            cfg.target,
            usize::MAX,
        ))
    } else {
        clean_single_cue_ai_output(&raw, target.is_music, cfg.target)
    };
    let fixed = reviewable_ai_text(target.translation.as_deref().unwrap_or(""), fixed);
    if fixed.is_empty() || fixed == "=" {
        bail!(
            "AI returned an empty subtitle for Cue #{:02}.",
            target_idx + 1
        );
    }
    Ok((
        fixed,
        provider.total_prompt_tokens,
        provider.total_completion_tokens,
    ))
}

/// Translates all subtitle cues from Turkish into `cfg.target` in episode-context-aware batches,
/// passing a sliding window of the previous 6 translated cues + active series glossary to guarantee
/// consistent names, honorifics, and Ottoman historical tone across an entire 2.5-hour episode.
pub fn translate_segments<F>(
    segments: &[TranscriptSegment],
    cfg: &TranslateConfig,
    on_batch: F,
) -> Result<Vec<(usize, String)>>
where
    F: FnMut(usize, usize, &[(usize, String)]),
{
    translate_segments_cancellable(segments, cfg, None, on_batch)
}

pub fn translate_segments_cancellable<F>(
    segments: &[TranscriptSegment],
    cfg: &TranslateConfig,
    cancel: Option<&AtomicBool>,
    on_batch: F,
) -> Result<Vec<(usize, String)>>
where
    F: FnMut(usize, usize, &[(usize, String)]),
{
    translate_segments_with_status(segments, cfg, cancel, on_batch, |_| {})
}

pub fn translate_segments_with_status<F, S>(
    segments: &[TranscriptSegment],
    cfg: &TranslateConfig,
    cancel: Option<&AtomicBool>,
    mut on_batch: F,
    mut on_status: S,
) -> Result<Vec<(usize, String)>>
where
    F: FnMut(usize, usize, &[(usize, String)]),
    S: FnMut(&str),
{
    if segments.is_empty() {
        return Ok(Vec::new());
    }
    let mut provider = prepare_provider(cfg)?;
    let mut tm = TranslationMemory::load();

    let batches = split_into_scene_batches(segments, cfg.batch_size);
    let total = segments.len();
    let total_batches = batches.len().max(1);
    let mut all_translated: Vec<(usize, String)> = Vec::with_capacity(total);
    let mut recent_ctx: Vec<ContextCue> = Vec::with_capacity(4);
    let mut tm_hits = 0usize;

    let glossary_block = cfg.smart_context_block_for(segments);
    let src_name = source_lang_prompt_name(cfg);

    let mut system_prompt = format!(
        "Broadcast subtitle translator ({} · {} · {} -> {}).{}\n\
         Style:\n{}\n\
         Translate every `DO:` line using `PREV:`/`NEXT:` context, `[Speaker]`/`[M]` tags, and glossary (`[M]` = poetic lyrics, no ♪).\n\
         OUTPUT FORMAT (one line per cue, exact IDs, no prose): `INDEX|TRANSLATION`",
        cfg.series.display_name(),
        cfg.genre.label(),
        src_name,
        cfg.target.display_name(),
        glossary_block,
        cfg.style_guidance()
    );
    system_prompt.push_str(&cfg.translation_line_guidance());

    let mut processed_so_far = 0usize;
    for (batch_idx, chunk) in batches.iter().enumerate() {
        let chunk = *chunk;
        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            tm.save_if_dirty();
            bail!("Translation cancelled by user.");
        }

        // 2-tier zero-token resolution: Disk TM cache + within-batch exact dedupe
        let mut resolved: std::collections::HashMap<usize, String> =
            std::collections::HashMap::with_capacity(chunk.len());
        let mut send_list: Vec<(usize, bool, Option<&str>, String, Option<&str>)> = Vec::new();
        let mut dup_groups: std::collections::HashMap<String, Vec<usize>> =
            std::collections::HashMap::new();

        for s in chunk {
            let clean_src = pre_clean_source(cfg, &s.text);
            if is_trivial_non_speech(&clean_src) {
                resolved.insert(s.index, clean_src);
                continue;
            }
            let key = cfg.cache_key(ProofreadScope::Translation, s.is_music, &clean_src);
            if let Some(hit) = tm.get(&key) {
                if !hit.translation.is_empty() {
                    resolved.insert(s.index, hit.translation.clone());
                    tm_hits += 1;
                    continue;
                }
            }
            let grp = dup_groups.entry(key).or_default();
            if grp.is_empty() {
                send_list.push((s.index, s.is_music, s.actor.as_deref(), clean_src, None));
            } else {
                tm_hits += 1;
            }
            grp.push(s.index);
        }

        if !send_list.is_empty() {
            let lookahead = build_lookahead_context(segments, processed_so_far + chunk.len());
            let user_payload = format_compact_payload(&recent_ctx, &lookahead, &send_list);
            let est_out = ((send_list.len() as u32) * 36).clamp(512, 4096);
            let mut batch_status = |msg: &str| {
                let cache_note = if tm_hits > 0 {
                    format!(" · {tm_hits} cached")
                } else {
                    String::new()
                };
                on_status(&format!(
                    "Batch {}/{total_batches}{cache_note} · {msg}",
                    batch_idx + 1
                ));
            };
            let raw_content = call_llm_batch(
                &mut provider,
                cfg,
                &system_prompt,
                &user_payload,
                est_out,
                cancel,
                Some(&mut batch_status),
            )?;

            let mut parsed_map: std::collections::HashMap<usize, String> =
                std::collections::HashMap::new();
            for (idx, txt) in parse_pipe_or_json_pairs(&raw_content).with_context(|| {
                format!(
                    "Model returned unparseable translation payload: {}",
                    raw_content.chars().take(180).collect::<String>()
                )
            })? {
                let cleaned = cfg.clean_translation(&txt);
                if !cleaned.is_empty() {
                    parsed_map.insert(idx, cleaned);
                }
            }

            // Surgical retry for 1..=5 missed cues (avoids redoing the whole batch!)
            let missing: Vec<(usize, bool, Option<&str>, String, Option<&str>)> = send_list
                .iter()
                .filter(|(idx, _, _, _, _)| !parsed_map.contains_key(idx))
                .cloned()
                .collect();
            if !missing.is_empty() && missing.len() <= 5 {
                let retry_payload = format_compact_payload(&recent_ctx, &lookahead, &missing);
                if let Ok(raw_retry) = call_llm_batch(
                    &mut provider,
                    cfg,
                    &system_prompt,
                    &retry_payload,
                    512,
                    cancel,
                    None,
                ) {
                    if let Ok(items) = parse_pipe_or_json_pairs(&raw_retry) {
                        for (idx, txt) in items {
                            let cleaned = cfg.clean_translation(&txt);
                            if !cleaned.is_empty() {
                                parsed_map.insert(idx, cleaned);
                            }
                        }
                    }
                }
            }

            for (key, idxs) in dup_groups {
                let rep = idxs[0];
                if let Some(tr) = parsed_map.get(&rep).cloned() {
                    let src_tr = send_list
                        .iter()
                        .find(|(id, _, _, _, _)| *id == rep)
                        .map(|(_, _, _, t, _)| t.clone())
                        .unwrap_or_default();
                    tm.put(key, src_tr, tr.clone());
                    for id in idxs {
                        resolved.insert(id, tr.clone());
                    }
                }
            }
        }

        let mut batch_pairs = Vec::with_capacity(chunk.len());
        for seg in chunk {
            let tr_now = resolved
                .get(&seg.index)
                .cloned()
                .map(|text| reviewable_ai_text(seg.translation.as_deref().unwrap_or(""), text));
            if let Some(ref tr) = tr_now {
                batch_pairs.push((seg.index, tr.clone()));
            }
            recent_ctx.push(ContextCue {
                index: seg.index,
                music: seg.is_music,
                speaker: seg.actor.clone(),
                text: seg.text.clone(),
                translation: tr_now,
            });
        }
        if recent_ctx.len() > 4 {
            let drain_n = recent_ctx.len() - 4;
            recent_ctx.drain(0..drain_n);
        }

        all_translated.extend(batch_pairs.iter().cloned());
        processed_so_far += chunk.len();
        let done = processed_so_far.min(total);
        on_batch(done, total, &batch_pairs);
    }

    tm.save_if_dirty();
    on_status(&format!(
        "Done · {} in / {} out tok ({} total · {} cached)",
        provider.total_prompt_tokens,
        provider.total_completion_tokens,
        provider.total_prompt_tokens + provider.total_completion_tokens,
        tm_hits
    ));
    Ok(all_translated)
}

#[derive(Deserialize)]
pub(super) struct CombinedBatchItem {
    pub(super) index: usize,
    #[serde(default)]
    pub(super) original: String,
    #[serde(default)]
    pub(super) translation: String,
}

pub(super) fn parse_combined_batch_json(raw: &str) -> Result<Vec<CombinedBatchItem>> {
    if let Ok(v) = serde_json::from_str::<Vec<CombinedBatchItem>>(raw) {
        return Ok(v);
    }
    let start = raw
        .find('[')
        .ok_or_else(|| anyhow::anyhow!("No JSON array '[' found in model output"))?;
    let end = raw
        .rfind(']')
        .ok_or_else(|| anyhow::anyhow!("No JSON array ']' found in model output"))?;
    if end <= start {
        bail!("Invalid JSON array slice");
    }
    serde_json::from_str::<Vec<CombinedBatchItem>>(&raw[start..=end])
        .context("Failed to deserialize combined Fix+Translate JSON array")
}

/// Single-pass AI Proofread + Translate: fixes original Turkish ASR errors AND translates into
/// `cfg.target` in ONE combined LLM call per batch over a warm persistent session (2x faster than
/// two-pass proofreading + translation, with higher consistency across both tracks).
pub fn proofread_and_translate_segments<F, S>(
    segments: &[TranscriptSegment],
    cfg: &TranslateConfig,
    cancel: Option<&AtomicBool>,
    mut on_batch: F,
    mut on_status: S,
) -> Result<Vec<(usize, String, String)>>
where
    F: FnMut(usize, usize, &[(usize, String, String)]),
    S: FnMut(&str),
{
    if segments.is_empty() {
        return Ok(Vec::new());
    }
    let mut provider = prepare_provider(cfg)?;
    let mut tm = TranslationMemory::load();
    let batches = split_into_scene_batches(segments, cfg.batch_size);
    let total = segments.len();
    let total_batches = batches.len().max(1);
    let mut all_pairs: Vec<(usize, String, String)> = Vec::with_capacity(total);
    let mut recent_ctx: Vec<ContextCue> = Vec::with_capacity(4);
    let mut tm_hits = 0usize;

    let glossary_block = cfg.smart_context_block_for(segments);
    let src_name = source_lang_prompt_name(cfg);
    let turkish_extras = if is_turkish_mode(cfg) {
        " Ottoman names, leaked song refrains, diacritics şğüöçıİ,"
    } else {
        ""
    };

    let mut system_prompt = format!(
        "Broadcast subtitle editor & translator ({} · {} · {} -> {}).{}\n\
         Style:\n{}\n\
         For every `DO:` line (using `PREV:`/`NEXT:` context, `[Speaker]`/`[M]` tags & glossary):\n\
         1. Fix {} ASR errors (proper names,{turkish_extras} grammar, punctuation).\n\
         2. Translate the corrected source line idiomatically into {} (`[M]` = poetic lyrics, no ♪).\n\
         ULTRA-COMPACT DELTA OUTPUT (1 line per cue, exact IDs, no prose):\n\
         `INDEX|FIXED_SOURCE_OR_=|TRANSLATION`\n\
         Put `=` in column 2 whenever the source line needs NO correction (saves tokens); write fixed source ONLY when changed.",
        cfg.series.display_name(),
        cfg.genre.label(),
        src_name,
        cfg.target.display_name(),
        glossary_block,
        cfg.style_guidance(),
        src_name,
        cfg.target.display_name(),
    );
    system_prompt.push_str(cfg.source_line_guidance());
    system_prompt.push_str(&cfg.translation_line_guidance());

    let mut processed_so_far = 0usize;
    for (batch_idx, chunk) in batches.iter().enumerate() {
        let chunk = *chunk;
        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            tm.save_if_dirty();
            bail!("AI Fix + Translate cancelled by user.");
        }

        // Free local deterministic pre-pass + 2-tier TM cache & within-batch dedupe
        let mut resolved: std::collections::HashMap<usize, (String, String)> =
            std::collections::HashMap::with_capacity(chunk.len());
        let mut send_list: Vec<(usize, bool, Option<&str>, String, Option<&str>)> = Vec::new();
        let mut dup_groups: std::collections::HashMap<String, Vec<usize>> =
            std::collections::HashMap::new();
        let mut pre_orig: std::collections::HashMap<usize, String> =
            std::collections::HashMap::with_capacity(chunk.len());

        for s in chunk {
            let pre = pre_clean_source(cfg, &s.text);
            pre_orig.insert(s.index, pre.clone());
            if is_trivial_non_speech(&pre) {
                resolved.insert(s.index, (pre.clone(), pre));
                continue;
            }
            let key = cfg.cache_key(ProofreadScope::OriginalAndTranslate, s.is_music, &pre);
            if let Some(hit) = tm.get(&key) {
                if !hit.translation.is_empty() {
                    let orig = if hit.fixed_tr.is_empty() {
                        pre
                    } else {
                        hit.fixed_tr.clone()
                    };
                    resolved.insert(s.index, (orig, hit.translation.clone()));
                    tm_hits += 1;
                    continue;
                }
            }
            let grp = dup_groups.entry(key).or_default();
            if grp.is_empty() {
                send_list.push((s.index, s.is_music, s.actor.as_deref(), pre, None));
            } else {
                tm_hits += 1;
            }
            grp.push(s.index);
        }

        if !send_list.is_empty() {
            let lookahead = build_lookahead_context(segments, processed_so_far + chunk.len());
            let user_payload = format_compact_payload(&recent_ctx, &lookahead, &send_list);
            let est_out = ((send_list.len() as u32) * 44).clamp(512, 4800);
            let mut batch_status = |msg: &str| {
                let cache_note = if tm_hits > 0 {
                    format!(" · {tm_hits} cached")
                } else {
                    String::new()
                };
                on_status(&format!(
                    "Batch {}/{total_batches}{cache_note} · {msg}",
                    batch_idx + 1
                ));
            };
            let raw_content = call_llm_batch(
                &mut provider,
                cfg,
                &system_prompt,
                &user_payload,
                est_out,
                cancel,
                Some(&mut batch_status),
            )?;

            let mut parsed_map: std::collections::HashMap<usize, (String, String)> =
                std::collections::HashMap::new();
            for (idx, orig_raw, tr_raw) in
                parse_pipe_or_json_combined(&raw_content).with_context(|| {
                    format!(
                        "Model returned unparseable Fix+Translate payload: {}",
                        raw_content.chars().take(180).collect::<String>()
                    )
                })?
            {
                let base_orig = pre_orig.get(&idx).cloned().unwrap_or_default();
                let fixed_orig = if orig_raw == "=" || orig_raw.is_empty() {
                    base_orig
                } else {
                    cfg.clean_source(&orig_raw)
                };
                let tr = cfg.clean_translation(&tr_raw);
                if !tr.is_empty() {
                    parsed_map.insert(idx, (fixed_orig, tr));
                }
            }

            // Surgical retry for 1..=5 missed cues only
            let missing: Vec<(usize, bool, Option<&str>, String, Option<&str>)> = send_list
                .iter()
                .filter(|(idx, _, _, _, _)| !parsed_map.contains_key(idx))
                .cloned()
                .collect();
            if !missing.is_empty() && missing.len() <= 5 {
                let retry_payload = format_compact_payload(&recent_ctx, &lookahead, &missing);
                if let Ok(raw_retry) = call_llm_batch(
                    &mut provider,
                    cfg,
                    &system_prompt,
                    &retry_payload,
                    640,
                    cancel,
                    None,
                ) {
                    if let Ok(items) = parse_pipe_or_json_combined(&raw_retry) {
                        for (idx, orig_raw, tr_raw) in items {
                            let base_orig = pre_orig.get(&idx).cloned().unwrap_or_default();
                            let fixed_orig = if orig_raw == "=" || orig_raw.is_empty() {
                                base_orig
                            } else {
                                cfg.clean_source(&orig_raw)
                            };
                            let tr = cfg.clean_translation(&tr_raw);
                            if !tr.is_empty() {
                                parsed_map.insert(idx, (fixed_orig, tr));
                            }
                        }
                    }
                }
            }

            for (key, idxs) in dup_groups {
                let rep = idxs[0];
                if let Some((fixed_o, tr)) = parsed_map.get(&rep).cloned() {
                    tm.put(key, fixed_o.clone(), tr.clone());
                    for id in idxs {
                        resolved.insert(id, (fixed_o.clone(), tr.clone()));
                    }
                }
            }
        }

        let mut batch_triples = Vec::with_capacity(chunk.len());
        for seg in chunk {
            let (orig_now, tr_now) = resolved.get(&seg.index).cloned().unwrap_or_else(|| {
                (
                    pre_orig
                        .get(&seg.index)
                        .cloned()
                        .unwrap_or_else(|| seg.text.clone()),
                    String::new(),
                )
            });
            let orig_now = reviewable_ai_source(&seg.text, orig_now);
            let tr_now = reviewable_ai_text(seg.translation.as_deref().unwrap_or(""), tr_now);
            batch_triples.push((seg.index, orig_now.clone(), tr_now.clone()));
            recent_ctx.push(ContextCue {
                index: seg.index,
                music: seg.is_music,
                speaker: seg.actor.clone(),
                text: orig_now,
                translation: if tr_now.is_empty() {
                    None
                } else {
                    Some(tr_now)
                },
            });
        }
        if recent_ctx.len() > 4 {
            let drain_n = recent_ctx.len() - 4;
            recent_ctx.drain(0..drain_n);
        }

        all_pairs.extend(batch_triples.iter().cloned());
        processed_so_far += chunk.len();
        let done = processed_so_far.min(total);
        on_batch(done, total, &batch_triples);
    }

    tm.save_if_dirty();
    on_status(&format!(
        "Done · {} in / {} out tok ({} total · {} cached)",
        provider.total_prompt_tokens,
        provider.total_completion_tokens,
        provider.total_prompt_tokens + provider.total_completion_tokens,
        tm_hits
    ));
    Ok(all_pairs)
}
