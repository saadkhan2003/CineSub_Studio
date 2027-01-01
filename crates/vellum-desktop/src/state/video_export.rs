use super::State;
use std::fs;
use std::path::{Path, PathBuf};
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
use std::process::{Command, Output};
use std::sync::{Arc, mpsc};
use vellum_core::edit::default_soft_sub_mkv_path;
use vellum_core::subtitle::BurnTrackMode;

#[derive(Clone, Copy)]
pub(super) enum VideoExportKind {
    Mp4,
    SoftMp4,
    Mkv,
}

impl VideoExportKind {
    fn extension(self) -> &'static str {
        match self {
            Self::Mp4 | Self::SoftMp4 => "mp4",
            Self::Mkv => "mkv",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Mp4 => "Save Burn-In MP4",
            Self::SoftMp4 => "Save Soft-Sub MP4",
            Self::Mkv => "Save Soft-Sub MKV",
        }
    }
}

pub(super) struct VideoExportPicker {
    kind: VideoExportKind,
    media: PathBuf,
    track: BurnTrackMode,
    rx: mpsc::Receiver<Result<Option<VideoExportDestination>, String>>,
}

pub(super) struct VideoExportDestination {
    pub(super) path: PathBuf,
    replace: bool,
}

impl VideoExportDestination {
    pub(super) fn write(
        self,
        render: impl FnOnce(&Path) -> Result<(), String>,
    ) -> Result<PathBuf, String> {
        let dir = self
            .path
            .parent()
            .expect("save dialog returns an absolute file path");
        let extension = self
            .path
            .extension()
            .expect("save dialog adds the video extension");
        let mut suffix = std::ffi::OsString::from(".");
        suffix.push(extension);
        // Keep the work file on the destination filesystem so publishing needs no full video copy.
        let work = tempfile::Builder::new()
            .prefix(".vellum-render-")
            .suffix(&suffix)
            .tempfile_in(dir)
            .map_err(|err| format!("Cannot write in {}: {err}", dir.display()))?
            .into_temp_path();
        render(&work)?;
        let result = if self.replace {
            work.persist(&self.path)
        } else {
            work.persist_noclobber(&self.path)
        };
        result.map_err(|err| format!("Could not save {}: {}", self.path.display(), err.error))?;
        Ok(self.path)
    }
}

impl State {
    pub(super) fn choose_video_export_destination(&mut self, kind: VideoExportKind) {
        if self.is_running() || self.rx.is_some() {
            return;
        }
        let Some((media, track)) = self.video_export_input() else {
            return;
        };
        let suggestion = match kind {
            VideoExportKind::Mp4 => self.suggested_platform_burn_path(&media, track),
            VideoExportKind::Mkv => default_soft_sub_mkv_path(&media, track),
            VideoExportKind::SoftMp4 => {
                default_soft_sub_mkv_path(&media, track).with_extension("mp4")
            }
        };
        let (tx, rx) = mpsc::channel();
        let input = media.clone();
        let waker = Arc::clone(&self.waker);
        self.video_export_picker = Some(VideoExportPicker {
            kind,
            media,
            track,
            rx,
        });
        std::thread::spawn(move || {
            let _ = tx.send(pick_video_export(kind, &input, suggestion));
            if let Ok(waker) = waker.lock() {
                if let Some(wake) = waker.as_ref() {
                    wake();
                }
            }
        });
    }

    pub(super) fn poll_video_export_picker(&mut self) -> bool {
        let Some(picker) = &self.video_export_picker else {
            return false;
        };
        let result = match picker.rx.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(mpsc::TryRecvError::Disconnected) => {
                Err("The Save As dialog closed unexpectedly.".into())
            }
        };
        let VideoExportPicker {
            kind, media, track, ..
        } = self.video_export_picker.take().unwrap();
        match result {
            Ok(Some(destination)) => {
                if Path::new(self.input_path.text.trim()) != media
                    || self.settings.burn_track_mode != track
                {
                    self.toast = Some(
                        "The media or subtitle track changed. Start the video export again.".into(),
                    );
                } else if self.is_running() || self.rx.is_some() {
                    self.toast =
                        Some("Finish the current job, then start the video export again.".into());
                } else if self.video_export_input().is_some() {
                    match kind {
                        VideoExportKind::Mp4 => self.render_burn_mp4(destination),
                        VideoExportKind::Mkv => self.render_remux_mkv(destination),
                        VideoExportKind::SoftMp4 => self.render_remux_mp4(destination),
                    }
                }
            }
            Ok(None) => self.toast = Some("Video export cancelled.".into()),
            Err(error) => self.toast = Some(error),
        }
        true
    }

    fn video_export_input(&mut self) -> Option<(PathBuf, BurnTrackMode)> {
        let media = PathBuf::from(self.input_path.text.trim());
        let track = self.settings.burn_track_mode;
        let error = if !media.is_file() {
            "Load a valid video or audio file first."
        } else if track == BurnTrackMode::ExternalFile {
            if Path::new(self.settings.burn_external_sub_path.trim()).is_file() {
                return Some((media, track));
            }
            "Choose an external subtitle file before exporting."
        } else if track == BurnTrackMode::TranslatedOnly && !self.has_translations() {
            "The selected track has no translated subtitles."
        } else if !self.segments.iter().any(|cue| !cue.text.trim().is_empty())
            && (track == BurnTrackMode::OriginalOnly || !self.has_translations())
        {
            "The selected track has no subtitle text."
        } else {
            return Some((media, track));
        };
        self.toast = Some(error.into());
        None
    }
}

