use super::TranscriptSegment;
use anyhow::{Context, Result};
use std::path::Path;

pub fn parse_any_subtitle(path: &Path) -> Result<Vec<TranscriptSegment>> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    match ext.as_str() {
        "ass" | "ssa" => parse_ass(path),
        "sbv" => parse_sbv(path),
        "sub" => parse_microdvd(path, 25.0),
        "ttml" | "xml" | "dfxp" => parse_ttml(path),
        "csv" => parse_csv(path),
        "txt" => parse_plain_text(path),
        _ => parse_srt(path),
    }
}

/// Parses SubStation Alpha (`.ass` / `.ssa`) Dialogue lines (preserving Actor names & `♪` music).
pub fn parse_ass(path: &Path) -> Result<Vec<TranscriptSegment>> {
    let content = std::fs::read_to_string(path)
        .with_context(|| format!("Failed to read ASS file: {}", path.display()))?;
    let mut out = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim();
        let Some(rest) = trimmed.strip_prefix("Dialogue:") else {
            continue;
        };
        let parts: Vec<&str> = rest.splitn(10, ',').collect();
        if parts.len() < 10 {
            continue;
        }
        let (Some(start_ms), Some(end_ms)) =
            (parse_ass_ts(parts[1].trim()), parse_ass_ts(parts[2].trim()))
        else {
            continue;
        };
        if parts[3].trim().eq_ignore_ascii_case("Box") && parts[9].contains("\\p1") {
            continue;
        }
        let style = parts[3].trim().to_lowercase();
        let actor_raw = parts[4].trim();
        let actor = if actor_raw.is_empty() {
            None
        } else {
            Some(actor_raw.to_string())
        };
        let raw_text = strip_ass_tags(parts[9].trim())
            .replace("\\N", " ")
            .replace("\\n", " ");
        let is_music = raw_text.contains('♪') || style.contains("music") || style.contains("lyric");
        let clean = raw_text.trim_matches(|c| c == '♪' || c == ' ').to_string();
        if clean.is_empty() {
            continue;
        }
        out.push(TranscriptSegment {
            index: out.len() + 1,
            start_ms,
            end_ms,
            text: clean,
            translation: None,
            actor,
            is_music,
            no_speech_prob: 0.0,
            words: Vec::new(),
        });
    }
    Ok(out)
}

/// Parses YouTube `.sbv` (`H:MM:SS.mmm,H:MM:SS.mmm`).
pub fn parse_sbv(path: &Path) -> Result<Vec<TranscriptSegment>> {
    let content = std::fs::read_to_string(path)
        .with_context(|| format!("Failed to read SBV file: {}", path.display()))?;
    let normalized = content.replace("\r\n", "\n");
    let mut out = Vec::new();
    for block in normalized.split("\n\n") {
        let lines: Vec<&str> = block
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        if lines.len() < 2 {
            continue;
        }
        let Some((lhs, rhs)) = lines[0].split_once(',') else {
            continue;
        };
        let (Some(start_ms), Some(end_ms)) = (parse_srt_ts(lhs.trim()), parse_srt_ts(rhs.trim()))
        else {
            continue;
        };
        let raw_text = lines[1..].join(" ");
        let is_music = raw_text.contains('♪');
        let clean = raw_text.trim_matches(|c| c == '♪' || c == ' ').to_string();
        if clean.is_empty() {
            continue;
        }
        out.push(TranscriptSegment {
            index: out.len() + 1,
            start_ms,
            end_ms,
            text: clean,
            translation: None,
            actor: None,
            is_music,
            no_speech_prob: 0.0,
            words: Vec::new(),
        });
    }
    Ok(out)
}

/// Parses MicroDVD `.sub` (`{start_frame}{end_frame}Text|Line 2`).
pub fn parse_microdvd(path: &Path, fps: f64) -> Result<Vec<TranscriptSegment>> {
    let content = std::fs::read_to_string(path)
        .with_context(|| format!("Failed to read MicroDVD .sub: {}", path.display()))?;
    let re = regex::Regex::new(r"^\{(\d+)\}\{(\d+)\}(.+)$").unwrap();
    let fps = if fps > 0.0 { fps } else { 25.0 };
    let mut out = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim();
        let Some(caps) = re.captures(trimmed) else {
            continue;
        };
        let sf: f64 = caps[1].parse().unwrap_or(0.0);
        let ef: f64 = caps[2].parse().unwrap_or(0.0);
        if ef <= sf {
            continue;
        }
        let raw = caps[3].replace('|', " ");
        let is_music = raw.contains('♪');
        let clean = strip_ass_tags(&raw)
            .trim_matches(|c| c == '♪' || c == ' ')
            .to_string();
        if clean.is_empty() {
            continue;
        }
        out.push(TranscriptSegment {
            index: out.len() + 1,
            start_ms: ((sf / fps) * 1000.0).round() as i64,
            end_ms: ((ef / fps) * 1000.0).round() as i64,
            text: clean,
            translation: None,
            actor: None,
            is_music,
            no_speech_prob: 0.0,
            words: Vec::new(),
        });
    }
    Ok(out)
}

