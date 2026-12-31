use anyhow::{Context, Result, bail};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DownloadableId {
    WhisperTurbo,
    WhisperLargeV3,
    WhisperDistilEn,
    WhisperMedium,
    WhisperSmall,
    SileroVad,
    KimVocal2,
    FontJameelNastaleeq,
    FontNotoNastaliq,
    FfmpegSuite,
    YtDlp,
    OllamaModel,
}

impl DownloadableId {
    pub const WHISPER_MODELS: &'static [Self] = &[
        Self::WhisperTurbo,
        Self::WhisperLargeV3,
        Self::WhisperDistilEn,
        Self::WhisperMedium,
        Self::WhisperSmall,
    ];

    pub fn whisper_rel_path(self) -> Option<&'static str> {
        match self {
            Self::WhisperTurbo => Some("models/ggml-large-v3-turbo-q5_0.bin"),
            Self::WhisperLargeV3 => Some("models/ggml-large-v3-q5_0.bin"),
            Self::WhisperDistilEn => Some("models/ggml-distil-large-v3.bin"),
            Self::WhisperMedium => Some("models/ggml-medium-q5_0.bin"),
            Self::WhisperSmall => Some("models/ggml-small-q5_1.bin"),
            _ => None,
        }
    }

    pub fn whisper_short_label(self) -> &'static str {
        match self {
            Self::WhisperTurbo => "Large-v3-Turbo (Fast 99 Langs)",
            Self::WhisperLargeV3 => "Large-v3 Ultra (Max Accuracy)",
            Self::WhisperDistilEn => "Distil-Large-v3 (2× English)",
            Self::WhisperMedium => "Medium Q5_0 (Balanced 99 Langs)",
            Self::WhisperSmall => "Small Q5_1 (Lightweight CPU/4GB)",
            _ => self.title(),
        }
    }

    pub fn active_whisper_id(path: &str) -> Option<Self> {
        let low = path.to_lowercase();
        if low.contains("distil-large-v3") {
            Some(Self::WhisperDistilEn)
        } else if low.contains("large-v3-turbo") || low.contains("turbo") {
            Some(Self::WhisperTurbo)
        } else if low.contains("large-v3") {
            Some(Self::WhisperLargeV3)
        } else if low.contains("ggml-medium") {
            Some(Self::WhisperMedium)
        } else if low.contains("ggml-small") {
            Some(Self::WhisperSmall)
        } else {
            None
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::WhisperTurbo => "Whisper Large-v3-Turbo (Q5_0 · 99 Langs)",
            Self::WhisperLargeV3 => "Whisper Large-v3 Ultra (Q5_0 · 99 Langs)",
            Self::WhisperDistilEn => "Whisper Distil-Large-v3 (English 2× Fast)",
            Self::WhisperMedium => "Whisper Medium (Q5_0 · Balanced 99 Langs)",
            Self::WhisperSmall => "Whisper Small (Q5_1 · Lightweight 99 Langs)",
            Self::SileroVad => "Silero VAD v5.1.2",
            Self::KimVocal2 => "Kim_Vocal_2 Vocal Separator",
            Self::FontJameelNastaleeq => "Jameel Noori Nastaleeq Font",
            Self::FontNotoNastaliq => "Noto Nastaliq Urdu Font",
            Self::FfmpegSuite => "Portable FFmpeg + FFprobe (Cross-Platform)",
            Self::YtDlp => "YouTube download tool (yt-dlp)",
            Self::OllamaModel => "Ollama Local Translator Model",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::WhisperTurbo => {
                "Fast 5× real-time GPU global 99-language speech & lyrics model (~548 MB)"
            }
            Self::WhisperLargeV3 => {
                "Maximum-accuracy 99-language model for noisy, accented, or CJK/Arabic audio (~1.03 GB)"
            }
            Self::WhisperDistilEn => {
                "2× faster English-only model ideal for Hollywood movies, podcasts & YouTube (~1.52 GB)"
            }
            Self::WhisperMedium => {
                "Balanced 99-language model for 6–8 GB RAM laptops & clean dialogue (~539 MB)"
            }
            Self::WhisperSmall => {
                "Ultra-lightweight 99-language model for 4–8 GB RAM or CPU-only laptops (~190 MB)"
            }
            Self::SileroVad => "Neural voice-activity detector for clean speech chunking (~865 KB)",
            Self::KimVocal2 => {
                "MDX-Net vocal/music stem separator for clean ♪ lyrics & dialogue (~64 MB)"
            }
            Self::FontJameelNastaleeq => {
                "Optional local font. Install a licensed copy through your operating system."
            }
            Self::FontNotoNastaliq => {
                "Google Noto Nastaliq Urdu open-source fallback font (~440 KB)"
            }
            Self::FfmpegSuite => {
                "Self-contained FFmpeg + FFprobe with libass for audio, waveforms & MP4 burn-in (~95 MB)"
            }
            Self::YtDlp => "Verified downloader for public links and direct media URLs",
            Self::OllamaModel => "100% offline free AI translator model via local Ollama server",
        }
    }

    pub fn url(self) -> &'static str {
        match self {
            Self::WhisperTurbo => {
                "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-large-v3-turbo-q5_0.bin"
            }
            Self::WhisperLargeV3 => {
                "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-large-v3-q5_0.bin"
            }
            Self::WhisperDistilEn => {
                "https://huggingface.co/distil-whisper/distil-large-v3-ggml/resolve/0d78dd96ed9fc152325f63b53788fec3b43de031/ggml-distil-large-v3.bin"
            }
            Self::WhisperMedium => {
                "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-medium-q5_0.bin"
            }
            Self::WhisperSmall => {
                "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-small-q5_1.bin"
            }
            Self::SileroVad => {
                "https://huggingface.co/ggml-org/whisper-vad/resolve/9ffd54a1e1ee413ddf265af9913beaf518d1639b/ggml-silero-v5.1.2.bin"
            }
            Self::KimVocal2 => {
                "https://huggingface.co/seanghay/uvr_models/resolve/6f4fc0cfb0717c9033ffed12471a53008f145b20/Kim_Vocal_2.onnx"
            }
            Self::FontJameelNastaleeq => "",
            Self::FontNotoNastaliq => {
                "https://raw.githubusercontent.com/google/fonts/900d04478c1245a3474c056d095eae15cdb3c8fd/ofl/notonastaliqurdu/NotoNastaliqUrdu%5Bwght%5D.ttf"
            }
            // The upstream month-end build is retained longer than the daily snapshots.
            Self::FfmpegSuite => {
                #[cfg(target_os = "windows")]
                {
                    "https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/autobuild-2026-11-30-12-45/ffmpeg-n8.1.3-1018-g945159fc5b-win64-gpl-8.1.zip"
                }
                #[cfg(target_os = "macos")]
                {
                    "https://ffmpeg.martin-riedl.de/download/macos/arm64/1795207104_9.1/ffmpeg.zip"
                }
                #[cfg(not(any(target_os = "windows", target_os = "macos")))]
                {
                    "https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/autobuild-2026-11-30-12-45/ffmpeg-n8.1.3-1018-g945159fc5b-linux64-gpl-8.1.tar.xz"
                }
            }
            #[cfg(target_os = "windows")]
            Self::YtDlp => {
                "https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.12/yt-dlp.exe"
            }
            #[cfg(target_os = "macos")]
            Self::YtDlp => {
                "https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.12/yt-dlp_macos"
            }
            #[cfg(not(any(target_os = "windows", target_os = "macos")))]
            Self::YtDlp => {
                "https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.12/yt-dlp_linux"
            }
            Self::OllamaModel => "",
        }
    }

    // From the pinned Hugging Face LFS metadata and the FFmpeg publishers'
    // release checksums. Never take an expected digest from the binary response.
    fn sha256(self) -> Option<&'static str> {
        Some(match self {
            Self::WhisperTurbo => {
                "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2"
            }
            Self::WhisperLargeV3 => {
                "d75795ecff3f83b5faa89d1900604ad8c780abd5739fae406de19f23ecd98ad1"
            }
            Self::WhisperDistilEn => {
                "2883a11b90fb10ed592d826edeaee7d2929bf1ab985109fe9e1e7b4d2b69a298"
            }
            Self::WhisperMedium => {
                "19fea4b380c3a618ec4723c3eef2eb785ffba0d0538cf43f8f235e7b3b34220f"
            }
            Self::WhisperSmall => {
                "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb"
            }
            Self::SileroVad => "29940d98d42b91fbd05ce489f3ecf7c72f0a42f027e4875919a28fb4c04ea2cf",
            Self::KimVocal2 => "ce74ef3b6a6024ce44211a07be9cf8bc6d87728cc852a68ab34eb8e58cde9c8b",
            Self::FontNotoNastaliq => {
                "98a4787f34eb6fde57fb9a1121a8f216301196ab0da98ea110cad581be8abbcd"
            }
            #[cfg(target_os = "windows")]
            Self::FfmpegSuite => "69f58130894c67902d03a475cc3faec8ed621118f803b32a954d430035762264",
            #[cfg(target_os = "macos")]
            Self::FfmpegSuite => "1f66e9a690a7f1c9e60b012379f8869c11818d1797f45b21dbb2f2564ba61ae1",
            #[cfg(not(any(target_os = "windows", target_os = "macos")))]
            Self::FfmpegSuite => "3bd3f0fbc19de29dc1ab395ca8539cd4f202d6a95be6a7ff7a8e2ddb966f92da",
            #[cfg(target_os = "windows")]
            Self::YtDlp => "4ecf269cf8d492df9a1e5c8b52658a2b531bb18cb7739045229707fa3d8c76b6",
            #[cfg(target_os = "macos")]
            Self::YtDlp => "1f5896e8d8f6a29c97ce1b9831923284cbe852d086a52b9d7286065e5bbed619",
            #[cfg(not(any(target_os = "windows", target_os = "macos")))]
            Self::YtDlp => "57fb976d662123be366065e364f0f4a8924007c2988c7b1ca3b309201333cc7a",
            Self::FontJameelNastaleeq | Self::OllamaModel => return None,
        })
    }

    pub fn min_valid_bytes(self) -> u64 {
        match self {
            Self::WhisperTurbo => 350 * 1024 * 1024,
            Self::WhisperLargeV3 => 700 * 1024 * 1024,
            Self::WhisperDistilEn => 500 * 1024 * 1024,
            Self::WhisperMedium => 350 * 1024 * 1024,
            Self::WhisperSmall => 120 * 1024 * 1024,
            Self::SileroVad => 400 * 1024,
            Self::KimVocal2 => 40 * 1024 * 1024,
            Self::FontJameelNastaleeq => 500 * 1024,
            Self::FontNotoNastaliq => 150 * 1024,
            Self::FfmpegSuite => {
                #[cfg(target_os = "macos")]
                {
                    15 * 1024 * 1024
                }
                #[cfg(not(target_os = "macos"))]
                {
                    30 * 1024 * 1024
                }
            }
            Self::YtDlp => 20 * 1024 * 1024,
            Self::OllamaModel => 0,
        }
    }

    pub fn approx_size_label(self) -> &'static str {
        match self {
            Self::WhisperTurbo => "~548 MB",
            Self::WhisperLargeV3 => "~1.03 GB",
            Self::WhisperDistilEn => "~1.52 GB",
            Self::WhisperMedium => "~539 MB",
            Self::WhisperSmall => "~190 MB",
            Self::SileroVad => "~865 KB",
            Self::KimVocal2 => "~64 MB",
            Self::FontJameelNastaleeq => "~10.3 MB",
            Self::FontNotoNastaliq => "~440 KB",
            Self::FfmpegSuite => "~95 MB",
            Self::YtDlp => "23–42 MB",
            Self::OllamaModel => "~4.7 GB",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ItemHealth {
    pub installed: bool,
    pub size_bytes: u64,
    pub detail: String,
    pub path: Option<PathBuf>,
}

impl ItemHealth {
    pub fn size_display(&self) -> String {
        if self.size_bytes >= 1024 * 1024 * 1024 {
            format!(
                "{:.2} GB",
                self.size_bytes as f64 / (1024.0 * 1024.0 * 1024.0)
            )
        } else if self.size_bytes >= 1024 * 1024 {
            format!("{:.1} MB", self.size_bytes as f64 / (1024.0 * 1024.0))
        } else if self.size_bytes >= 1024 {
            format!("{} KB", self.size_bytes / 1024)
        } else {
            String::new()
        }
    }
}

#[derive(Clone, Debug)]
pub struct DependencyHealth {
    pub active_whisper: ItemHealth,
    pub whisper_turbo: ItemHealth,
    pub whisper_large_v3: ItemHealth,
    pub whisper_distil_en: ItemHealth,
    pub whisper_medium: ItemHealth,
    pub whisper_small: ItemHealth,
    pub silero_vad: ItemHealth,
    pub kim_vocal: ItemHealth,
    pub font_jameel: ItemHealth,
    pub font_noto_nastaliq: ItemHealth,
    pub ffmpeg: ItemHealth,
    pub ffprobe: ItemHealth,
    pub mpv: ItemHealth,
    pub opencode_acp: ItemHealth,
    pub antigravity_acp: ItemHealth,
    pub codex_cli: ItemHealth,
    pub ollama_installed: bool,
    pub ollama_running: bool,
    pub ollama_model_ready: bool,
    pub ollama_model_name: String,
}

impl DependencyHealth {
    pub fn refresh_models(&mut self, root: &Path, whisper: &Path, vad: &Path, vocal: &Path) {
        self.active_whisper = inspect_model(whisper);
        self.whisper_turbo = whisper_health_at(DownloadableId::WhisperTurbo, root, whisper);
        self.whisper_large_v3 = whisper_health_at(DownloadableId::WhisperLargeV3, root, whisper);
        self.whisper_distil_en = whisper_health_at(DownloadableId::WhisperDistilEn, root, whisper);
        self.whisper_medium = whisper_health_at(DownloadableId::WhisperMedium, root, whisper);
        self.whisper_small = whisper_health_at(DownloadableId::WhisperSmall, root, whisper);
        self.silero_vad = check_model_file(vad, DownloadableId::SileroVad.min_valid_bytes());
        self.kim_vocal = check_model_file(vocal, DownloadableId::KimVocal2.min_valid_bytes());
    }

    pub fn whisper_health(&self, id: DownloadableId) -> &ItemHealth {
        match id {
            DownloadableId::WhisperLargeV3 => &self.whisper_large_v3,
            DownloadableId::WhisperDistilEn => &self.whisper_distil_en,
            DownloadableId::WhisperMedium => &self.whisper_medium,
            DownloadableId::WhisperSmall => &self.whisper_small,
            _ => &self.whisper_turbo,
        }
    }

    pub fn core_models_ready(&self) -> usize {
        usize::from(self.active_whisper.installed)
            + usize::from(self.silero_vad.installed)
            + usize::from(self.kim_vocal.installed)
    }

    pub fn missing_core_ids(&self) -> Vec<DownloadableId> {
        let mut out = Vec::new();
        if !self.ffmpeg.installed || !self.ffprobe.installed {
            out.push(DownloadableId::FfmpegSuite);
        }
        if !self.silero_vad.installed {
            out.push(DownloadableId::SileroVad);
        }
        if !self.kim_vocal.installed {
            out.push(DownloadableId::KimVocal2);
        }
        if !self.active_whisper.installed
            && let Some(id) = self
                .active_whisper
                .path
                .as_deref()
                .and_then(catalog_whisper_id)
        {
            out.push(id);
        }
        out
    }

    pub fn missing_recommended_pack_ids(&self) -> Vec<DownloadableId> {
        let mut out = self.missing_core_ids();
        if !self.font_noto_nastaliq.installed {
            out.push(DownloadableId::FontNotoNastaliq);
        }
        out
    }

    pub fn is_fully_ready(&self) -> bool {
        self.core_models_ready() == 3 && self.ffmpeg.installed && self.ffprobe.installed
    }
}

/// Computes total disk bytes occupied by files directly inside `dir`.
pub fn dir_total_bytes(dir: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .filter_map(|e| e.metadata().ok())
        .filter(|m| m.is_file())
        .map(|m| m.len())
        .sum()
}

/// Deletes an installed local model/font/managed binary from disk and returns freed bytes.
pub fn delete_installed_item(
    id: DownloadableId,
    project_root: &Path,
    whisper_path: &Path,
    vad_path: &Path,
    vocal_path: &Path,
) -> Result<u64> {
    if id == DownloadableId::FfmpegSuite {
        let bin = managed_tools_bin_dir();
        let mut freed = 0;
        for name in ["ffmpeg", "ffprobe"] {
            let binary = bin.join(ffmpeg_binary_name(name));
            if let Ok(metadata) = fs::metadata(&binary) {
                fs::remove_file(&binary)
                    .with_context(|| format!("Failed deleting {}", binary.display()))?;
                freed += metadata.len();
            }
        }
        if freed == 0 {
            bail!("No managed FFmpeg tools are installed");
        }
        return Ok(freed);
    }
    let path = target_path_for(id, project_root, whisper_path, vad_path, vocal_path);
    if path.as_os_str().is_empty() || !path.exists() {
        bail!("Item is not installed at {}", path.display());
    }
    let freed = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    fs::remove_file(&path).with_context(|| format!("Failed deleting {}", path.display()))?;
    Ok(freed)
}

pub fn managed_tools_bin_dir() -> PathBuf {
    let root = crate::storage::managed_bin_dir();
    if let Ok(name) = fs::read_to_string(root.join("active-ffmpeg")) {
        if name.starts_with("ffmpeg-")
            && name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        {
            let active = root.join(name);
            if active.join(ffmpeg_binary_name("ffmpeg")).is_file()
                && active.join(ffmpeg_binary_name("ffprobe")).is_file()
            {
                return active;
            }
        }
    }
    root
}

fn ffmpeg_binary_name(name: &str) -> String {
    if cfg!(target_os = "windows") {
        format!("{name}.exe")
    } else {
        name.into()
    }
}

fn resolve_media_binary(name: &str) -> PathBuf {
    #[cfg(target_os = "windows")]
    let bin_name = format!("{name}.exe");
    #[cfg(not(target_os = "windows"))]
    let bin_name = name.to_string();

    // 1. Next to current executable (`bin/ffmpeg`) or sibling `tools/bin/ffmpeg`
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let direct = dir.join(&bin_name);
            if direct.is_file() {
                return direct;
            }
            if let Some(root) = dir.parent() {
                let tools = root.join("tools/bin").join(&bin_name);
                if tools.is_file() {
                    return tools;
                }
            }
        }
    }
    // 2. Managed in-app downloaded portable FFmpeg
    let managed = managed_tools_bin_dir().join(&bin_name);
    if managed.is_file() {
        return managed;
    }
    // 3. Common macOS Homebrew locations (GUI apps on macOS don't inherit brew PATH)
    #[cfg(target_os = "macos")]
    {
        for dir in ["/opt/homebrew/bin", "/usr/local/bin"] {
            let p = Path::new(dir).join(&bin_name);
            if p.is_file() {
                return p;
            }
        }
    }
    // 4. Fallback to system PATH
    PathBuf::from(bin_name)
}

