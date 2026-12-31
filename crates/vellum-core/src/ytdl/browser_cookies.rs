use std::ffi::OsString;
#[cfg(target_os = "windows")]
use std::path::Path;
use std::path::PathBuf;

/// Browsers accepted by yt-dlp's `--cookies-from-browser` option.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CookieBrowser {
    Firefox,
    Chrome,
    Chromium,
    Brave,
    Edge,
    Vivaldi,
    Opera,
    Safari,
    Whale,
}

impl CookieBrowser {
    const ALL: [Self; 9] = [
        Self::Firefox,
        Self::Chrome,
        Self::Chromium,
        Self::Brave,
        Self::Edge,
        Self::Vivaldi,
        Self::Opera,
        Self::Safari,
        Self::Whale,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Firefox => "firefox",
            Self::Chrome => "chrome",
            Self::Chromium => "chromium",
            Self::Brave => "brave",
            Self::Edge => "edge",
            Self::Vivaldi => "vivaldi",
            Self::Opera => "opera",
            Self::Safari => "safari",
            Self::Whale => "whale",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Firefox => "Firefox",
            Self::Chrome => "Google Chrome",
            Self::Chromium => "Chromium",
            Self::Brave => "Brave",
            Self::Edge => "Microsoft Edge",
            Self::Vivaldi => "Vivaldi",
            Self::Opera => "Opera",
            Self::Safari => "Safari",
            Self::Whale => "Naver Whale",
        }
    }

    pub(super) fn ytdlp_argument(self) -> OsString {
        #[cfg(target_os = "linux")]
        if let Some(root) = linux::BrowserPaths::current().packaged_profile(self) {
            let mut arg = OsString::from(self.id());
            arg.push(":");
            arg.push(root.as_os_str());
            return arg;
        }
        OsString::from(self.id())
    }
}

/// Detects installations without opening any cookie files or launching browsers.
pub fn installed_cookie_browsers() -> Vec<CookieBrowser> {
    let home = crate::platform::home_dir();

    #[cfg(target_os = "linux")]
    let installed = {
        let paths = linux::BrowserPaths::new(home);
        move |browser| paths.installed(browser)
    };

    #[cfg(target_os = "macos")]
    let installed = {
        let roots = [
            PathBuf::from("/Applications"),
            PathBuf::from("/System/Applications"),
            home.join("Applications"),
        ];
        move |browser: CookieBrowser| {
            let bundles: &[&str] = match browser {
                CookieBrowser::Firefox => &["Firefox.app"],
                CookieBrowser::Chrome => &["Google Chrome.app"],
                CookieBrowser::Chromium => &["Chromium.app"],
                CookieBrowser::Brave => &["Brave Browser.app"],
                CookieBrowser::Edge => &["Microsoft Edge.app"],
                CookieBrowser::Vivaldi => &["Vivaldi.app"],
                CookieBrowser::Opera => &["Opera.app"],
                CookieBrowser::Safari => &["Safari.app"],
                CookieBrowser::Whale => &["Whale.app", "Naver Whale.app"],
            };
            roots
                .iter()
                .any(|root| bundles.iter().any(|name| root.join(name).is_dir()))
        }
    };

    #[cfg(target_os = "windows")]
    let installed = {
        let roots = ["LOCALAPPDATA", "ProgramFiles", "ProgramFiles(x86)"]
            .into_iter()
            .filter_map(std::env::var_os)
            .map(PathBuf::from)
            .chain([home.join("AppData/Local")])
            .collect::<Vec<_>>();
        move |browser: CookieBrowser| {
            let paths: &[&str] = match browser {
                CookieBrowser::Firefox => &[
                    "Mozilla Firefox/firefox.exe",
                    "Mozilla Firefox ESR/firefox.exe",
                    "Packages/Mozilla.Firefox_n80bbvh6b1yt2/LocalCache/Roaming/Mozilla/Firefox/profiles.ini",
                ],
                CookieBrowser::Chrome => &["Google/Chrome/Application/chrome.exe"],
                CookieBrowser::Chromium => &["Chromium/Application/chrome.exe"],
                CookieBrowser::Brave => &["BraveSoftware/Brave-Browser/Application/brave.exe"],
                CookieBrowser::Edge => &["Microsoft/Edge/Application/msedge.exe"],
                CookieBrowser::Vivaldi => &["Vivaldi/Application/vivaldi.exe"],
                CookieBrowser::Opera => &["Opera/launcher.exe", "Programs/Opera/launcher.exe"],
                CookieBrowser::Whale => &["Naver/Naver Whale/Application/whale.exe"],
                CookieBrowser::Safari => &[],
            };
            roots.iter().any(|root| contains_file(root, paths))
        }
    };

    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    let installed = |_| false;

    CookieBrowser::ALL
        .into_iter()
        .filter(|&browser| installed(browser))
        .collect()
}

