use rune::Pixels;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use vellum_core::ProgressEvent;
use vellum_core::downloads::{DownloadProgress, DownloadableId};
use vellum_core::edit::{
    BurnProgress, LogoOverlayConfig, VideoBlurMask, decode_image_rgba, decode_logo_image,
};
use vellum_core::glossary::SeriesPreset;
use vellum_core::speaker::{DiarizationReport, VoiceGenderReport};
use vellum_core::subtitle::{AssStyleConfig, BurnTrackMode, TranscriptSegment};
use vellum_core::translate::{ProofreadScope, TargetLanguage};
use vellum_core::updater::UpdateCheckResult;
use vellum_core::ytdl::UrlDownloadProgress;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum NavPage {
    Dashboard,
    Studio,
    BatchQueue,
    AssaDesigner,
    ExportBurn,
    SyncTiming,
    EditQc,
    CompareMerge,
    Translator,
    Glossaries,
    Downloads,
    Settings,
}

impl NavPage {
    pub fn title(self) -> &'static str {
        match self {
            Self::Dashboard => "Projects",
            Self::Studio => "Studio",
            Self::BatchQueue => "Batch Queue",
            Self::AssaDesigner => "ASSA & Logo Designer",
            Self::ExportBurn => "Export & Burn",
            Self::SyncTiming => "Sync & Timing",
            Self::EditQc => "Edit & QC",
            Self::CompareMerge => "Compare & Merge",
            Self::Translator => "AI Fix & Translate",
            Self::Glossaries => "Glossaries",
            Self::Downloads => "Downloads & Setup",
            Self::Settings => "Settings",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum StudioViewMode {
    List,
    Source,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CompareFilter {
    All,
    DiffsOnly,
    TimingOnly,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CueDragMode {
    Move,
    ResizeStart,
    ResizeEnd,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ActiveSplitter {
    None,
    Sidebar,
    RightDock,
    Monitor,
    Timeline,
    EditorBar,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum StudioDockTab {
    Cue,
    Tools,
    Style,
    Pipeline,
    Display,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ToolsSubTab {
    Edit,
    Sync,
    Qc,
    Stats,
}

#[allow(dead_code)]
impl ToolsSubTab {
    pub const ALL: &'static [ToolsSubTab] = &[Self::Edit, Self::Sync, Self::Qc, Self::Stats];
    pub fn label(self) -> &'static str {
        match self {
            Self::Edit => "Edit",
            Self::Sync => "Sync",
            Self::Qc => "QC",
            Self::Stats => "Export",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum StyleSubTab {
    Logo,
    Assa,
}

#[allow(dead_code)]
impl StyleSubTab {
    pub const ALL: &'static [StyleSubTab] = &[Self::Logo, Self::Assa];
    pub fn label(self) -> &'static str {
        match self {
            Self::Logo => "Logo",
            Self::Assa => "ASSA",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AssaBgMode {
    Video,
    DarkNight,
    BrightSnow,
    SplitDay,
}

impl AssaBgMode {
    pub const ALL: &'static [Self] = &[
        Self::Video,
        Self::DarkNight,
        Self::BrightSnow,
        Self::SplitDay,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Video => "Video",
            Self::DarkNight => "Night",
            Self::BrightSnow => "Snow",
            Self::SplitDay => "Split",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ExportPreviewMode {
    LiveWysiwyg,
    ExactFfmpegFrame,
    CompletedVideo,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AssaDesignTab {
    SubtitleStyle,
    Layout,
    Effects,
    Styles,
    LogoWatermark,
}

impl AssaDesignTab {
    pub const ALL: [Self; 5] = [
        Self::SubtitleStyle,
        Self::Layout,
        Self::Effects,
        Self::Styles,
        Self::LogoWatermark,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::SubtitleStyle => "Typography",
            Self::Layout => "Layout",
            Self::Effects => "Effects",
            Self::Styles => "Styles",
            Self::LogoWatermark => "Logo",
        }
    }

    pub fn next(self, reverse: bool) -> Self {
        let current = Self::ALL.iter().position(|&tab| tab == self).unwrap_or(0);
        let offset = if reverse { Self::ALL.len() - 1 } else { 1 };
        Self::ALL[(current + offset) % Self::ALL.len()]
    }
}

#[derive(Clone, Debug)]
pub struct HistoryEntry {
    pub label: String,
    pub segments: Vec<TranscriptSegment>,
}

#[derive(Clone, Debug)]
pub struct DesignSnapshot {
    pub label: String,
    pub ass_style: AssStyleConfig,
    pub logo: LogoOverlayConfig,
    pub extra_logos: Vec<LogoOverlayConfig>,
    pub blur_masks: Vec<VideoBlurMask>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SettingsTab {
    Appearance,
    Engine,
    AudioVad,
    WhisperMusic,
    Translation,
    Paths,
}

impl SettingsTab {
    pub const ALL: &'static [SettingsTab] = &[
        Self::Appearance,
        Self::Engine,
        Self::AudioVad,
        Self::WhisperMusic,
        Self::Translation,
        Self::Paths,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Appearance => "UI",
            Self::Engine => "GPU",
            Self::AudioVad => "Audio",
            Self::WhisperMusic => "Whisper",
            Self::Translation => "Translate",
            Self::Paths => "Paths",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SegmentFilter {
    All,
    Dialogue,
    Music,
    Issues,
}

#[derive(Clone, Debug)]
pub enum JobStatus {
    Idle,
    Running {
        stage: String,
        progress: f32,
        detail: String,
    },
    Done {
        summary: String,
    },
    Error(String),
    SetupRequired(SetupIssue),
    DownloadError {
        id: DownloadableId,
        detail: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupIssue {
    Whisper,
    Ffmpeg,
}

impl SetupIssue {
    pub fn title(self) -> &'static str {
        match self {
            Self::Whisper => "Whisper model unavailable",
            Self::Ffmpeg => "FFmpeg is unavailable",
        }
    }
}

#[derive(Clone, Debug)]
pub enum QueueItemStatus {
    Pending,
    Running {
        progress: f32,
        stage: String,
    },
    Done {
        cues: usize,
        music: usize,
        outputs: Vec<PathBuf>,
    },
    Failed(String),
}

#[derive(Clone, Debug)]
pub struct QueueItem {
    pub id: u64,
    pub path: PathBuf,
    pub series: SeriesPreset,
    pub status: QueueItemStatus,
}

pub enum BgMessage {
    Pipeline(ProgressEvent),
    TranscriptionCancelled,
    TranscriptionTranslationFailed(String),
    QueueItemStart {
        id: u64,
    },
    QueueItemProgress {
        id: u64,
        progress: f32,
        stage: String,
    },
    QueueItemDone {
        id: u64,
        cues: usize,
        music: usize,
        saved: Vec<PathBuf>,
    },
    QueueItemFailed {
        id: u64,
        error: String,
    },
    QueueFinished {
        completed: usize,
        failed: usize,
    },
    TranslateBatch {
        done: usize,
        total: usize,
        pairs: Vec<(usize, String)>,
    },
    TranslateFinished {
        lang: TargetLanguage,
        count: usize,
        saved: Option<PathBuf>,
    },
    TranslateFailed(String),
    ProofreadOriginalBatch {
        done: usize,
        total: usize,
        pairs: Vec<(usize, String)>,
        two_stage: bool,
    },
    ProofreadCombinedBatch {
        done: usize,
        total: usize,
        triples: Vec<(usize, String, String)>,
    },
    AiStreamStatus(String),
    ProofreadFinished {
        scope: ProofreadScope,
        original_changed: usize,
        translated_count: usize,
        saved: Vec<PathBuf>,
    },
    ProofreadFailed(String),
    SingleCueAiDone {
        index: usize,
        translation: String,
        model: String,
        prompt_tokens: u64,
        completion_tokens: u64,
    },
    SingleCueAiFailed(String),
    PickedMedia(Vec<PathBuf>),
    PickedVideoAttachment {
        subtitle_source: PathBuf,
        video: Option<PathBuf>,
    },
    PickedSavedProject(Option<PathBuf>),
    PickedReplacementMedia {
        old: PathBuf,
        replacement: Option<PathBuf>,
    },
    PickedSrt(Option<PathBuf>),
    PickedAppendSub(Option<PathBuf>),
    PickedBurnSub(Option<PathBuf>),
    PickedCompareSub(Option<PathBuf>),
    PickedLogo(Option<PathBuf>),
    PickedExtraLogo(usize, Option<PathBuf>),
    PickedIntroClip(Option<PathBuf>),
    PickedOutroClip(Option<PathBuf>),
    PickedAssImport(Option<PathBuf>),
    PickedAssExport(Option<PathBuf>),
    PickedBibleImport(Option<PathBuf>),
    PickedBibleExport(Option<PathBuf>),
    PickedProfileImport(Option<PathBuf>),
    PickedProfileExport(Option<PathBuf>),
    EntityScoutDone(Vec<vellum_core::series_memory::LearnedEntity>),
    EntityScoutFailed(String),
    CastFetchDone(vellum_core::entity_grounding::GroundedShowContext),
    CastFetchFailed(String),
    WaveformReady {
        path: PathBuf,
        peaks: Vec<f32>,
        duration_s: f64,
        video_size: (u32, u32),
    },
    ShotChangesReady {
        path: PathBuf,
        shots_ms: Vec<i64>,
    },
    ShotChangesFailed(String),
    ExtractedSubs(Vec<TranscriptSegment>),
    ExtractedSubsFailed(String),
    BurnProgress(BurnProgress),
    BurnDone(PathBuf),
    BurnFailed(String),
    DownloadProgress(DownloadProgress),
    DownloadDone {
        label: String,
    },
    DownloadFailed {
        id: DownloadableId,
        detail: String,
    },
    DownloadCancelled,
    UrlDownloadProgress(UrlDownloadProgress),
    UrlDownloadDone(PathBuf),
    AudioImportFinished(Result<PathBuf, String>),
    AudioExportProgress {
        processed_s: f64,
        duration_s: f64,
    },
    AudioExportFinished {
        source: PathBuf,
        result: Result<Option<PathBuf>, String>,
    },
    UrlDownloadFailed(String),
    VoiceGenderDone {
        updates: Vec<(usize, String)>,
        report: VoiceGenderReport,
    },
    VoiceGenderFailed(String),
    DiarizationDone {
        updates: Vec<(usize, String)>,
        report: DiarizationReport,
    },
    DiarizationFailed(String),
    PickedWatchFolder(Option<PathBuf>),
    UpdateCheckDone(Result<UpdateCheckResult, String>),
    UpdateDownloadProgress {
        pct: f32,
        got: u64,
        total: u64,
    },
    UpdateDownloadDone(Result<PathBuf, String>),
    RescueProgress {
        done: usize,
        total: usize,
        detail: String,
    },
    RescueDone {
        rescued: Vec<TranscriptSegment>,
        regions_count: usize,
    },
    RescueFailed(String),
    MultiLangProgress {
        lang_idx: usize,
        total_langs: usize,
        lang_label: String,
        detail: String,
    },
    MultiLangDone {
        languages_done: usize,
        exported_files: Vec<PathBuf>,
        mkv_path: Option<PathBuf>,
    },
    MultiLangFailed(String),
}

/// Per-video isolated workspace state saved under `~/.config/vellum/projects/<hash>.json`.
/// Ensures every video/episode keeps its own independent logo, .ASS style, series preset,
/// burn track selection, and transcribed/translated subtitles with zero bleed between videos.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(super) struct VideoProjectState {
    pub(super) schema_version: u32,
    pub(super) revision: u64,
    pub(super) media_path: String,
    pub(super) project_name: String,
    pub(super) series: SeriesPreset,
    pub(super) target_lang: TargetLanguage,
    pub(super) logo: LogoOverlayConfig,
    #[serde(default)]
    pub(super) extra_logos: Vec<LogoOverlayConfig>,
    #[serde(default)]
    pub(super) blur_masks: Vec<VideoBlurMask>,
    pub(super) ass_style: AssStyleConfig,
    pub(super) burn_track_mode: BurnTrackMode,
    pub(super) burn_external_sub_path: String,
    pub(super) episode_notes: String,
    pub(super) segments: Vec<TranscriptSegment>,
    #[serde(default)]
    pub(super) qc_pass_pct: u8,
    #[serde(default)]
    pub(super) rendered_mp4: Option<String>,
}

impl Default for VideoProjectState {
    fn default() -> Self {
        Self {
            schema_version: super::project_store::SCHEMA_VERSION,
            revision: 0,
            media_path: String::new(),
            project_name: String::new(),
            series: SeriesPreset::HollywoodCinema,
            target_lang: TargetLanguage::English,
            logo: LogoOverlayConfig::default(),
            extra_logos: Vec::new(),
            blur_masks: Vec::new(),
            ass_style: AssStyleConfig::default(),
            burn_track_mode: BurnTrackMode::OriginalOnly,
            burn_external_sub_path: String::new(),
            episode_notes: String::new(),
            segments: Vec::new(),
            qc_pass_pct: 100,
            rendered_mp4: None,
        }
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct RecoverySession {
    pub media_path: PathBuf,
    pub filename: String,
    pub cues: usize,
    pub translated: usize,
}

pub(super) fn recovery_session_path() -> PathBuf {
    vellum_core::storage::recovery_session_path()
}

pub(super) fn load_recovery_session() -> Option<RecoverySession> {
    let raw = std::fs::read_to_string(recovery_session_path()).ok()?;
    let sess: RecoverySession = serde_json::from_str(&raw).ok()?;
    if sess.media_path.is_file() && read_newer_draft(&sess.media_path).is_some() {
        Some(sess)
    } else {
        None
    }
}

pub(super) fn save_recovery_session(sess: &RecoverySession) {
    let p = recovery_session_path();
    if let Ok(json) = serde_json::to_string_pretty(sess) {
        let _ = vellum_core::platform::atomic_write(&p, json);
    }
}

pub(super) fn clear_recovery_session() {
    let _ = std::fs::remove_file(recovery_session_path());
}

pub(super) fn is_project_source(path: &Path) -> bool {
    is_subtitle_file(path)
        || vellum_core::edit::is_audio_only_path(path)
        || path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| {
                matches!(
                    ext.to_ascii_lowercase().as_str(),
                    "mp4"
                        | "mkv"
                        | "webm"
                        | "mov"
                        | "avi"
                        | "m4v"
                        | "mpeg"
                        | "mpg"
                        | "ts"
                        | "mts"
                        | "m2ts"
                )
            })
}

pub(super) fn is_subtitle_file(path: &Path) -> bool {
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(
        extension.as_str(),
        "srt" | "vtt" | "ass" | "ssa" | "sbv" | "sub" | "ttml" | "xml" | "csv" | "txt"
    )
}

pub(super) fn read_project(path: &Path) -> Option<VideoProjectState> {
    super::project_store::load(path).ok().flatten()
}

pub(super) fn read_newer_draft(media: &Path) -> Option<VideoProjectState> {
    newer_draft(
        &video_project_file_path(media),
        &video_draft_file_path(media),
    )
}

fn newer_draft(saved_path: &Path, draft_path: &Path) -> Option<VideoProjectState> {
    let draft = read_project(draft_path)?;
    let Some(saved) = read_project(saved_path) else {
        return Some(draft);
    };
    if saved.revision != 0 && draft.revision != 0 {
        return (draft.revision > saved.revision).then_some(draft);
    }
    // Legacy snapshots lack revisions. Compare the files' timestamps.
    let saved_time = std::fs::metadata(saved_path).ok()?.modified().ok()?;
    let draft_time = std::fs::metadata(draft_path).ok()?.modified().ok()?;
    (draft_time > saved_time).then_some(draft)
}

pub(super) fn next_project_revision(previous: u64) -> u64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |age| age.as_nanos().min(u64::MAX as u128) as u64);
    now.max(previous.saturating_add(1))
}

pub(super) fn clear_recovery_for(media: &Path) {
    let session = std::fs::read(recovery_session_path())
        .ok()
        .and_then(|bytes| serde_json::from_slice::<RecoverySession>(&bytes).ok());
    if session.is_some_and(|session| media_path_hash(&session.media_path) == media_path_hash(media))
    {
        clear_recovery_session();
    }
}

fn media_path_hash(media_path: &Path) -> u64 {
    let canonical = std::fs::canonicalize(media_path).unwrap_or_else(|_| media_path.to_path_buf());
    let key = canonical.to_string_lossy();
    // Deterministic 64-bit FNV-1a hash of canonical media path
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in key.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

/// Tier 2 permanent user-saved project path (NEVER auto-deleted by retention cleanup).
pub(super) fn video_project_file_path(media_path: &Path) -> PathBuf {
    let hash = media_path_hash(media_path);
    vellum_core::storage::saved_projects_dir().join(format!("{hash:016x}.json"))
}

/// Tier 3 disposable unsaved working draft path (auto-deleted after retention TTL).
pub(super) fn video_draft_file_path(media_path: &Path) -> PathBuf {
    let hash = media_path_hash(media_path);
    vellum_core::storage::drafts_dir().join(format!("{hash:016x}.json"))
}

/// Tier 3 cached thumbnail PNG path (auto-deleted after retention TTL).
pub(super) fn video_thumb_file_path(media_path: &Path) -> PathBuf {
    let hash = media_path_hash(media_path);
    vellum_core::storage::thumbs_dir().join(format!("{hash:016x}.png"))
}

pub(super) fn delete_video_project_file(media_path: &Path) {
    let _ = std::fs::remove_file(video_project_file_path(media_path));
    let _ = std::fs::remove_file(video_draft_file_path(media_path));
    let _ = std::fs::remove_file(video_thumb_file_path(media_path));
}

pub(super) fn promote_draft_to_saved_project(media_path: &Path) -> Result<(), String> {
    let mut draft = read_newer_draft(media_path).ok_or("No newer recovery draft to save.")?;
    let saved = video_project_file_path(media_path);
    let existing = super::project_store::load(&saved).map_err(|error| {
        format!(
            "Cannot replace unreadable project {}: {error}",
            saved.display()
        )
    })?;
    draft.revision = next_project_revision(
        draft
            .revision
            .max(existing.map_or(0, |project| project.revision)),
    );
    super::project_store::save(&saved, &draft)
        .map_err(|error| format!("Could not save {}: {error}", saved.display()))?;
    let _ = std::fs::remove_file(video_draft_file_path(media_path));
    clear_recovery_for(media_path);
    Ok(())
}

#[derive(Clone, Debug)]
pub struct RecentProjectSummary {
    pub media_path: PathBuf,
    pub filename: String,
    pub project_name: String,
    pub modified: std::time::SystemTime,
    pub series: SeriesPreset,
    pub cues: usize,
    pub translated: usize,
    pub exists_on_disk: bool,
    pub has_newer_draft: bool,
    /// Saved project or auto-expiring draft.
    pub is_saved_permanently: bool,
}

fn collect_projects_from_dir(
    dir: &Path,
    is_saved_permanently: bool,
    seen_hashes: &mut std::collections::HashSet<String>,
    items: &mut Vec<(std::time::SystemTime, RecentProjectSummary)>,
) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let stem = p
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        if seen_hashes.contains(&stem) {
            continue;
        }
        let mtime = entry
            .metadata()
            .and_then(|m| m.modified())
            .unwrap_or(std::time::UNIX_EPOCH);
        let Ok(raw) = std::fs::read_to_string(&p) else {
            continue;
        };
        let Ok(proj) = serde_json::from_str::<VideoProjectState>(&raw) else {
            continue;
        };
        if proj.media_path.trim().is_empty() {
            continue;
        }
        let mp = PathBuf::from(&proj.media_path);
        let filename = mp
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("video")
            .to_string();
        let translated = proj
            .segments
            .iter()
            .filter(|s| {
                s.translation
                    .as_deref()
                    .is_some_and(|t| !t.trim().is_empty())
            })
            .count();
        let exists_on_disk = mp.is_file();
        let has_newer_draft = if is_saved_permanently {
            read_newer_draft(&mp).is_some()
        } else {
            true
        };
        seen_hashes.insert(stem);
        items.push((
            mtime,
            RecentProjectSummary {
                media_path: mp,
                filename,
                project_name: proj.project_name,
                modified: mtime,
                series: proj.series,
                cues: proj.segments.len(),
                translated,
                exists_on_disk,
                has_newer_draft,
                is_saved_permanently,
            },
        ));
    }
}

pub(super) fn scan_recent_projects() -> Vec<RecentProjectSummary> {
    let mut items: Vec<(std::time::SystemTime, RecentProjectSummary)> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    // Tier 2 saved projects take priority over Tier 3 unsaved drafts
    collect_projects_from_dir(
        &vellum_core::storage::saved_projects_dir(),
        true,
        &mut seen,
        &mut items,
    );
    collect_projects_from_dir(
        &vellum_core::storage::drafts_dir(),
        false,
        &mut seen,
        &mut items,
    );
    items.sort_by_key(|a| std::cmp::Reverse(a.0));
    items.into_iter().map(|(_, s)| s).collect()
}

pub fn shorten_gpu(name: &str) -> String {
    name.replace("AMD Radeon Graphics ", "Radeon ")
        .replace("(RADV RENOIR)", "Vulkan")
        .replace("(radv)", "")
        .trim()
        .to_string()
}

pub(super) fn detect_project_root() -> PathBuf {
    let is_workspace = |root: &Path| {
        root.join("assets/vellum.svg").is_file()
            || vellum_core::downloads::DownloadableId::WHISPER_MODELS
                .iter()
                .filter_map(|id| id.whisper_rel_path())
                .any(|path| root.join(path).is_file())
    };
    if let Ok(cwd) = std::env::current_dir()
        && is_workspace(&cwd)
    {
        return cwd;
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(root) = exe
            .ancestors()
            .skip(1)
            .take(2)
            .find(|dir| is_workspace(dir))
    {
        return root.to_path_buf();
    }
    vellum_core::platform::home_dir().join("Projects/vellum")
}

pub(super) fn toggle_html_wrap(s: &str, tag: &str) -> String {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    if let Some(inner) = s.strip_prefix(&open).and_then(|x| x.strip_suffix(&close)) {
        inner.to_string()
    } else {
        format!("{open}{s}{close}")
    }
}

#[derive(Copy, Clone)]
pub(super) enum DialogKind {
    MediaSingle,
    AttachVideo,
    SavedProject,
    ReplacementMedia,
    MediaMulti,
    Subtitle,
    LogoImage,
}

pub fn load_pixels_from_path(path: &Path, max_dim: u32) -> Option<(Pixels, f32)> {
    let (w, h, rgba) = decode_image_rgba(path, max_dim).ok()?;
    let aspect = (w as f32) / (h.max(1) as f32);
    Some((Pixels::from_rgba(w, h, rgba), aspect))
}

/// Decodes a logo image once and returns its pixels, aspect ratio, and normalized
/// visible (non-transparent) bounds for auto-fitting the opaque background plate.
pub fn load_logo_pixels_from_path(path: &Path, max_dim: u32) -> Option<(Pixels, f32, [f32; 4])> {
    let image = decode_logo_image(path, max_dim).ok()?;
    Some((
        Pixels::from_rgba(image.width, image.height, image.rgba),
        image.aspect,
        image.visible_bounds,
    ))
}

pub(super) fn load_brand_icon(project_root: &Path) -> Option<Pixels> {
    let mut asset_dirs = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(bin_dir) = exe.parent()
    {
        // Look inside the installed bundle before using assets from a source checkout.
        asset_dirs.push(bin_dir.join("assets"));
        if let Some(prefix) = bin_dir.parent() {
            asset_dirs.push(prefix.join("assets"));
            asset_dirs.push(prefix.join("share/vellum/assets"));
            asset_dirs.push(prefix.join("Resources/assets"));
        }
    }
    asset_dirs.push(project_root.join("assets"));
    asset_dirs.push(PathBuf::from("/usr/share/vellum/assets"));
    asset_dirs
        .iter()
        .flat_map(|dir| ["vellum-128.png", "vellum-64.png"].map(|name| dir.join(name)))
        .filter(|path| path.is_file())
        .find_map(|path| load_pixels_from_path(&path, 64).map(|(pixels, _)| pixels))
}

pub(super) fn run_native_file_dialog(kind: DialogKind) -> Vec<PathBuf> {
    let multi = matches!(kind, DialogKind::MediaMulti);
    let (title, filter) = match kind {
        DialogKind::Subtitle => (
            "Open Subtitle File (.srt / .ass / .vtt / .sbv / .sub / .ttml / .csv / .txt)",
            "Subtitles | *.srt *.ass *.ssa *.vtt *.sbv *.sub *.ttml *.xml *.csv *.txt",
        ),
        DialogKind::LogoImage => (
            "Select Logo / Watermark Image",
            "Images | *.png *.webp *.jpg *.jpeg *.svg",
        ),
        DialogKind::AttachVideo => (
            "Choose a video for this subtitle project",
            "Video | *.mp4 *.mkv *.webm *.mov *.avi *.m4v *.mpeg *.mpg *.ts *.mts *.m2ts",
        ),
        DialogKind::MediaMulti => (
            "Select Episodes to Add to Batch Queue",
            "Media files | *.mp4 *.mkv *.webm *.mov *.avi *.wav *.mp3 *.m4a *.flac *.ogg *.aac *.opus",
        ),
        DialogKind::MediaSingle | DialogKind::SavedProject | DialogKind::ReplacementMedia => (
            match kind {
                DialogKind::SavedProject => "Choose the source file for a saved Vellum project",
                DialogKind::ReplacementMedia => "Locate the original project source",
                _ => "Choose video, audio, or subtitles",
            },
            "Project media | *.mp4 *.mkv *.webm *.mov *.avi *.m4v *.mpeg *.mpg *.ts *.mts *.m2ts *.wav *.mp3 *.m4a *.flac *.ogg *.aac *.opus *.srt *.vtt *.ass *.ssa",
        ),
    };
    vellum_core::platform::pick_files(title, multi, &[filter])
}

pub(super) fn pick_dialog(title: &str, multi: bool, filters: &[&str]) -> Vec<PathBuf> {
    vellum_core::platform::pick_files(title, multi, filters)
}

pub(super) fn save_dialog(title: &str, suggested_name: &str, filters: &[&str]) -> Option<PathBuf> {
    vellum_core::platform::save_file(title, suggested_name, filters)
}

/// Discovers installed subtitle-ready font families across Linux (`fc-list`), Windows, and macOS.
pub(super) fn discover_installed_fonts() -> Vec<String> {
    let curated = [
        "Jameel Noori Nastaleeq",
        "Jameel Noori Nastaleeq Kasheeda",
        "Noto Nastaliq Urdu",
        "DejaVu Sans",
        "DejaVu Serif",
        "Noto Sans",
        "Noto Serif",
        "Noto Naskh Arabic",
        "Segoe UI",
        "Arial",
        "Helvetica Neue",
        "Ubuntu",
        "Liberation Sans",
        "Inter",
        "Roboto",
    ];
    let mut set = std::collections::BTreeSet::new();
    if let Ok(out) = Command::new("fc-list").args([":", "family"]).output() {
        if out.status.success() {
            let raw = String::from_utf8_lossy(&out.stdout);
            for line in raw.lines() {
                for fam in line.split(',') {
                    let f = fam.trim();
                    if !f.is_empty() && f.len() <= 48 && !f.starts_with('.') {
                        set.insert(f.to_string());
                    }
                }
            }
        }
    }
    if set.is_empty() {
        #[allow(unused_mut)]
        let mut dirs = vec![vellum_core::downloads::user_fonts_dir()];
        #[cfg(target_os = "windows")]
        dirs.push(PathBuf::from(r"C:\Windows\Fonts"));
        #[cfg(target_os = "macos")]
        {
            dirs.push(PathBuf::from("/Library/Fonts"));
            dirs.push(PathBuf::from("/System/Library/Fonts"));
        }
        for dir in dirs {
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    let ext = p
                        .extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    if !matches!(ext.as_str(), "ttf" | "otf" | "ttc") {
                        continue;
                    }
                    if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                        let clean = stem
                            .replace(" Regular", "")
                            .replace("-Regular", "")
                            .replace("[wght]", "")
                            .trim()
                            .to_string();
                        if !clean.is_empty() && clean.len() <= 32 {
                            set.insert(clean);
                        }
                    }
                }
            }
        }
    }
    // Curated subtitle fonts first, then every other installed family alphabetically.
    let mut found: Vec<String> = curated
        .iter()
        .filter(|c| set.contains(**c))
        .map(|c| c.to_string())
        .collect();
    for family in set {
        if !found.contains(&family) {
            found.push(family);
        }
    }
    if found.is_empty() {
        found = curated.iter().take(8).map(|s| s.to_string()).collect();
    }
    found
}

/// Loads user-installed Urdu Nastaleeq fonts (e.g. Jameel Noori Nastaleeq, Noto Nastaliq Urdu)
/// off the UI thread across Linux (`fc-match`), Windows, and macOS so Rune renders true
/// Nastaleeq calligraphy in Live .ASS & Video previews on every OS.
pub(super) fn spawn_user_urdu_font_loader() -> Receiver<Vec<Vec<u8>>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut blobs = Vec::new();
        let mut found_families = Vec::new();

        // 1. Fontconfig lookup (Linux / systems with fc-match)
        for family in [
            vellum_core::subtitle::JAMEEL_NOORI_NASTALEEQ,
            "Noto Nastaliq Urdu",
        ] {
            if let Ok(output) = Command::new("fc-match")
                .args([
                    "-f",
                    "%{family}\n%{file}",
                    &format!("{family}:style=Regular"),
                ])
                .output()
            {
                if output.status.success() {
                    if let Ok(text) = String::from_utf8(output.stdout) {
                        if let Some((matched, path)) = text.split_once('\n') {
                            if matched
                                .split(',')
                                .any(|name| name.trim().eq_ignore_ascii_case(family))
                            {
                                let path = Path::new(path);
                                if path.metadata().is_ok_and(|m| m.len() <= 32 * 1024 * 1024) {
                                    if let Ok(bytes) = std::fs::read(path) {
                                        blobs.push(bytes);
                                        found_families.push(family);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // 2. Native OS font-directory fallback (Windows & macOS)
        #[allow(unused_mut)]
        let mut search_dirs = vec![vellum_core::downloads::user_fonts_dir()];
        #[cfg(target_os = "windows")]
        search_dirs.push(PathBuf::from(r"C:\Windows\Fonts"));
        #[cfg(target_os = "macos")]
        {
            search_dirs.push(PathBuf::from("/Library/Fonts"));
            search_dirs.push(PathBuf::from("/System/Library/Fonts"));
        }
        for family in [
            vellum_core::subtitle::JAMEEL_NOORI_NASTALEEQ,
            "Noto Nastaliq Urdu",
        ] {
            if found_families.contains(&family) {
                continue;
            }
            let needle: String = family
                .to_lowercase()
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .collect();
            'dirs: for dir in &search_dirs {
                if let Ok(entries) = std::fs::read_dir(dir) {
                    for entry in entries.flatten() {
                        let p = entry.path();
                        if !p.is_file() {
                            continue;
                        }
                        let fname = p
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("")
                            .to_lowercase();
                        let compact: String = fname
                            .chars()
                            .filter(|c| c.is_ascii_alphanumeric())
                            .collect();
                        if compact.contains(&needle)
                            && !compact.contains("kasheeda")
                            && p.metadata().is_ok_and(|m| m.len() <= 32 * 1024 * 1024)
                        {
                            if let Ok(bytes) = std::fs::read(&p) {
                                blobs.push(bytes);
                                break 'dirs;
                            }
                        }
                    }
                }
            }
        }

        let _ = tx.send(blobs);
    });
    rx
}

#[cfg(test)]
mod recovery_tests {
    use super::*;

    #[test]
    fn newer_draft_wins_only_for_explicit_recovery() {
        let root = tempfile::tempdir().unwrap();
        let saved = root.path().join("project.json");
        let draft = root.path().join("draft.json");
        let put = |path: &Path, revision, note: &str| {
            let contents = VideoProjectState {
                revision,
                episode_notes: note.into(),
                ..VideoProjectState::default()
            };
            vellum_core::platform::atomic_write(path, serde_json::to_vec(&contents).unwrap())
                .unwrap();
        };
        put(&saved, 10, "saved");
        put(&draft, 11, "newer draft");
        assert_eq!(read_project(&saved).unwrap().episode_notes, "saved");
        assert_eq!(
            newer_draft(&saved, &draft).unwrap().episode_notes,
            "newer draft"
        );
        put(&saved, 12, "updated save");
        assert!(newer_draft(&saved, &draft).is_none());
        std::fs::write(&saved, "corrupt").unwrap();
        assert_eq!(
            newer_draft(&saved, &draft).unwrap().episode_notes,
            "newer draft"
        );
    }
}