pub fn resolve_ffmpeg_bin() -> PathBuf {
    resolve_media_binary("ffmpeg")
}

pub fn resolve_ffprobe_bin() -> PathBuf {
    resolve_media_binary("ffprobe")
}

#[derive(Clone, Debug)]
pub struct DownloadProgress {
    pub id: DownloadableId,
    pub label: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub percent: f32,
    pub speed_mbps: f64,
    pub eta_s: f64,
    pub status_text: String,
}

pub fn user_fonts_dir() -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        return crate::platform::home_dir().join("Library/Fonts");
    }
    #[cfg(target_os = "windows")]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            if !local.trim().is_empty() {
                return PathBuf::from(local).join("Microsoft/Windows/Fonts");
            }
        }
        return crate::platform::home_dir().join("AppData/Local/Microsoft/Windows/Fonts");
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        crate::platform::home_dir().join(".local/share/fonts")
    }
}

pub fn target_path_for(
    id: DownloadableId,
    project_root: &Path,
    whisper_path: &Path,
    vad_path: &Path,
    vocal_path: &Path,
) -> PathBuf {
    match id {
        DownloadableId::SileroVad => vad_path.to_path_buf(),
        DownloadableId::KimVocal2 => vocal_path.to_path_buf(),
        DownloadableId::FontJameelNastaleeq => {
            user_fonts_dir().join("Jameel Noori Nastaleeq Regular.ttf")
        }
        DownloadableId::FontNotoNastaliq => user_fonts_dir().join("NotoNastaliqUrdu-Regular.ttf"),
        DownloadableId::FfmpegSuite => managed_tools_bin_dir().join(ffmpeg_binary_name("ffmpeg")),
        DownloadableId::YtDlp => crate::ytdl::managed_ytdlp_path(),
        DownloadableId::OllamaModel => PathBuf::new(),
        _ => whisper_catalog_path(id, project_root, whisper_path),
    }
}

