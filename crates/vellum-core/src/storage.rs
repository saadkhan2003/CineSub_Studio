//! 4-Tier Cross-Platform Storage, RAII Job Scratch, Legacy Migration & Retention Cleanup.
//!
//! Tier 1 — Permanent User Config (`platform::config_dir()`):
//!   settings.json, custom_bibles.json, series_memory/, watch_history.json
//!
//! Tier 2 — Permanent App Data & Explicitly Saved Work (`platform::data_dir()`):
//!   projects/ (user-saved projects ONLY — never auto-deleted),
//!   models/, bin/, tm_cache.json
//!
//! Tier 3 — Disposable Caches & Unsaved Drafts (`platform::cache_dir()`):
//!   drafts/ (unsaved working drafts — auto-deleted after retention window or when source video is gone),
//!   thumbs/, backups/, previews/, active_session.json
//!
//! Tier 4 — Active Job Scratch (`<temp_dir>/cinesub-studio/run_<pid>/`):
//!   RAII-guarded FFmpeg/WAV/ASS/PNG intermediates + automatic dead-PID orphan sweep on launch.

use crate::platform::{cache_dir, config_dir, data_dir};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

static SCRATCH_SEQ: AtomicU64 = AtomicU64::new(1);

/// Retention period for disposable caches, auto-backups, thumbnails, and unsaved drafts.
/// Permanently saved user projects (`Tier 2`) and config (`Tier 1`) are NEVER auto-deleted.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum RetentionDays {
    Days7,
    Days14,
    #[default]
    Days30,
    Days90,
    Never,
}

impl RetentionDays {
    pub const ALL: &'static [Self] = &[
        Self::Days7,
        Self::Days14,
        Self::Days30,
        Self::Days90,
        Self::Never,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Days7 => "7 days",
            Self::Days14 => "14 days",
            Self::Days30 => "30 days (Recommended)",
            Self::Days90 => "90 days",
            Self::Never => "Never auto-delete",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Days7 => "7d",
            Self::Days14 => "14d",
            Self::Days30 => "30d",
            Self::Days90 => "90d",
            Self::Never => "Off",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Days7 => "Aggressive cleanup for unsaved drafts, thumbnails & auto-backups",
            Self::Days14 => "Clean disposable caches and unsaved drafts after 2 weeks",
            Self::Days30 => "Balanced commercial studio retention — keeps saved projects forever",
            Self::Days90 => "Keep unsaved drafts and caches for 3 months",
            Self::Never => "Disable time-based auto-deletion (manual cleanup only)",
        }
    }

    pub fn days(self) -> Option<u64> {
        match self {
            Self::Days7 => Some(7),
            Self::Days14 => Some(14),
            Self::Days30 => Some(30),
            Self::Days90 => Some(90),
            Self::Never => None,
        }
    }

    pub fn duration(self) -> Option<Duration> {
        self.days().map(|d| Duration::from_secs(d * 86_400))
    }
}

#[derive(Clone, Debug)]
pub struct CleanupPolicy {
    pub retention: RetentionDays,
    pub prune_missing_video_drafts: bool,
    pub clean_previews_on_startup: bool,
}

