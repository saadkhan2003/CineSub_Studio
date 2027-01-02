mod ai_jobs;
mod automation_ops;
mod batch_jobs;
mod dashboard_ops;
mod edit_tools;
mod export_folder;
mod font_picker;
mod global_ops;
mod glossary_ops;
mod jobs;
mod launcher;
mod media_import;
mod media_ops;
mod overlays;
mod playback;
mod poll;
mod project;
mod project_store;
mod relink;
mod source_scan;
mod studio_ops;
mod subtitle_preview;
mod system_ops;
mod transcription_audio;
mod types;
mod video_export;
mod workspace_actions;

pub use font_picker::FontFilter;
pub use launcher::{LAUNCHER_SIZE, LauncherPage, ProjectFilter};
pub use poll::poll;
pub(crate) use subtitle_preview::{PreviewContent, offscreen_snapshot};
pub use types::{
    ActiveSplitter, AssaBgMode, AssaDesignTab, BgMessage, CompareFilter, CueDragMode,
    DesignSnapshot, ExportPreviewMode, HistoryEntry, JobStatus, NavPage, QueueItem,
    QueueItemStatus, RecentProjectSummary, RecoverySession, SegmentFilter, SettingsTab, SetupIssue,
    StudioDockTab, StudioViewMode, StyleSubTab, ToolsSubTab, load_logo_pixels_from_path,
    load_pixels_from_path, shorten_gpu,
};
pub use workspace_actions::WorkspaceAction;