pub fn catalog_whisper_id(path: &Path) -> Option<DownloadableId> {
    let name = path.file_name()?.to_str()?;
    DownloadableId::WHISPER_MODELS.iter().copied().find(|id| {
        id.whisper_rel_path()
            .and_then(|relative| Path::new(relative).file_name()?.to_str())
            .is_some_and(|catalog_name| name.eq_ignore_ascii_case(catalog_name))
    })
}

fn model_id(path: &Path) -> Option<DownloadableId> {
    match path.file_name()?.to_str()? {
        "ggml-silero-v5.1.2.bin" => Some(DownloadableId::SileroVad),
        "Kim_Vocal_2.onnx" => Some(DownloadableId::KimVocal2),
        _ => catalog_whisper_id(path),
    }
}

pub fn inspect_model(path: &Path) -> ItemHealth {
    check_model_file(
        path,
        model_id(path).map_or(1, DownloadableId::min_valid_bytes),
    )
}

pub fn resolve_model_path(project_root: &Path, configured: &Path) -> PathBuf {
    resolve_model_path_in(project_root, &crate::storage::models_dir(), configured)
}

fn resolve_model_path_in(project_root: &Path, managed: &Path, configured: &Path) -> PathBuf {
    let Some(name) = configured.file_name() else {
        return configured.to_path_buf();
    };
    let preferred = project_root.join(configured);
    if inspect_model(&preferred).installed
        || (configured.is_absolute() && model_id(configured).is_none())
    {
        return preferred;
    }
    let workspace = project_root.join("models").join(name);
    let managed = managed.join(name);
    // A complete copy of the same catalog model can replace a stale or partial path.
    [workspace, managed.clone()]
        .into_iter()
        .find(|path| inspect_model(path).installed)
        .unwrap_or_else(|| {
            if preferred.is_file() {
                preferred
            } else {
                managed
            }
        })
}