impl Default for CleanupPolicy {
    fn default() -> Self {
        Self {
            retention: RetentionDays::Days30,
            prune_missing_video_drafts: true,
            clean_previews_on_startup: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DirStats {
    pub files: usize,
    pub bytes: u64,
}

#[derive(Clone, Debug, Default)]
pub struct StorageUsageReport {
    pub temp_and_previews: DirStats,
    pub thumbs: DirStats,
    pub backups: DirStats,
    pub unsaved_drafts: DirStats,
    pub saved_projects: DirStats,
    pub tm_cache: DirStats,
    pub models_and_tools: DirStats,
}

impl StorageUsageReport {
    pub fn cleanable_bytes(&self) -> u64 {
        self.temp_and_previews.bytes
            + self.thumbs.bytes
            + self.backups.bytes
            + self.unsaved_drafts.bytes
    }

    pub fn total_bytes(&self) -> u64 {
        self.cleanable_bytes()
            + self.saved_projects.bytes
            + self.tm_cache.bytes
            + self.models_and_tools.bytes
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CleanupResult {
    pub removed_files: usize,
    pub freed_bytes: u64,
}

impl CleanupResult {
    fn add(&mut self, files: usize, bytes: u64) {
        self.removed_files += files;
        self.freed_bytes += bytes;
    }

    pub fn merge(&mut self, other: Self) {
        self.removed_files += other.removed_files;
        self.freed_bytes += other.freed_bytes;
    }
}

// ─── Tier 2: Permanent App Data Directories ──────────────────────────────────

/// Permanently saved user projects (`Tier 2`). Never auto-deleted by retention cleanup.
pub fn saved_projects_dir() -> PathBuf {
    data_dir().join("projects")
}

/// Downloaded AI models directory (`Tier 2`), surviving app upgrades and read-only installs.
pub fn models_dir() -> PathBuf {
    data_dir().join("models")
}

/// Managed portable media binaries (`ffmpeg` / `ffprobe`, `Tier 2`).
pub fn managed_bin_dir() -> PathBuf {
    data_dir().join("bin")
}

/// Persistent LRU Translation Memory cache (`Tier 2`).
pub fn tm_cache_path() -> PathBuf {
    data_dir().join("tm_cache.json")
}

// ─── Tier 3: Disposable Cache & Unsaved Draft Directories ────────────────────

/// Unsaved working drafts & 30-second crash checkpoints (`Tier 3`, auto-cleaned by retention).
pub fn drafts_dir() -> PathBuf {
    cache_dir().join("drafts")
}

/// Regenerable 16:9 video thumbnail PNG cache (`Tier 3`, auto-cleaned by retention).
pub fn thumbs_dir() -> PathBuf {
    cache_dir().join("thumbs")
}

/// Rolling subtitle auto-backups (`Tier 3`, auto-cleaned by retention + count cap).
pub fn backups_dir() -> PathBuf {
    cache_dir().join("backups")
}

/// Crash & diagnostic logs directory (`Tier 3`, auto-cleaned by retention).
pub fn logs_dir() -> PathBuf {
    cache_dir().join("logs")
}

/// Path to the rotating panic / crash log file.
pub fn crash_log_path() -> PathBuf {
    logs_dir().join("crash.log")
}

/// Installs a panic hook that appends structured crash details (timestamp, OS, version,
/// location, payload) to `crash_log_path()` before running the previous hook.
pub fn install_crash_log_hook(app_version: &'static str) {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let log_path = crash_log_path();
        if let Some(parent) = log_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let ts = SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let loc = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "<unknown>".to_string());
        let msg = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "<non-string panic payload>".to_string()
        };
        let entry = format!(
            "[ts={ts}] Vellum v{app_version} ({}/{}) PANIC at {loc}: {msg}\n",
            std::env::consts::OS,
            std::env::consts::ARCH
        );
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
        {
            use std::io::Write;
            let _ = f.write_all(entry.as_bytes());
        }
        prev(info);
    }));
}

/// Builds a concise, privacy-safe diagnostics report (OS, version, storage tiers, recent crash tail).
pub fn build_diagnostics_summary(
    app_version: &str,
    gpu_name: &str,
    workspace_models: Option<&Path>,
) -> String {
    let usage = inspect_storage_usage(workspace_models);
    let mut out = format!(
        "Vellum Diagnostics\n\
         Version: {app_version}\n\
         Platform: {} ({})\n\
         GPU: {gpu_name}\n\
         Config Dir: {}\n\
         Data Dir: {}\n\
         Cache Dir: {}\n\
         Storage: {} total ({} cleanable · {} saved projects · {} unsaved drafts)\n",
        std::env::consts::OS,
        std::env::consts::ARCH,
        config_dir().display(),
        data_dir().display(),
        cache_dir().display(),
        format_bytes(usage.total_bytes()),
        format_bytes(usage.cleanable_bytes()),
        usage.saved_projects.files,
        usage.unsaved_drafts.files,
    );
    let crash_p = crash_log_path();
    if let Ok(raw) = std::fs::read_to_string(&crash_p) {
        let tail: Vec<&str> = raw.lines().rev().take(8).collect();
        if !tail.is_empty() {
            out.push_str("\nRecent Crash Log Entries:\n");
            for line in tail.into_iter().rev() {
                out.push_str("  ");
                out.push_str(line);
                out.push('\n');
            }
        }
    } else {
        out.push_str("\nCrash Log: clean (no recorded panics)\n");
    }
    out
}

