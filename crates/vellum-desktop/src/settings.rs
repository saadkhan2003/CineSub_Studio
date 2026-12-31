use crate::i18n::UiLocale;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use vellum_core::edit::{
    ExportPlatformPreset, LogoOverlayConfig, RenderQualityPreset, VideoBlurMask, VideoEncoderMode,
};
use vellum_core::glossary::{CustomSeriesBible, SeriesPreset};
use vellum_core::languages::{GenreTone, SourceLanguage};
use vellum_core::music::MusicDetectConfig;
use vellum_core::subtitle::{AssStyleConfig, BurnTrackMode, OutputFormat, SocialCaptionStyle};
use vellum_core::translate::{ProviderPreset, TargetLanguage};

fn default_max_words_per_line() -> usize {
    vellum_core::subtitle::DEFAULT_MAX_WORDS_PER_LINE
}

fn default_max_words_per_cue() -> usize {
    vellum_core::subtitle::DEFAULT_MAX_WORDS_PER_CUE
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NamedAssPreset {
    pub name: String,
    pub style: AssStyleConfig,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NamedLogoPreset {
    pub name: String,
    pub logo: LogoOverlayConfig,
}

/// Complete portable backup bundle (`.vellumprofile`) for transferring Vellum to a new PC.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StudioProfileBundle {
    pub version: u32,
    pub settings: AppSettings,
    #[serde(default)]
    pub custom_bibles: Vec<CustomSeriesBible>,
    #[serde(default)]
    pub series_memories: BTreeMap<String, vellum_core::series_memory::SeriesMemory>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    ZincDark,
    OledBlack,
    CrispLight,
}

impl ThemeMode {
    pub const ALL: &'static [ThemeMode] = &[Self::ZincDark, Self::OledBlack, Self::CrispLight];

    pub fn label(self) -> &'static str {
        match self {
            Self::ZincDark => "Google Dark",
            Self::OledBlack => "OLED Black",
            Self::CrispLight => "Google Light",
        }
    }

    pub fn is_light(self) -> bool {
        matches!(self, Self::CrispLight)
    }

    pub fn toggle_light_dark(self) -> Self {
        match self {
            Self::CrispLight => Self::ZincDark,
            Self::ZincDark | Self::OledBlack => Self::CrispLight,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccentColor {
    Zinc,
    Indigo,
    Violet,
    Emerald,
    Amber,
    Rose,
}

impl AccentColor {
    pub const ALL: &'static [AccentColor] = &[
        Self::Zinc,
        Self::Indigo,
        Self::Violet,
        Self::Emerald,
        Self::Amber,
        Self::Rose,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Zinc => "Graphite",
            Self::Indigo => "Google Blue",
            Self::Violet => "Gemini Purple",
            Self::Emerald => "Google Green",
            Self::Amber => "Google Amber",
            Self::Rose => "Google Red",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RowDensity {
    Compact,
    Normal,
    Spacious,
}

impl RowDensity {
    pub const ALL: &'static [RowDensity] = &[Self::Compact, Self::Normal, Self::Spacious];

    pub fn label(self) -> &'static str {
        match self {
            Self::Compact => "Compact",
            Self::Normal => "Normal",
            Self::Spacious => "Spacious",
        }
    }

    pub fn row_py(self) -> f32 {
        match self {
            Self::Compact => 5.0,
            Self::Normal => 9.0,
            Self::Spacious => 14.0,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StudioLayout {
    /// 1 — Pro 3-Pane: [ List | Video ] over [ Waveform ], Right [ Inspector ]
    SideBySide,
    /// 2 — SE Classic: [ List | Video ] over [ Editor Bar ] over [ Full Waveform ]
    ClassicSe,
    /// 3 — Video Right: Left [ List / Editor ] | Right [ Video / Waveform ]
    VideoRight,
    /// 4 — Video Left: Left [ Video / Waveform ] | Right [ List / Editor ]
    VideoLeft,
    /// 5 — Cinema Stack: Left [ Video / List / Waveform ] | Right [ Inspector ]
    Stacked,
    /// 6 — Top Monitor: Top [ Video | Inspector ], Mid [ Waveform ], Bot [ List ]
    TopVideoInspector,
    /// 7 — Full List Top: Top [ Full-Width List ], Bot [ Video | Inspector ] + [ Waveform ]
    FullListTop,
    /// 8 — Waveform Master: Top [ Video | List | Inspector ], Bot [ Tall Waveform ]
    WaveformMaster,
    /// 9 — Clean Focus: Left [ Full-Height List ] | Right [ Cue Inspector ]
    CleanEditor,
}

impl StudioLayout {
    pub const ALL: &'static [StudioLayout] = &[
        Self::SideBySide,
        Self::ClassicSe,
        Self::VideoRight,
        Self::VideoLeft,
        Self::Stacked,
        Self::TopVideoInspector,
        Self::FullListTop,
        Self::WaveformMaster,
        Self::CleanEditor,
    ];

    pub fn number(self) -> usize {
        match self {
            Self::SideBySide => 1,
            Self::ClassicSe => 2,
            Self::VideoRight => 3,
            Self::VideoLeft => 4,
            Self::Stacked => 5,
            Self::TopVideoInspector => 6,
            Self::FullListTop => 7,
            Self::WaveformMaster => 8,
            Self::CleanEditor => 9,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::SideBySide => "Pro 3-Pane",
            Self::ClassicSe => "SE Classic",
            Self::VideoRight => "Video Right",
            Self::VideoLeft => "Video Left",
            Self::Stacked => "Cinema Stack",
            Self::TopVideoInspector => "Top Monitor",
            Self::FullListTop => "Wide List Top",
            Self::WaveformMaster => "Waveform Pro",
            Self::CleanEditor => "Clean Focus",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::SideBySide => "List + Video over Waveform, Right Inspector",
            Self::ClassicSe => "Classic SE: List + Video, Editor Bar, Full Wave",
            Self::VideoRight => "List + Editor on Left, Video + Wave on Right",
            Self::VideoLeft => "Video + Wave on Left, List + Editor on Right",
            Self::Stacked => "Video over List & Wave, Right Inspector",
            Self::TopVideoInspector => "Video + Inspector Top, Wave Mid, List Bottom",
            Self::FullListTop => "Full-Width List Top, Video + Inspector + Wave",
            Self::WaveformMaster => "3-Column Top with Tall Precision Waveform",
            Self::CleanEditor => "Distraction-Free Full-Height List + Inspector",
        }
    }

    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|&l| l == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    pub fn uses_compact_cards(self) -> bool {
        matches!(
            self,
            Self::SideBySide | Self::ClassicSe | Self::WaveformMaster
        )
    }
}

/// When the Studio monitor rasterizes the subtitle overlay shown over the video.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SubtitlePreviewMode {
    /// Re-render after every edit, with a short settle delay.
    #[default]
    Live,
    /// Render only when the user asks, so editing and playback stay light.
    Manual,
    /// Never rasterize subtitles over the video.
    Off,
}

impl SubtitlePreviewMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Live => "Sub preview: Live",
            Self::Manual => "Sub preview: Manual",
            Self::Off => "Sub preview: Off",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Live => Self::Manual,
            Self::Manual => Self::Off,
            Self::Off => Self::Live,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    // A. Appearance, Typography & Studio UI Customization
    pub theme: ThemeMode,
    pub accent: AccentColor,
    pub text_scale: f32,
    pub cue_font_size: f32,
    pub corner_radius: f32,
    pub row_density: RowDensity,
    pub show_sidebar: bool,
    pub sidebar_width: f32,
    pub show_right_panel: bool,
    pub right_panel_width: f32,
    pub show_studio_toolbar: bool,
    pub show_status_bar: bool,
    pub show_line_numbers: bool,
    pub show_timecode_col: bool,
    pub show_translation_inline: bool,
    pub show_type_col: bool,
    pub show_srt_preview: bool,
    pub show_confidence_badges: bool,
    pub show_player: bool,
    pub show_waveform: bool,
    pub show_timeline: bool,
    pub studio_layout: StudioLayout,
    pub monitor_width: f32,
    pub player_height: f32,
    pub timeline_height: f32,
    pub editor_bar_height: f32,
    pub sync_cue_on_click: bool,

    // B. Hardware & GPU/CPU Balance
    pub use_gpu: bool,
    pub vocal_use_gpu: bool,
    pub gpu_device: i32,
    pub gpu_yield_ms: u64,
    pub threads: i32,
    pub enable_dtw: bool,

    // C. Audio & Vocal Isolation (Kim_Vocal_2)
    #[serde(default)]
    pub vocal_mode: vellum_core::VocalIsolationMode,
    pub separate_vocals: bool,
    pub save_stems: bool,
    pub dialogue_filter: bool,

    // D. Silero VAD Segmentation
    pub use_vad: bool,
    pub vad_threshold: f32,
    pub vad_min_speech_ms: i32,
    pub vad_min_silence_ms: i32,
    pub vad_speech_pad_ms: i32,

    // E. Whisper Decoding & Subtitles
    #[serde(default)]
    pub source_lang: SourceLanguage,
    #[serde(default)]
    pub genre_tone: GenreTone,
    #[serde(default)]
    pub ui_locale: UiLocale,
    #[serde(default = "default_true_setting")]
    pub onboarding_completed: bool,
    #[serde(default = "default_true_setting")]
    pub walkthrough_completed: bool,
    pub default_series: SeriesPreset,
    pub beam_size: i32,
    pub no_speech_thold: f32,
    pub no_context: bool,
    pub max_wrap_chars: usize,
    #[serde(default = "default_max_words_per_line")]
    pub max_words_per_line: usize,
    #[serde(default = "default_max_words_per_cue")]
    pub max_words_per_cue: usize,
    #[serde(default = "default_true_setting")]
    pub strip_trailing_commas: bool,
    pub output_format: OutputFormat,

    // F. Music / Singing ♪ Detection
    pub music_config: MusicDetectConfig,

    // G. Historical Translation
    pub provider: ProviderPreset,
    pub target_lang: TargetLanguage,
    pub api_endpoint: String,
    pub api_model: String,
    /// Stored in the OS secret store (never serialized into settings.json or profiles).
    #[serde(default, skip_serializing)]
    pub api_key: String,
    pub translate_batch_size: usize,
    pub bilingual_export: bool,
    pub auto_translate_after: bool,

    // H. Model & Storage Paths
    pub whisper_model_path: String,
    pub vad_model_path: String,
    pub vocal_model_path: String,
    pub quiet_logs: bool,

    // I. Styled .ASS, Custom Presets, Logo Watermark, Blur/Glass Masks & Burn-In Track Selection
    pub ass_style: AssStyleConfig,
    pub saved_ass_presets: Vec<NamedAssPreset>,
    pub logo: LogoOverlayConfig,
    #[serde(default)]
    pub blur_masks: Vec<VideoBlurMask>,
    pub burn_track_mode: BurnTrackMode,
    pub burn_external_sub_path: String,
    pub burn_apply_style_to_external: bool,
    /// Video encoder backend for MP4 Burn-In (`CpuX264`, `GpuVaapiH264`, `GpuVaapiHevc`).
    #[serde(default)]
    pub video_encoder: VideoEncoderMode,
    /// Output quality preset for MP4 Burn-In (`FastDraft`, `Balanced`, `BroadcastHigh`, `ArchiveMaster`).
    #[serde(default)]
    pub render_quality: RenderQualityPreset,

    // J. Overnight Batch Queue Pipeline Toggles & Custom Shortcut Overrides
    #[serde(default)]
    pub batch_auto_split: bool,
    #[serde(default)]
    pub batch_ai_translate: bool,
    #[serde(default)]
    pub batch_burn_mp4: bool,
    #[serde(default)]
    pub custom_shortcuts: BTreeMap<String, String>,

    // K. Commercial Production Suite (Logo Presets, Multi-Logo, Platform Render, Intro/Outro, Rules)
    #[serde(default)]
    pub saved_logo_presets: Vec<NamedLogoPreset>,
    #[serde(default)]
    pub extra_logos: Vec<LogoOverlayConfig>,
    #[serde(default)]
    pub export_platform: ExportPlatformPreset,
    #[serde(default)]
    pub social_caption_style: SocialCaptionStyle,
    #[serde(default = "default_true_setting")]
    pub use_social_karaoke_on_9x16: bool,
    #[serde(default)]
    pub normalize_loudness: bool,
    #[serde(default)]
    pub intro_clip_path: String,
    #[serde(default)]
    pub outro_clip_path: String,
    #[serde(default)]
    pub post_render_open_folder: bool,
    pub subtitle_preview_mode: SubtitlePreviewMode,
    #[serde(default = "default_true_setting")]
    pub notify_on_complete: bool,
    #[serde(default)]
    pub series_replace_rules: BTreeMap<String, String>,
    #[serde(default)]
    pub watch_config: vellum_core::watch_folder::WatchConfig,
    #[serde(default = "default_github_repo")]
    pub update_github_repo: String,
    #[serde(default)]
    pub update_manifest_url: String,

    // L. 4-Tier Storage & Auto-Cleanup Retention Policy
    #[serde(default)]
    pub retention_days: vellum_core::storage::RetentionDays,
    #[serde(default = "default_true_setting")]
    pub prune_missing_video_drafts: bool,
    #[serde(default = "default_true_setting")]
    pub clean_previews_on_startup: bool,
}

fn default_github_repo() -> String {
    vellum_core::updater::DEFAULT_GITHUB_REPO.to_string()
}

fn default_true_setting() -> bool {
    true
}

impl Default for AppSettings {
    fn default() -> Self {
        let provider = if vellum_core::translate::resolve_codex_binary("codex-cli").is_some() {
            ProviderPreset::CodexCli
        } else {
            ProviderPreset::OllamaLocal
        };
        Self {
            theme: ThemeMode::ZincDark,
            accent: AccentColor::Indigo,
            text_scale: 1.0,
            cue_font_size: 14.5,
            corner_radius: 10.0,
            row_density: RowDensity::Normal,
            show_sidebar: true,
            sidebar_width: 236.0,
            show_right_panel: true,
            right_panel_width: 348.0,
            show_studio_toolbar: true,
            show_status_bar: true,
            show_line_numbers: true,
            show_timecode_col: true,
            show_translation_inline: true,
            show_type_col: true,
            show_srt_preview: true,
            show_confidence_badges: true,
            show_player: true,
            show_waveform: true,
            show_timeline: true,
            studio_layout: StudioLayout::ClassicSe,
            monitor_width: 760.0,
            player_height: 230.0,
            timeline_height: 204.0,
            editor_bar_height: 152.0,
            sync_cue_on_click: true,

            use_gpu: true,
            vocal_use_gpu: false,
            gpu_device: 0,
            gpu_yield_ms: 45,
            threads: 6,
            enable_dtw: false,

            vocal_mode: vellum_core::VocalIsolationMode::SmartAuto,
            separate_vocals: true,
            save_stems: false,
            dialogue_filter: false,

            use_vad: true,
            vad_threshold: 0.22,
            vad_min_speech_ms: 180,
            vad_min_silence_ms: 350,
            vad_speech_pad_ms: 180,

            source_lang: SourceLanguage::Auto,
            genre_tone: GenreTone::HollywoodCinema,
            ui_locale: UiLocale::English,
            onboarding_completed: true,
            walkthrough_completed: true,
            default_series: SeriesPreset::HollywoodCinema,
            beam_size: 3,
            no_speech_thold: 0.85,
            no_context: true,
            max_wrap_chars: 42,
            max_words_per_line: vellum_core::subtitle::DEFAULT_MAX_WORDS_PER_LINE,
            max_words_per_cue: vellum_core::subtitle::DEFAULT_MAX_WORDS_PER_CUE,
            strip_trailing_commas: true,
            output_format: OutputFormat::All,

            music_config: MusicDetectConfig::default(),

            provider,
            target_lang: TargetLanguage::English,
            api_endpoint: provider.default_endpoint().to_string(),
            api_model: provider.default_model().to_string(),
            api_key: String::new(),
            translate_batch_size: 40,
            bilingual_export: false,
            auto_translate_after: false,

            whisper_model_path: "models/ggml-large-v3-turbo-q5_0.bin".to_string(),
            vad_model_path: "models/ggml-silero-v5.1.2.bin".to_string(),
            vocal_model_path: "models/Kim_Vocal_2.onnx".to_string(),
            quiet_logs: true,

            ass_style: Self::default_subtitle_style(TargetLanguage::English),
            saved_ass_presets: Vec::new(),
            logo: LogoOverlayConfig::default(),
            blur_masks: Vec::new(),
            burn_track_mode: BurnTrackMode::OriginalOnly,
            burn_external_sub_path: String::new(),
            burn_apply_style_to_external: true,
            video_encoder: VideoEncoderMode::AutoGpu,
            render_quality: RenderQualityPreset::Balanced,
            batch_auto_split: true,
            batch_ai_translate: false,
            batch_burn_mp4: false,
            custom_shortcuts: BTreeMap::new(),
            saved_logo_presets: Vec::new(),
            extra_logos: Vec::new(),
            export_platform: ExportPlatformPreset::Standard16x9,
            social_caption_style: SocialCaptionStyle::HormoziPop,
            use_social_karaoke_on_9x16: true,
            normalize_loudness: false,
            intro_clip_path: String::new(),
            outro_clip_path: String::new(),
            post_render_open_folder: false,
            subtitle_preview_mode: SubtitlePreviewMode::default(),
            notify_on_complete: true,
            series_replace_rules: BTreeMap::new(),
            watch_config: vellum_core::watch_folder::WatchConfig::default(),
            update_github_repo: default_github_repo(),
            update_manifest_url: String::new(),
            retention_days: vellum_core::storage::RetentionDays::Days30,
            prune_missing_video_drafts: true,
            clean_previews_on_startup: true,
        }
    }
}

impl AppSettings {
    pub(crate) fn default_subtitle_style(language: TargetLanguage) -> AssStyleConfig {
        let mut style = AssStyleConfig::default();
        style.font_name = language.default_font().to_owned();
        style
    }

    pub fn config_path() -> PathBuf {
        vellum_core::platform::config_dir().join("settings.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(raw) = std::fs::read_to_string(&path) {
            if let Ok(mut parsed) = serde_json::from_str::<Self>(&raw) {
                parsed.clamp();
                let legacy_key = parsed.api_key.trim().to_string();
                if !legacy_key.is_empty() {
                    // Migrate plaintext keys out of settings.json into the OS secret store.
                    let _ = vellum_core::secrets::store_secret("api_key", &legacy_key);
                }
                parsed.api_key = vellum_core::secrets::load_secret("api_key").unwrap_or(legacy_key);
                if !parsed.api_key.is_empty()
                    && serde_json::from_str::<serde_json::Value>(&raw)
                        .ok()
                        .and_then(|v| v.get("api_key").cloned())
                        .is_some()
                {
                    let _ = parsed.save();
                }
                return parsed;
            }
        }
        let mut settings = Self::default();
        settings.api_key = vellum_core::secrets::load_secret("api_key").unwrap_or_default();
        settings
    }

    pub fn cleanup_policy(&self) -> vellum_core::storage::CleanupPolicy {
        vellum_core::storage::CleanupPolicy {
            retention: self.retention_days,
            prune_missing_video_drafts: self.prune_missing_video_drafts,
            clean_previews_on_startup: self.clean_previews_on_startup,
        }
    }

    pub fn save(&self) -> Result<(), String> {
        if self.api_key.trim().is_empty() {
            vellum_core::secrets::clear_secret("api_key")
                .map_err(|e| format!("Failed to clear stored API key: {e}"))?;
        } else {
            vellum_core::secrets::store_secret("api_key", &self.api_key)
                .map_err(|e| format!("Failed to store API key in OS secret store: {e}"))?;
        }
        let path = Self::config_path();
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize settings: {e}"))?;
        vellum_core::platform::atomic_write(&path, json)
            .map_err(|e| format!("Failed to write settings: {e}"))
    }

    pub fn export_profile_bundle(
        &self,
        custom_bibles: &[CustomSeriesBible],
        path: &Path,
    ) -> Result<(), String> {
        let bundle = StudioProfileBundle {
            version: 2,
            settings: self.clone(),
            custom_bibles: custom_bibles.to_vec(),
            series_memories: vellum_core::series_memory::load_all_series_memories(),
        };
        let json = serde_json::to_string_pretty(&bundle)
            .map_err(|e| format!("Failed serializing profile: {e}"))?;
        std::fs::write(path, json).map_err(|e| format!("Failed writing {}: {e}", path.display()))
    }

    pub fn import_profile_bundle(path: &Path) -> Result<StudioProfileBundle, String> {
        let raw = std::fs::read_to_string(path)
            .map_err(|e| format!("Failed reading {}: {e}", path.display()))?;
        let mut bundle: StudioProfileBundle =
            serde_json::from_str(&raw).map_err(|e| format!("Invalid .vellumprofile file: {e}"))?;
        bundle.settings.clamp();
        // API keys are never portable; keep the local OS-stored key.
        bundle.settings.api_key = vellum_core::secrets::load_secret("api_key").unwrap_or_default();
        Ok(bundle)
    }

    pub fn clamp(&mut self) {
        self.text_scale = self.text_scale.clamp(0.80, 1.50);
        self.cue_font_size = self.cue_font_size.clamp(11.0, 22.0);
        self.corner_radius = self.corner_radius.clamp(0.0, 10.0);
        self.sidebar_width = self.sidebar_width.clamp(148.0, 320.0);
        self.right_panel_width = self.right_panel_width.clamp(280.0, 560.0);
        self.monitor_width = self.monitor_width.clamp(280.0, 960.0);
        self.player_height = self.player_height.clamp(150.0, 440.0);
        self.timeline_height = self.timeline_height.clamp(140.0, 360.0);
        self.threads = self.threads.clamp(1, 32);
        self.gpu_yield_ms = self.gpu_yield_ms.min(1000);
        self.beam_size = self.beam_size.clamp(1, 8);
        self.vad_threshold = self.vad_threshold.clamp(0.05, 0.90);
        self.vad_min_speech_ms = self.vad_min_speech_ms.clamp(60, 1500);
        self.vad_min_silence_ms = self.vad_min_silence_ms.clamp(100, 2000);
        self.vad_speech_pad_ms = self.vad_speech_pad_ms.clamp(0, 600);
        self.no_speech_thold = self.no_speech_thold.clamp(0.20, 0.99);
        self.max_wrap_chars = self.max_wrap_chars.clamp(24, 84);
        self.max_words_per_line = self.max_words_per_line.clamp(3, 20);
        if self.max_words_per_cue > 0 {
            self.max_words_per_cue = self.max_words_per_cue.clamp(4, 30);
        }
        vellum_core::subtitle::set_strip_trailing_commas(self.strip_trailing_commas);
        self.translate_batch_size = self.translate_batch_size.clamp(4, 60);
        self.music_config.harm_threshold = self.music_config.harm_threshold.clamp(0.70, 0.96);
        self.music_config.min_steady_ms = self.music_config.min_steady_ms.clamp(250.0, 1400.0);
        self.ass_style.clamp_numbers();
        self.logo.scale_pct = self.logo.scale_pct.clamp(2, 80);
        self.logo.width_px = self.logo.width_px.clamp(16, 3840);
        self.logo.height_px = self.logo.height_px.clamp(16, 2160);
        self.logo.x_pct = self.logo.x_pct.clamp(0.0, 100.0);
        self.logo.y_pct = self.logo.y_pct.clamp(0.0, 100.0);
        self.logo.opacity_pct = self.logo.opacity_pct.clamp(10, 100);
        self.logo.rotation_deg = self.logo.rotation_deg.clamp(-180.0, 180.0);
        self.logo.margin_px = self.logo.margin_px.clamp(0, 400);
    }

    pub fn resolve_model_path(&self, project_root: &Path, raw: &str) -> PathBuf {
        vellum_core::downloads::resolve_model_path(project_root, Path::new(raw.trim()))
    }
}