fn whisper_catalog_path(id: DownloadableId, root: &Path, active: &Path) -> PathBuf {
    if catalog_whisper_id(active) == Some(id) {
        return active.to_path_buf();
    }
    resolve_model_path(
        root,
        Path::new(id.whisper_rel_path().expect("Whisper catalog model")),
    )
}

fn whisper_health_at(id: DownloadableId, root: &Path, active: &Path) -> ItemHealth {
    inspect_model(&whisper_catalog_path(id, root, active))
}

fn check_model_file(path: &Path, min_bytes: u64) -> ItemHealth {
    match fs::metadata(path) {
        Ok(m) if m.is_file() && m.len() >= min_bytes => ItemHealth {
            installed: true,
            size_bytes: m.len(),
            detail: "File present · size checked".to_string(),
            path: Some(path.to_path_buf()),
        },
        Ok(m) if m.is_file() => ItemHealth {
            installed: false,
            size_bytes: m.len(),
            detail: "Incomplete file — re-download".to_string(),
            path: Some(path.to_path_buf()),
        },
        _ => ItemHealth {
            installed: false,
            size_bytes: 0,
            detail: "Not downloaded".to_string(),
            path: Some(path.to_path_buf()),
        },
    }
}

fn check_font_installed(query: &str, fc_cache_output: &str) -> ItemHealth {
    let q_low = query.to_lowercase();
    for line in fc_cache_output.lines() {
        if line.to_lowercase().contains(&q_low) {
            let file_path = line.split(':').next().map(str::trim).map(PathBuf::from);
            let sz = file_path
                .as_ref()
                .and_then(|p| fs::metadata(p).ok())
                .map(|m| m.len())
                .unwrap_or(0);
            return ItemHealth {
                installed: true,
                size_bytes: sz,
                detail: "Installed & active in libass".to_string(),
                path: file_path,
            };
        }
    }
    // Cross-platform filesystem fallback (Windows & macOS don't ship fc-list by default)
    let compact_query: String = q_low
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    #[allow(unused_mut)]
    let mut search_dirs = vec![user_fonts_dir()];
    #[cfg(target_os = "windows")]
    search_dirs.push(PathBuf::from(r"C:\Windows\Fonts"));
    #[cfg(target_os = "macos")]
    {
        search_dirs.push(PathBuf::from("/Library/Fonts"));
        search_dirs.push(PathBuf::from("/System/Library/Fonts"));
    }
    for dir in search_dirs {
        if let Ok(entries) = fs::read_dir(&dir) {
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
                let compact_name: String = fname
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric())
                    .collect();
                if fname.contains(&q_low)
                    || (!compact_query.is_empty() && compact_name.contains(&compact_query))
                {
                    let sz = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                    return ItemHealth {
                        installed: true,
                        size_bytes: sz,
                        detail: "Installed & ready for rendering".to_string(),
                        path: Some(p),
                    };
                }
            }
        }
    }
    ItemHealth {
        installed: false,
        size_bytes: 0,
        detail: "Not installed".to_string(),
        path: None,
    }
}

fn check_cli_tool(bin: &str, version_arg: &str) -> ItemHealth {
    match Command::new(bin).arg(version_arg).output() {
        Ok(out) if out.status.success() => {
            let first = String::from_utf8_lossy(&out.stdout)
                .lines()
                .next()
                .unwrap_or("installed")
                .trim()
                .chars()
                .take(44)
                .collect::<String>();
            ItemHealth {
                installed: true,
                size_bytes: 0,
                detail: first,
                path: None,
            }
        }
        _ => ItemHealth {
            installed: false,
            size_bytes: 0,
            detail: format!("Install `{bin}` via system package manager"),
            path: None,
        },
    }
}