/// Ephemeral preview outputs (`test10s_*.mp4`, `live_preview.ass`, 1:1 previews, `Tier 3`).
/// Wiped automatically on startup and graceful exit unless the user explicitly exports/saves.
pub fn previews_dir() -> PathBuf {
    cache_dir().join("previews")
}

/// Transient crash-recovery session pointer (`Tier 3`).
pub fn recovery_session_path() -> PathBuf {
    cache_dir().join("active_session.json")
}

// ─── Tier 4: Active Per-PID Job Scratch with RAII Auto-Delete ────────────────

pub fn scratch_root() -> PathBuf {
    std::env::temp_dir().join("vellum")
}

pub fn current_run_scratch_dir() -> PathBuf {
    scratch_root().join(format!("run_{}", std::process::id()))
}

/// Creates a unique scratch file path inside `<temp>/cinesub-studio/run_<pid>/` wrapped in an
/// RAII guard that removes the file automatically on drop (success, error, or cancellation).
pub fn scratch_file(prefix: &str, ext: &str) -> ScratchFile {
    let dir = current_run_scratch_dir();
    let _ = std::fs::create_dir_all(&dir);
    let seq = SCRATCH_SEQ.fetch_add(1, Ordering::Relaxed);
    let clean_ext = ext.trim_start_matches('.');
    let filename = if clean_ext.is_empty() {
        format!("{prefix}_{seq}")
    } else {
        format!("{prefix}_{seq}.{clean_ext}")
    };
    ScratchFile {
        path: dir.join(filename),
    }
}

/// Creates a unique scratch subdirectory inside `<temp>/cinesub-studio/run_<pid>/` wrapped in
/// an RAII guard that deletes the entire directory tree on drop.
pub fn scratch_dir(prefix: &str) -> ScratchDir {
    let seq = SCRATCH_SEQ.fetch_add(1, Ordering::Relaxed);
    let path = current_run_scratch_dir().join(format!("{prefix}_{seq}"));
    let _ = std::fs::create_dir_all(&path);
    ScratchDir { path }
}

pub struct ScratchFile {
    path: PathBuf,
}

