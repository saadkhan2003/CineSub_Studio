use super::types::{is_project_source, is_subtitle_file};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

const MAX_DIR_DEPTH: usize = 8;
const OUTPUT_FOLDER_LABELS: &[&str] = &[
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

fn is_generated_output_dir(name: &str) -> bool {
    name.eq_ignore_ascii_case("processed")
        || OUTPUT_FOLDER_LABELS
            .iter()
            .any(|label| name.contains(label))
}

fn push_unique(path: &Path, seen: &mut HashSet<PathBuf>, out: &mut Vec<PathBuf>) {
    let key = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if seen.insert(key) {
        out.push(path.to_path_buf());
    }
}

fn collect_dir(
    dir: &Path,
    depth: usize,
    visited_dirs: &mut HashSet<PathBuf>,
    seen: &mut HashSet<PathBuf>,
    out: &mut Vec<PathBuf>,
) {
    if depth > MAX_DIR_DEPTH {
        return;
    }
    let canonical = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    if !visited_dirs.insert(canonical) {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            if !is_generated_output_dir(&name) {
                collect_dir(&path, depth + 1, visited_dirs, seen, out);
            }
        } else if path.is_file() && is_project_source(&path) {
            push_unique(&path, seen, out);
        }
    }
}

/// Expands files and directories into a sorted, deduplicated list of supported media/subtitle
/// files. Hidden entries and Vellum output folders are skipped.
pub(super) fn expand_source_paths(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut visited_dirs = HashSet::new();
    for path in paths {
        if path.is_dir() {
            collect_dir(path, 0, &mut visited_dirs, &mut seen, &mut out);
        } else if path.is_file() && is_project_source(path) {
            push_unique(path, &mut seen, &mut out);
        }
    }
    out.sort();
    out
}

/// Expands paths and returns only media files (audio/video), excluding subtitle sidecars.
pub(super) fn expand_media_paths(paths: &[PathBuf]) -> Vec<PathBuf> {
    expand_source_paths(paths)
        .into_iter()
        .filter(|path| !is_subtitle_file(path))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_nested_directories_and_skips_sidecars_and_outputs() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        let season = root.join("Season 1");
        let output = root.join("Episode-batch-AbCdEf");
        std::fs::create_dir_all(&season).unwrap();
        std::fs::create_dir_all(&output).unwrap();
        let media = season.join("Episode 01.mp4");
        let subtitle = season.join("Episode 01.srt");
        let ignored_output = output.join("rendered.mp4");
        let hidden = root.join(".hidden.mp4");
        for path in [&media, &subtitle, &ignored_output, &hidden] {
            std::fs::write(path, []).unwrap();
        }

        let found = expand_source_paths(&[root.to_path_buf()]);
        assert_eq!(found, vec![media.clone(), subtitle.clone()]);
        let media_only = expand_media_paths(&[root.to_path_buf()]);
        assert_eq!(media_only, vec![media]);
    }

    #[test]
    fn skips_processed_and_hidden_folders_and_deduplicates_inputs() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        let processed = root.join("Processed");
        let hidden = root.join(".cache");
        std::fs::create_dir_all(&processed).unwrap();
        std::fs::create_dir_all(&hidden).unwrap();
        let episode = root.join("Episode.mp4");
        let processed_episode = processed.join("Old.mp4");
        let hidden_episode = hidden.join("Secret.mp4");
        for path in [&episode, &processed_episode, &hidden_episode] {
            std::fs::write(path, []).unwrap();
        }
        let direct = vec![episode.clone(), episode.clone(), root.to_path_buf()];
        assert_eq!(expand_media_paths(&direct), vec![episode]);
    }
}
