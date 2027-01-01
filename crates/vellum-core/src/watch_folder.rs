use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// Persistent configuration for overnight Watch Folder automation (e.g. `~/VellumInbox`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WatchConfig {
    pub enabled: bool,
    pub folder_path: String,
    pub move_processed: bool,
    pub auto_entity_scout: bool,
    pub auto_qc_fix: bool,
}

impl Default for WatchConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            folder_path: default_watch_folder_path().to_string_lossy().into_owned(),
            move_processed: true,
            auto_entity_scout: true,
            auto_qc_fix: true,
        }
    }
}

pub fn default_watch_folder_path() -> PathBuf {
    crate::platform::home_dir().join("VellumInbox")
}

fn watch_history_path() -> PathBuf {
    crate::platform::config_dir().join("watch_history.json")
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct WatchHistory {
    /// Set of `"canonical_path|size|mtime_secs"` keys already processed by Watch Folder.
    pub processed_keys: HashSet<String>,
}

impl WatchHistory {
    pub fn load() -> Self {
        let p = watch_history_path();
        if let Ok(raw) = std::fs::read_to_string(&p) {
            if let Ok(h) = serde_json::from_str::<Self>(&raw) {
                return h;
            }
        }
        Self::default()
    }

    pub fn save(&self) -> Result<()> {
        let p = watch_history_path();
        let json = serde_json::to_string_pretty(self)?;
        crate::platform::atomic_write(&p, json)
            .with_context(|| format!("Failed saving watch history {}", p.display()))
    }

    pub fn key_for(path: &Path) -> Option<String> {
        let meta = std::fs::metadata(path).ok()?;
        if !meta.is_file() {
            return None;
        }
        let size = meta.len();
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let canon = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        Some(format!("{}|{size}|{mtime}", canon.display()))
    }

    pub fn is_processed(&self, path: &Path) -> bool {
        Self::key_for(path).is_some_and(|k| self.processed_keys.contains(&k))
    }

    pub fn mark_processed(&mut self, path: &Path) {
        if let Some(k) = Self::key_for(path) {
            self.processed_keys.insert(k);
        }
    }
}

/// Checks if a filename is a candidate raw episode/movie for Watch Folder ingestion
/// (rejects partial downloads, temp files, hidden files, and already-rendered CineSub outputs).
pub fn is_watchable_media(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    if name.starts_with('.') {
        return false;
    }
    let low = name.to_ascii_lowercase();
    if low.ends_with(".part")
        || low.ends_with(".crdownload")
        || low.ends_with(".tmp")
        || low.ends_with(".ytdl")
    {
        return false;
    }
    // Skip files produced by Vellum itself so we never re-trigger on outputs!
    for skip_suffix in [
        "_subbed.mp4",
        "_translated.mp4",
        "_original.mp4",
        "_bilingual.mp4",
        "_extsub.mp4",
        "_softsub.mkv",
        "_vocals.wav",
    ] {
        if low.ends_with(skip_suffix) {
            return false;
        }
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(
        ext.as_str(),
        "mp4" | "mkv" | "mov" | "webm" | "avi" | "ts" | "m4v" | "mp3" | "wav" | "m4a" | "flac"
    )
}

const WATCH_OUTPUT_FOLDER_LABELS: &[&str] = &[
    "-translated-",
    "-proofread-",
    "-multilang-",
    "-split-",
    "-export-",
    "-batch-",
    "-auto-",
    "-stems-",
    "-vellum-",
];

fn is_watch_output_dir(name: &str) -> bool {
    name.eq_ignore_ascii_case("processed")
        || WATCH_OUTPUT_FOLDER_LABELS
            .iter()
            .any(|label| name.contains(label))
}

fn collect_watchable_files(
    dir: &Path,
    depth: usize,
    visited: &mut HashSet<PathBuf>,
    out: &mut Vec<PathBuf>,
) {
    if depth > 8 {
        return;
    }
    let canonical = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    if !visited.insert(canonical) {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        if path.is_dir() {
            if !is_watch_output_dir(name) {
                collect_watchable_files(&path, depth + 1, visited, out);
            }
        } else if path.is_file() && is_watchable_media(&path) {
            out.push(path);
        }
    }
}

/// Stateful stability-gated directory scanner.
/// Emits a newly dropped media file ONLY once its byte size has remained unchanged across
/// two consecutive scans (prevents ingesting files that are still copying or downloading!).
#[derive(Clone, Debug, Default)]
pub struct WatchScanner {
    /// path -> (last_observed_size, stable_ticks)
    seen: HashMap<PathBuf, (u64, u8)>,
}

impl WatchScanner {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        self.seen.clear();
    }

    /// Scans `folder` recursively and returns newly arrived, size-stable media files not yet in
    /// `history`.
    pub fn poll_ready_files(&mut self, folder: &Path, history: &WatchHistory) -> Vec<PathBuf> {
        let mut files = Vec::new();
        let mut visited = HashSet::new();
        collect_watchable_files(folder, 0, &mut visited, &mut files);
        files.sort();

        let mut present = HashSet::new();
        let mut ready = Vec::new();

        for path in files {
            if history.is_processed(&path) {
                continue;
            }
            let Ok(meta) = std::fs::metadata(&path) else {
                continue;
            };
            let size = meta.len();
            if size == 0 {
                continue;
            }
            present.insert(path.clone());
            let state = self.seen.entry(path.clone()).or_insert((size, 0));
            if state.0 == size {
                state.1 = state.1.saturating_add(1);
                if state.1 >= 2 {
                    ready.push(path);
                }
            } else {
                state.0 = size;
                state.1 = 0;
            }
        }

        // Prune vanished files
        self.seen.retain(|p, _| present.contains(p));
        // Remove emitted paths so they don't re-emit while queued
        for r in &ready {
            self.seen.remove(r);
        }
        ready.sort();
        ready
    }
}

/// Moves a completed Watch Folder source episode into `<watch_dir>/Processed/<filename>`.
pub fn move_to_processed(src: &Path, watch_dir: &Path) -> Result<PathBuf> {
    let dest_dir = watch_dir.join("Processed");
    std::fs::create_dir_all(&dest_dir)?;
    let fname = src
        .file_name()
        .ok_or_else(|| anyhow::anyhow!("Invalid source filename"))?;
    let mut dest = dest_dir.join(fname);
    if dest.exists() {
        let stem = src.file_stem().and_then(|s| s.to_str()).unwrap_or("media");
        let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("mp4");
        let ts = std::time::SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        dest = dest_dir.join(format!("{stem}_{ts}.{ext}"));
    }
    if std::fs::rename(src, &dest).is_err() {
        std::fs::copy(src, &dest)?;
        let _ = std::fs::remove_file(src);
    }
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_watch_scanner_stability_gating_and_filters() {
        let dir = std::env::temp_dir().join(format!("vellum_watch_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let ep = dir.join("Episode_101.mp4");
        let part = dir.join("Episode_102.mp4.part");
        let rendered = dir.join("Episode_100_translated.mp4");
        std::fs::write(&ep, vec![1u8; 4096]).unwrap();
        std::fs::write(&part, vec![1u8; 4096]).unwrap();
        std::fs::write(&rendered, vec![1u8; 4096]).unwrap();

        let mut history = WatchHistory::default();
        let mut scanner = WatchScanner::new();

        // Poll 1: newly seen (ticks=1), still waiting for stability confirmation
        assert!(scanner.poll_ready_files(&dir, &history).is_empty());

        // Simulate still-copying file growing before poll 2 -> resets stability counter!
        std::fs::write(&ep, vec![1u8; 8192]).unwrap();
        assert!(scanner.poll_ready_files(&dir, &history).is_empty());

        // Poll 3: size unchanged once (ticks=1)
        assert!(scanner.poll_ready_files(&dir, &history).is_empty());

        // Poll 4: size unchanged twice (ticks=2) -> emits ONLY Episode_101.mp4!
        let ready = scanner.poll_ready_files(&dir, &history);
        assert_eq!(ready, vec![ep.clone()]);

        // Marking processed prevents future re-ingestion
        history.mark_processed(&ep);
        assert!(scanner.poll_ready_files(&dir, &history).is_empty());
        assert!(scanner.poll_ready_files(&dir, &history).is_empty());

        // Move to Processed/ works cleanly
        let moved = move_to_processed(&ep, &dir).unwrap();
        assert!(moved.is_file());
        assert!(!ep.exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_watch_scanner_recurses_and_skips_output_folders() {
        let dir =
            std::env::temp_dir().join(format!("vellum_watch_nested_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let season = dir.join("Season 1");
        let rendered = dir.join("Episode-batch-AbCdEf");
        let processed = dir.join("Processed");
        std::fs::create_dir_all(&season).unwrap();
        std::fs::create_dir_all(&rendered).unwrap();
        std::fs::create_dir_all(&processed).unwrap();

        let nested = season.join("Episode 201.mp4");
        let output = rendered.join("rendered.mp4");
        let done = processed.join("Old.mp4");
        for path in [&nested, &output, &done] {
            std::fs::write(path, vec![1u8; 4096]).unwrap();
        }

        let history = WatchHistory::default();
        let mut scanner = WatchScanner::new();
        assert!(scanner.poll_ready_files(&dir, &history).is_empty());
        let ready = scanner.poll_ready_files(&dir, &history);
        assert_eq!(ready, vec![nested]);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