pub fn detect_ffmpeg_health() -> ItemHealth {
    let binary = resolve_ffmpeg_bin();
    let mut health = check_cli_tool(binary.to_string_lossy().as_ref(), "-version");
    if health.installed {
        health.path = Some(binary);
    } else {
        health.detail = "Install portable FFmpeg from Downloads & Setup".into();
    }
    health
}

pub fn detect_dependency_health(
    project_root: &Path,
    whisper_path: &Path,
    vad_path: &Path,
    vocal_path: &Path,
    ollama_endpoint: &str,
    ollama_model: &str,
) -> DependencyHealth {
    let fc_out = Command::new("fc-list")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();

    let whisper_turbo = whisper_health_at(DownloadableId::WhisperTurbo, project_root, whisper_path);
    let whisper_large_v3 =
        whisper_health_at(DownloadableId::WhisperLargeV3, project_root, whisper_path);
    let whisper_distil_en =
        whisper_health_at(DownloadableId::WhisperDistilEn, project_root, whisper_path);
    let whisper_medium =
        whisper_health_at(DownloadableId::WhisperMedium, project_root, whisper_path);
    let whisper_small = whisper_health_at(DownloadableId::WhisperSmall, project_root, whisper_path);
    let silero_vad = check_model_file(vad_path, DownloadableId::SileroVad.min_valid_bytes());
    let kim_vocal = check_model_file(vocal_path, DownloadableId::KimVocal2.min_valid_bytes());

    let font_jameel = check_font_installed("Jameel Noori Nastaleeq", &fc_out);
    let font_noto_nastaliq = check_font_installed("Noto Nastaliq Urdu", &fc_out);

    let ffprobe_bin = resolve_ffprobe_bin();
    let ffmpeg = detect_ffmpeg_health();
    let mut ffprobe = check_cli_tool(ffprobe_bin.to_string_lossy().as_ref(), "-version");
    if ffprobe.installed {
        ffprobe.path = Some(ffprobe_bin);
    } else {
        ffprobe.detail = "Installed automatically with Portable FFmpeg".to_string();
    }
    let mpv = check_cli_tool("mpv", "--version");
    let opencode_acp = match crate::translate::resolve_opencode_binary("opencode-acp") {
        Some(bin) => {
            let mut h = check_cli_tool(bin.to_string_lossy().as_ref(), "--version");
            h.path = Some(bin);
            h
        }
        None => ItemHealth {
            installed: false,
            size_bytes: 0,
            detail: "Install OpenCode CLI (`opencode acp`)".to_string(),
            path: None,
        },
    };
    let antigravity_acp = match crate::translate::resolve_antigravity_binary("antigravity-acp") {
        Some(bin) => {
            let mut h = check_cli_tool(bin.to_string_lossy().as_ref(), "--version");
            h.path = Some(bin);
            h
        }
        None => ItemHealth {
            installed: false,
            size_bytes: 0,
            detail: "Install Antigravity CLI (`agy acp`)".to_string(),
            path: None,
        },
    };
    let codex_cli = match crate::translate::resolve_codex_binary("codex-app-server") {
        Some(bin) => {
            let mut h = check_cli_tool(bin.to_string_lossy().as_ref(), "--version");
            h.path = Some(bin);
            h
        }
        None => ItemHealth {
            installed: false,
            size_bytes: 0,
            detail: "Install Codex CLI (`codex app-server`)".to_string(),
            path: None,
        },
    };

    let ollama_installed = Command::new("ollama")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success());

    let base_url = ollama_base_url(ollama_endpoint);
    let model_name = if ollama_model.trim().is_empty() {
        "qwen2.5:7b".to_string()
    } else {
        ollama_model.trim().to_string()
    };
    let (ollama_running, ollama_model_ready) = probe_ollama_tags(&base_url, &model_name);

    DependencyHealth {
        active_whisper: inspect_model(whisper_path),
        whisper_turbo,
        whisper_large_v3,
        whisper_distil_en,
        whisper_medium,
        whisper_small,
        silero_vad,
        kim_vocal,
        font_jameel,
        font_noto_nastaliq,
        ffmpeg,
        ffprobe,
        mpv,
        opencode_acp,
        antigravity_acp,
        codex_cli,
        ollama_installed,
        ollama_running,
        ollama_model_ready,
        ollama_model_name: model_name,
    }
}

fn ollama_base_url(endpoint: &str) -> String {
    let trimmed = endpoint.trim();
    if trimmed.is_empty() || !trimmed.contains("11434") {
        return "http://127.0.0.1:11434".to_string();
    }
    if let Some(idx) = trimmed.find("/v1/") {
        trimmed[..idx].to_string()
    } else {
        trimmed.trim_end_matches('/').to_string()
    }
}

fn probe_ollama_tags(base_url: &str, target_model: &str) -> (bool, bool) {
    let agent = crate::http::agent_builder()
        .timeout_global(Some(Duration::from_millis(600)))
        .build()
        .new_agent();
    let url = format!("{base_url}/api/tags");
    let Ok(mut resp) = agent.get(&url).call() else {
        return (false, false);
    };
    let Ok(body) = resp.body_mut().read_to_string() else {
        return (true, false);
    };
    let t_low = target_model.to_lowercase();
    let base_name = t_low.split(':').next().unwrap_or(&t_low);
    let has_model = body.to_lowercase().contains(&t_low) || body.to_lowercase().contains(base_name);
    (true, has_model)
}

/// Downloads a pinned managed asset and verifies it before replacing any existing file.
pub fn download_managed_asset(
    id: DownloadableId,
    destination: &Path,
    cancel_flag: Option<&AtomicBool>,
    progress: impl FnMut(DownloadProgress),
) -> Result<PathBuf> {
    let sha256 = id
        .sha256()
        .context("No approved managed download. Use an installed copy.")?;
    download_verified(
        id,
        id.url(),
        destination,
        (id.min_valid_bytes(), sha256),
        cancel_flag,
        progress,
    )
}

/// Downloads a yt-dlp build from a release with its published checksum verified.
pub fn download_verified_ytdlp(
    url: &str,
    expected_sha256: &str,
    destination: &Path,
    cancel_flag: Option<&AtomicBool>,
    progress: impl FnMut(DownloadProgress),
) -> Result<PathBuf> {
    download_verified(
        DownloadableId::YtDlp,
        url,
        destination,
        (DownloadableId::YtDlp.min_valid_bytes(), expected_sha256),
        cancel_flag,
        progress,
    )
}

