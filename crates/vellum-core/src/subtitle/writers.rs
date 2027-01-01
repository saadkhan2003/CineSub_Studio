use super::{
    AssStyleConfig, BurnTrackMode, OutputFormat, TranscriptSegment, format_sbv_ts,
    format_segment_text, format_ts, parse_ass, parse_srt, segments_for_track, wrap_subtitle,
    write_ass, write_ass_for_track,
};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

pub fn write_translated_srt(
    segments: &[TranscriptSegment],
    base_output: &Path,
    lang_code: &str,
    bilingual: bool,
) -> Result<PathBuf> {
    write_translated_srt_with_wrap(segments, base_output, lang_code, bilingual, 42)
}

pub fn write_translated_srt_with_wrap(
    segments: &[TranscriptSegment],
    base_output: &Path,
    lang_code: &str,
    bilingual: bool,
    max_wrap_chars: usize,
) -> Result<PathBuf> {
    let wrap = max_wrap_chars.clamp(24, 96);
    let tr_wrap = (wrap + 4).min(100);
    let stem = base_output
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("subtitles");
    let parent = base_output.parent().unwrap_or_else(|| Path::new("."));
    let suffix = if bilingual {
        format!("tr-{lang_code}.srt")
    } else {
        format!("{lang_code}.srt")
    };
    let out_path = parent.join(format!("{stem}.{suffix}"));

    crate::platform::atomic_write_with(&out_path, |file| {
        let mut w = BufWriter::new(file);
        let mut index = 0;
        for seg in segments {
            let translation = seg
                .translation
                .as_deref()
                .map(str::trim)
                .filter(|line| !line.is_empty());
            if translation.is_none() && (!bilingual || seg.text.trim().is_empty()) {
                continue;
            }
            index += 1;
            writeln!(w, "{index}")?;
            writeln!(
                w,
                "{} --> {}",
                format_ts(seg.start_ms, ','),
                format_ts(seg.end_ms, ',')
            )?;
            if bilingual && !seg.text.trim().is_empty() {
                writeln!(w, "{}", format_segment_text(seg, wrap))?;
            }
            if let Some(text) = translation {
                let styled = if seg.is_music {
                    format!("♪ {} ♪", text.trim_matches(|c| c == '♪' || c == ' '))
                } else {
                    text.to_string()
                };
                writeln!(w, "{}", wrap_subtitle(&styled, tr_wrap))?;
            }
            writeln!(w)?;
        }
        w.flush()
    })
    .with_context(|| format!("Cannot write {}", out_path.display()))?;
    Ok(out_path)
}

pub fn write_outputs(
    segments: &[TranscriptSegment],
    base_output: &Path,
    format: OutputFormat,
) -> Result<Vec<PathBuf>> {
    write_outputs_with_wrap(segments, base_output, format, 42)
}

pub fn write_outputs_with_wrap(
    segments: &[TranscriptSegment],
    base_output: &Path,
    format: OutputFormat,
    max_wrap_chars: usize,
) -> Result<Vec<PathBuf>> {
    let wrap = max_wrap_chars.clamp(24, 96);
    let mut written = Vec::new();
    match format {
        OutputFormat::Srt => {
            let p = base_output.with_extension("srt");
            write_srt(segments, &p, wrap)?;
            written.push(p);
        }
        OutputFormat::Vtt => {
            let p = base_output.with_extension("vtt");
            write_vtt(segments, &p, wrap)?;
            written.push(p);
        }
        OutputFormat::Ass => {
            let p = base_output.with_extension("ass");
            write_ass(segments, &p, false, wrap)?;
            written.push(p);
        }
        OutputFormat::Sbv => {
            let p = base_output.with_extension("sbv");
            write_sbv(segments, &p, wrap)?;
            written.push(p);
        }
        OutputFormat::Ttml => {
            let p = base_output.with_extension("ttml");
            write_ttml(segments, &p, wrap)?;
            written.push(p);
        }
        OutputFormat::Csv => {
            let p = base_output.with_extension("csv");
            write_csv(segments, &p)?;
            written.push(p);
        }
        OutputFormat::Txt => {
            let p = base_output.with_extension("txt");
            write_txt(segments, &p)?;
            written.push(p);
        }
        OutputFormat::Json => {
            let p = base_output.with_extension("json");
            write_json(segments, &p)?;
            written.push(p);
        }
        OutputFormat::All => {
            let srt = base_output.with_extension("srt");
            let ass = base_output.with_extension("ass");
            let txt = base_output.with_extension("txt");
            let json = base_output.with_extension("json");
            write_srt(segments, &srt, wrap)?;
            write_ass(segments, &ass, false, wrap)?;
            write_txt(segments, &txt)?;
            write_json(segments, &json)?;
            written.extend([srt, ass, txt, json]);
        }
    }
    Ok(written)
}

