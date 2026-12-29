use super::cache::normalize_urdu_subtitle;
use super::config::TranslateConfig;
use super::transport::{call_llm_batch, prepare_provider};
use crate::series_memory::{EntityKind, LearnedEntity, ScoutedCandidate};
use anyhow::Result;
use std::sync::atomic::AtomicBool;

/// Stage 2 (1-Shot Low-Token AI Entity Scout):
/// Resolves newly discovered character names, places, forts, historical titles, and Whisper ASR
/// misspellings into canonical Turkish + exact Urdu Nastaleeq + English + gender + 1-line role note.
/// Uses ~250–400 tokens total via the user's active ACP / Codex / OpenCode / API / Ollama provider!
pub fn resolve_entities_with_ai(
    candidates: &[ScoutedCandidate],
    cfg: &TranslateConfig,
    episode_synopsis: &str,
    cancel: Option<&AtomicBool>,
    mut on_status: impl FnMut(&str),
) -> Result<Vec<LearnedEntity>> {
    if candidates.is_empty() {
        return Ok(Vec::new());
    }
    let mut provider = prepare_provider(cfg)?;
    let series_name = cfg.series.display_name();

    let system_prompt = format!(
        "You are a Turkish historical drama localization specialist for \"{series_name}\".\n\
         Analyze candidate unknown names, places, titles, or Whisper ASR misspellings from a new episode.\n\
         For EACH candidate, output EXACTLY ONE pipe-delimited line (no headers, no markdown, no extra commentary):\n\
         RAW|KIND|CANONICAL_TR|URDU|ENGLISH|GENDER|NOTE\n\
         Rules:\n\
         - KIND must be one of: Person, Place, Title, Term, AsrTypo\n\
         - CANONICAL_TR: exact authentic Turkish spelling (fix any Whisper ASR typo!)\n\
         - URDU: authentic Pakistani Urdu Nastaleeq spelling (proper ک/ی/ے, ZERO Devanagari, ZERO Latin)\n\
         - ENGLISH: clean standard English transliteration\n\
         - GENDER: M (male person), F (female person), or - (place/title/term)\n\
         - NOTE: 3–8 word context role (e.g. 'Ottoman grand vizier' or 'Fortress in Anatolia')\n\
         - Skip ordinary non-entity Turkish words by omitting them."
    );

    let mut payload = String::new();
    let syn = episode_synopsis.trim();
    if !syn.is_empty() {
        payload.push_str("Episode Synopsis / Cast Hint:\n");
        payload.push_str(&syn.chars().take(600).collect::<String>());
        payload.push_str("\n\n");
    }
    payload.push_str("Candidates to resolve:\n");
    for (idx, c) in candidates.iter().take(24).enumerate() {
        let hint = c
            .fuzzy_match_known
            .as_deref()
            .map(|k| format!(" [possible ASR typo of: {k}]"))
            .unwrap_or_default();
        payload.push_str(&format!(
            "{}. {}{} (×{}) — context: \"{}\"\n",
            idx + 1,
            c.raw_term,
            hint,
            c.occurrences,
            c.sample_context.replace('\n', " ")
        ));
    }

    on_status("AI Entity Scout: resolving new characters, places & ASR typos...");
    let raw_reply = call_llm_batch(
        &mut provider,
        cfg,
        &system_prompt,
        &payload,
        700,
        cancel,
        Some(&mut on_status),
    )?;

    let mut results = parse_entity_scout_reply(&raw_reply, candidates);
    // Fallback: if LLM returned nothing parseable, still surface local heuristic candidates cleanly
    if results.is_empty() {
        for c in candidates {
            results.push(LearnedEntity {
                canonical_tr: c
                    .fuzzy_match_known
                    .clone()
                    .unwrap_or_else(|| c.raw_term.clone()),
                aliases_tr: if c.fuzzy_match_known.is_some() {
                    vec![c.raw_term.clone()]
                } else {
                    Vec::new()
                },
                urdu: String::new(),
                english: c.raw_term.clone(),
                kind: c.likely_kind,
                gender: String::new(),
                note: c.sample_context.chars().take(64).collect(),
                occurrences: c.occurrences,
            });
        }
    }
    Ok(results)
}

