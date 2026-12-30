use super::cache::normalize_urdu_subtitle;
use super::config::TranslateConfig;
use super::transport::{call_llm_batch, prepare_provider};
use crate::entity_grounding::ground_unknown_candidates_web_for_lang;
use crate::series_memory::{EntityKind, LearnedEntity, ScoutedCandidate};
use anyhow::Result;
use std::collections::HashMap;
use std::sync::atomic::AtomicBool;

/// Stage 2 (1-Shot Low-Token AI Entity Scout with optional zero-key live Web Grounding):
/// Resolves newly discovered character names, places, forts, historical titles, and Whisper ASR
/// misspellings into canonical source spelling + exact Urdu Nastaleeq + English + gender + note.
pub fn resolve_entities_with_ai(
    candidates: &[ScoutedCandidate],
    cfg: &TranslateConfig,
    episode_synopsis: &str,
    cancel: Option<&AtomicBool>,
    on_status: impl FnMut(&str),
) -> Result<Vec<LearnedEntity>> {
    resolve_entities_with_grounding(candidates, cfg, episode_synopsis, true, cancel, on_status)
}

pub fn resolve_entities_with_grounding(
    candidates: &[ScoutedCandidate],
    cfg: &TranslateConfig,
    episode_synopsis: &str,
    web_grounding: bool,
    cancel: Option<&AtomicBool>,
    mut on_status: impl FnMut(&str),
) -> Result<Vec<LearnedEntity>> {
    if candidates.is_empty() {
        return Ok(Vec::new());
    }
    let series_name = cfg.series.display_name();

    let web_snippets = if web_grounding {
        let wiki_lang = cfg.source_lang.wiki_subdomain();
        on_status("Web Grounding: verifying unknown names & places (Wikipedia / Web)...");
        ground_unknown_candidates_web_for_lang(series_name, wiki_lang, candidates, 8)
    } else {
        HashMap::new()
    };

    let mut provider = prepare_provider(cfg)?;

    let target_name = cfg.target.display_name();
    let target_code = cfg.target.code();
    let target_col_rule = if target_code == "ur" {
        "TARGET: authentic Pakistani Urdu Nastaleeq spelling (proper ک/ی/ے, ZERO Devanagari, ZERO Latin)".to_string()
    } else {
        format!("TARGET: exact natural canonical spelling/transliteration in {target_name}")
    };

    let system_prompt = format!(
        "You are a film & TV localization specialist for \"{series_name}\".\n\
         Analyze candidate unknown names, places, titles, or Whisper ASR misspellings from a new episode.\n\
         For EACH candidate, output EXACTLY ONE pipe-delimited line (no headers, no markdown, no extra commentary):\n\
         RAW|KIND|CANONICAL_SRC|TARGET|ENGLISH|GENDER|NOTE\n\
         Rules:\n\
         - KIND must be one of: Person, Place, Title, Term, AsrTypo\n\
         - CANONICAL_SRC: exact authentic original spelling (use any [Web Grounding] or Synopsis spelling; fix Whisper ASR typos!)\n\
         - {target_col_rule}\n\
         - ENGLISH: clean standard English transliteration\n\
         - GENDER: M (male person), F (female person), or - (place/title/term)\n\
         - NOTE: 3–8 word context role (e.g. 'Lead detective', 'Coastal capital city', or 'Historical commander')\n\
         - Skip ordinary non-entity words by omitting them."
    );

    let mut payload = String::new();
    let syn = episode_synopsis.trim();
    if !syn.is_empty() {
        payload.push_str("Episode Synopsis / Official Cast Hint:\n");
        payload.push_str(&syn.chars().take(900).collect::<String>());
        payload.push_str("\n\n");
    }
    payload.push_str("Candidates to resolve:\n");
    for (idx, c) in candidates.iter().take(24).enumerate() {
        let hint = c
            .fuzzy_match_known
            .as_deref()
            .map(|k| format!(" [possible ASR typo of: {k}]"))
            .unwrap_or_default();
        let web_ctx = web_snippets
            .get(c.raw_term.trim())
            .map(|s| format!(" | Web Grounding: {s}"))
            .unwrap_or_default();
        payload.push_str(&format!(
            "{}. {}{} (×{}) — context: \"{}\"{}\n",
            idx + 1,
            c.raw_term,
            hint,
            c.occurrences,
            c.sample_context.replace('\n', " "),
            web_ctx,
        ));
    }

    on_status("AI Entity Scout: resolving new characters, places & ASR typos...");
    let raw_reply = call_llm_batch(
        &mut provider,
        cfg,
        &system_prompt,
        &payload,
        850,
        cancel,
        Some(&mut on_status),
    )?;

    let mut results = parse_entity_scout_reply_for_lang(&raw_reply, candidates, target_code);
    apply_grounding_confidence(&mut results, candidates, syn, &web_snippets);

    // Fallback: if LLM returned nothing parseable, still surface local heuristic candidates cleanly
    if results.is_empty() {
        for c in candidates {
            let grounded = web_snippets.contains_key(c.raw_term.trim());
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
                translations: std::collections::BTreeMap::new(),
                kind: c.likely_kind,
                gender: String::new(),
                note: c.sample_context.chars().take(64).collect(),
                occurrences: c.occurrences,
                needs_review: !grounded && c.fuzzy_match_known.is_none(),
                source_note: if grounded {
                    "Web Verified".into()
                } else if c.fuzzy_match_known.is_some() {
                    "ASR Fuzzy".into()
                } else {
                    "Local Scan".into()
                },
            });
        }
    }
    Ok(results)
}

