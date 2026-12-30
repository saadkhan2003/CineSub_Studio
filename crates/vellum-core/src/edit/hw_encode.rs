//! Cross-platform Hardware GPU Video Encoder detection & FFmpeg argument builder
//! supporting NVIDIA NVENC, AMD AMF, Linux VAAPI, Intel QuickSync (QSV), and Apple VideoToolbox,
//! with automatic safe fallback to universal software `libx264`.

use super::ffmpeg_burn::{ExportPlatformPreset, RenderQualityPreset, VideoEncoderMode};
use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;

/// Probes FFmpeg once per process for available hardware H.264/HEVC encoders on this OS/machine.
pub fn detect_available_hw_encoders() -> &'static [VideoEncoderMode] {
    static DETECTED: OnceLock<Vec<VideoEncoderMode>> = OnceLock::new();
    DETECTED.get_or_init(|| {
        let mut list = Vec::new();
        let ffmpeg = crate::downloads::resolve_ffmpeg_bin();
        let raw = Command::new(ffmpeg)
            .args(["-hide_banner", "-encoders"])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default();

        #[cfg(target_os = "macos")]
        {
            if raw.contains("h264_videotoolbox") {
                list.push(VideoEncoderMode::GpuVideoToolboxH264);
            }
        }

        #[cfg(target_os = "windows")]
        {
            if raw.contains("h264_nvenc") {
                list.push(VideoEncoderMode::GpuNvencH264);
            }
            if raw.contains("h264_amf") {
                list.push(VideoEncoderMode::GpuAmfH264);
            }
            if raw.contains("h264_qsv") {
                list.push(VideoEncoderMode::GpuQsvH264);
            }
        }

        #[cfg(target_os = "linux")]
        {
            if raw.contains("h264_nvenc") && Path::new("/dev/nvidia0").exists() {
                list.push(VideoEncoderMode::GpuNvencH264);
            }
            if Path::new("/dev/dri/renderD128").exists() {
                if raw.contains("h264_vaapi") {
                    list.push(VideoEncoderMode::GpuVaapiH264);
                }
                if raw.contains("hevc_vaapi") {
                    list.push(VideoEncoderMode::GpuVaapiHevc);
                }
            }
            if raw.contains("h264_qsv") && Path::new("/dev/dri/renderD128").exists() {
                list.push(VideoEncoderMode::GpuQsvH264);
            }
        }

        list
    })
}

/// Resolves `VideoEncoderMode::AutoGpu` to the fastest detected hardware encoder on this host,
/// or safely falls back to `CpuX264` if no compatible hardware encoder is present.
pub fn resolve_effective_encoder(requested: VideoEncoderMode) -> VideoEncoderMode {
    match requested {
        VideoEncoderMode::AutoGpu => detect_available_hw_encoders()
            .first()
            .copied()
            .unwrap_or(VideoEncoderMode::CpuX264),
        VideoEncoderMode::GpuVaapiH264 | VideoEncoderMode::GpuVaapiHevc => {
            if Path::new("/dev/dri/renderD128").exists() {
                requested
            } else {
                VideoEncoderMode::CpuX264
            }
        }
        other => other,
    }
}

/// Builds the FFmpeg `-c:v ...` video encoder arguments for any hardware/software backend.
pub fn build_video_encoder_args(
    effective: VideoEncoderMode,
    quality: RenderQualityPreset,
    platform: ExportPlatformPreset,
) -> Vec<String> {
    let crf = if platform == ExportPlatformPreset::TelegramCompact {
        "24"
    } else {
        quality.crf()
    };
    let qp = quality.vaapi_qp();

    match effective {
        VideoEncoderMode::GpuVaapiH264 => vec![
            "-c:v".into(),
            "h264_vaapi".into(),
            "-qp".into(),
            qp.into(),
        ],
        VideoEncoderMode::GpuVaapiHevc => vec![
            "-c:v".into(),
            "hevc_vaapi".into(),
            "-qp".into(),
            qp.into(),
        ],
        VideoEncoderMode::GpuNvencH264 => vec![
            "-c:v".into(),
            "h264_nvenc".into(),
            "-preset".into(),
            "p4".into(),
            "-rc".into(),
            "vbr".into(),
            "-cq".into(),
            crf.into(),
            "-pix_fmt".into(),
            "yuv420p".into(),
        ],
        VideoEncoderMode::GpuAmfH264 => vec![
            "-c:v".into(),
            "h264_amf".into(),
            "-quality".into(),
            "balanced".into(),
            "-rc".into(),
            "cqp".into(),
            "-qp_i".into(),
            qp.into(),
            "-qp_p".into(),
            qp.into(),
            "-pix_fmt".into(),
            "yuv420p".into(),
        ],
        VideoEncoderMode::GpuQsvH264 => vec![
            "-c:v".into(),
            "h264_qsv".into(),
            "-global_quality".into(),
            qp.into(),
            "-pix_fmt".into(),
            "nv12".into(),
        ],
        VideoEncoderMode::GpuVideoToolboxH264 => vec![
            "-c:v".into(),
            "h264_videotoolbox".into(),
            "-q:v".into(),
            match quality {
                RenderQualityPreset::FastDraft => "55",
                RenderQualityPreset::Balanced => "68",
                RenderQualityPreset::BroadcastHigh => "78",
                RenderQualityPreset::ArchiveMaster => "88",
            }
            .into(),
            "-pix_fmt".into(),
            "yuv420p".into(),
        ],
        VideoEncoderMode::CpuX264 | VideoEncoderMode::AutoGpu => vec![
            "-c:v".into(),
            "libx264".into(),
            "-preset".into(),
            quality.x264_preset().into(),
            "-crf".into(),
            crf.into(),
            "-pix_fmt".into(),
            "yuv420p".into(),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hw_encoder_args_for_all_backends() {
        let nv = build_video_encoder_args(
            VideoEncoderMode::GpuNvencH264,
            RenderQualityPreset::Balanced,
            ExportPlatformPreset::Standard16x9,
        );
        assert!(nv.contains(&"h264_nvenc".to_string()));

        let vt = build_video_encoder_args(
            VideoEncoderMode::GpuVideoToolboxH264,
            RenderQualityPreset::BroadcastHigh,
            ExportPlatformPreset::YouTube1080p,
        );
        assert!(vt.contains(&"h264_videotoolbox".to_string()));

        let amf = build_video_encoder_args(
            VideoEncoderMode::GpuAmfH264,
            RenderQualityPreset::Balanced,
            ExportPlatformPreset::Standard16x9,
        );
        assert!(amf.contains(&"h264_amf".to_string()));

        let cpu = build_video_encoder_args(
            VideoEncoderMode::CpuX264,
            RenderQualityPreset::Balanced,
            ExportPlatformPreset::TelegramCompact,
        );
        assert!(cpu.contains(&"libx264".to_string()) && cpu.contains(&"24".to_string()));
    }
}