pub fn write_srt(segments: &[TranscriptSegment], path: &Path, max_chars: usize) -> Result<()> {
    crate::platform::atomic_write_with(path, |file| {
        let mut w = BufWriter::new(file);
        for (i, seg) in segments.iter().enumerate() {
            writeln!(w, "{}", i + 1)?;
            writeln!(
                w,
                "{} --> {}",
                format_ts(seg.start_ms, ','),
                format_ts(seg.end_ms, ',')
            )?;
            writeln!(w, "{}", format_segment_text(seg, max_chars))?;
            writeln!(w)?;
        }
        w.flush()
    })
    .with_context(|| format!("Cannot write {}", path.display()))
}

fn write_vtt(segments: &[TranscriptSegment], path: &Path, max_chars: usize) -> Result<()> {
    crate::platform::atomic_write_with(path, |file| {
        let mut w = BufWriter::new(file);
        writeln!(w, "WEBVTT\n")?;
        for seg in segments {
            writeln!(
                w,
                "{} --> {}",
                format_ts(seg.start_ms, '.'),
                format_ts(seg.end_ms, '.')
            )?;
            writeln!(w, "{}", format_segment_text(seg, max_chars))?;
            writeln!(w)?;
        }
        w.flush()
    })
    .with_context(|| format!("Cannot write {}", path.display()))
}

