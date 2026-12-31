use std::path::{Path, PathBuf};

const SUBTITLE_EXTENSIONS: &[&str] = &["srt", "ass", "ssa", "vtt", "sub", "smi", "sbv", "ttml"];

/// Subtitle files next to `video` that players such as VLC and mpv load automatically.
///
/// Players match a subtitle when its file name starts with the video's name, so an export called
/// `Show 98..mp4` picks up `Show 98. Trailer.srt`. Those files draw on top of already burned
/// subtitles, which looks like a second subtitle track.
pub fn player_autoload_subtitles(video: &Path) -> Vec<PathBuf> {
    let (Some(dir), Some(stem)) = (video.parent(), video.file_stem().and_then(|s| s.to_str()))
    else {
        return Vec::new();
    };
    let dir = if dir.as_os_str().is_empty() {
        Path::new(".")
    } else {
        dir
    };
    let stem = stem.to_lowercase();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            let is_subtitle = path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| SUBTITLE_EXTENSIONS.contains(&e.to_lowercase().as_str()));
            is_subtitle
                && path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .is_some_and(|name| name.to_lowercase().starts_with(&stem))
        })
        .collect();
    found.sort();
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_sidecars_that_share_the_video_name_prefix() {
        let dir = tempfile::tempdir().unwrap();
        let video = dir.path().join("Show 98..mp4");
        for name in [
            "Show 98. Trailer.srt",
            "Show 98. Trailer.ur.SRT",
            "Show 98. Trailer.json",
            "Other.srt",
        ] {
            std::fs::write(dir.path().join(name), "").unwrap();
        }
        let names: Vec<_> = player_autoload_subtitles(&video)
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["Show 98. Trailer.srt", "Show 98. Trailer.ur.SRT"]);
    }

    #[test]
    fn distinct_export_names_have_no_sidecars() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Show 98. Trailer.srt"), "").unwrap();
        let video = dir.path().join("Show 98. Trailer_translated.mp4");
        assert!(player_autoload_subtitles(&video).is_empty());
    }
}
