use anyhow::{Context, Result, bail};
use std::fs::{self, File};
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
                "2× faster English-only model ideal for Hollywood movies, podcasts & YouTube (~750 MB)"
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
                "Authentic Pakistani Urdu Nastaleeq calligraphy for broadcast .ASS styling"
            }
            Self::FontNotoNastaliq => {
                "Google Noto Nastaliq Urdu open-source fallback font (~440 KB)"
            }
            Self::FfmpegSuite => {
                "Self-contained FFmpeg + FFprobe with libass for audio, waveforms & MP4 burn-in (~95 MB)"
            }
            Self::OllamaModel => "100% offline free AI translator model via local Ollama server",
        }
    }

    pub fn url(self) -> &'static str {
        match self {
            Self::WhisperTurbo => {
                "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q5_0.bin"
            }
            Self::WhisperLargeV3 => {
                "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-q5_0.bin"
            }
            Self::WhisperDistilEn => {
                "https://huggingface.co/distil-whisper/distil-large-v3-ggml/resolve/main/ggml-distil-large-v3.bin"
            }
            Self::WhisperMedium => {
                "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-medium-q5_0.bin"
            }
            Self::WhisperSmall => {
                "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small-q5_1.bin"
            }
            Self::SileroVad => {
                "https://huggingface.co/ggml-org/whisper-vad/resolve/main/ggml-silero-v5.1.2.bin"
            }
            Self::KimVocal2 => {
                "https://huggingface.co/seanghay/uvr_models/resolve/main/Kim_Vocal_2.onnx"
            }
            Self::FontJameelNastaleeq => {
                "https://raw.githubusercontent.com/tarikrahman/jameel-noori-nastaleeq/master/Jameel%20Noori%20Nastaleeq%20Regular.ttf"
            }
            Self::FontNotoNastaliq => {
                "https://raw.githubusercontent.com/google/fonts/ofl/notonastaliqurdu/NotoNastaliqUrdu%5Bwght%5D.ttf"
            }
            Self::FfmpegSuite => {
                #[cfg(target_os = "windows")]
                {
                    "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip"
                }
                #[cfg(target_os = "macos")]
                {
                    "https://ffmpeg.martin-riedl.de/redirect/latest/macos/arm64/release/ffmpeg.zip"
                }
                #[cfg(not(any(target_os = "windows", target_os = "macos")))]
                {
                    "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-linux64-gpl.tar.xz"
                }
            }
            Self::OllamaModel => "",
        }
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
            Self::OllamaModel => 0,
        }
    }

    pub fn approx_size_label(self) -> &'static str {
        match self {
            Self::WhisperTurbo => "~548 MB",
            Self::WhisperLargeV3 => "~1.03 GB",
            Self::WhisperDistilEn => "~750 MB",
            Self::WhisperMedium => "~539 MB",
            Self::WhisperSmall => "~190 MB",
            Self::SileroVad => "~865 KB",
            Self::KimVocal2 => "~64 MB",
            Self::FontJameelNastaleeq => "~10.3 MB",
            Self::FontNotoNastaliq => "~440 KB",
            Self::FfmpegSuite => "~95 MB",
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
        if !self.font_jameel.installed {
            out.push(DownloadableId::FontJameelNastaleeq);
        }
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
    let path = target_path_for(id, project_root, whisper_path, vad_path, vocal_path);
    if path.as_os_str().is_empty() || !path.exists() {
        bail!("Item is not installed at {}", path.display());
    }
    let mut freed = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    fs::remove_file(&path).with_context(|| format!("Failed deleting {}", path.display()))?;
    if id == DownloadableId::FfmpegSuite {
        let ffprobe = managed_tools_bin_dir().join("ffprobe");
        if ffprobe.is_file() {
            freed += fs::metadata(&ffprobe).map(|m| m.len()).unwrap_or(0);
            let _ = fs::remove_file(&ffprobe);
        }
    }
    Ok(freed)
}