pub(crate) fn apply_grounding_confidence(
    entities: &mut [LearnedEntity],
    candidates: &[ScoutedCandidate],
    synopsis: &str,
    web_snippets: &HashMap<String, String>,
) {
    let syn_low = synopsis.to_lowercase();
    for ent in entities.iter_mut() {
        let matched_cand = candidates.iter().find(|c| {
            c.raw_term.eq_ignore_ascii_case(&ent.canonical_tr)
                || ent
                    .aliases_tr
                    .iter()
                    .any(|a| a.eq_ignore_ascii_case(&c.raw_term))
        });
        let web_hit = web_snippets.contains_key(ent.canonical_tr.trim())
            || matched_cand.is_some_and(|c| web_snippets.contains_key(c.raw_term.trim()));
        let syn_hit = !syn_low.is_empty()
            && (syn_low.contains(&ent.canonical_tr.to_lowercase())
                || (!ent.english.is_empty() && syn_low.contains(&ent.english.to_lowercase())));
        let fuzzy_hit = matched_cand.is_some_and(|c| c.fuzzy_match_known.is_some());

        if web_hit {
            ent.source_note = "Web Verified".to_string();
            ent.needs_review = false;
        } else if syn_hit {
            ent.source_note = "Cast Hint".to_string();
            ent.needs_review = false;
        } else if fuzzy_hit {
            ent.source_note = "ASR Fuzzy".to_string();
            ent.needs_review = false;
        } else {
            ent.source_note = "AI Inferred".to_string();
            // Flag low-occurrence unseen names so the user can double-check in 5 seconds!
            ent.needs_review = ent.occurrences <= 2;
        }
    }
}

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn parse_entity_scout_reply(
    raw: &str,
    candidates: &[ScoutedCandidate],
) -> Vec<LearnedEntity> {
    parse_entity_scout_reply_for_lang(raw, candidates, "ur")
}

pub(crate) fn parse_entity_scout_reply_for_lang(
    raw: &str,
    candidates: &[ScoutedCandidate],
    target_code: &str,
) -> Vec<LearnedEntity> {
    let code = target_code.trim().to_ascii_lowercase();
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
        let raw_target = parts[3].trim_matches('"');
        let english = parts[4].trim_matches('"').to_string();
        let mut translations = std::collections::BTreeMap::new();
        let urdu = if code == "ur" {
            let norm = normalize_urdu_subtitle(raw_target);
            if !norm.is_empty() {
                translations.insert("ur".to_string(), norm.clone());
            }
            norm
        } else {
            if !raw_target.trim().is_empty() && !code.is_empty() {
                translations.insert(code.clone(), raw_target.trim().to_string());
            }
            String::new()
        };
        if !english.trim().is_empty() {
            translations.insert("en".to_string(), english.trim().to_string());
        }
        let gender_raw = parts
            .get(5)
            .copied()
            .unwrap_or("")
            .trim()
            .to_ascii_uppercase();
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
            translations,
            kind,
            gender,
            note,
            occurrences: occ,
            needs_review: false,
            source_note: String::new(),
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

    #[test]
    fn test_parse_entity_scout_reply_multilang() {
        let cands = vec![ScoutedCandidate {
            raw_term: "Kurokawa".into(),
            occurrences: 5,
            sample_context: "Kurokawa arrived at dawn.".into(),
            fuzzy_match_known: None,
            likely_kind: EntityKind::Person,
        }];
        let reply = "Kurokawa|Person|Kurokawa|黒川|Kurokawa|M|Lead detective";
        let parsed = parse_entity_scout_reply_for_lang(reply, &cands, "ja");
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].target_spelling("ja"), "黒川");
        assert_eq!(parsed[0].target_spelling("en"), "Kurokawa");
        assert_eq!(
            parsed[0].translations.get("ja").map(|s| s.as_str()),
            Some("黒川")
        );
    }
}