impl ScratchFile {
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for ScratchFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

pub struct ScratchDir {
    path: PathBuf,
}

impl ScratchDir {
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

// ─── One-Time Legacy Migration (`cinesub-studio` -> `vellum` & Tier 2/3) ────

fn legacy_cinesub_config_dir() -> PathBuf {
    config_dir()
        .parent()
        .map(|p| p.join("cinesub-studio"))
        .unwrap_or_else(|| config_dir().join("cinesub-studio"))
}

fn legacy_cinesub_data_dir() -> PathBuf {
    data_dir()
        .parent()
        .map(|p| p.join("cinesub-studio"))
        .unwrap_or_else(|| data_dir().join("cinesub-studio"))
}

/// Safely migrates settings, glossaries, saved projects, AI models, and managed tools
/// from legacy `cinesub-studio` directories into `vellum` OS-standard Tier 1/2/3 folders.
/// Never overwrites newer destination files; safe to call on every startup.
pub fn migrate_legacy_config_storage() {
    let cfg = config_dir();
    let data = data_dir();

    // 1. Migrate legacy v1.x CineSub Studio config & data into Vellum (copy/move without clobbering)
    let old_cfg = legacy_cinesub_config_dir();
    if old_cfg.is_dir() && old_cfg != cfg {
        for fname in ["settings.json", "custom_bibles.json", "watch_history.json"] {
            migrate_single_file(&old_cfg.join(fname), &cfg.join(fname));
        }
        migrate_dir_contents(&old_cfg.join("series_memory"), &cfg.join("series_memory"));
        migrate_dir_contents(&old_cfg.join("projects"), &saved_projects_dir());
        migrate_dir_contents(&old_cfg.join("thumbs"), &thumbs_dir());
        migrate_dir_contents(&old_cfg.join("backups"), &backups_dir());
        migrate_single_file(&old_cfg.join("tm_cache.json"), &tm_cache_path());
        migrate_single_file(
            &old_cfg.join("active_session.json"),
            &recovery_session_path(),
        );
    }
    let old_data = legacy_cinesub_data_dir();
    if old_data.is_dir() && old_data != data {
        migrate_dir_contents(&old_data.join("projects"), &saved_projects_dir());
        migrate_dir_contents(&old_data.join("models"), &data.join("models"));
        migrate_dir_contents(&old_data.join("bin"), &data.join("bin"));
        migrate_single_file(&old_data.join("tm_cache.json"), &tm_cache_path());
    }

    // 2. Migrate any legacy flat files directly inside config_dir() into Tier 2/3
    migrate_dir_contents(&cfg.join("projects"), &saved_projects_dir());
    migrate_dir_contents(&cfg.join("thumbs"), &thumbs_dir());
    migrate_dir_contents(&cfg.join("backups"), &backups_dir());
    migrate_single_file(&cfg.join("tm_cache.json"), &tm_cache_path());
    migrate_single_file(&cfg.join("active_session.json"), &recovery_session_path());
}

fn migrate_single_file(src: &Path, dst: &Path) {
    if !src.is_file() || dst.exists() {
        return;
    }
    if let Some(parent) = dst.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if std::fs::rename(src, dst).is_err() && std::fs::copy(src, dst).is_ok() {
        let _ = std::fs::remove_file(src);
    }
}

fn migrate_dir_contents(src_dir: &Path, dst_dir: &Path) {
    if !src_dir.is_dir() || src_dir == dst_dir {
        return;
    }
    let Ok(entries) = std::fs::read_dir(src_dir) else {
        return;
    };
    let _ = std::fs::create_dir_all(dst_dir);
    for entry in entries.flatten() {
        let src = entry.path();
        if !src.is_file() {
            continue;
        }
        let Some(name) = src.file_name() else {
            continue;
        };
        let dst = dst_dir.join(name);
        if !dst.exists() {
            if std::fs::rename(&src, &dst).is_err() && std::fs::copy(&src, &dst).is_ok() {
                let _ = std::fs::remove_file(&src);
            }
        }
    }
    // Remove legacy empty folder once everything moved cleanly
    let _ = std::fs::remove_dir(src_dir);
}

// ─── Cleanup & Retention Engine ──────────────────────────────────────────────

/// Removes dead-PID scratch directories, legacy `/tmp/dizi-*` & `/tmp/cinesub_*` orphans,
/// and optionally wipes ephemeral `previews/` on launch.
pub fn cleanup_startup_orphans(clean_previews: bool) -> CleanupResult {
    let mut res = CleanupResult::default();
    let my_pid = std::process::id();

    // 1. Sweep dead-PID run_<pid> folders under <temp>/cinesub-studio/
    if let Ok(entries) = std::fs::read_dir(scratch_root()) {
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            let name_s = name.to_string_lossy();
            if let Some(pid_str) = name_s.strip_prefix("run_") {
                if let Ok(pid) = pid_str.parse::<u32>() {
                    if pid == my_pid || is_pid_alive(pid, &path) {
                        continue;
                    }
                    res.merge(remove_path_counted(&path));
                }
            }
        }
    }

    // 2. Sweep legacy flat `/tmp/dizi-*` and `/tmp/cinesub_*` leftovers older than 5 minutes
    let stale_cutoff = Duration::from_secs(300);
    if let Ok(entries) = std::fs::read_dir(std::env::temp_dir()) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let s = name.to_string_lossy();
            let is_legacy = s.starts_with("dizi-")
                || s.starts_with("dizi_")
                || s.starts_with("cinesub_test10s_")
                || s.starts_with("cinesub_studio_live_preview")
                || s.starts_with("cinesub_vocals_")
                || s.starts_with("cinesub_burn_")
                || s.starts_with("cinesub_prev_")
                || s.starts_with("cinesub_mux_")
                || s.starts_with("cinesub_ext_")
                || s.starts_with("cinesub_logo_")
                || s.starts_with("cinesub_src_parse_");
            if !is_legacy {
                continue;
            }
            let path = entry.path();
            if is_older_than(&path, stale_cutoff) {
                res.merge(remove_path_counted(&path));
            }
        }
    }

    // 3. Wipe ephemeral preview clips / live preview ASS files on startup
    if clean_previews {
        res.merge(clear_dir_contents(&previews_dir()));
    }

    res
}

/// Removes the current process's scratch directory and ephemeral previews on graceful app exit.
pub fn cleanup_on_exit(clean_previews: bool) {
    let _ = std::fs::remove_dir_all(current_run_scratch_dir());
    if clean_previews {
        let _ = clear_dir_contents(&previews_dir());
    }
}