fn write_sbv(segments: &[TranscriptSegment], path: &Path, max_chars: usize) -> Result<()> {
    crate::platform::atomic_write_with(path, |file| {
        let mut w = BufWriter::new(file);
        for seg in segments {
            writeln!(
                w,
                "{},{}",
                format_sbv_ts(seg.start_ms),
                format_sbv_ts(seg.end_ms)
            )?;
            writeln!(w, "{}", format_segment_text(seg, max_chars))?;
            writeln!(w)?;
        }
        w.flush()
    })
    .with_context(|| format!("Cannot write {}", path.display()))
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn write_ttml(segments: &[TranscriptSegment], path: &Path, max_chars: usize) -> Result<()> {
    crate::platform::atomic_write_with(path, |file| {
        let mut w = BufWriter::new(file);
        writeln!(w, r#"<?xml version="1.0" encoding="UTF-8"?>"#)?;
        writeln!(
            w,
            r#"<tt xml:lang="tr" xmlns="http://www.w3.org/ns/ttml" xmlns:tts="http://www.w3.org/ns/ttml#styling">"#
        )?;
        writeln!(w, "  <head><styling>")?;
        writeln!(
            w,
            r#"    <style xml:id="default" tts:fontFamily="sansSerif" tts:fontSize="100%" tts:color="white" tts:textAlign="center"/>"#
        )?;
        writeln!(
            w,
            r##"    <style xml:id="music" tts:fontFamily="sansSerif" tts:fontStyle="italic" tts:color="#FFD038" tts:textAlign="center"/>"##
        )?;
        writeln!(w, "  </styling></head>")?;
        writeln!(w, "  <body><div>")?;
        for seg in segments {
            let style_id = if seg.is_music { "music" } else { "default" };
            let body = xml_escape(&format_segment_text(seg, max_chars)).replace('\n', "<br/>");
            writeln!(
                w,
                r#"    <p begin="{}" end="{}" style="{style_id}">{body}</p>"#,
                format_ts(seg.start_ms, '.'),
                format_ts(seg.end_ms, '.')
            )?;
        }
        writeln!(w, "  </div></body>\n</tt>")?;
        w.flush()
    }).with_context(|| format!("Cannot write {}", path.display()))
}

fn csv_escape(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn write_csv(segments: &[TranscriptSegment], path: &Path) -> Result<()> {
    crate::platform::atomic_write_with(path, |file| {
        let mut w = BufWriter::new(file);
        writeln!(w, "Index,Start,End,Actor,Type,Text,Translation")?;
        for (i, seg) in segments.iter().enumerate() {
            let kind = if seg.is_music { "Music" } else { "Dialogue" };
            let actor = seg.actor.as_deref().unwrap_or("");
            let tr = seg.translation.as_deref().unwrap_or("");
            writeln!(
                w,
                "{},{},{},{},{},{},{}",
                i + 1,
                format_ts(seg.start_ms, '.'),
                format_ts(seg.end_ms, '.'),
                csv_escape(actor),
                kind,
                csv_escape(&seg.text),
                csv_escape(tr),
            )?;
        }
        w.flush()
    })
    .with_context(|| format!("Cannot write {}", path.display()))
}

fn write_txt(segments: &[TranscriptSegment], path: &Path) -> Result<()> {
    crate::platform::atomic_write_with(path, |file| {
        let mut w = BufWriter::new(file);
        for seg in segments {
            let line = if seg.is_music {
                format!("♪ {} ♪", seg.text.trim_matches(|c| c == '♪' || c == ' '))
            } else {
                seg.text.clone()
            };
            if let Some(ref actor) = seg.actor {
                if !actor.trim().is_empty() {
                    writeln!(
                        w,
                        "[{}] {}: {}",
                        format_ts(seg.start_ms, '.'),
                        actor.trim(),
                        line
                    )?;
                    continue;
                }
            }
            writeln!(w, "[{}] {}", format_ts(seg.start_ms, '.'), line)?;
        }
        w.flush()
    })
    .with_context(|| format!("Cannot write {}", path.display()))
}

fn write_json(segments: &[TranscriptSegment], path: &Path) -> Result<()> {
    crate::platform::atomic_write_with(path, |file| {
        let mut w = BufWriter::new(file);
        serde_json::to_writer_pretty(&mut w, segments)?;
        w.flush()
    })
    .with_context(|| format!("Cannot write {}", path.display()))
}

/// Supported live raw formats in Studio's Subtitle Edit `Source View` editor.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SourceViewFormat {
    Srt,
    Ass,
    Vtt,
}

impl SourceViewFormat {
    pub const ALL: &'static [SourceViewFormat] = &[Self::Srt, Self::Ass, Self::Vtt];
    pub fn label(self) -> &'static str {
        match self {
            Self::Srt => ".SRT",
            Self::Ass => ".ASS",
            Self::Vtt => ".VTT",
        }
    }
}

/// Renders subtitle cues directly to a raw `.SRT`, `.ASS`, or `.VTT` string for Subtitle Edit's
/// live `Source View` editor (preserving track selection and custom `.ASS` styling).
pub fn render_source_text(
    segments: &[TranscriptSegment],
    fmt: SourceViewFormat,
    track: BurnTrackMode,
    max_chars: usize,
    style: &AssStyleConfig,
) -> String {
    let resolved_track = if track == BurnTrackMode::ExternalFile {
        BurnTrackMode::OriginalOnly
    } else {
        track
    };
    let tmp = std::env::temp_dir().join(format!(
        "vellum_src_view_{}_{}.tmp",
        std::process::id(),
        fmt.label().trim_start_matches('.')
    ));
    let res = match fmt {
        SourceViewFormat::Ass => {
            write_ass_for_track(segments, &tmp, resolved_track, max_chars, style)
        }
        SourceViewFormat::Srt => {
            let proj = segments_for_track(segments, resolved_track);
            write_srt(&proj, &tmp, max_chars)
        }
        SourceViewFormat::Vtt => {
            let proj = segments_for_track(segments, resolved_track);
            write_vtt(&proj, &tmp, max_chars)
        }
    };
    let text = if res.is_ok() {
        std::fs::read_to_string(&tmp).unwrap_or_default()
    } else {
        String::new()
    };
    let _ = std::fs::remove_file(&tmp);
    text
}

/// Parses raw edited `.SRT`, `.ASS`, or `.VTT` text from `Source View` back into `TranscriptSegment`s.
pub fn parse_source_text(raw: &str, fmt: SourceViewFormat) -> Result<Vec<TranscriptSegment>> {
    let ext = match fmt {
        SourceViewFormat::Srt => "srt",
        SourceViewFormat::Ass => "ass",
        SourceViewFormat::Vtt => "vtt",
    };
    let tmp_guard = crate::storage::scratch_file("src_parse", ext);
    let tmp = tmp_guard.path();
    std::fs::write(tmp, raw).context("Failed to stage Source View text for parsing")?;
    let parsed = match fmt {
        SourceViewFormat::Ass => parse_ass(tmp),
        SourceViewFormat::Srt | SourceViewFormat::Vtt => parse_srt(tmp),
    };
    let segs = parsed?;
    if segs.is_empty() && !raw.trim().is_empty() {
        anyhow::bail!(
            "No valid {} cues found in Source View. Check timestamp syntax (e.g. 00:00:01,000 --> 00:00:04,000).",
            fmt.label()
        );
    }
    Ok(segs)
}