use crate::settings::AppSettings;
use crate::state::types::{
    detect_project_root, discover_installed_fonts, load_brand_icon, load_recovery_session,
    scan_recent_projects, spawn_user_urdu_font_loader, video_thumb_file_path,
};
use rune::{Pixels, Player, TextEdit};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use vellum_core::SystemInfo;
use vellum_core::acp::DiscoveredModel;
use vellum_core::downloads::{
    DependencyHealth, DownloadProgress, DownloadableId, detect_dependency_health,
};
use vellum_core::edit::{BurnProgress, LogoOverlayConfig};
use vellum_core::glossary::SeriesPreset;
use vellum_core::subtitle::{BurnTrackMode, SourceViewFormat, TranscriptSegment};
use vellum_core::translate::ProviderPreset;
use vellum_core::ytdl::{CookieBrowser, UrlQuality, installed_cookie_browsers};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum AssCanvasTool {
    Arrange,
    BoxPadding,
    Shadow,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum AssColorTarget {
    Text,
    Outline,
    Background,
    Shadow,
    BoxBorder,
    Translation,
    Music,
    KaraokeSecondary,
}

#[derive(Clone, Copy)]
pub(crate) enum AssCanvasAction {
    Move,
    Resize([f32; 2]),
    ScaleX,
    ScaleY,
    Rotate,
    BoxPadding,
    Shadow,
}

pub(crate) struct AssCanvasDrag {
    pub style: vellum_core::subtitle::AssStyleConfig,
    pub frame_points: [f32; 2],
    pub bounds: [f32; 4],
    pub start: [f32; 2],
    pub action: AssCanvasAction,
    pub snap: [bool; 2],
}

#[derive(Clone, Copy)]
pub(crate) enum OverlayCanvasAction {
    Move,
    Resize([f32; 2]),
    Rotate,
}

pub(crate) enum OverlayCanvasDrag {
    Logo {
        original: LogoOverlayConfig,
        rect: (i32, i32, u32, u32),
        action: OverlayCanvasAction,
        box_points: [f32; 2],
        start: [f32; 2],
    },
}

pub struct State {
    pub project_root: PathBuf,
    pub sys_info: SystemInfo,

    // Persistent A-to-Z settings
    pub settings: AppSettings,
    pub settings_dirty: bool,
    saved_settings: AppSettings,

    // SaaS Navigation
    pub page: NavPage,
    pub launcher: Option<LauncherPage>,
    pub launcher_issue: Option<String>,
    pub launcher_save_error: Option<String>,
    pub launcher_project_name: TextEdit,
    pub launcher_filter: ProjectFilter,
    pub launcher_sort_by_name: bool,
    pub project_name: String,
    expand_studio_window: bool,
    pub studio_dock: StudioDockTab,
    pub tools_sub_tab: ToolsSubTab,
    pub style_sub_tab: StyleSubTab,
    pub settings_tab: SettingsTab,
    pub pending_workspace_action: Option<WorkspaceAction>,
    pub workspace_action_error: Option<String>,
    pub drop_hover: bool,
    pub active_splitter: ActiveSplitter,
    pub layout_picker_open: bool,
    pub shortcuts_modal_open: bool,
    pub shortcut_hints_held: bool,
    pub shortcuts_filter: TextEdit,

    // Active media & inputs
    pub input_path: TextEdit,
    pub custom_glossary: TextEdit,
    pub search_query: TextEdit,
    pub start_sec_input: TextEdit,
    pub duration_sec_input: TextEdit,
    pub series: SeriesPreset,

    // Settings path & API text editors (synced with self.settings)
    pub api_endpoint: TextEdit,
    pub api_model: TextEdit,
    pub api_key: TextEdit,
    pub whisper_model_input: TextEdit,
    pub vad_model_input: TextEdit,
    pub vocal_model_input: TextEdit,

    // Batch Queue
    pub queue: Vec<QueueItem>,
    pub next_queue_id: u64,
    pub queue_running: bool,

    // Subtitle cue sheet & inspector
    pub status: JobStatus,
    pub segments: Vec<TranscriptSegment>,
    pub selected_index: Option<usize>,
    pub cue_editor: TextEdit,
    pub translation_editor: TextEdit,
    pub actor_editor: TextEdit,
    pub filter: SegmentFilter,
    pub saved_files: Vec<PathBuf>,
    pub dirty: bool,
    saved_project_snapshot: Option<types::VideoProjectState>,
    active_draft_revision: Option<u64>,
    pub project_saved_permanently: bool,
    pub toast: Option<String>,
    pub storage_report: vellum_core::storage::StorageUsageReport,

    // Embedded Video & Audio Player + Waveform + Shot Cuts + Native GPU Images
    pub player: Option<Player>,
    pub player_path: Option<PathBuf>,
    pub player_audio_only: bool,
    pub player_time_s: f64,
    pub player_duration_s: f64,
    pub video_size: (u32, u32),
    pub loop_selected_cue: bool,
    pub waveform_peaks: Vec<f32>,
    pub waveform_zoom: f64,
    pub waveform_scroll_s: f64,
    pub waveform_vzoom: f32,
    pub waveform_follow_playhead: bool,
    pub waveform_auto_zoomed: bool,
    pub waveform_snap_shots: bool,
    pub waveform_selection: Option<(f64, f64)>,
    /// Optional on-the-fly Kim_Vocal_2 vocal separation for missing-speech region rescue.
    pub rescue_vocal_split: bool,
    pub waveform_play_stop_s: Option<f64>,
    pub(crate) subtitle_lane_width: f32,
    pub waveform_drag_orig: Option<(usize, i64, i64)>,
    pub shot_changes_ms: Vec<i64>,
    pub brand_icon: Option<Pixels>,
    pub logo_pixels: Option<Pixels>,
    pub logo_aspect: f32,

    // Subtitle Edit A-to-Z Workbench State (History, Regex/Multi-Replace, 2-Pt Sync, Logo px/%, ASSA)
    pub undo_stack: Vec<HistoryEntry>,
    pub redo_stack: Vec<HistoryEntry>,
    pub design_undo_stack: Vec<DesignSnapshot>,
    pub design_redo_stack: Vec<DesignSnapshot>,
    pub number_prev_values: std::collections::HashMap<&'static str, Option<f64>>,
    pub(crate) main_window: Option<rune::WindowHandle>,
    pub(crate) number_scrub_viewport: (f32, f32),
    pub(crate) number_scrub: Option<crate::ui_tools::number_scrub::NumberScrub>,
    pub(crate) slider_drag_snapshot: Option<(&'static str, DesignSnapshot, Option<f64>)>,
    pub find_input: TextEdit,
    pub replace_input: TextEdit,
    pub find_regex: bool,
    pub find_case_sensitive: bool,
    pub replace_in_translations: bool,
    pub multi_replace_input: TextEdit,
    pub shift_ms_input: TextEdit,
    pub speed_pct_input: TextEdit,
    pub sync_pt1_src_ms: Option<i64>,
    pub sync_pt1_dst_ms: Option<i64>,
    pub sync_pt2_src_ms: Option<i64>,
    pub sync_pt2_dst_ms: Option<i64>,
    pub logo_x_input: TextEdit,
    pub logo_y_input: TextEdit,
    pub logo_w_input: TextEdit,
    pub logo_h_input: TextEdit,
    pub logo_start_input: TextEdit,
    pub logo_end_input: TextEdit,
    pub assa_tab: AssaDesignTab,
    pub ass_font_input: TextEdit,
    pub ass_custom_hex_input: TextEdit,
    pub ass_outline_hex_input: TextEdit,
    pub ass_back_hex_input: TextEdit,
    pub ass_shadow_hex_input: TextEdit,
    pub ass_box_border_hex_input: TextEdit,
    pub ass_translation_hex_input: TextEdit,
    pub ass_music_hex_input: TextEdit,
    pub ass_karaoke_hex_input: TextEdit,
    pub ass_sample_text_input: TextEdit,
    pub ass_preset_name_input: TextEdit,
    pub ass_show_safe_guides: bool,
    pub ass_show_code_preview: bool,
    pub(crate) ass_number_drafts:
        std::collections::HashMap<&'static str, rune_headless::NumberFieldState>,
    pub ass_preview_music: bool,
    pub ass_preview_bilingual: bool,
    pub(crate) ass_color_target: Option<AssColorTarget>,
    pub(crate) ass_color_hue: f32,
    pub(crate) ass_canvas_tool: Option<AssCanvasTool>,
    pub(crate) ass_canvas_drag: Option<AssCanvasDrag>,
    pub(crate) overlay_canvas_drag: Option<OverlayCanvasDrag>,
    pub system_fonts: Vec<String>,
    video_export_picker: Option<video_export::VideoExportPicker>,
    pub burn_running: bool,
    pub burn_progress: Option<BurnProgress>,
    pub burn_cancel: Option<Arc<AtomicBool>>,
    pub transcription_cancel: Option<Arc<AtomicBool>>,
    pub audio_export_cancel: Option<Arc<AtomicBool>>,
    last_transcription_audio: Option<(PathBuf, PathBuf)>,
    pub last_rendered_video: Option<PathBuf>,

    // Self-Contained Downloads & Dependency Health Center
    pub deps: DependencyHealth,
    pub download_running: bool,
    pub download_current: Option<DownloadableId>,
    pub download_progress: Option<DownloadProgress>,
    pub download_cancel: Option<Arc<AtomicBool>>,

    // AI Episode Proofread & Translation Job Control
    pub ai_running: bool,
    pub ai_cancel: Option<Arc<AtomicBool>>,
    pub last_ai_summary: Option<String>,

    // Single-Cue AI Re-Fix Modal (with optional extra prompt & default/custom LLM model)
    pub cue_ai_open: bool,
    pub cue_ai_prompt: TextEdit,
    pub cue_ai_provider_override: Option<ProviderPreset>,
    pub cue_ai_model_override: TextEdit,
    pub cue_ai_running: bool,
    pub cue_ai_target_idx: Option<usize>,

    // Subtitle Edit Feature #2: Live Raw Source View (.SRT / .ASS / .VTT)
    pub studio_view_mode: StudioViewMode,
    pub source_format: SourceViewFormat,
    pub source_track: BurnTrackMode,
    pub source_editor: TextEdit,
    pub source_error: Option<String>,

    // Subtitle Edit Feature #3: Side-by-Side Subtitle Compare & Merge by Timecode
    pub compare_label: String,
    pub compare_segments: Vec<TranscriptSegment>,
    pub compare_filter: CompareFilter,

    // Commercial Dashboard: Isolated Per-Video Recent Projects & Crash Recovery + URL Importer
    pub recent_projects: Vec<RecentProjectSummary>,
    pub recovery_prompt: Option<RecoverySession>,
    pub last_autosave_now: f64,
    pub last_autosave_label: Option<String>,
    pub url_input: TextEdit,
    pub url_quality: UrlQuality,
    pub url_cookie_browser: Option<CookieBrowser>,
    pub url_installed_browsers: Vec<CookieBrowser>,
    pub url_downloading: bool,
    pub url_import_error: Option<String>,
    pub local_media_choice: Option<PathBuf>,
    local_media_subtitle: Option<PathBuf>,
    pub local_media_error: Option<String>,
    pub extracting_local_audio: bool,
    pub url_cancel: Option<Arc<AtomicBool>>,
    pub shortcut_capturing_action: Option<String>,

    // Live Searchable LLM Model Browser (ACP / Codex App-Server / Ollama / OpenRouter / APIs)
    pub discovered_models: Vec<DiscoveredModel>,
    pub model_search: TextEdit,
    pub model_discovery_error: Option<String>,
    pub models_loading: bool,
    pub model_rx: Option<Receiver<(ProviderPreset, Result<Vec<DiscoveredModel>, String>)>>,
    pub episode_notes: TextEdit,
    pub urdu_font_configured: bool,
    pub font_rx: Option<Receiver<Vec<Vec<u8>>>>,

    // Export & Burn: Interactive Final Output Preview (Live + 1:1 FFmpeg Frame + Completed MP4)
    pub export_preview_mode: ExportPreviewMode,
    pub exact_preview_pixels: Option<Pixels>,
    pub exact_preview_aspect: f32,
    pub exact_preview_ts_s: f64,
    pub exact_preview_loading: bool,
    pub exact_preview_rx: Option<Receiver<Result<(Vec<u8>, u32, u32, f64), String>>>,
    pub rendered_player: Option<Player>,
    pub rendered_player_time_s: f64,
    pub rendered_player_dur_s: f64,

    // Commercial 13-Tab Suite State
    pub recent_search: TextEdit,
    pub recent_thumbs: std::collections::HashMap<PathBuf, Pixels>,
    pub thumb_rx: Option<Receiver<(PathBuf, Vec<u8>, u32, u32)>>,
    pub full_auto_stage: Option<u8>,
    pub selected_indices: std::collections::BTreeSet<usize>,
    pub studio_find_open: bool,
    pub player_volume: f32,
    pub waveform_spectrogram: bool,
    pub queue_paused: Arc<AtomicBool>,
    pub queue_skip_current: Arc<AtomicBool>,
    pub queue_cancel: Arc<AtomicBool>,
    pub batch_summary_note: Option<String>,
    pub assa_bg_mode: AssaBgMode,
    pub logo_preset_name_input: TextEdit,
    pub plate_logo_slot: Option<usize>,
    pub plate_color_input: TextEdit,
    pub extra_logo_pixels: std::collections::HashMap<String, (Pixels, f32, [f32; 4])>,
    pub sync_max_offset_s: f64,
    pub tm_search: TextEdit,
    pub tm_add_src: TextEdit,
    pub tm_add_dst: TextEdit,
    pub tm_entries: Vec<(String, String, String)>,
    pub tm_total_count: usize,
    pub tm_drawer_open: bool,
    pub custom_bibles: Vec<vellum_core::glossary::CustomSeriesBible>,
    pub active_custom_bible: Option<String>,
    pub bible_name_input: TextEdit,
    pub bible_prompt_input: TextEdit,
    pub bible_body_input: TextEdit,
    pub extracted_names: Vec<(String, usize)>,
    // Living Series Memory & AI Unknown Entity Scout
    pub series_memory: vellum_core::series_memory::SeriesMemory,
    pub synopsis_input: TextEdit,
    pub cast_query_input: TextEdit,
    pub cast_fetch_running: bool,
    pub cast_fetch_cancel: Option<Arc<AtomicBool>>,
    pub cast_fetch_rx: Option<Receiver<BgMessage>>,
    pub scout_web_grounding: bool,
    pub scouted_candidates: Vec<vellum_core::series_memory::ScoutedCandidate>,
    pub scouted_entities: Vec<vellum_core::series_memory::LearnedEntity>,
    pub scout_running: bool,
    pub settings_search: TextEdit,
    pub update_status: Option<String>,
    // Speaker Diarization, Watch Folder Automation & GitHub Auto-Updater
    pub speaker_rename_inputs: std::collections::HashMap<String, TextEdit>,
    pub speaker_clusters_cache: Vec<vellum_core::speaker::SpeakerCluster>,
    pub watch_folder_input: TextEdit,
    pub watch_scanner: vellum_core::watch_folder::WatchScanner,
    pub watch_history: vellum_core::watch_folder::WatchHistory,
    pub last_watch_poll_now: f64,
    pub update_manifest_input: TextEdit,
    pub update_checking: bool,
    pub update_available: Option<vellum_core::updater::ReleaseInfo>,
    pub update_downloading: bool,
    pub update_download_pct: f32,
    pub update_downloaded_path: Option<PathBuf>,
    pub update_cancel: Option<Arc<AtomicBool>>,
    pub update_auto_check_started: bool,
    pub update_rx: Option<Receiver<BgMessage>>,

    // Global Studio: Onboarding, Interactive Walkthrough Tour, Dropdowns, Multi-Language & HW Encoders
    pub onboarding_open: bool,
    pub onboarding_step: usize,
    pub sidebar_notifs_open: bool,
    pub notifications: Vec<AppNotification>,
    pub dismissed_live_alerts: std::collections::BTreeSet<String>,
    pub next_notif_id: u64,
    pub onboarding_profile: u8,
    pub walkthrough_active: bool,
    pub walkthrough_step: usize,
    pub open_dropdown: Option<crate::ui::dropdown::DropdownKind>,
    pub open_dropdown_anchor: Option<String>,
    pub open_dropdown_rect: Option<[f32; 4]>,
    pub dropdown_search: TextEdit,
    pub dropdown_hover_idx: usize,
    pub multilang_targets: Vec<vellum_core::languages::TargetLanguage>,
    pub multilang_mux_mkv: bool,
    pub multilang_running: bool,
    pub hw_encoders_detected: Vec<vellum_core::edit::VideoEncoderMode>,

    // Async bridge to Rune UI loop
    pub rx: Option<Receiver<BgMessage>>,
    pub waveform_rx: Option<Receiver<BgMessage>>,
    pub waker: Arc<Mutex<Option<Box<dyn Fn() + Send + Sync>>>>,
    pub(crate) subtitle_preview: subtitle_preview::SubtitlePreview,
    pub font_picker: font_picker::FontPicker,
    /// Cues Whisper has found so far; they only reach Studio once transcription finishes.
    pub live_cue_count: usize,
}

impl State {
    pub fn new() -> Self {
        let root = detect_project_root();
        // One-time safe migration from legacy `~/.config/vellum/{projects,thumbs,backups,...}`
        // into OS-standard Tier 2 (Data) and Tier 3 (Cache) directories.
        vellum_core::storage::migrate_legacy_config_storage();

        let is_first_run = !AppSettings::config_path().exists();
        let mut settings = AppSettings::load();
        if is_first_run {
            settings.onboarding_completed = false;
            settings.walkthrough_completed = false;
        }
        // Automatic startup retention cleanup & dead-PID scratch orphan sweep
        let _ = vellum_core::storage::run_retention_cleanup(&settings.cleanup_policy());
        let storage_report =
            vellum_core::storage::inspect_storage_usage(Some(&root.join("models")));
        let hw_encoders_detected = vellum_core::edit::detect_available_hw_encoders();

        // Fill API key from env if settings.api_key is blank
        if settings.api_key.is_empty() {
            if let Ok(k) = std::env::var("GEMINI_API_KEY")
                .or_else(|_| std::env::var("OPENAI_API_KEY"))
                .or_else(|_| std::env::var("GROQ_API_KEY"))
            {
                settings.api_key = k;
            }
        }

        let whisper_model = settings.resolve_model_path(&root, &settings.whisper_model_path);
        let vad_model = settings.resolve_model_path(&root, &settings.vad_model_path);
        let vocal_model = settings.resolve_model_path(&root, &settings.vocal_model_path);
        let sys_info = SystemInfo::detect(&whisper_model, &vad_model, &vocal_model);
        let ollama_m = if settings.provider == ProviderPreset::OllamaLocal {
            settings.api_model.as_str()
        } else {
            "qwen2.5:7b"
        };
        let deps = detect_dependency_health(
            &root,
            &whisper_model,
            &vad_model,
            &vocal_model,
            &settings.api_endpoint,
            ollama_m,
        );

        // Never auto-load random videos from Downloads on startup, and never bleed a global logo across videos
        settings.logo = LogoOverlayConfig::default();
        let input_path = TextEdit::default();

        let mut cue_editor = TextEdit::default();
        cue_editor.set_single_line(false);

        let mut translation_editor = TextEdit::default();
        translation_editor.set_single_line(false);

        let mut custom_glossary = TextEdit::default();
        custom_glossary.set_single_line(false);

        let mut episode_notes = TextEdit::default();
        episode_notes.set_single_line(false);

        let mut source_editor = TextEdit::default();
        source_editor.set_single_line(false);

        let mut api_endpoint = TextEdit::default();
        api_endpoint.replace_text(settings.api_endpoint.clone());

        let mut api_model = TextEdit::default();
        api_model.replace_text(settings.api_model.clone());

        let mut api_key = TextEdit::default();
        api_key.replace_text(settings.api_key.clone());

        let mut whisper_model_input = TextEdit::default();
        whisper_model_input.replace_text(settings.whisper_model_path.clone());

        let mut vad_model_input = TextEdit::default();
        vad_model_input.replace_text(settings.vad_model_path.clone());

        let mut vocal_model_input = TextEdit::default();
        vocal_model_input.replace_text(settings.vocal_model_path.clone());

        let mut shift_ms_input = TextEdit::default();
        shift_ms_input.replace_text("500");

        let mut speed_pct_input = TextEdit::default();
        speed_pct_input.replace_text("104.27");

        let mut multi_replace_input = TextEdit::default();
        multi_replace_input.set_single_line(false);

        let mut logo_x_input = TextEdit::default();
        logo_x_input.replace_text(settings.logo.x_px.to_string());
        let mut logo_y_input = TextEdit::default();
        logo_y_input.replace_text(settings.logo.y_px.to_string());
        let mut logo_w_input = TextEdit::default();
        logo_w_input.replace_text(settings.logo.width_px.to_string());
        let mut logo_h_input = TextEdit::default();
        logo_h_input.replace_text(settings.logo.height_px.to_string());
        let mut logo_start_input = TextEdit::default();
        if let Some(st) = settings.logo.start_sec {
            logo_start_input.replace_text(st.to_string());
        }
        let mut logo_end_input = TextEdit::default();
        if let Some(en) = settings.logo.end_sec {
            logo_end_input.replace_text(en.to_string());
        }

        let mut ass_font_input = TextEdit::default();
        ass_font_input.replace_text(settings.ass_style.font_name.clone());
        let mut ass_custom_hex_input = TextEdit::default();
        ass_custom_hex_input.replace_text(settings.ass_style.custom_hex.clone());
        let mut ass_outline_hex_input = TextEdit::default();
        ass_outline_hex_input.replace_text(settings.ass_style.outline_color_hex.clone());
        let mut ass_back_hex_input = TextEdit::default();
        ass_back_hex_input.replace_text(settings.ass_style.back_color_hex.clone());
        let mut ass_shadow_hex_input = TextEdit::default();
        ass_shadow_hex_input.replace_text(settings.ass_style.shadow_color_hex.clone());
        let mut ass_box_border_hex_input = TextEdit::default();
        ass_box_border_hex_input.replace_text(settings.ass_style.box_border_color_hex.clone());
        let mut ass_translation_hex_input = TextEdit::default();
        ass_translation_hex_input.replace_text(settings.ass_style.translation_color_hex.clone());
        let mut ass_music_hex_input = TextEdit::default();
        ass_music_hex_input.replace_text(settings.ass_style.music_color_hex.clone());
        let mut ass_karaoke_hex_input = TextEdit::default();
        ass_karaoke_hex_input.replace_text(settings.ass_style.karaoke_secondary_hex.clone());
        let ass_sample_text_input = TextEdit::default();
        let ass_preset_name_input = TextEdit::default();
        let system_fonts = discover_installed_fonts();

        let brand_icon = load_brand_icon(&root);

        // Logo is strictly per-video — starts clean until a video with its own saved logo is opened
        let (logo_pixels, logo_aspect) = (None, 1.0);

        let series = settings.default_series;

        let custom_bibles = vellum_core::glossary::load_custom_bibles();
        let tm_loaded = vellum_core::translate::TranslationMemory::load();
        let tm_total_count = tm_loaded.len();
        let tm_entries = tm_loaded.list_entries("", 60);
        let mut bible_prompt_input = TextEdit::default();
        bible_prompt_input.set_single_line(false);
        let mut bible_body_input = TextEdit::default();
        bible_body_input.set_single_line(false);
        let mut synopsis_input = TextEdit::default();
        synopsis_input.set_single_line(false);
        let series_memory =
            vellum_core::series_memory::SeriesMemory::load_for_series(series.cli_slug());

        let recent_projects = scan_recent_projects();
        let mut recent_thumbs = std::collections::HashMap::new();
        for rp in recent_projects.iter().take(24) {
            let tp = video_thumb_file_path(&rp.media_path);
            if tp.is_file() {
                if let Some((px, _)) = load_pixels_from_path(&tp, 160) {
                    recent_thumbs.insert(rp.media_path.clone(), px);
                }
            }
        }

        let mut watch_folder_input = TextEdit::default();
        watch_folder_input.replace_text(settings.watch_config.folder_path.clone());
        let mut update_manifest_input = TextEdit::default();
        update_manifest_input.replace_text(settings.update_manifest_url.clone());
        let onboarding_open = !settings.onboarding_completed;

        let mut state = Self {
            project_root: root,
            sys_info,
            saved_settings: settings.clone(),
            settings,
            settings_dirty: false,
            page: NavPage::Dashboard,
            launcher: None,
            launcher_issue: None,
            launcher_save_error: None,
            launcher_project_name: TextEdit::default(),
            launcher_filter: ProjectFilter::All,
            launcher_sort_by_name: false,
            project_name: String::new(),
            expand_studio_window: false,
            studio_dock: StudioDockTab::Cue,
            tools_sub_tab: ToolsSubTab::Edit,
            style_sub_tab: StyleSubTab::Logo,
            settings_tab: SettingsTab::Appearance,
            pending_workspace_action: None,
            workspace_action_error: None,
            drop_hover: false,
            active_splitter: ActiveSplitter::None,
            layout_picker_open: false,
            shortcuts_modal_open: false,
            shortcut_hints_held: false,
            shortcuts_filter: TextEdit::default(),
            input_path,
            custom_glossary,
            search_query: TextEdit::default(),
            start_sec_input: TextEdit::default(),
            duration_sec_input: TextEdit::default(),
            series,
            api_endpoint,
            api_model,
            api_key,
            whisper_model_input,
            vad_model_input,
            vocal_model_input,
            queue: Vec::new(),
            next_queue_id: 1,
            queue_running: false,
            status: JobStatus::Idle,
            segments: Vec::new(),
            selected_index: None,
            cue_editor,
            translation_editor,
            actor_editor: TextEdit::default(),
            filter: SegmentFilter::All,
            saved_files: Vec::new(),
            dirty: false,
            saved_project_snapshot: None,
            active_draft_revision: None,
            project_saved_permanently: false,
            toast: None,
            storage_report,
            player: None,
            player_path: None,
            player_audio_only: false,
            player_time_s: 0.0,
            player_duration_s: 0.0,
            video_size: (1920, 1080),
            loop_selected_cue: false,
            waveform_peaks: Vec::new(),
            waveform_zoom: 1.0,
            waveform_scroll_s: 0.0,
            waveform_vzoom: 1.0,
            waveform_follow_playhead: true,
            waveform_auto_zoomed: false,
            waveform_snap_shots: true,
            waveform_selection: None,
            rescue_vocal_split: false,
            waveform_play_stop_s: None,
            subtitle_lane_width: 0.0,
            waveform_drag_orig: None,
            shot_changes_ms: Vec::new(),
            brand_icon,
            logo_pixels,
            logo_aspect,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            design_undo_stack: Vec::new(),
            design_redo_stack: Vec::new(),
            number_prev_values: std::collections::HashMap::new(),
            main_window: None,
            number_scrub_viewport: (0.0, 0.0),
            number_scrub: None,
            slider_drag_snapshot: None,
            find_input: TextEdit::default(),
            replace_input: TextEdit::default(),
            find_regex: false,
            find_case_sensitive: false,
            replace_in_translations: true,
            multi_replace_input,
            shift_ms_input,
            speed_pct_input,
            sync_pt1_src_ms: None,
            sync_pt1_dst_ms: None,
            sync_pt2_src_ms: None,
            sync_pt2_dst_ms: None,
            logo_x_input,
            logo_y_input,
            logo_w_input,
            logo_h_input,
            logo_start_input,
            logo_end_input,
            assa_tab: AssaDesignTab::SubtitleStyle,
            ass_font_input,
            ass_custom_hex_input,
            ass_outline_hex_input,
            ass_back_hex_input,
            ass_shadow_hex_input,
            ass_box_border_hex_input,
            ass_translation_hex_input,
            ass_music_hex_input,
            ass_karaoke_hex_input,
            ass_sample_text_input,
            ass_preset_name_input,
            ass_show_safe_guides: false,
            ass_show_code_preview: false,
            ass_number_drafts: Default::default(),
            ass_preview_music: false,
            ass_preview_bilingual: false,
            ass_color_target: None,
            ass_color_hue: 0.0,
            ass_canvas_tool: Some(AssCanvasTool::Arrange),
            ass_canvas_drag: None,
            overlay_canvas_drag: None,
            system_fonts,
            video_export_picker: None,
            burn_running: false,
            burn_progress: None,
            burn_cancel: None,
            transcription_cancel: None,
            audio_export_cancel: None,
            last_transcription_audio: None,
            last_rendered_video: None,
            deps,
            download_running: false,
            download_current: None,
            download_progress: None,
            download_cancel: None,
            ai_running: false,
            ai_cancel: None,
            last_ai_summary: None,
            cue_ai_open: false,
            cue_ai_prompt: TextEdit::default(),
            cue_ai_provider_override: None,
            cue_ai_model_override: TextEdit::default(),
            cue_ai_running: false,
            cue_ai_target_idx: None,
            studio_view_mode: StudioViewMode::List,
            source_format: SourceViewFormat::Srt,
            source_track: BurnTrackMode::OriginalOnly,
            source_editor,
            source_error: None,
            compare_label: String::new(),
            compare_segments: Vec::new(),
            compare_filter: CompareFilter::All,
            recent_projects,
            recovery_prompt: load_recovery_session(),
            last_autosave_now: 0.0,
            last_autosave_label: None,
            url_input: TextEdit::default(),
            url_quality: UrlQuality::Best1080p,
            url_cookie_browser: None,
            url_installed_browsers: installed_cookie_browsers(),
            url_downloading: false,
            url_import_error: None,
            local_media_choice: None,
            local_media_subtitle: None,
            local_media_error: None,
            extracting_local_audio: false,
            url_cancel: None,
            shortcut_capturing_action: None,
            discovered_models: Vec::new(),
            model_search: TextEdit::default(),
            model_discovery_error: None,
            models_loading: false,
            model_rx: None,
            episode_notes,
            urdu_font_configured: false,
            font_rx: Some(spawn_user_urdu_font_loader()),
            export_preview_mode: ExportPreviewMode::LiveWysiwyg,
            exact_preview_pixels: None,
            exact_preview_aspect: 16.0 / 9.0,
            exact_preview_ts_s: 0.0,
            exact_preview_loading: false,
            exact_preview_rx: None,
            rendered_player: None,
            rendered_player_time_s: 0.0,
            rendered_player_dur_s: 0.0,
            recent_search: TextEdit::default(),
            recent_thumbs,
            thumb_rx: None,
            full_auto_stage: None,
            selected_indices: std::collections::BTreeSet::new(),
            studio_find_open: false,
            player_volume: 1.0,
            waveform_spectrogram: false,
            queue_paused: Arc::new(AtomicBool::new(false)),
            queue_skip_current: Arc::new(AtomicBool::new(false)),
            queue_cancel: Arc::new(AtomicBool::new(false)),
            batch_summary_note: None,
            assa_bg_mode: AssaBgMode::Video,
            logo_preset_name_input: TextEdit::default(),
            plate_logo_slot: None,
            plate_color_input: TextEdit::default(),
            extra_logo_pixels: std::collections::HashMap::new(),
            sync_max_offset_s: 12.0,
            tm_search: TextEdit::default(),
            tm_add_src: TextEdit::default(),
            tm_add_dst: TextEdit::default(),
            tm_entries,
            tm_total_count,
            tm_drawer_open: false,
            custom_bibles,
            active_custom_bible: None,
            bible_name_input: TextEdit::default(),
            bible_prompt_input,
            bible_body_input,
            extracted_names: Vec::new(),
            series_memory,
            synopsis_input,
            cast_query_input: TextEdit::default(),
            cast_fetch_running: false,
            cast_fetch_cancel: None,
            cast_fetch_rx: None,
            scout_web_grounding: true,
            scouted_candidates: Vec::new(),
            scouted_entities: Vec::new(),
            scout_running: false,
            settings_search: TextEdit::default(),
            update_status: None,
            speaker_rename_inputs: std::collections::HashMap::new(),
            speaker_clusters_cache: Vec::new(),
            watch_folder_input,
            watch_scanner: vellum_core::watch_folder::WatchScanner::new(),
            watch_history: vellum_core::watch_folder::WatchHistory::load(),
            last_watch_poll_now: 0.0,
            update_manifest_input,
            update_checking: false,
            update_available: None,
            update_downloading: false,
            update_download_pct: 0.0,
            update_downloaded_path: None,
            update_cancel: None,
            update_auto_check_started: false,
            update_rx: None,
            onboarding_open,
            onboarding_step: 0,
            sidebar_notifs_open: false,
            notifications: Vec::new(),
            dismissed_live_alerts: std::collections::BTreeSet::new(),
            next_notif_id: 1,
            onboarding_profile: 0,
            walkthrough_active: false,
            walkthrough_step: 0,
            open_dropdown: None,
            open_dropdown_anchor: None,
            open_dropdown_rect: None,
            dropdown_search: TextEdit::default(),
            dropdown_hover_idx: 0,
            multilang_targets: vec![
                vellum_core::languages::TargetLanguage::English,
                vellum_core::languages::TargetLanguage::Spanish,
                vellum_core::languages::TargetLanguage::Urdu,
                vellum_core::languages::TargetLanguage::Arabic,
            ],
            multilang_mux_mkv: true,
            multilang_running: false,
            hw_encoders_detected: hw_encoders_detected.to_vec(),
            rx: None,
            waveform_rx: None,
            waker: Arc::new(Mutex::new(None)),
            subtitle_preview: Default::default(),
            font_picker: Default::default(),
            live_cue_count: 0,
        };

        state.sync_plate_color();
        state.record_project_baseline();
        vellum_core::subtitle::set_active_max_words_per_line(state.settings.max_words_per_line);
        state
    }

    pub fn push_notification(
        &mut self,
        title: impl Into<String>,
        detail: impl Into<String>,
        level: NotifLevel,
        target: NavPage,
    ) {
        self.push_notification_inner(title.into(), detail.into(), level, target, None);
    }

    fn push_notification_inner(
        &mut self,
        title: String,
        detail: String,
        level: NotifLevel,
        target: NavPage,
        settings_tab: Option<SettingsTab>,
    ) {
        let id = self.next_notif_id;
        self.next_notif_id += 1;
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let hh = (secs / 3600) % 24;
        let mm = (secs / 60) % 60;
        self.notifications.insert(
            0,
            AppNotification {
                id,
                title,
                detail,
                level,
                target,
                settings_tab,
                time_label: format!("{hh:02}:{mm:02} UTC"),
                unread: true,
            },
        );
        if self.notifications.len() > 30 {
            self.notifications.truncate(30);
        }
    }

    pub fn mark_all_notifications_read(&mut self) {
        for n in &mut self.notifications {
            n.unread = false;
        }
    }

    pub fn dismiss_notification(&mut self, id: u64) {
        self.notifications.retain(|n| n.id != id);
    }

    pub fn dismiss_live_alert(&mut self, key: String) {
        self.dismissed_live_alerts.insert(key);
    }

    pub fn clear_all_notifications(&mut self) {
        self.notifications.clear();
        for key in ["qc", "unsaved", "queue_fail", "models", "scout", "update"] {
            self.dismissed_live_alerts.insert(key.to_string());
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum NotifLevel {
    Success,
    Info,
    Warning,
    Error,
}

#[derive(Clone, Debug)]
pub struct AppNotification {
    pub id: u64,
    pub title: String,
    pub detail: String,
    pub level: NotifLevel,
    pub target: NavPage,
    pub settings_tab: Option<SettingsTab>,
    pub time_label: String,
    pub unread: bool,
}
