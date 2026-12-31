use super::State;
use rune::{TextEdit, Tx};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, Receiver};

const SCRIPT_KEYWORDS: &[&str] = &[
    "nastaliq",
    "nastaleeq",
    "naskh",
    "arab",
    "kufi",
    "urdu",
    "amiri",
    "scheherazade",
    "lateef",
    "jameel",
    "noori",
    "cairo",
    "tajawal",
    "almarai",
    "harmattan",
    "markazi",
    "mirza",
    "reem",
    "aref",
    "katibeh",
    "vazir",
    "lalezar",
    "changa",
    "el messiri",
    "mada",
    "lemonada",
    "readex",
    "sakkal",
    "traditional arabic",
    "simplified arabic",
    "kacst",
    "farsi",
    "persian",
    "sindhi",
    "gulzar",
    "noto sans arabic",
];

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum FontFilter {
    #[default]
    All,
    UrduArabic,
    Latin,
}

impl FontFilter {
    pub const ALL: [Self; 3] = [Self::All, Self::UrduArabic, Self::Latin];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::UrduArabic => "Urdu & Arabic",
            Self::Latin => "Latin",
        }
    }

    fn accepts(self, family: &str) -> bool {
        let lower = family.to_ascii_lowercase();
        let rtl = SCRIPT_KEYWORDS.iter().any(|k| lower.contains(k));
        match self {
            Self::All => true,
            Self::UrduArabic => rtl,
            Self::Latin => !rtl,
        }
    }
}

pub struct AddedFont {
    pub family: String,
    pub bytes: Vec<u8>,
}

#[derive(Default)]
pub struct FontPicker {
    pub open: bool,
    pub search: TextEdit,
    pub filter: FontFilter,
    pub add_rx: Option<Receiver<Result<Vec<AddedFont>, String>>>,
}

impl State {
    /// Installed families matching the picker's search text and script filter.
    pub fn picker_fonts(&self) -> Vec<&String> {
        let query = self.font_picker.search.text.trim().to_ascii_lowercase();
        self.system_fonts
            .iter()
            .filter(|name| self.font_picker.filter.accepts(name))
            .filter(|name| query.is_empty() || name.to_ascii_lowercase().contains(&query))
            .collect()
    }

    pub fn add_font_files(&mut self) {
        if self.font_picker.add_rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.font_picker.add_rx = Some(rx);
        let waker = std::sync::Arc::clone(&self.waker);
        std::thread::spawn(move || {
            let picked = super::types::pick_dialog(
                "Add Font Files",
                true,
                &["*.ttf *.otf *.ttc *.TTF *.OTF *.TTC"],
            );
            let _ = tx.send(install_fonts(&picked));
            if let Ok(waker) = waker.lock()
                && let Some(wake) = waker.as_ref()
            {
                wake();
            }
        });
    }

    pub(super) fn poll_font_additions(&mut self, tx: &mut Tx) -> bool {
        let Some(rx) = &self.font_picker.add_rx else {
            return false;
        };
        let Ok(result) = rx.try_recv() else {
            return false;
        };
        self.font_picker.add_rx = None;
        match result {
            Ok(fonts) if fonts.is_empty() => {}
            Ok(fonts) => {
                let mut last = None;
                for font in fonts {
                    tx.add_font(font.bytes);
                    if !self.system_fonts.iter().any(|f| f == &font.family) {
                        self.system_fonts.insert(0, font.family.clone());
                    }
                    last = Some(font.family);
                }
                if let Some(family) = last {
                    self.set_ass_font(&family);
                    self.toast = Some(format!("Added font {family} and applied it to the style."));
                }
            }
            Err(error) => self.toast = Some(error),
        }
        true
    }
}

fn install_fonts(paths: &[PathBuf]) -> Result<Vec<AddedFont>, String> {
    let dir = vellum_core::downloads::user_fonts_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("Cannot create {}: {e}", dir.display()))?;
    let mut added = Vec::new();
    for path in paths {
        let is_font = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "ttf" | "otf" | "ttc"));
        if !is_font {
            return Err(format!("{} is not a TTF, OTF or TTC font.", path.display()));
        }
        let name = path.file_name().ok_or("Invalid font path")?;
        let dest = dir.join(name);
        if dest != *path {
            std::fs::copy(path, &dest)
                .map_err(|e| format!("Could not copy {}: {e}", path.display()))?;
        }
        let bytes = std::fs::read(&dest).map_err(|e| format!("Could not read font: {e}"))?;
        added.push(AddedFont {
            family: font_family(&dest),
            bytes,
        });
    }
    #[cfg(target_os = "linux")]
    let _ = Command::new("fc-cache").arg("-f").arg(&dir).status();
    Ok(added)
}

/// The family name libass and fontconfig will match, falling back to the file name.
fn font_family(path: &Path) -> String {
    if let Ok(out) = Command::new("fc-scan")
        .args(["--format", "%{family[0]}", "--"])
        .arg(path)
        .output()
        && out.status.success()
    {
        let family = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !family.is_empty() {
            return family;
        }
    }
    path.file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Custom Font")
        .replace(['-', '_'], " ")
}