fn download_verified(
    id: DownloadableId,
    url: &str,
    dest_path: &Path,
    (min_valid_bytes, expected_sha256): (u64, &str),
    cancel_flag: Option<&AtomicBool>,
    mut on_progress: impl FnMut(DownloadProgress),
) -> Result<PathBuf> {
    if cancel_flag.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
        bail!("Download cancelled by user");
    }
    let parent = dest_path
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)
        .with_context(|| format!("Cannot create directory {}", parent.display()))?;

    let label = id.title().to_string();
    on_progress(DownloadProgress {
        id,
        label: label.clone(),
        downloaded_bytes: 0,
        total_bytes: 0,
        percent: 0.01,
        speed_mbps: 0.0,
        eta_s: 0.0,
        status_text: "Connecting...".to_string(),
    });

    let agent = crate::http::agent_builder()
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_global(Some(Duration::from_secs(3600)))
        .build()
        .new_agent();

    let mut resp = agent
        .get(url)
        .header("User-Agent", "Vellum/2.1")
        .call()
        .with_context(|| format!("Failed to connect to download {}", id.title()))?;

    let total_bytes = resp
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or(0);

    let mut reader = resp.body_mut().as_reader();
    let mut file = tempfile::NamedTempFile::new_in(parent).with_context(|| {
        format!(
            "Cannot create download staging file in {}",
            parent.display()
        )
    })?;
    let mut digest = ring::digest::Context::new(&ring::digest::SHA256);

    let mut buf = vec![0u8; 64 * 1024];
    let mut downloaded = 0u64;
    let start_t = Instant::now();
    let mut last_emit = Instant::now() - Duration::from_secs(1);

    loop {
        if cancel_flag.is_some_and(|f| f.load(Ordering::Relaxed)) {
            bail!("Download cancelled by user");
        }
        let n = reader
            .read(&mut buf)
            .with_context(|| format!("Network read failed while downloading {}", id.title()))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])
            .with_context(|| format!("Disk write failed while saving {}", id.title()))?;
        digest.update(&buf[..n]);
        downloaded += n as u64;

        if last_emit.elapsed() >= Duration::from_millis(120) {
            last_emit = Instant::now();
            let elapsed = start_t.elapsed().as_secs_f64().max(0.05);
            let speed_mbps = (downloaded as f64 / (1024.0 * 1024.0)) / elapsed;
            let (pct, eta_s) = if total_bytes > 0 {
                let p = (downloaded as f64 / total_bytes as f64).clamp(0.01, 0.99) as f32;
                let rem_mb = (total_bytes.saturating_sub(downloaded)) as f64 / (1024.0 * 1024.0);
                let eta = if speed_mbps > 0.01 {
                    rem_mb / speed_mbps
                } else {
                    0.0
                };
                (p, eta)
            } else {
                (0.5, 0.0)
            };
            on_progress(DownloadProgress {
                id,
                label: label.clone(),
                downloaded_bytes: downloaded,
                total_bytes,
                percent: pct,
                speed_mbps,
                eta_s,
                status_text: "Downloading...".to_string(),
            });
        }
    }

    if cancel_flag.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
        bail!("Download cancelled by user");
    }
    if downloaded < min_valid_bytes || (total_bytes != 0 && downloaded != total_bytes) {
        bail!(
            "Incomplete download for {} ({} bytes)",
            id.title(),
            downloaded
        );
    }
    let actual = digest
        .finish()
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    if actual != expected_sha256 {
        bail!(
            "Checksum mismatch for {}. The existing file was kept.",
            id.title()
        );
    }
    #[cfg(unix)]
    if id == DownloadableId::YtDlp {
        use std::os::unix::fs::PermissionsExt;
        file.as_file()
            .set_permissions(fs::Permissions::from_mode(0o700))?;
    }
    file.as_file().sync_all()?;
    file.persist(dest_path)
        .map_err(|error| error.error)
        .with_context(|| format!("Failed to finalize {}", dest_path.display()))?;

    // If this was a font, refresh fontconfig cache so libass picks it up immediately!
    if matches!(
        id,
        DownloadableId::FontJameelNastaleeq | DownloadableId::FontNotoNastaliq
    ) {
        on_progress(DownloadProgress {
            id,
            label: label.clone(),
            downloaded_bytes: downloaded,
            total_bytes: downloaded,
            percent: 0.99,
            speed_mbps: 0.0,
            eta_s: 0.0,
            status_text: "Registering installed font with OS...".to_string(),
        });
        #[cfg(target_os = "windows")]
        {
            let value_name = match id {
                DownloadableId::FontJameelNastaleeq => "Jameel Noori Nastaleeq (TrueType)",
                _ => "Noto Nastaliq Urdu (TrueType)",
            };
            let _ = Command::new("reg")
                .args([
                    "add",
                    r"HKCU\Software\Microsoft\Windows NT\CurrentVersion\Fonts",
                    "/v",
                    value_name,
                    "/t",
                    "REG_SZ",
                    "/d",
                    &dest_path.to_string_lossy(),
                    "/f",
                ])
                .status();
        }
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        {
            let _ = Command::new("fc-cache").arg("-f").status();
        }
    }

    on_progress(DownloadProgress {
        id,
        label,
        downloaded_bytes: downloaded,
        total_bytes: downloaded,
        percent: 1.0,
        speed_mbps: 0.0,
        eta_s: 0.0,
        status_text: "Complete — Working ✓".to_string(),
    });

    Ok(dest_path.to_path_buf())
}

