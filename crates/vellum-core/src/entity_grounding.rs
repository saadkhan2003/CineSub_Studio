//! Zero-API-key 3-layer Entity Grounding for Movies & TV Series:
//! 1. Official Cast & Synopsis Auto-Fetch (TVmaze + English/Turkish Wikipedia)
//! 2. Fast Live Web-Snippet Grounding for brand-new/unseen character & place names
//! 3. Local Video Metadata & YouTube/TRT1 `.description` sidecar extraction

use crate::downloads::resolve_ffprobe_bin;
use crate::series_memory::ScoutedCandidate;
use anyhow::{Context, Result, bail};
use serde::Deserialize;
use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const UA: &str = "Vellum/1.0 (https://github.com/saadkhan2003/Vellum)";

/// Aggregated real-world show/movie metadata fetched from TVmaze and/or Wikipedia.
#[derive(Clone, Debug, Default)]
pub struct GroundedShowContext {
    pub title: String,
    pub sources: Vec<String>,
    pub synopsis: String,
    pub character_names: Vec<String>,
    /// Ready-to-use compact hint block for the Episode Synopsis / Cast Hint box.
    pub formatted_hint: String,
}

fn http_agent(timeout_secs: u64) -> ureq::Agent {
    crate::http::agent_builder()
        .timeout_connect(Some(Duration::from_secs(timeout_secs.min(3))))
        .timeout_global(Some(Duration::from_secs(timeout_secs)))
        .build()
        .new_agent()
}

/// Minimal RFC 3986 percent-encoding for UTF-8 query parameters (handles Turkish ğ/ş/ı/İ/ç/ö/ü).
pub fn url_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char);
            }
            b' ' => out.push_str("%20"),
            other => {
                out.push_str(&format!("%{:02X}", other));
            }
        }
    }
    out
}

/// Strips simple HTML tags & common HTML entities from TVmaze/Wikipedia snippets.
pub fn strip_html_tags(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut in_tag = false;
    for ch in raw.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    let decoded = out
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ");
    decoded.split_whitespace().collect::<Vec<_>>().join(" ")
}

// ─── Layer 1: Official Cast & Synopsis Auto-Fetch (TVmaze + Wikipedia) ───────

#[derive(Deserialize)]
struct TvMazeShow {
    #[serde(default)]
    name: String,
    #[serde(default)]
    summary: Option<String>,
    #[serde(rename = "_embedded", default)]
    embedded: Option<TvMazeEmbedded>,
}

#[derive(Deserialize)]
struct TvMazeEmbedded {
    #[serde(default)]
    cast: Vec<TvMazeCastItem>,
}

#[derive(Deserialize)]
struct TvMazeCastItem {
    #[serde(default)]
    character: Option<TvMazeCharacter>,
}

#[derive(Deserialize)]
struct TvMazeCharacter {
    #[serde(default)]
    name: String,
}

pub(crate) fn parse_tvmaze_show_json(raw: &str) -> Result<(String, String, Vec<String>)> {
    let show: TvMazeShow = serde_json::from_str(raw).context("Invalid TVmaze JSON")?;
    let title = show.name.trim().to_string();
    let summary = show
        .summary
        .as_deref()
        .map(strip_html_tags)
        .unwrap_or_default();
    let mut chars = BTreeSet::new();
    if let Some(emb) = show.embedded {
        for item in emb.cast {
            if let Some(ch) = item.character {
                let n = ch.name.trim();
                if !n.is_empty() && n.len() <= 48 {
                    chars.insert(n.to_string());
                }
            }
        }
    }
    Ok((title, summary, chars.into_iter().collect()))
}

#[derive(Deserialize)]
struct WikiSearchResp {
    #[serde(default)]
    query: Option<WikiSearchQuery>,
}

#[derive(Deserialize)]
struct WikiSearchQuery {
    #[serde(default)]
    search: Vec<WikiSearchHit>,
}

#[derive(Deserialize)]
struct WikiSearchHit {
    #[serde(default)]
    title: String,
    #[serde(default)]
    snippet: String,
}