/// Executes full retention cleanup across Tier 3 disposable directories (`drafts/`, `thumbs/`,
/// `backups/`, `previews/`) and dead Tier 4 scratch. NEVER deletes permanent saved projects.
pub fn run_retention_cleanup(policy: &CleanupPolicy) -> CleanupResult {
    let mut res = cleanup_startup_orphans(policy.clean_previews_on_startup);

    if let Some(max_age) = policy.retention.duration() {
        res.merge(prune_dir_older_than(&drafts_dir(), max_age));
        res.merge(prune_dir_older_than(&thumbs_dir(), max_age));
        res.merge(prune_dir_older_than(&backups_dir(), max_age));
        res.merge(prune_dir_older_than(&logs_dir(), max_age));
    }

    if policy.prune_missing_video_drafts {
        res.merge(prune_missing_video_drafts());
    }

    res
}

/// Immediately clears all ephemeral preview clips, live preview files, and thumbnail cache.
pub fn clean_temp_and_caches() -> CleanupResult {
    let mut res = cleanup_startup_orphans(true);
    res.merge(clear_dir_contents(&thumbs_dir()));
    res.merge(clear_dir_contents(&backups_dir()));
    res
}

/// Immediately discards all unsaved drafts in `Tier 3` (`drafts/`).
/// Permanently saved projects in `Tier 2` (`projects/`) are untouched.
pub fn clear_unsaved_drafts() -> CleanupResult {
    clear_dir_contents(&drafts_dir())
}

/// Prunes unsaved draft files whose source video no longer exists on disk.
/// Permanent user-saved projects in `saved_projects_dir()` are never touched.
/// A draft that still has a saved project snapshot is kept so the project can be
/// relinked to a moved source without losing newer recovery work.
pub fn prune_missing_video_drafts() -> CleanupResult {
    let mut res = CleanupResult::default();
    let Ok(entries) = std::fs::read_dir(drafts_dir()) else {
        return res;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Ok(raw) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
            continue;
        };
        let media = val
            .get("media_path")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim();
        if draft_source_missing(&path, media) {
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                let thumb = thumbs_dir().join(format!("{stem}.png"));
                if thumb.is_file() {
                    res.merge(remove_path_counted(&thumb));
                }
            }
            res.merge(remove_path_counted(&path));
        }
    }
    res
}

fn draft_source_missing(draft_path: &Path, media: &str) -> bool {
    if media.is_empty() || Path::new(media).exists() {
        return false;
    }
    let Some(name) = draft_path.file_name() else {
        return true;
    };
    !saved_projects_dir().join(name).is_file()
}

/// Computes live disk usage breakdown across all CineSub Studio storage tiers.
pub fn inspect_storage_usage(workspace_models_dir: Option<&Path>) -> StorageUsageReport {
    let mut temp_and_previews = dir_stats(&previews_dir());
    let scratch = dir_stats(&scratch_root());
    temp_and_previews.files += scratch.files;
    temp_and_previews.bytes += scratch.bytes;

    let mut models_and_tools = dir_stats(&models_dir());
    let bins = dir_stats(&managed_bin_dir());
    models_and_tools.files += bins.files;
    models_and_tools.bytes += bins.bytes;
    if let Some(ws_models) = workspace_models_dir {
        if ws_models != models_dir() && ws_models.is_dir() {
            let ws = dir_stats(ws_models);
            models_and_tools.files += ws.files;
            models_and_tools.bytes += ws.bytes;
        }
    }

    let tm_path = tm_cache_path();
    let tm_cache = if tm_path.is_file() {
        DirStats {
            files: 1,
            bytes: std::fs::metadata(&tm_path).map(|m| m.len()).unwrap_or(0),
        }
    } else {
        DirStats::default()
    };

    StorageUsageReport {
        temp_and_previews,
        thumbs: dir_stats(&thumbs_dir()),
        backups: dir_stats(&backups_dir()),
        unsaved_drafts: dir_stats(&drafts_dir()),
        saved_projects: dir_stats(&saved_projects_dir()),
        tm_cache,
        models_and_tools,
    }
}

pub fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.2} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

// ─── Internal Helpers ────────────────────────────────────────────────────────