/// Parses Netflix / W3C TTML / DFXP (`.ttml`, `.xml`).
pub fn parse_ttml(path: &Path) -> Result<Vec<TranscriptSegment>> {
    let content = std::fs::read_to_string(path)
        .with_context(|| format!("Failed to read TTML: {}", path.display()))?;
    let re_p = regex::Regex::new(r#"(?s)<p[^>]*begin="([^"]+)"[^>]*end="([^"]+)"[^>]*>(.*?)</p>"#)
        .unwrap();
    let re_tag = regex::Regex::new(r"<[^>]+>").unwrap();
    let mut out = Vec::new();
    for caps in re_p.captures_iter(&content) {
        let (Some(start_ms), Some(end_ms)) = (parse_ttml_ts(&caps[1]), parse_ttml_ts(&caps[2]))
        else {
            continue;
        };
        let inner = caps[3]
            .replace("<br/>", " ")
            .replace("<br />", " ")
            .replace("<br>", " ");
        let plain = re_tag
            .replace_all(&inner, "")
            .replace("&amp;", "&")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&#39;", "'");
        let clean_ws = plain.split_whitespace().collect::<Vec<_>>().join(" ");
        let is_music = clean_ws.contains('♪');
        let clean = clean_ws.trim_matches(|c| c == '♪' || c == ' ').to_string();
        if clean.is_empty() || end_ms <= start_ms {
            continue;
        }
        out.push(TranscriptSegment {
            index: out.len() + 1,
            start_ms,
            end_ms,
            text: clean,
            translation: None,
            actor: None,
            is_music,
            no_speech_prob: 0.0,
            words: Vec::new(),
        });
    }
    Ok(out)
}

fn parse_ttml_ts(s: &str) -> Option<i64> {
    let s = s.trim();
    if let Some(secs) = s.strip_suffix('s') {
        return secs
            .parse::<f64>()
            .ok()
            .map(|v| (v * 1000.0).round() as i64);
    }
    if let Some(ticks) = s.strip_suffix('t') {
        return ticks.parse::<i64>().ok().map(|t| t / 10_000);
    }
    parse_srt_ts(s)
}

/// Parses CSV (`Index,Start,End,Actor,Type,Text,Translation`).
pub fn parse_csv(path: &Path) -> Result<Vec<TranscriptSegment>> {
    let content = std::fs::read_to_string(path)
        .with_context(|| format!("Failed to read CSV: {}", path.display()))?;
    let mut out = Vec::new();
    for (li, line) in content.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let fields = split_csv_line(trimmed);
        if li == 0 && fields.iter().any(|f| f.eq_ignore_ascii_case("start")) {
            continue;
        }
        if fields.len() < 4 {
            continue;
        }
        // Accept either (Start, End, Text) or (Index, Start, End, Actor, Type, Text, Translation)
        let (start_ms, end_ms, actor, is_music, text, translation) = if fields.len() >= 6 {
            let Some(s) = parse_srt_ts(&fields[1]) else {
                continue;
            };
            let Some(e) = parse_srt_ts(&fields[2]) else {
                continue;
            };
            let act = if fields[3].trim().is_empty() {
                None
            } else {
                Some(fields[3].trim().to_string())
            };
            let mus = fields[4].to_lowercase().contains("music") || fields[5].contains('♪');
            let tr = fields.get(6).and_then(|t| {
                let t = t.trim();
                if t.is_empty() {
                    None
                } else {
                    Some(t.to_string())
                }
            });
            (s, e, act, mus, fields[5].trim().to_string(), tr)
        } else {
            let Some(s) = parse_srt_ts(&fields[0]) else {
                continue;
            };
            let Some(e) = parse_srt_ts(&fields[1]) else {
                continue;
            };
            let mus = fields[2].contains('♪');
            (
                s,
                e,
                None,
                mus,
                fields[2].trim().to_string(),
                fields
                    .get(3)
                    .map(|t| t.trim().to_string())
                    .filter(|t| !t.is_empty()),
            )
        };
        let clean = text.trim_matches(|c| c == '♪' || c == ' ').to_string();
        if clean.is_empty() {
            continue;
        }
        out.push(TranscriptSegment {
            index: out.len() + 1,
            start_ms,
            end_ms: end_ms.max(start_ms + 300),
            text: clean,
            translation,
            actor,
            is_music,
            no_speech_prob: 0.0,
            words: Vec::new(),
        });
    }
    Ok(out)
}

fn split_csv_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                if in_quotes && chars.peek() == Some(&'"') {
                    chars.next();
                    cur.push('"');
                } else {
                    in_quotes = !in_quotes;
                }
            }
            ',' if !in_quotes => {
                fields.push(std::mem::take(&mut cur));
            }
            _ => cur.push(c),
        }
    }
    fields.push(cur);
    fields
}