pub fn managed_tools_bin_dir() -> PathBuf {
    crate::storage::managed_bin_dir()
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
        DownloadableId::FfmpegSuite => managed_tools_bin_dir().join("ffmpeg"),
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
            detail: "Verified on disk".to_string(),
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

/// Streams a file directly over HTTPS using `ureq`, writing to `.part` with real-time progress
/// callbacks (`%`, MB/s, ETA), instant cancellation, size validation, and atomic rename!
pub fn download_http_with_progress<F>(
    id: DownloadableId,
    url: &str,
    dest_path: &Path,
    min_valid_bytes: u64,
    cancel_flag: Option<&AtomicBool>,
    mut on_progress: F,
) -> Result<PathBuf>
where
    F: FnMut(DownloadProgress),
{
    if url.trim().is_empty() {
        bail!("Download URL is empty for {}", id.title());
    }
    if let Some(parent) = dest_path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("Cannot create directory {}", parent.display()))?;
    }

    let part_path = PathBuf::from(format!("{}.part", dest_path.display()));
    let _ = fs::remove_file(&part_path);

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
    let mut file = File::create(&part_path)
        .with_context(|| format!("Cannot write {}", part_path.display()))?;

    let mut buf = vec![0u8; 64 * 1024];
    let mut downloaded = 0u64;
    let start_t = Instant::now();
    let mut last_emit = Instant::now() - Duration::from_secs(1);

    loop {
        if cancel_flag.is_some_and(|f| f.load(Ordering::Relaxed)) {
            drop(file);
            let _ = fs::remove_file(&part_path);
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

    file.flush()?;
    drop(file);

    if downloaded < min_valid_bytes {
        let _ = fs::remove_file(&part_path);
        bail!(
            "Downloaded file for {} was unexpectedly small ({} bytes); removed partial file",
            id.title(),
            downloaded
        );
    }

    fs::rename(&part_path, dest_path)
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
    let bin_dir = managed_tools_bin_dir();
    fs::create_dir_all(&bin_dir).with_context(|| format!("Cannot create {}", bin_dir.display()))?;

    #[cfg(target_os = "windows")]
    {
        let archive_path =
            std::env::temp_dir().join(format!("vellum_ffmpeg_suite_{}.zip", std::process::id()));
        let dl = download_http_with_progress(
            DownloadableId::FfmpegSuite,
            DownloadableId::FfmpegSuite.url(),
            &archive_path,
            DownloadableId::FfmpegSuite.min_valid_bytes(),
            cancel_flag,
            |mut p| {
                p.percent = (p.percent * 0.85).clamp(0.01, 0.85);
                on_progress(p);
            },
        );
        if let Err(e) = dl {
            let _ = fs::remove_file(&archive_path);
            return Err(e);
        }

        on_progress(DownloadProgress {
            id: DownloadableId::FfmpegSuite,
            label: DownloadableId::FfmpegSuite.title().to_string(),
            downloaded_bytes: 0,
            total_bytes: 0,
            percent: 0.90,
            speed_mbps: 0.0,
            eta_s: 0.0,
            status_text: "Extracting ffmpeg.exe & ffprobe.exe...".to_string(),
        });

        let unpack_dir =
            std::env::temp_dir().join(format!("vellum_ffmpeg_unpack_{}", std::process::id()));
        let _ = fs::remove_dir_all(&unpack_dir);
        fs::create_dir_all(&unpack_dir)?;

        let ps = format!(
            "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
            archive_path.to_string_lossy().replace('\'', "''"),
            unpack_dir.to_string_lossy().replace('\'', "''"),
        );
        let status = Command::new("powershell")
            .args(["-NoProfile", "-Command", &ps])
            .status()
            .context("Failed to run PowerShell Expand-Archive for portable FFmpeg")?;
        let _ = fs::remove_file(&archive_path);
        if !status.success() {
            let _ = fs::remove_dir_all(&unpack_dir);
            bail!(
                "Failed to extract Windows FFmpeg zip (exit {:?})",
                status.code()
            );
        }

        // Locate extracted */bin/ffmpeg.exe and */bin/ffprobe.exe
        let mut found_ffmpeg = false;
        if let Ok(top) = fs::read_dir(&unpack_dir) {
            for entry in top.flatten() {
                let candidate_bin = entry.path().join("bin");
                let src_ff = candidate_bin.join("ffmpeg.exe");
                let src_fp = candidate_bin.join("ffprobe.exe");
                if src_ff.is_file() {
                    fs::copy(&src_ff, bin_dir.join("ffmpeg.exe"))?;
                    found_ffmpeg = true;
                }
                if src_fp.is_file() {
                    let _ = fs::copy(&src_fp, bin_dir.join("ffprobe.exe"));
                }
            }
        }
        let _ = fs::remove_dir_all(&unpack_dir);
        let ffmpeg_out = bin_dir.join("ffmpeg.exe");
        if !found_ffmpeg || !ffmpeg_out.is_file() {
            bail!(
                "Extracted zip did not contain ffmpeg.exe at {}",
                ffmpeg_out.display()
            );
        }

        on_progress(DownloadProgress {
            id: DownloadableId::FfmpegSuite,
            label: DownloadableId::FfmpegSuite.title().to_string(),
            downloaded_bytes: 0,
            total_bytes: 0,
            percent: 1.0,
            speed_mbps: 0.0,
            eta_s: 0.0,
            status_text: "Installed & Working ✓".to_string(),
        });
        return Ok(ffmpeg_out);
    }

    #[cfg(target_os = "macos")]
    {
        let ff_zip = std::env::temp_dir().join(format!("vellum_ffmpeg_{}.zip", std::process::id()));
        let fp_zip =
            std::env::temp_dir().join(format!("vellum_ffprobe_{}.zip", std::process::id()));
        let dl1 = download_http_with_progress(
            DownloadableId::FfmpegSuite,
            DownloadableId::FfmpegSuite.url(),
            &ff_zip,
            DownloadableId::FfmpegSuite.min_valid_bytes(),
            cancel_flag,
            |mut p| {
                p.percent = (p.percent * 0.55).clamp(0.01, 0.55);
                on_progress(p);
            },
        );
        if let Err(e) = dl1 {
            let _ = fs::remove_file(&ff_zip);
            return Err(e);
        }
        let dl2 = download_http_with_progress(
            DownloadableId::FfmpegSuite,
            "https://ffmpeg.martin-riedl.de/redirect/latest/macos/arm64/snapshot/ffprobe.zip",
            &fp_zip,
            5 * 1024 * 1024,
            cancel_flag,
            |mut p| {
                p.percent = (0.55 + p.percent * 0.35).clamp(0.55, 0.90);
                p.status_text = "Downloading portable ffprobe (macOS arm64)...".to_string();
                on_progress(p);
            },
        );
        if let Err(e) = dl2 {
            let _ = fs::remove_file(&ff_zip);
            let _ = fs::remove_file(&fp_zip);
            return Err(e);
        }

        on_progress(DownloadProgress {
            id: DownloadableId::FfmpegSuite,
            label: DownloadableId::FfmpegSuite.title().to_string(),
            downloaded_bytes: 0,
            total_bytes: 0,
            percent: 0.94,
            speed_mbps: 0.0,
            eta_s: 0.0,
            status_text: "Extracting macOS ffmpeg & ffprobe binaries...".to_string(),
        });
        for z in [&ff_zip, &fp_zip] {
            let st = Command::new("unzip")
                .args(["-o", "-q"])
                .arg(z)
                .arg("-d")
                .arg(&bin_dir)
                .status()
                .context("Failed to run `unzip` for portable macOS FFmpeg")?;
            let _ = fs::remove_file(z);
            if !st.success() {
                bail!(
                    "Failed to unzip macOS FFmpeg archive (exit {:?})",
                    st.code()
                );
            }
        }
        let ffmpeg_out = bin_dir.join("ffmpeg");
        let ffprobe_out = bin_dir.join("ffprobe");
        {
            use std::os::unix::fs::PermissionsExt;
            for p in [&ffmpeg_out, &ffprobe_out] {
                if p.exists() {
                    let _ = fs::set_permissions(p, fs::Permissions::from_mode(0o755));
                    let _ = Command::new("xattr")
                        .args(["-dr", "com.apple.quarantine"])
                        .arg(p)
                        .status();
                }
            }
        }
        if !ffmpeg_out.is_file() {
            bail!(
                "Extracted archive did not contain ffmpeg at {}",
                ffmpeg_out.display()
            );
        }
        on_progress(DownloadProgress {
            id: DownloadableId::FfmpegSuite,
            label: DownloadableId::FfmpegSuite.title().to_string(),
            downloaded_bytes: 0,
            total_bytes: 0,
            percent: 1.0,
            speed_mbps: 0.0,
            eta_s: 0.0,
            status_text: "Installed & Working ✓".to_string(),
        });
        return Ok(ffmpeg_out);
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let archive_path =
            std::env::temp_dir().join(format!("vellum_ffmpeg_suite_{}.tar.xz", std::process::id()));

        let dl = download_http_with_progress(
            DownloadableId::FfmpegSuite,
            DownloadableId::FfmpegSuite.url(),
            &archive_path,
            DownloadableId::FfmpegSuite.min_valid_bytes(),
            cancel_flag,
            |mut p| {
                p.percent = (p.percent * 0.88).clamp(0.01, 0.88);
                on_progress(p);
            },
        );
        if let Err(e) = dl {
            let _ = fs::remove_file(&archive_path);
            return Err(e);
        }

        on_progress(DownloadProgress {
            id: DownloadableId::FfmpegSuite,
            label: DownloadableId::FfmpegSuite.title().to_string(),
            downloaded_bytes: 0,
            total_bytes: 0,
            percent: 0.92,
            speed_mbps: 0.0,
            eta_s: 0.0,
            status_text: "Extracting ffmpeg & ffprobe binaries...".to_string(),
        });

        let status = Command::new("tar")
            .arg("-xJf")
            .arg(&archive_path)
            .arg("-C")
            .arg(&bin_dir)
            .args([
                "--strip-components=2",
                "--wildcards",
                "*/bin/ffmpeg",
                "*/bin/ffprobe",
            ])
            .status()
            .context("Failed to run `tar` to extract portable FFmpeg archive")?;
        let _ = fs::remove_file(&archive_path);

        if !status.success() {
            bail!(
                "Failed to extract ffmpeg/ffprobe from static archive (exit {:?})",
                status.code()
            );
        }

        let ffmpeg_out = bin_dir.join("ffmpeg");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let ffprobe_out = bin_dir.join("ffprobe");
            for p in [&ffmpeg_out, &ffprobe_out] {
                if p.exists() {
                    let _ = fs::set_permissions(p, fs::Permissions::from_mode(0o755));
                }
            }
        }

        if !ffmpeg_out.is_file() {
            bail!(
                "Extracted archive did not contain ffmpeg binary at {}",
                ffmpeg_out.display()
            );
        }

        on_progress(DownloadProgress {
            id: DownloadableId::FfmpegSuite,
            label: DownloadableId::FfmpegSuite.title().to_string(),
            downloaded_bytes: 0,
            total_bytes: 0,
            percent: 1.0,
            speed_mbps: 0.0,
            eta_s: 0.0,
            status_text: "Installed & Working ✓".to_string(),
        });

        Ok(ffmpeg_out)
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
    use std::net::TcpListener;

    #[test]
    fn test_http_streaming_download_progress_and_atomic_rename() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let payload = vec![0xABu8; 256 * 1024]; // 256 KB
        let payload_len = payload.len();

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

        let dest = std::env::temp_dir().join("vellum_dl_test_model.bin");
        let _ = fs::remove_file(&dest);
        let url = format!("http://{addr}/test.bin");
        let mut updates = Vec::new();
        let out = download_http_with_progress(
            DownloadableId::SileroVad,
            &url,
            &dest,
            100 * 1024,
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
