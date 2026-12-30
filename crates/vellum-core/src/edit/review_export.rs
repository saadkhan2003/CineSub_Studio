//! Standalone Client & Team Review Deliverables:
//! - Self-contained Interactive HTML Proof Sheet (`.html`) with search, QC filters,
//!   auto-RTL Urdu/Arabic layout, print-to-PDF stylesheet, editable reviewer notes
//!   saved in `localStorage`, and 1-click "Download Reviewer Notes (.CSV)".
//! - Excel-safe UTF-8 BOM Studio Review `.CSV` with timecodes, CPS, speaker tags, and QC flags.

use super::qc::{QcReport, compute_stats};
use crate::languages::TargetLanguage;
use crate::subtitle::TranscriptSegment;

fn format_srt_ts(ms: i64) -> String {
    let clamped = ms.max(0);
    let millis = clamped % 1000;
    let total_s = clamped / 1000;
    let s = total_s % 60;
    let m = (total_s / 60) % 60;
    let h = total_s / 3600;
    format!("{h:02}:{m:02}:{s:02},{millis:03}")
}

#[derive(Clone, Debug)]
pub struct ReviewExportMeta {
    pub title: String,
    pub media_filename: String,
    pub duration_s: f64,
    pub source_lang_label: String,
    pub target_lang: TargetLanguage,
    pub series_label: String,
    pub app_version: String,
}

fn html_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 16);
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

fn csv_escape(input: &str) -> String {
    let cleaned = input.replace('\r', "");
    if cleaned.contains([',', '"', '\n']) {
        format!("\"{}\"", cleaned.replace('"', "\"\""))
    } else {
        cleaned
    }
}

fn cue_qc_flags(
    seg: &TranscriptSegment,
    pos: usize,
    all: &[TranscriptSegment],
    target_lang: TargetLanguage,
) -> Vec<&'static str> {
    let mut flags = Vec::new();
    let dur_s = (seg.end_ms - seg.start_ms).max(0) as f64 / 1000.0;
    if (pos > 0 && all[pos - 1].end_ms > seg.start_ms)
        || (pos + 1 < all.len() && seg.end_ms > all[pos + 1].start_ms)
    {
        flags.push("OVERLAP");
    }
    if !seg.is_music {
        if dur_s < 0.83 {
            flags.push("SHORT");
        } else if dur_s > 7.0 {
            flags.push("LONG");
        }
        let active_txt = seg
            .translation
            .as_deref()
            .filter(|t| !t.trim().is_empty())
            .unwrap_or(&seg.text);
        let max_cps = if seg
            .translation
            .as_deref()
            .is_some_and(|t| !t.trim().is_empty())
        {
            target_lang.netflix_max_cps()
        } else {
            20.0
        };
        let cps = active_txt.chars().count() as f64 / dur_s.max(0.1);
        if cps > max_cps {
            flags.push("FAST_CPS");
        }
    }
    flags
}

/// Generates an Excel-friendly UTF-8 BOM CSV review sheet with timecodes, duration, CPS,
/// speaker labels, QC flags, and an empty `Reviewer_Note` column for client feedback.
pub fn build_review_csv(
    segments: &[TranscriptSegment],
    meta: &ReviewExportMeta,
    _qc: &QcReport,
) -> String {
    let mut out = String::with_capacity(segments.len() * 140 + 128);
    // UTF-8 BOM so Microsoft Excel renders Arabic/Urdu/CJK/Turkish cleanly without mojibake
    out.push('\u{FEFF}');
    out.push_str(
        "Index,Start,End,Duration_s,CPS,Speaker,Type,Original,Translation,QC_Flags,Reviewer_Note\n",
    );
    for (pos, seg) in segments.iter().enumerate() {
        let dur_s = (seg.end_ms - seg.start_ms).max(0) as f64 / 1000.0;
        let active_txt = seg
            .translation
            .as_deref()
            .filter(|t| !t.trim().is_empty())
            .unwrap_or(&seg.text);
        let cps = active_txt.chars().count() as f64 / dur_s.max(0.1);
        let flags = cue_qc_flags(seg, pos, segments, meta.target_lang);
        let kind = if seg.is_music { "Music" } else { "Voice" };
        out.push_str(&format!(
            "{},{},{},{:.2},{:.1},{},{},{},{},{},\n",
            seg.index,
            format_srt_ts(seg.start_ms),
            format_srt_ts(seg.end_ms),
            dur_s,
            cps,
            csv_escape(seg.actor.as_deref().unwrap_or("")),
            kind,
            csv_escape(&seg.text),
            csv_escape(seg.translation.as_deref().unwrap_or("")),
            csv_escape(&flags.join(" | ")),
        ));
    }
    out
}