#[cfg(target_os = "windows")]
fn contains_file(root: &Path, names: &[&str]) -> bool {
    names.iter().any(|name| root.join(name).is_file())
}

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    struct BrowserLocations {
        executables: &'static [&'static str],
        flatpak_id: &'static str,
        config_dir: &'static str,
    }

    impl CookieBrowser {
        fn linux_locations(self) -> Option<BrowserLocations> {
            let (executables, flatpak_id, config_dir): (&[_], _, _) = match self {
                Self::Firefox => (
                    &["firefox", "firefox-esr"],
                    "org.mozilla.firefox",
                    "mozilla/firefox",
                ),
                Self::Chrome => (
                    &["google-chrome", "google-chrome-stable"],
                    "com.google.Chrome",
                    "google-chrome",
                ),
                Self::Chromium => (
                    &["chromium", "chromium-browser"],
                    "org.chromium.Chromium",
                    "chromium",
                ),
                Self::Brave => (
                    &["brave", "brave-browser", "brave-browser-stable"],
                    "com.brave.Browser",
                    "BraveSoftware/Brave-Browser",
                ),
                Self::Edge => (
                    &["microsoft-edge", "microsoft-edge-stable"],
                    "com.microsoft.Edge",
                    "microsoft-edge",
                ),
                Self::Vivaldi => (
                    &["vivaldi", "vivaldi-stable"],
                    "com.vivaldi.Vivaldi",
                    "vivaldi",
                ),
                Self::Opera => (&["opera"], "com.opera.Opera", "opera"),
                Self::Whale => (&["naver-whale"], "com.naver.Whale", "naver-whale"),
                Self::Safari => return None,
            };
            Some(BrowserLocations {
                executables,
                flatpak_id,
                config_dir,
            })
        }
    }

    pub(super) struct BrowserPaths {
        home: PathBuf,
        config: PathBuf,
        bin_dirs: Vec<PathBuf>,
        flatpak_exports: Vec<PathBuf>,
        snap_desktops: PathBuf,
    }

    impl BrowserPaths {
        pub(super) fn current() -> Self {
            Self::new(crate::platform::home_dir())
        }

        pub(super) fn new(home: PathBuf) -> Self {
            let data = std::env::var_os("XDG_DATA_HOME")
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(".local/share"));
            let config = std::env::var_os("XDG_CONFIG_HOME")
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(".config"));
            let path = std::env::var_os("PATH").unwrap_or_default();
            Self {
                bin_dirs: std::env::split_paths(&path)
                    .filter(|p| !p.as_os_str().is_empty())
                    .chain([
                        home.join(".local/bin"),
                        PathBuf::from("/usr/local/bin"),
                        PathBuf::from("/usr/bin"),
                        PathBuf::from("/snap/bin"),
                    ])
                    .collect(),
                flatpak_exports: vec![
                    data.join("flatpak/exports/share/applications"),
                    PathBuf::from("/var/lib/flatpak/exports/share/applications"),
                ],
                snap_desktops: PathBuf::from("/var/lib/snapd/desktop/applications"),
                home,
                config,
            }
        }

        pub(super) fn installed(&self, browser: CookieBrowser) -> bool {
            browser.linux_locations().is_some_and(|loc| {
                self.bin_dirs.iter().any(|dir| {
                    loc.executables.iter().any(|name| {
                        dir.join(name)
                            .metadata()
                            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
                    })
                }) || self.flatpak_installed(loc.flatpak_id)
                    || self.snap_installed(browser)
            })
        }

        fn flatpak_installed(&self, app_id: &str) -> bool {
            let desktop = format!("{app_id}.desktop");
            self.flatpak_exports
                .iter()
                .any(|dir| dir.join(&desktop).is_file())
        }

        fn snap_installed(&self, browser: CookieBrowser) -> bool {
            let id = browser.id();
            self.snap_desktops
                .join(format!("{id}_{id}.desktop"))
                .is_file()
        }

        pub(super) fn packaged_profile(&self, browser: CookieBrowser) -> Option<PathBuf> {
            // The managed yt-dlp build searches Firefox's native, Flatpak and Snap profiles itself.
            if browser == CookieBrowser::Firefox {
                return None;
            }
            let loc = browser.linux_locations()?;
            if self.config.join(loc.config_dir).is_dir() {
                return None;
            }
            let flatpak = self
                .home
                .join(".var/app")
                .join(loc.flatpak_id)
                .join("config")
                .join(loc.config_dir);
            if flatpak.is_dir() && self.flatpak_installed(loc.flatpak_id) {
                return Some(flatpak);
            }
            let snap = self
                .home
                .join("snap")
                .join(browser.id())
                .join("common")
                .join(loc.config_dir);
            (snap.is_dir() && self.snap_installed(browser)).then_some(snap)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn finds_installs_without_treating_leftover_profiles_as_browsers() {
            let dir = tempfile::tempdir().unwrap();
            let home = dir.path().to_path_buf();
            let paths = BrowserPaths {
                config: home.join(".config"),
                bin_dirs: vec![home.join("bin")],
                flatpak_exports: vec![home.join("flatpak")],
                snap_desktops: home.join("snap-apps"),
                home: home.clone(),
            };
            for dir in [
                &paths.bin_dirs[0],
                &paths.flatpak_exports[0],
                &paths.snap_desktops,
            ] {
                std::fs::create_dir_all(dir).unwrap();
            }
            let firefox = home.join("bin/firefox");
            std::fs::write(&firefox, "").unwrap();
            std::fs::set_permissions(&firefox, std::fs::Permissions::from_mode(0o755)).unwrap();
            std::fs::write(home.join("bin/vivaldi"), "").unwrap();
            std::fs::write(home.join("flatpak/com.brave.Browser.desktop"), "").unwrap();
            std::fs::write(home.join("snap-apps/chromium_chromium.desktop"), "").unwrap();
            std::fs::create_dir_all(paths.config.join("google-chrome")).unwrap();
            let brave_profile =
                home.join(".var/app/com.brave.Browser/config/BraveSoftware/Brave-Browser");
            std::fs::create_dir_all(&brave_profile).unwrap();
            let chromium_profile = home.join("snap/chromium/common/chromium");
            std::fs::create_dir_all(&chromium_profile).unwrap();

            let detected: Vec<_> = CookieBrowser::ALL
                .into_iter()
                .filter(|&b| paths.installed(b))
                .collect();
            assert_eq!(
                detected,
                [
                    CookieBrowser::Firefox,
                    CookieBrowser::Chromium,
                    CookieBrowser::Brave
                ]
            );
            assert_eq!(
                paths.packaged_profile(CookieBrowser::Brave),
                Some(brave_profile)
            );
            assert_eq!(
                paths.packaged_profile(CookieBrowser::Chromium),
                Some(chromium_profile)
            );
            assert_eq!(paths.packaged_profile(CookieBrowser::Firefox), None);
        }
    }
}