/// Imports plain text (`.txt`) into auto-timed subtitle cues (17 CPS reading speed).
pub fn parse_plain_text(path: &Path) -> Result<Vec<TranscriptSegment>> {
    let content = std::fs::read_to_string(path)
        .with_context(|| format!("Failed to read TXT: {}", path.display()))?;
    let mut out = Vec::new();
    let mut cursor_ms = 500i64;
    let re_ts = regex::Regex::new(r"^\[(\d{2}:\d{2}:\d{2}[.,]\d{3})\]\s*(.+)$").unwrap();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let (start_ms, body) = if let Some(caps) = re_ts.captures(trimmed) {
            let s = parse_srt_ts(&caps[1]).unwrap_or(cursor_ms);
            (s, caps[2].trim().to_string())
        } else {
            (cursor_ms, trimmed.to_string())
        };
        let is_music = body.contains('♪');
        let clean = body.trim_matches(|c| c == '♪' || c == ' ').to_string();
        if clean.is_empty() {
            continue;
        }
        let dur_ms = ((clean.chars().count() as f64 / 17.0) * 1000.0)
            .round()
            .clamp(1200.0, 5500.0) as i64;
        let end_ms = start_ms + dur_ms;
        cursor_ms = end_ms + 120;
        out.push(TranscriptSegment {
            index: out.len() + 1,
            start_ms,
            end_ms,
            text: clean,
            translation: None,
            actor: None,
            is_music,
            no_speech_prob: 0.0,
            words: Vec::new(),
        });
    }
    Ok(out)
}

fn parse_ass_ts(s: &str) -> Option<i64> {
    let (hms, cs_str) = s.split_once('.')?;
    let mut parts = hms.split(':');
    let h: i64 = parts.next()?.parse().ok()?;
    let m: i64 = parts.next()?.parse().ok()?;
    let sec: i64 = parts.next()?.parse().ok()?;
    let cs: i64 = cs_str.parse().ok()?;
    Some(h * 3_600_000 + m * 60_000 + sec * 1_000 + cs * 10)
}

pub(super) fn strip_ass_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_brace = false;
    for ch in s.chars() {
        match ch {
            '{' => in_brace = true,
            '}' => in_brace = false,
            _ if !in_brace => out.push(ch),
            _ => {}
        }
    }
    out
}

pub fn parse_srt(path: &Path) -> Result<Vec<TranscriptSegment>> {
    let content = std::fs::read_to_string(path)
        .with_context(|| format!("Failed to read SRT/VTT file: {}", path.display()))?;
    let normalized = content.replace("\r\n", "\n");
    let mut out = Vec::new();

    for block in normalized.split("\n\n") {
        let lines: Vec<&str> = block
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        if lines.len() < 2 {
            continue;
        }
        let ts_idx = if lines[0].contains("-->") {
            0
        } else if lines.len() >= 2 && lines[1].contains("-->") {
            1
        } else {
            continue;
        };
        let Some((lhs, rhs)) = lines[ts_idx].split_once("-->") else {
            continue;
        };
        let (Some(start_ms), Some(end_ms)) = (parse_srt_ts(lhs.trim()), parse_srt_ts(rhs.trim()))
        else {
            continue;
        };
        let raw_text = lines[ts_idx + 1..].join(" ");
        let is_music = raw_text.contains('♪');
        let clean_text = raw_text.trim_matches(|c| c == '♪' || c == ' ').to_string();
        if clean_text.is_empty() {
            continue;
        }
        out.push(TranscriptSegment {
            index: out.len() + 1,
            start_ms,
            end_ms,
            text: clean_text,
            translation: None,
            actor: None,
            is_music,
            no_speech_prob: 0.0,
            words: Vec::new(),
        });
    }
    Ok(out)
}

pub fn parse_srt_ts(s: &str) -> Option<i64> {
    let s = s.split_whitespace().next()?;
    let (hms, ms_str) = s.split_once(',').or_else(|| s.split_once('.'))?;
    let mut parts = hms.split(':');
    let a = parts.next()?.parse::<i64>().ok()?;
    let b = parts.next()?.parse::<i64>().ok()?;
    let c = parts.next().and_then(|v| v.parse::<i64>().ok());
    let (h, m, sec) = match c {
        Some(sec) => (a, b, sec),
        None => (0, a, b), // WebVTT MM:SS.mmm
    };
    let ms_padded = match ms_str.len() {
        1 => ms_str.parse::<i64>().ok()? * 100,
        2 => ms_str.parse::<i64>().ok()? * 10,
        _ => ms_str[..3.min(ms_str.len())].parse::<i64>().ok()?,
    };
    Some(h * 3_600_000 + m * 60_000 + sec * 1_000 + ms_padded)
}