/// Generates a zero-dependency, self-contained interactive HTML5 Proof Sheet that clients
/// or team proofreaders can open in any browser, search/filter, add notes (saved locally),
/// print to PDF, or export reviewer corrections back to CSV.
pub fn build_review_html(
    segments: &[TranscriptSegment],
    meta: &ReviewExportMeta,
    qc: &QcReport,
) -> String {
    let stats = compute_stats(segments, 42);
    let tr_pct = if stats.total_cues > 0 {
        (stats.translated_cues as f64 / stats.total_cues as f64) * 100.0
    } else {
        0.0
    };
    let word_aligned = segments.iter().filter(|s| !s.words.is_empty()).count();
    let is_rtl = meta.target_lang.is_rtl();
    let rtl_attr = if is_rtl { " dir=\"rtl\"" } else { "" };
    let tr_class = if is_rtl { "tr-cell rtl" } else { "tr-cell" };

    let mut rows_html = String::with_capacity(segments.len() * 340);
    for (pos, seg) in segments.iter().enumerate() {
        let dur_s = (seg.end_ms - seg.start_ms).max(0) as f64 / 1000.0;
        let tr_text = seg.translation.as_deref().unwrap_or("").trim();
        let active_txt = if tr_text.is_empty() {
            seg.text.as_str()
        } else {
            tr_text
        };
        let cps = active_txt.chars().count() as f64 / dur_s.max(0.1);
        let flags = cue_qc_flags(seg, pos, segments, meta.target_lang);
        let has_qc = !flags.is_empty() || qc.has_issue(seg.index);
        let untranslated = tr_text.is_empty();

        let mut badges = String::new();
        if seg.is_music {
            badges.push_str("<span class=\"pill pill-music\">♪ Music</span>");
        }
        for fl in &flags {
            let cls = if *fl == "OVERLAP" {
                "pill-err"
            } else {
                "pill-warn"
            };
            badges.push_str(&format!("<span class=\"pill {cls}\">{fl}</span>"));
        }
        if badges.is_empty() {
            badges.push_str("<span class=\"pill pill-ok\">OK</span>");
        }

        let speaker_html = seg
            .actor
            .as_deref()
            .filter(|a| !a.trim().is_empty())
            .map(|a| format!("<span class=\"speaker\">{}</span>", html_escape(a.trim())))
            .unwrap_or_else(|| "<span class=\"muted\">—</span>".to_string());

        rows_html.push_str(&format!(
            "<tr data-idx=\"{idx}\" data-qc=\"{qc_f}\" data-untr=\"{untr_f}\" data-music=\"{mus_f}\">\
             <td class=\"idx\">#{idx:02}</td>\
             <td class=\"tc\"><div>{st} → {en}</div><div class=\"sub\">{dur:.2}s · {cps:.1} cps</div></td>\
             <td>{spk}</td>\
             <td class=\"orig\">{orig}</td>\
             <td class=\"{tr_class}\"{rtl_attr}>{tr}</td>\
             <td class=\"flags\">{badges}</td>\
             <td class=\"note-cell\"><textarea class=\"note\" data-idx=\"{idx}\" rows=\"2\" placeholder=\"Add review note or fix...\"></textarea></td>\
             </tr>\n",
            idx = seg.index,
            qc_f = if has_qc { "1" } else { "0" },
            untr_f = if untranslated { "1" } else { "0" },
            mus_f = if seg.is_music { "1" } else { "0" },
            st = format_srt_ts(seg.start_ms),
            en = format_srt_ts(seg.end_ms),
            dur = dur_s,
            cps = cps,
            spk = speaker_html,
            orig = html_escape(&seg.text),
            tr_class = tr_class,
            rtl_attr = rtl_attr,
            tr = if tr_text.is_empty() {
                "<span class=\"muted\">(untranslated)</span>".to_string()
            } else {
                html_escape(tr_text)
            },
            badges = badges,
        ));
    }

    let safe_title = html_escape(&meta.title);
    let safe_media = html_escape(&meta.media_filename);
    let safe_src = html_escape(&meta.source_lang_label);
    let safe_dst = html_escape(meta.target_lang.display_name());
    let safe_series = html_escape(&meta.series_label);
    let safe_ver = html_escape(&meta.app_version);
    let dur_min = (meta.duration_s / 60.0).floor() as u64;
    let dur_sec = (meta.duration_s % 60.0).round() as u64;
    let storage_key = format!(
        "vellum_review_notes_{}",
        meta.media_filename
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .collect::<String>()
    );

    format!(
        r##"<!DOCTYPE html>
<html lang="en" data-theme="dark">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>{safe_title} — Vellum Review Proof Sheet</title>
<style>
:root {{
  --bg: #0f1117; --surface: #171b24; --surface2: #1f2533; --border: #2c3446;
  --fg: #eef2f8; --muted: #94a3b8; --accent: #60a5fa; --ok: #34d399;
  --warn: #fbbf24; --err: #f87171;
}}
[data-theme="light"] {{
  --bg: #f8fafc; --surface: #ffffff; --surface2: #f1f5f9; --border: #cbd5e1;
  --fg: #0f172a; --muted: #475569; --accent: #1d4ed8; --ok: #059669;
  --warn: #d97706; --err: #dc2626;
}}
* {{ box-sizing: border-box; }}
body {{
  margin: 0; padding: 24px; background: var(--bg); color: var(--fg);
  font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, "Noto Sans", sans-serif;
  line-height: 1.5;
}}
.wrap {{ max-width: 1440px; margin: 0 auto; }}
header {{
  display: flex; flex-wrap: wrap; justify-content: space-between; align-items: flex-start;
  gap: 16px; margin-bottom: 18px; padding-bottom: 16px; border-bottom: 1px solid var(--border);
}}
h1 {{ margin: 0 0 4px 0; font-size: 22px; font-weight: 700; }}
.meta {{ color: var(--muted); font-size: 13px; }}
.kpis {{
  display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
  gap: 10px; margin-bottom: 16px;
}}
.kpi {{
  background: var(--surface); border: 1px solid var(--border); border-radius: 12px;
  padding: 12px 14px;
}}
.kpi .lbl {{ font-size: 11px; text-transform: uppercase; letter-spacing: .04em; color: var(--muted); }}
.kpi .val {{ font-size: 19px; font-weight: 700; margin-top: 2px; }}
.toolbar {{
  display: flex; flex-wrap: wrap; gap: 8px; align-items: center;
  background: var(--surface); border: 1px solid var(--border); border-radius: 12px;
  padding: 10px 12px; margin-bottom: 14px;
}}
.toolbar input[type="search"] {{
  flex: 1 1 240px; padding: 8px 12px; border-radius: 8px; border: 1px solid var(--border);
  background: var(--surface2); color: var(--fg); font-size: 13px;
}}
button {{
  padding: 7px 12px; border-radius: 8px; border: 1px solid var(--border);
  background: var(--surface2); color: var(--fg); cursor: pointer; font-size: 12.5px; font-weight: 600;
}}
button.active, button.primary {{
  background: var(--accent); color: #fff; border-color: var(--accent);
}}
table {{
  width: 100%; border-collapse: collapse; background: var(--surface);
  border: 1px solid var(--border); border-radius: 12px; overflow: hidden; font-size: 13.5px;
}}
th {{
  text-align: left; padding: 10px 12px; background: var(--surface2); color: var(--muted);
  font-size: 11.5px; text-transform: uppercase; letter-spacing: .04em; border-bottom: 1px solid var(--border);
}}
td {{ padding: 10px 12px; border-bottom: 1px solid var(--border); vertical-align: top; }}
tr:hover td {{ background: rgba(96, 165, 250, 0.05); }}
.idx {{ font-family: ui-monospace, monospace; font-weight: 700; color: var(--accent); width: 54px; }}
.tc {{ font-family: ui-monospace, monospace; font-size: 12px; white-space: nowrap; width: 195px; }}
.sub {{ color: var(--muted); font-size: 11px; margin-top: 2px; }}
.orig {{ min-width: 220px; }}
.tr-cell {{ min-width: 240px; }}
.tr-cell.rtl {{
  font-family: "Jameel Noori Nastaleeq", "Noto Nastaliq Urdu", "Noto Naskh Arabic", Tahoma, sans-serif;
  font-size: 19px; line-height: 1.9; text-align: right;
}}
.speaker {{
  display: inline-block; padding: 2px 8px; border-radius: 999px; font-size: 11.5px;
  background: var(--surface2); border: 1px solid var(--border); white-space: nowrap;
}}
.pill {{
  display: inline-block; padding: 2px 7px; border-radius: 999px; font-size: 11px;
  font-weight: 700; margin: 0 3px 3px 0;
}}
.pill-ok {{ background: rgba(52, 211, 153, 0.14); color: var(--ok); }}
.pill-warn {{ background: rgba(251, 191, 36, 0.16); color: var(--warn); }}
.pill-err {{ background: rgba(248, 113, 113, 0.18); color: var(--err); }}
.pill-music {{ background: rgba(251, 191, 36, 0.15); color: var(--warn); }}
.muted {{ color: var(--muted); }}
textarea.note {{
  width: 100%; min-width: 180px; resize: vertical; padding: 6px 8px; border-radius: 6px;
  border: 1px solid var(--border); background: var(--surface2); color: var(--fg); font-size: 12.5px;
}}
.hidden {{ display: none !important; }}
@media print {{
  body {{ background: #fff; color: #000; padding: 0; }}
  .toolbar, .no-print {{ display: none !important; }}
  table {{ border-color: #cbd5e1; }}
  th, td {{ border-color: #cbd5e1; color: #000; }}
  textarea.note {{ border: 1px solid #cbd5e1; background: #fff; color: #000; }}
}}
</style>
</head>
<body>
<div class="wrap">
  <header>
    <div>
      <h1>{safe_title}</h1>
      <div class="meta">Media: <strong>{safe_media}</strong> ({dur_min}:{dur_sec:02}) · {safe_src} → {safe_dst} · Profile: {safe_series} · Vellum v{safe_ver}</div>
    </div>
    <div class="no-print" style="display:flex;gap:8px;">
      <button onclick="toggleTheme()">Dark / Light</button>
      <button onclick="window.print()">Print / Save PDF</button>
      <button class="primary" onclick="exportNotesCsv()">Download Review Notes (.CSV)</button>
    </div>
  </header>

  <section class="kpis">
    <div class="kpi"><div class="lbl">Total Cues</div><div class="val">{total_cues} <span class="meta">({music_cues} ♪)</span></div></div>
    <div class="kpi"><div class="lbl">Words</div><div class="val">{total_words}</div></div>
    <div class="kpi"><div class="lbl">Translated</div><div class="val">{tr_pct:.0}% <span class="meta">({tr_cues}/{total_cues})</span></div></div>
    <div class="kpi"><div class="lbl">Netflix QC Pass</div><div class="val">{qc_pct:.0}% <span class="meta">({qc_iss} issues)</span></div></div>
    <div class="kpi"><div class="lbl">Reading Speed</div><div class="val">{avg_cps:.1} <span class="meta">avg · {max_cps:.1} max CPS</span></div></div>
    <div class="kpi"><div class="lbl">Word-Aligned</div><div class="val">{word_aligned}/{total_cues}</div></div>
  </section>

  <div class="toolbar no-print">
    <input id="search" type="search" placeholder="Search cues, speakers, or translations..." oninput="applyFilters()">
    <button id="f-all" class="active" onclick="setFilter('all')">All ({total_cues})</button>
    <button id="f-qc" onclick="setFilter('qc')">QC Issues</button>
    <button id="f-untr" onclick="setFilter('untr')">Untranslated</button>
    <button id="f-music" onclick="setFilter('music')">♪ Music</button>
    <span id="shown-count" class="meta" style="margin-left:auto;"></span>
  </div>

  <table>
    <thead>
      <tr>
        <th>#</th>
        <th>Timecode / CPS</th>
        <th>Speaker</th>
        <th>Original ({safe_src})</th>
        <th>Translation ({safe_dst})</th>
        <th>QC Flags</th>
        <th>Reviewer Note</th>
      </tr>
    </thead>
    <tbody id="cue-body">
{rows_html}
    </tbody>
  </table>
</div>
<script>
const STORAGE_KEY = "{storage_key}";
let activeFilter = "all";

function loadNotes() {{
  try {{
    const saved = JSON.parse(localStorage.getItem(STORAGE_KEY) || "{{}}");
    document.querySelectorAll("textarea.note").forEach(ta => {{
      if (saved[ta.dataset.idx]) ta.value = saved[ta.dataset.idx];
      ta.addEventListener("input", () => {{
        const cur = JSON.parse(localStorage.getItem(STORAGE_KEY) || "{{}}");
        cur[ta.dataset.idx] = ta.value;
        localStorage.setItem(STORAGE_KEY, JSON.stringify(cur));
      }});
    }});
  }} catch (_) {{}}
}}

function setFilter(mode) {{
  activeFilter = mode;
  ["all", "qc", "untr", "music"].forEach(k => {{
    const b = document.getElementById("f-" + k);
    if (b) b.classList.toggle("active", k === mode);
  }});
  applyFilters();
}}

function applyFilters() {{
  const q = (document.getElementById("search").value || "").toLowerCase().trim();
  const rows = document.querySelectorAll("#cue-body tr");
  let shown = 0;
  rows.forEach(tr => {{
    let ok = true;
    if (activeFilter === "qc" && tr.dataset.qc !== "1") ok = false;
    if (activeFilter === "untr" && tr.dataset.untr !== "1") ok = false;
    if (activeFilter === "music" && tr.dataset.music !== "1") ok = false;
    if (ok && q && !tr.innerText.toLowerCase().includes(q)) ok = false;
    tr.classList.toggle("hidden", !ok);
    if (ok) shown++;
  }});
  document.getElementById("shown-count").textContent = "Showing " + shown + " of " + rows.length + " cues";
}}

function toggleTheme() {{
  const html = document.documentElement;
  html.setAttribute("data-theme", html.getAttribute("data-theme") === "dark" ? "light" : "dark");
}}

function csvCell(v) {{
  const s = String(v || "").replace(/\r/g, "");
  return /[",\n]/.test(s) ? '"' + s.replace(/"/g, '""') + '"' : s;
}}

function exportNotesCsv() {{
  const lines = ["\uFEFFIndex,Timecode,Original,Translation,Reviewer_Note"];
  document.querySelectorAll("#cue-body tr").forEach(tr => {{
    const idx = tr.dataset.idx;
    const tc = tr.querySelector(".tc div").textContent.trim();
    const orig = tr.querySelector(".orig").textContent.trim();
    const dst = tr.querySelector(".tr-cell").textContent.trim();
    const note = tr.querySelector("textarea.note").value.trim();
    lines.push([idx, tc, orig, dst, note].map(csvCell).join(","));
  }});
  const blob = new Blob([lines.join("\n")], {{ type: "text/csv;charset=utf-8;" }});
  const a = document.createElement("a");
  a.href = URL.createObjectURL(blob);
  a.download = "{safe_media}_reviewer_notes.csv";
  a.click();
  URL.revokeObjectURL(a.href);
}}

loadNotes();
applyFilters();
</script>
</body>
</html>
"##,
        total_cues = stats.total_cues,
        music_cues = stats.music_cues,
        total_words = stats.total_words,
        tr_cues = stats.translated_cues,
        qc_pct = stats.netflix_pass_pct,
        qc_iss = qc.total_issues,
        avg_cps = stats.avg_cps,
        max_cps = stats.max_cps,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::analyze_qc;

    #[test]
    fn test_review_html_and_csv_export_rtl_and_xss_safe() {
        let segs = vec![
            TranscriptSegment {
                index: 1,
                start_ms: 1000,
                end_ms: 2800,
                text: "Hello <script>alert(1)</script> world!".into(),
                translation: Some("ہیلو دنیا، خوش آمدید۔".into()),
                actor: Some("Detective".into()),
                is_music: false,
                no_speech_prob: 0.01,
                words: Vec::new(),
            },
            TranscriptSegment {
                index: 2,
                start_ms: 2500, // overlap!
                end_ms: 3000,
                text: "Soft theme plays".into(),
                translation: None,
                actor: None,
                is_music: true,
                no_speech_prob: 0.02,
                words: Vec::new(),
            },
        ];
        let meta = ReviewExportMeta {
            title: "Episode 01 Review".into(),
            media_filename: "episode_01.mp4".into(),
            duration_s: 125.0,
            source_lang_label: "English".into(),
            target_lang: TargetLanguage::Urdu,
            series_label: "Hollywood Cinema".into(),
            app_version: "1.3.0".into(),
        };
        let qc = analyze_qc(&segs, 42);

        let html = build_review_html(&segs, &meta, &qc);
        assert!(html.contains("<!DOCTYPE html>"));
        assert!(
            !html.contains("<script>alert(1)</script>"),
            "must escape HTML in cues"
        );
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(
            html.contains("dir=\"rtl\""),
            "Urdu translation column must set RTL direction"
        );
        assert!(
            html.contains("OVERLAP"),
            "overlap flag must appear in HTML proof sheet"
        );
        assert!(html.contains("Download Review Notes (.CSV)"));

        let csv = build_review_csv(&segs, &meta, &qc);
        assert!(
            csv.starts_with('\u{FEFF}'),
            "CSV must include UTF-8 BOM for Excel"
        );
        assert!(csv.contains("Detective"));
        assert!(csv.contains("OVERLAP"));
        assert!(csv.contains("ہیلو دنیا، خوش آمدید۔"));
    }
}