fn dir_stats(dir: &Path) -> DirStats {
    let mut out = DirStats::default();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let sub = dir_stats(&path);
            out.files += sub.files;
            out.bytes += sub.bytes;
        } else if let Ok(meta) = entry.metadata() {
            out.files += 1;
            out.bytes += meta.len();
        }
    }
    out
}

fn clear_dir_contents(dir: &Path) -> CleanupResult {
    let mut res = CleanupResult::default();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return res;
    };
    for entry in entries.flatten() {
        res.merge(remove_path_counted(&entry.path()));
    }
    res
}

fn prune_dir_older_than(dir: &Path, max_age: Duration) -> CleanupResult {
    let mut res = CleanupResult::default();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return res;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if is_older_than(&path, max_age) {
            res.merge(remove_path_counted(&path));
        }
    }
    res
}

fn is_older_than(path: &Path, max_age: Duration) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    let Ok(modified) = meta.modified() else {
        return false;
    };
    let Ok(elapsed) = SystemTime::now().duration_since(modified) else {
        return false;
    };
    elapsed >= max_age
}

fn remove_path_counted(path: &Path) -> CleanupResult {
    let mut res = CleanupResult::default();
    if path.is_dir() {
        let st = dir_stats(path);
        if std::fs::remove_dir_all(path).is_ok() {
            res.add(st.files.max(1), st.bytes);
        }
    } else if path.is_file() {
        let sz = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        if std::fs::remove_file(path).is_ok() {
            res.add(1, sz);
        }
    }
    res
}

fn is_pid_alive(pid: u32, dir_path: &Path) -> bool {
    #[cfg(target_os = "linux")]
    {
        let _ = dir_path;
        Path::new(&format!("/proc/{pid}")).exists()
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = pid;
        // On Windows/macOS, treat scratch folders modified within the last 2 hours as active
        // so concurrent CineSub Studio instances never delete each other's in-flight scratch.
        !is_older_than(dir_path, Duration::from_secs(7_200))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scratch_file_and_dir_auto_delete_on_drop() {
        let f_path;
        {
            let guard = scratch_file("unit_test_audio", "wav");
            f_path = guard.path().to_path_buf();
            std::fs::write(&f_path, b"hello-scratch").unwrap();
            assert!(f_path.is_file());
        }
        assert!(!f_path.exists(), "ScratchFile must auto-delete on Drop");

        let d_path;
        {
            let guard = scratch_dir("unit_test_unpack");
            d_path = guard.path().to_path_buf();
            std::fs::write(d_path.join("inner.txt"), b"x").unwrap();
            assert!(d_path.is_dir());
        }
        assert!(!d_path.exists(), "ScratchDir must auto-delete on Drop");
    }

    #[test]
    fn format_bytes_readable() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2.0 KB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5.0 MB");
    }

    #[test]
    fn missing_source_drafts_survive_when_a_saved_project_can_be_relinked() {
        let name = format!(
            "{:016x}.json",
            0xfeed_face_dead_beef ^ u64::from(std::process::id())
        );
        let draft = drafts_dir().join(&name);
        let saved = saved_projects_dir().join(&name);
        std::fs::create_dir_all(drafts_dir()).unwrap();
        std::fs::create_dir_all(saved_projects_dir()).unwrap();
        let missing = "/definitely/missing/vellum-relink-source.mp4";
        assert!(draft_source_missing(&draft, missing));
        std::fs::write(&saved, b"{}").unwrap();
        assert!(!draft_source_missing(&draft, missing));
        std::fs::remove_file(&saved).unwrap();
        assert!(draft_source_missing(&draft, missing));
        assert!(!draft_source_missing(&draft, ""));
    }

    #[test]
    fn retention_days_values() {
        assert_eq!(RetentionDays::Days7.days(), Some(7));
        assert_eq!(RetentionDays::Days30.days(), Some(30));
        assert_eq!(RetentionDays::Never.days(), None);
        assert!(RetentionDays::Never.duration().is_none());
    }

    #[test]
    fn diagnostics_summary_contains_version_and_tiers() {
        let diag = build_diagnostics_summary("2.0.0", "Vulkan Test GPU", None);
        assert!(diag.contains("Vellum Diagnostics"));
        assert!(diag.contains("Version: 2.0.0"));
        assert!(diag.contains("GPU: Vulkan Test GPU"));
        assert!(diag.contains("Storage:"));
    }
}