pub(crate) fn parse_wiki_search_json(raw: &str) -> Vec<(String, String)> {
    let Ok(parsed) = serde_json::from_str::<WikiSearchResp>(raw) else {
        return Vec::new();
    };
    parsed
        .query
        .map(|q| {
            q.search
                .into_iter()
                .map(|h| (h.title.trim().to_string(), strip_html_tags(&h.snippet)))
                .filter(|(t, _)| !t.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

#[derive(Deserialize)]
struct WikiSummaryResp {
    #[serde(default)]
    title: String,
    #[serde(default)]
    extract: String,
}

fn fetch_wiki_summary(agent: &ureq::Agent, lang: &str, query: &str) -> Option<(String, String)> {
    let search_url = format!(
        "https://{lang}.wikipedia.org/w/api.php?action=query&list=search&srsearch={}&srlimit=1&utf8=1&format=json",
        url_encode(query)
    );
    let mut resp = agent
        .get(&search_url)
        .header("User-Agent", UA)
        .call()
        .ok()?;
    let body = resp.body_mut().read_to_string().ok()?;
    let hits = parse_wiki_search_json(&body);
    let (page_title, _) = hits.into_iter().next()?;

    let sum_url = format!(
        "https://{lang}.wikipedia.org/api/rest_v1/page/summary/{}",
        url_encode(&page_title.replace(' ', "_"))
    );
    let mut sum_resp = agent.get(&sum_url).header("User-Agent", UA).call().ok()?;
    let sum_body = sum_resp.body_mut().read_to_string().ok()?;
    let sum: WikiSummaryResp = serde_json::from_str(&sum_body).ok()?;
    let clean = strip_html_tags(&sum.extract);
    if clean.is_empty() {
        return None;
    }
    Some((
        if sum.title.is_empty() {
            page_title
        } else {
            sum.title
        },
        clean,
    ))
}

/// Fetches official cast names & show/movie overview using free zero-API-key sources
/// (TVmaze + English & source-language Wikipedia) **in parallel** with a tight 5s timeout.
pub fn fetch_official_cast_and_synopsis(title_query: &str) -> Result<GroundedShowContext> {
    fetch_official_cast_and_synopsis_for_lang(title_query, "tr", None)
}

/// Parallel, cancellable official cast & synopsis fetch (TVmaze + EN Wikipedia + optional local Wikipedia).
pub fn fetch_official_cast_and_synopsis_for_lang(
    title_query: &str,
    secondary_wiki_lang: &str,
    cancel_flag: Option<&AtomicBool>,
) -> Result<GroundedShowContext> {
    let q = title_query.trim();
    if q.is_empty() {
        bail!(
            "Enter a movie or TV series title first (e.g. 'Mehmed: Fetihler Sultanı' or 'Inception')."
        );
    }
    if cancel_flag.is_some_and(|f| f.load(Ordering::Relaxed)) {
        bail!("Cast fetch cancelled by user.");
    }

    let sec_lang = secondary_wiki_lang.trim().to_ascii_lowercase();
    let fetch_sec = !sec_lang.is_empty() && sec_lang != "en";

    // Run TVmaze, EN Wikipedia, and Secondary Wikipedia IN PARALLEL (~0.5–1.5s typical, 5s hard cap)
    let (tvmaze_res, en_wiki_res, sec_wiki_res) = std::thread::scope(|scope| {
        let h_tv = scope.spawn(|| {
            if cancel_flag.is_some_and(|f| f.load(Ordering::Relaxed)) {
                return None;
            }
            let agent = http_agent(5);
            let tvmaze_url = format!(
                "https://api.tvmaze.com/singlesearch/shows?q={}&embed=cast",
                url_encode(q)
            );
            let mut resp = agent
                .get(&tvmaze_url)
                .header("User-Agent", UA)
                .call()
                .ok()?;
            let raw = resp.body_mut().read_to_string().ok()?;
            parse_tvmaze_show_json(&raw).ok()
        });
        let h_en = scope.spawn(|| {
            if cancel_flag.is_some_and(|f| f.load(Ordering::Relaxed)) {
                return None;
            }
            let agent = http_agent(5);
            fetch_wiki_summary(&agent, "en", q)
        });
        let h_sec = scope.spawn(|| {
            if !fetch_sec || cancel_flag.is_some_and(|f| f.load(Ordering::Relaxed)) {
                return None;
            }
            let agent = http_agent(5);
            fetch_wiki_summary(&agent, &sec_lang, q)
        });
        (
            h_tv.join().ok().flatten(),
            h_en.join().ok().flatten(),
            h_sec.join().ok().flatten(),
        )
    });

    if cancel_flag.is_some_and(|f| f.load(Ordering::Relaxed)) {
        bail!("Cast fetch cancelled by user.");
    }

    let mut ctx = GroundedShowContext {
        title: q.to_string(),
        ..Default::default()
    };
    let mut char_set = BTreeSet::new();

    if let Some((name, summary, chars)) = tvmaze_res {
        if !name.is_empty() {
            ctx.title = name;
        }
        if !summary.is_empty() {
            ctx.synopsis = summary;
        }
        for c in chars {
            char_set.insert(c);
        }
        ctx.sources.push("TVmaze".to_string());
    }

    if let Some((wtitle, extract)) = en_wiki_res {
        if ctx.sources.is_empty() {
            ctx.title = wtitle;
        }
        if ctx.synopsis.is_empty() {
            ctx.synopsis = extract;
        } else if !extract.is_empty() {
            ctx.synopsis.push('\n');
            ctx.synopsis
                .push_str(&extract.chars().take(360).collect::<String>());
        }
        ctx.sources.push("Wikipedia (EN)".to_string());
    }

    if let Some((_sec_title, sec_extract)) = sec_wiki_res {
        if !sec_extract.is_empty() {
            if !ctx.synopsis.is_empty() {
                ctx.synopsis.push('\n');
            }
            ctx.synopsis
                .push_str(&sec_extract.chars().take(360).collect::<String>());
            ctx.sources
                .push(format!("Wikipedia ({})", sec_lang.to_ascii_uppercase()));
        }
    }

    if ctx.sources.is_empty() {
        bail!(
            "No official TVmaze or Wikipedia entry found for \"{q}\". Try a shorter title or paste a synopsis manually."
        );
    }

    ctx.character_names = char_set.into_iter().collect();

    let mut hint = format!("Title: {} ({})\n", ctx.title, ctx.sources.join(" + "));
    if !ctx.character_names.is_empty() {
        let preview: Vec<&str> = ctx
            .character_names
            .iter()
            .take(45)
            .map(String::as_str)
            .collect();
        hint.push_str("Official Cast Characters: ");
        hint.push_str(&preview.join(", "));
        hint.push('\n');
    }
    if !ctx.synopsis.is_empty() {
        hint.push_str("Synopsis: ");
        hint.push_str(&ctx.synopsis.chars().take(700).collect::<String>());
    }
    ctx.formatted_hint = hint.trim().to_string();
    Ok(ctx)
}

// ─── Layer 2: Live Web-Snippet Grounding for Brand-New / Unseen Names ────────

#[derive(Deserialize)]
struct DdgResp {
    #[serde(rename = "Heading", default)]
    heading: String,
    #[serde(rename = "AbstractText", default)]
    abstract_text: String,
    #[serde(rename = "RelatedTopics", default)]
    related_topics: Vec<DdgTopic>,
}

#[derive(Deserialize)]
struct DdgTopic {
    #[serde(rename = "Text", default)]
    text: String,
}

pub(crate) fn parse_ddg_instant_json(raw: &str) -> Option<String> {
    let d: DdgResp = serde_json::from_str(raw).ok()?;
    let abs = strip_html_tags(&d.abstract_text);
    if !abs.is_empty() {
        let head = d.heading.trim();
        let snippet = abs.chars().take(180).collect::<String>();
        return Some(if head.is_empty() {
            snippet
        } else {
            format!("{head}: {snippet}")
        });
    }
    for t in d.related_topics {
        let txt = strip_html_tags(&t.text);
        if !txt.is_empty() {
            return Some(txt.chars().take(180).collect());
        }
    }
    None
}

/// Runs fast, zero-API-key web grounding using the active source language's Wikipedia first
/// (e.g. `ja`, `ko`, `tr`, `es`, `en`), then EN Wikipedia fallback, then DuckDuckGo Instant Answer.
pub fn ground_unknown_candidates_web(
    series_title: &str,
    candidates: &[ScoutedCandidate],
    max_queries: usize,
) -> HashMap<String, String> {
    ground_unknown_candidates_web_for_lang(series_title, "en", candidates, max_queries)
}

pub fn ground_unknown_candidates_web_for_lang(
    series_title: &str,
    primary_wiki_lang: &str,
    candidates: &[ScoutedCandidate],
    max_queries: usize,
) -> HashMap<String, String> {
    let mut grounded = HashMap::new();
    if candidates.is_empty() || max_queries == 0 {
        return grounded;
    }

    let agent = http_agent(4);
    let clean_series = series_title.trim();
    let primary = primary_wiki_lang.trim();
    let mut queried = 0usize;

    for cand in candidates {
        if queried >= max_queries {
            break;
        }
        if cand.fuzzy_match_known.is_some() {
            continue;
        }
        let term = cand.raw_term.trim();
        if term.len() < 3 {
            continue;
        }
        queried += 1;

        let scoped_q = if clean_series.is_empty()
            || clean_series.eq_ignore_ascii_case("Custom / No Glossary")
            || clean_series.eq_ignore_ascii_case("Hollywood / Modern Cinema")
        {
            term.to_string()
        } else {
            format!("{term} {clean_series}")
        };

        // 1. Primary source-language Wikipedia (e.g. TR for Turkish, JA for Anime, KO for K-Drama, EN for Hollywood)
        if !primary.is_empty() && primary != "en" {
            let tag = primary.to_ascii_uppercase();
            if let Some(snip) = wiki_top_snippet(&agent, primary, &scoped_q)
                .or_else(|| wiki_top_snippet(&agent, primary, term))
            {
                grounded.insert(term.to_string(), format!("[{tag}-Wiki] {snip}"));
                continue;
            }
        }

        // 2. English Wikipedia (global coverage for Hollywood movies, international TV, history)
        if let Some(snip) = wiki_top_snippet(&agent, "en", &scoped_q)
            .or_else(|| wiki_top_snippet(&agent, "en", term))
        {
            grounded.insert(term.to_string(), format!("[EN-Wiki] {snip}"));
            continue;
        }

        // 3. DuckDuckGo Instant Answer API (zero-key fallback)
        let ddg_url = format!(
            "https://api.duckduckgo.com/?q={}&format=json&no_html=1&skip_disambig=1",
            url_encode(&scoped_q)
        );
        if let Ok(mut resp) = agent.get(&ddg_url).header("User-Agent", UA).call() {
            if let Ok(body) = resp.body_mut().read_to_string() {
                if let Some(snip) = parse_ddg_instant_json(&body) {
                    grounded.insert(term.to_string(), format!("[Web] {snip}"));
                }
            }
        }
    }

    grounded
}

fn wiki_top_snippet(agent: &ureq::Agent, lang: &str, query: &str) -> Option<String> {
    let url = format!(
        "https://{lang}.wikipedia.org/w/api.php?action=query&list=search&srsearch={}&srlimit=1&utf8=1&format=json",
        url_encode(query)
    );
    let mut resp = agent.get(&url).header("User-Agent", UA).call().ok()?;
    let body = resp.body_mut().read_to_string().ok()?;
    let (title, snippet) = parse_wiki_search_json(&body).into_iter().next()?;
    let trimmed = snippet.chars().take(160).collect::<String>();
    if trimmed.is_empty() {
        Some(title)
    } else {
        Some(format!("{title}: {trimmed}"))
    }
}

// ─── Layer 3: Local Video Metadata & YouTube/TRT1 `.description` Extractor ───

/// Extracts episode description / title hints from either a sibling `.description` file
/// (auto-saved by `yt-dlp --write-description`) or embedded MP4/MKV metadata tags via `ffprobe`.
pub fn extract_media_metadata_hint(media_path: &Path) -> Option<String> {
    // 1. Check sibling `<stem>.description` (written automatically by yt-dlp downloads!)
    let desc_sidecar = media_path.with_extension("description");
    if let Ok(raw) = std::fs::read_to_string(&desc_sidecar) {
        let cleaned = clean_description_hint(&raw);
        if !cleaned.is_empty() {
            return Some(cleaned);
        }
    }

    // 2. Fallback: read embedded `title`, `description`, `comment`, `synopsis` tags via ffprobe
    let ffprobe = resolve_ffprobe_bin();
    let out = Command::new(ffprobe)
        .args([
            "-v",
            "quiet",
            "-show_entries",
            "format_tags=title,description,comment,synopsis",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(media_path)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let raw = String::from_utf8_lossy(&out.stdout);
    let cleaned = clean_description_hint(&raw);
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned)
    }
}

pub(crate) fn clean_description_hint(raw: &str) -> String {
    let lines: Vec<&str> = raw
        .lines()
        .map(str::trim)
        .filter(|l| {
            !l.is_empty()
                && !l.starts_with("http://")
                && !l.starts_with("https://")
                && !l.starts_with('#')
        })
        .take(12)
        .collect();
    let joined = lines.join(" · ");
    joined.chars().take(700).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_grounding_parsers_and_description_sidecar() {
        assert_eq!(
            strip_html_tags("<p><b>Sultan Mehmed</b> &amp; Zağanos</p>"),
            "Sultan Mehmed & Zağanos"
        );
        assert_eq!(url_encode("Mehmed: Fetihler"), "Mehmed%3A%20Fetihler");

        let tvmaze = r#"{
            "name": "Mehmed: Fetihler Sultanı",
            "summary": "<p>Epic life of <b>Sultan Mehmed II</b>.</p>",
            "_embedded": {
                "cast": [
                    {"character": {"name": "Sultan Mehmed"}},
                    {"character": {"name": "Çandarlı Halil Paşa"}}
                ]
            }
        }"#;
        let (title, sum, chars) = parse_tvmaze_show_json(tvmaze).unwrap();
        assert_eq!(title, "Mehmed: Fetihler Sultanı");
        assert!(sum.contains("Sultan Mehmed II"));
        assert!(chars.contains(&"Çandarlı Halil Paşa".to_string()));

        let wiki = r#"{"query":{"search":[{"title":"Zağanos Paşa","snippet":"<span class=\"searchmatch\">Zağanos</span> Paşa Osmanlı veziriazamı."}]}}"#;
        let hits = parse_wiki_search_json(wiki);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].0, "Zağanos Paşa");
        assert!(hits[0].1.contains("Osmanlı veziriazamı"));

        let ddg = r#"{"Heading":"Kastamonu Castle","AbstractText":"A historic fortress in northern Turkey.","RelatedTopics":[]}"#;
        let snip = parse_ddg_instant_json(ddg).unwrap();
        assert!(snip.contains("Kastamonu Castle"));

        let tmp_dir = std::env::temp_dir().join(format!("vellum_ground_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&tmp_dir);
        let vid = tmp_dir.join("ep97.mp4");
        let desc = tmp_dir.join("ep97.description");
        std::fs::write(
            &desc,
            "https://trt1.com.tr\n#Mehmed\nİsfendiyar Bey ve Kastamonu Kalesi kuşatması.\n",
        )
        .unwrap();
        let extracted = extract_media_metadata_hint(&vid).unwrap();
        assert!(extracted.contains("İsfendiyar Bey"));
        assert!(!extracted.contains("https://"));
        let _ = std::fs::remove_dir_all(&tmp_dir);
    }
}