pub(crate) fn parse_entity_scout_reply(
    raw: &str,
    candidates: &[ScoutedCandidate],
) -> Vec<LearnedEntity> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let trimmed = line
            .trim()
            .trim_start_matches('-')
            .trim_start_matches('*')
            .trim();
        if trimmed.is_empty() || trimmed.starts_with("```") || trimmed.starts_with("RAW|") {
            continue;
        }
        let parts: Vec<&str> = trimmed.split('|').map(str::trim).collect();
        if parts.len() < 5 {
            continue;
        }
        let raw_term = parts[0].trim_matches('"').to_string();
        let kind = EntityKind::from_token(parts[1]);
        let canon = parts[2].trim_matches('"').to_string();
        if canon.is_empty() {
            continue;
        }
        let urdu = normalize_urdu_subtitle(parts[3].trim_matches('"'));
        let english = parts[4].trim_matches('"').to_string();
        let gender_raw = parts.get(5).copied().unwrap_or("").trim().to_ascii_uppercase();
        let gender = if gender_raw == "M" || gender_raw == "F" {
            gender_raw
        } else {
            String::new()
        };
        let note = parts.get(6).copied().unwrap_or("").trim().to_string();

        let occ = candidates
            .iter()
            .find(|c| {
                c.raw_term.eq_ignore_ascii_case(&raw_term)
                    || c.raw_term.eq_ignore_ascii_case(&canon)
            })
            .map(|c| c.occurrences)
            .unwrap_or(1);

        let mut aliases_tr = Vec::new();
        if !raw_term.is_empty() && !raw_term.eq_ignore_ascii_case(&canon) {
            aliases_tr.push(raw_term);
        }

        out.push(LearnedEntity {
            canonical_tr: canon,
            aliases_tr,
            urdu,
            english,
            kind,
            gender,
            note,
            occurrences: occ,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_entity_scout_reply_and_urdu_normalization() {
        let cands = vec![
            ScoutedCandidate {
                raw_term: "Zaganus".into(),
                occurrences: 4,
                sample_context: "Zaganus geldi".into(),
                fuzzy_match_known: Some("Zağanos Paşa".into()),
                likely_kind: EntityKind::AsrTypo,
            },
            ScoutedCandidate {
                raw_term: "Belgrad Kalesi".into(),
                occurrences: 3,
                sample_context: "Belgrad Kalesi düştü".into(),
                fuzzy_match_known: None,
                likely_kind: EntityKind::Place,
            },
        ];

        // Includes markdown fence, header line, Arabic kaf/yeh that must normalize to Urdu ک/ی
        let reply = "\
```
RAW|KIND|CANONICAL_TR|URDU|ENGLISH|GENDER|NOTE
- Zaganus|AsrTypo|Zağanos Paşa|زاغانوس پاشا|Zaganos Pasha|M|Ottoman grand vizier
* Belgrad Kalesi|Place|Belgrad Kalesi|بلغراد قلعه كا يادگار|Belgrade Fortress|-|Danube fortress
```";

        let parsed = parse_entity_scout_reply(reply, &cands);
        assert_eq!(parsed.len(), 2);

        assert_eq!(parsed[0].canonical_tr, "Zağanos Paşa");
        assert_eq!(parsed[0].aliases_tr, vec!["Zaganus".to_string()]);
        assert_eq!(parsed[0].kind, EntityKind::AsrTypo);
        assert_eq!(parsed[0].gender, "M");
        assert_eq!(parsed[0].occurrences, 4);

        assert_eq!(parsed[1].canonical_tr, "Belgrad Kalesi");
        assert!(parsed[1].aliases_tr.is_empty());
        assert_eq!(parsed[1].kind, EntityKind::Place);
        assert_eq!(parsed[1].gender, "");
        assert!(
            parsed[1].urdu.contains('ک') && parsed[1].urdu.contains('ی'),
            "expected Arabic kaf/yeh to normalize to Urdu Nastaleeq: {}",
            parsed[1].urdu
        );
    }
}