/// Downloads a self-contained portable FFmpeg + FFprobe build (with libass & x264)
/// into Vellum's managed user bin folder across Linux, Windows, and macOS with ZERO admin/sudo!
pub fn download_ffmpeg_suite_with_progress<F>(
    cancel_flag: Option<&AtomicBool>,
    mut on_progress: F,
) -> Result<PathBuf>
where
    F: FnMut(DownloadProgress),
{
    let root = crate::storage::managed_bin_dir();
    fs::create_dir_all(&root)?;
    let staging = tempfile::tempdir_in(&root)?;
    let binaries = tempfile::Builder::new()
        .prefix("ffmpeg-")
        .tempdir_in(&root)?;
    let ffmpeg_name = ffmpeg_binary_name("ffmpeg");
    let ffprobe_name = ffmpeg_binary_name("ffprobe");
    let archive = staging
        .path()
        .join(if cfg!(any(target_os = "windows", target_os = "macos")) {
            "ffmpeg.zip"
        } else {
            "ffmpeg.tar.xz"
        });
    let id = DownloadableId::FfmpegSuite;
    let progress_limit = if cfg!(target_os = "macos") {
        0.55
    } else {
        0.88
    };
    download_managed_asset(id, &archive, cancel_flag, |mut progress| {
        progress.percent *= progress_limit;
        on_progress(progress);
    })?;

    #[cfg(target_os = "macos")]
    let probe_archive = {
        let path = staging.path().join("ffprobe.zip");
        download_verified(
            id,
            "https://ffmpeg.martin-riedl.de/download/macos/arm64/1795207104_9.1/ffprobe.zip",
            &path,
            (
                5 * 1024 * 1024,
                "6ef2df5f575042923a28537ab37adf936f28bf3e7b85de23a1447ed447ec1dbd",
            ),
            cancel_flag,
            |mut progress| {
                progress.percent = 0.55 + progress.percent * 0.33;
                progress.status_text = "Downloading FFprobe".into();
                on_progress(progress);
            },
        )?;
        path
    };

    on_progress(ffmpeg_install_progress(0.9, "Preparing FFmpeg and FFprobe"));
    #[cfg(target_os = "windows")]
    {
        let ps = format!(
            "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
            archive.to_string_lossy().replace('\'', "''"),
            staging.path().to_string_lossy().replace('\'', "''"),
        );
        let status = Command::new("powershell")
            .args(["-NoProfile", "-Command", &ps])
            .status()?;
        anyhow::ensure!(status.success(), "Could not extract the FFmpeg archive");
        let mut found = false;
        for entry in fs::read_dir(staging.path())? {
            let bin = entry?.path().join("bin");
            if bin.join(&ffmpeg_name).is_file() && bin.join(&ffprobe_name).is_file() {
                fs::copy(bin.join(&ffmpeg_name), binaries.path().join(&ffmpeg_name))?;
                fs::copy(bin.join(&ffprobe_name), binaries.path().join(&ffprobe_name))?;
                found = true;
                break;
            }
        }
        anyhow::ensure!(found, "Archive does not contain both FFmpeg and FFprobe");
    }
    #[cfg(target_os = "macos")]
    for archive in [&archive, &probe_archive] {
        let status = Command::new("unzip")
            .args(["-o", "-q"])
            .arg(archive)
            .arg("-d")
            .arg(binaries.path())
            .status()?;
        anyhow::ensure!(
            status.success(),
            "Could not extract the FFmpeg suite archive"
        );
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let status = Command::new("tar")
            .arg("-xJf")
            .arg(&archive)
            .arg("-C")
            .arg(binaries.path())
            .args([
                "--strip-components=2",
                "--wildcards",
                "*/bin/ffmpeg",
                "*/bin/ffprobe",
            ])
            .status()?;
        anyhow::ensure!(status.success(), "Could not extract the FFmpeg archive");
    }
    for (name, stem) in [(&ffmpeg_name, "ffmpeg"), (&ffprobe_name, "ffprobe")] {
        let binary = binaries.path().join(name);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&binary, fs::Permissions::from_mode(0o755))?;
        }
        let output = Command::new(&binary)
            .arg("-version")
            .output()
            .with_context(|| format!("Could not start {stem}"))?;
        anyhow::ensure!(
            output.status.success()
                && String::from_utf8_lossy(&output.stdout).starts_with(&format!("{stem} version")),
            "{stem} did not pass its version check"
        );
    }
    if cancel_flag.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
        bail!("Download cancelled by user");
    }
    // Switch the pair together after verification. The old selection stays usable
    // throughout extraction and if writing the pointer fails.
    let previous = managed_tools_bin_dir();
    let directory_name = binaries
        .path()
        .file_name()
        .and_then(|name| name.to_str())
        .context("Invalid FFmpeg staging directory")?;
    crate::platform::atomic_write(&root.join("active-ffmpeg"), directory_name)?;
    let installed = binaries.keep();
    if previous != root && previous != installed {
        let _ = fs::remove_dir_all(previous);
    }
    on_progress(ffmpeg_install_progress(1.0, "FFmpeg and FFprobe verified"));
    Ok(installed.join(ffmpeg_name))
}

fn ffmpeg_install_progress(percent: f32, status: &str) -> DownloadProgress {
    let id = DownloadableId::FfmpegSuite;
    DownloadProgress {
        id,
        label: id.title().into(),
        downloaded_bytes: 0,
        total_bytes: 0,
        percent,
        speed_mbps: 0.0,
        eta_s: 0.0,
        status_text: status.into(),
    }
}