fn pick_video_export(
    kind: VideoExportKind,
    media: &Path,
    suggestion: PathBuf,
) -> Result<Option<VideoExportDestination>, String> {
    let input =
        fs::canonicalize(media).map_err(|err| format!("Cannot open {}: {err}", media.display()))?;
    let mut suggestion = std::path::absolute(suggestion).map_err(|err| err.to_string())?;
    loop {
        let Some(mut path) = native_save_dialog(kind, &suggestion)? else {
            return Ok(None);
        };
        let extension_added = !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case(kind.extension()));
        if extension_added {
            path.as_mut_os_string()
                .push(format!(".{}", kind.extension()));
        }
        let replace = match fs::symlink_metadata(&path) {
            Ok(meta) if meta.is_file() => true,
            Ok(_) => {
                return Err(format!(
                    "Choose a regular file for the export: {}",
                    path.display()
                ));
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => false,
            Err(err) => return Err(format!("Cannot access {}: {err}", path.display())),
        };
        if replace && fs::canonicalize(&path).ok().as_ref() == Some(&input) {
            return Err(
                "Choose a different filename. The export cannot replace its source media.".into(),
            );
        }
        // An overwrite prompt for the name as typed does not cover a name with a suffix added.
        if extension_added && replace {
            suggestion = path;
            continue;
        }
        return Ok(Some(VideoExportDestination { path, replace }));
    }
}

fn native_save_dialog(kind: VideoExportKind, suggestion: &Path) -> Result<Option<PathBuf>, String> {
    let ext = kind.extension();
    let filter = format!("{} video | *.{ext}", ext.to_ascii_uppercase());
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    {
        let name = suggestion
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("output.mp4");
        return Ok(vellum_core::platform::save_file(
            kind.title(),
            name,
            &[&filter],
        ));
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let kde_filter = format!("{} video (*.{ext})", ext.to_ascii_uppercase());
        let mut kde = Command::new("kdialog");
        kde.args(["--title", kind.title(), "--getsavefilename"])
            .arg(suggestion)
            .arg(kde_filter);
        let mut filename = std::ffi::OsString::from("--filename=");
        filename.push(suggestion);
        let mut gtk = Command::new("zenity");
        gtk.args([
            "--file-selection",
            "--save",
            "--confirm-overwrite",
            "--title",
            kind.title(),
        ])
        .arg(filename)
        .args(["--file-filter", &filter]);

        let kde_desktop = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|desktop| {
            desktop
                .split(':')
                .any(|name| name.eq_ignore_ascii_case("KDE"))
        });
        let (first, fallback) = if kde_desktop { (kde, gtk) } else { (gtk, kde) };
        run_save_dialog(first)
            .or_else(|_| run_save_dialog(fallback))
            .map_err(|err| {
                format!("Could not open Save As. Check that KDialog or Zenity is available. {err}")
            })
    }
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn run_save_dialog(mut dialog: Command) -> Result<Option<PathBuf>, String> {
    let Output {
        status,
        stdout,
        stderr,
    } = dialog.output().map_err(|err| err.to_string())?;
    if status.code() == Some(1) {
        return Ok(None);
    }
    if !status.success() {
        return Err(String::from_utf8_lossy(&stderr).trim().into());
    }
    let path = String::from_utf8(stdout)
        .map_err(|err| format!("Could not read the selected filename: {err}"))?;
    let path = path.trim_end_matches(['\r', '\n']);
    if path.is_empty() {
        return Ok(None);
    }
    std::path::absolute(path)
        .map(Some)
        .map_err(|err| err.to_string())
}