/// Streams `POST /api/pull` from local Ollama server with live byte-level progress!
pub fn pull_ollama_model_with_progress<F>(
    endpoint: &str,
    model_name: &str,
    cancel_flag: Option<&AtomicBool>,
    mut on_progress: F,
) -> Result<String>
where
    F: FnMut(DownloadProgress),
{
    let base = ollama_base_url(endpoint);
    let url = format!("{base}/api/pull");
    let model = if model_name.trim().is_empty() {
        "qwen2.5:7b"
    } else {
        model_name.trim()
    };
    let label = format!("Ollama: {model}");

    on_progress(DownloadProgress {
        id: DownloadableId::OllamaModel,
        label: label.clone(),
        downloaded_bytes: 0,
        total_bytes: 0,
        percent: 0.02,
        speed_mbps: 0.0,
        eta_s: 0.0,
        status_text: "Connecting to local Ollama...".to_string(),
    });

    let agent = crate::http::agent_builder()
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_global(Some(Duration::from_secs(7200)))
        .build()
        .new_agent();

    let payload = serde_json::json!({ "name": model, "stream": true });
    let mut resp = agent
        .post(&url)
        .header("Content-Type", "application/json")
        .send_json(&payload)
        .with_context(|| {
            format!("Cannot reach Ollama at {base}. Start Ollama (`ollama serve`) first.")
        })?;

    let reader = BufReader::new(resp.body_mut().as_reader());
    let start_t = Instant::now();
    for line in reader.lines().map_while(Result::ok) {
        if cancel_flag.is_some_and(|f| f.load(Ordering::Relaxed)) {
            bail!("Ollama pull cancelled by user");
        }
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) else {
            continue;
        };
        if let Some(err) = v.get("error").and_then(|e| e.as_str()) {
            bail!("Ollama pull failed: {err}");
        }
        let status = v
            .get("status")
            .and_then(|s| s.as_str())
            .unwrap_or("pulling...")
            .to_string();
        let total = v.get("total").and_then(|x| x.as_u64()).unwrap_or(0);
        let done = v.get("completed").and_then(|x| x.as_u64()).unwrap_or(0);
        let elapsed = start_t.elapsed().as_secs_f64().max(0.1);
        let speed_mbps = (done as f64 / (1024.0 * 1024.0)) / elapsed;
        let (pct, eta_s) = if status == "success" {
            (1.0, 0.0)
        } else if total > 0 {
            let p = (done as f64 / total as f64).clamp(0.02, 0.99) as f32;
            let rem_mb = total.saturating_sub(done) as f64 / (1024.0 * 1024.0);
            let eta = if speed_mbps > 0.01 {
                rem_mb / speed_mbps
            } else {
                0.0
            };
            (p, eta)
        } else {
            (0.15, 0.0)
        };
        on_progress(DownloadProgress {
            id: DownloadableId::OllamaModel,
            label: label.clone(),
            downloaded_bytes: done,
            total_bytes: total,
            percent: pct,
            speed_mbps,
            eta_s,
            status_text: status,
        });
    }

    Ok(model.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::net::TcpListener;

    #[test]
    fn test_http_streaming_download_progress_and_atomic_rename() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let payload = vec![0xABu8; 256 * 1024]; // 256 KB
        let payload_len = payload.len();
        let digest = crate::updater::sha256_hex(&payload);

        let srv = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut req_buf = [0u8; 512];
                let _ = stream.read(&mut req_buf);
                let hdr = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {payload_len}\r\nConnection: close\r\n\r\n"
                );
                let _ = stream.write_all(hdr.as_bytes());
                let _ = stream.write_all(&payload);
                let _ = stream.flush();
            }
        });

        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("model.bin");
        let url = format!("http://{addr}/test.bin");
        let mut updates = Vec::new();
        let out = download_verified(
            DownloadableId::SileroVad,
            &url,
            &dest,
            (100 * 1024, &digest),
            None,
            |p| updates.push(p),
        )
        .unwrap();
        let _ = srv.join();

        assert_eq!(out, dest);
        assert_eq!(fs::metadata(&dest).unwrap().len(), payload_len as u64);
        assert!(!updates.is_empty());
        assert!((updates.last().unwrap().percent - 1.0).abs() < 0.01);
        let _ = fs::remove_file(&dest);
    }

    #[test]
    fn incorrect_checksum_keeps_existing_model() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/model", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0; 512];
            let _ = stream.read(&mut request).unwrap();
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\nConnection: close\r\n\r\nbad")
                .unwrap();
        });
        let directory = tempfile::tempdir().unwrap();
        let destination = directory.path().join("model.bin");
        fs::write(&destination, b"previous model").unwrap();
        let error = download_verified(
            DownloadableId::SileroVad,
            &url,
            &destination,
            (1, &crate::updater::sha256_hex(b"expected model")),
            None,
            |_| {},
        )
        .unwrap_err();
        server.join().unwrap();
        assert!(error.to_string().contains("Checksum mismatch"));
        assert_eq!(fs::read(destination).unwrap(), b"previous model");
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
    }

    #[test]
    fn test_detect_dependency_health_on_host() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut h = detect_dependency_health(
            &root,
            &root.join("models/ggml-large-v3-turbo-q5_0.bin"),
            &root.join("models/ggml-silero-v5.1.2.bin"),
            &root.join("models/Kim_Vocal_2.onnx"),
            "http://127.0.0.1:11434/v1/chat/completions",
            "qwen2.5:7b",
        );
        // Should always return a valid health report without panicking on any OS / CI runner.
        assert!(!h.ffmpeg.detail.is_empty());
        assert!(!h.font_jameel.detail.is_empty());

        let scratch = crate::storage::scratch_dir("selected-model-health");
        let root = scratch.path();
        let turbo = root.join(DownloadableId::WhisperTurbo.whisper_rel_path().unwrap());
        fs::create_dir_all(turbo.parent().unwrap()).unwrap();
        File::create(turbo)
            .unwrap()
            .set_len(DownloadableId::WhisperTurbo.min_valid_bytes())
            .unwrap();
        let missing = root.join(DownloadableId::WhisperMedium.whisper_rel_path().unwrap());
        h.refresh_models(root, &missing, Path::new(""), Path::new(""));
        assert!(h.whisper_turbo.installed);
        assert!(!h.active_whisper.installed);
        assert!(!h.is_fully_ready());
        assert!(
            h.missing_core_ids()
                .contains(&DownloadableId::WhisperMedium)
        );
    }

    #[test]
    fn test_whisper_model_catalog_and_active_detection() {
        assert_eq!(DownloadableId::WHISPER_MODELS.len(), 5);
        assert_eq!(
            DownloadableId::active_whisper_id("models/ggml-large-v3-turbo-q5_0.bin"),
            Some(DownloadableId::WhisperTurbo)
        );
        assert_eq!(
            DownloadableId::active_whisper_id("models/ggml-large-v3-q5_0.bin"),
            Some(DownloadableId::WhisperLargeV3)
        );
        assert_eq!(
            DownloadableId::active_whisper_id("models/ggml-distil-large-v3.bin"),
            Some(DownloadableId::WhisperDistilEn)
        );
        assert_eq!(
            DownloadableId::active_whisper_id("models/ggml-medium-q5_0.bin"),
            Some(DownloadableId::WhisperMedium)
        );
        assert_eq!(
            DownloadableId::active_whisper_id("models/ggml-small-q5_1.bin"),
            Some(DownloadableId::WhisperSmall)
        );
        for &id in DownloadableId::WHISPER_MODELS {
            assert!(id.whisper_rel_path().is_some());
            assert!(id.url().starts_with("https://"));
        }
    }

    #[test]
    fn reuses_complete_model_after_checkout_move_and_ignores_partial_copy() {
        let scratch = crate::storage::scratch_dir("model-resolution");
        let root = scratch.path().join("vellum");
        let managed = scratch.path().join("managed");
        let relative = Path::new(DownloadableId::WhisperTurbo.whisper_rel_path().unwrap());
        let installed = root.join(relative);
        let stale = scratch.path().join("old-checkout").join(relative);
        fs::create_dir_all(installed.parent().unwrap()).unwrap();
        fs::create_dir_all(&managed).unwrap();
        fs::write(&installed, b"partial").unwrap();
        let managed_model = managed.join(relative.file_name().unwrap());
        File::create(&managed_model)
            .unwrap()
            .set_len(DownloadableId::WhisperTurbo.min_valid_bytes())
            .unwrap();
        assert_eq!(
            resolve_model_path_in(&root, &managed, &stale),
            managed_model
        );
        assert_eq!(
            resolve_model_path_in(&root, &managed, relative),
            managed_model
        );

        fs::remove_file(&managed_model).unwrap();
        assert!(!inspect_model(&resolve_model_path_in(&root, &managed, relative)).installed);
        let custom = scratch.path().join("custom-large-v3.bin");
        assert_eq!(resolve_model_path_in(&root, &managed, &custom), custom);
    }
}
