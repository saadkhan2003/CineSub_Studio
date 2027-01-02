# Changelog

All notable changes to **Vellum** (formerly CineSub Studio) are documented in this file.
This project adheres to [Semantic Versioning](https://semver.org/).

---

## [2.1.1]

### Added

- ASSA Designer has separate Typography, Layout, Effects, Styles, and Logo tabs beside a shared interactive preview. The Styles tab includes built-in and custom presets, template import/export, and ASS source inspection.
- Studio subtitle preview offers Live, Manual, and Off modes, and caches recently rendered cues. ASSA Designer has a searchable font picker with local font import.
- Episode Consistency Audit separates music from Qur’an reference review. An editor can review a suggested reference without adding a label to the visible subtitle.
- Logo Watermark Studio adds a customizable background plate for each logo layer. Fit the plate to visible pixels, set a custom color, and adjust its size, padding, position, opacity, and corner radius. The plate can follow the logo or stay pinned to the video frame. Plate edits update the live preview, persist with the project, and support undo and redo.
- Vellum starts in a compact Projects window with a searchable library, separate recovery actions, and link import. The window expands into Studio when the project is ready. Create named projects, browse for existing projects by source file, or filter and sort the library.
- New local videos show media setup before Studio opens. Choose the original video or create a separate lossless audio project. Saved projects and local audio files open directly in Studio.
- Open folders from Projects, Studio, or Batch Queue. A single episode can load its matching subtitle from a separate subfolder into a new project. Vellum keeps saved edits on reopening and queues multi-episode folders. Folder scans skip hidden entries, `Processed`, and Vellum output folders.
- Subtitle-only Studio projects can attach media with **Add Video**, saving a video-backed copy with existing cue edits, translations, timing, and project settings while preserving the original subtitle-only project.
- Studio adds **Export Audio** beside **Transcribe** to isolate vocals with Kim Vocal 2, remove low rumble, level loudness, and save a full-timeline 16 kHz mono FLAC (plus a sibling `*.whisper-prompt.txt` glossary hint file when terms are configured) in a new sibling folder for external transcribers.
- **Glossaries** and the **Transcription audio ready** banner add **Copy Prompt** to copy the deduplicated Whisper `initial_prompt` (preset or custom Series Bible, custom glossary source terms, and Living Series Memory).
- `vellum-cli` adds `--vocal-mode smart-auto|fast-gpu|full-vocals` on `run`, a standalone `export-audio` subcommand (with optional `--write-prompt`), and an `export-prompt` subcommand.
- Added a ready-to-run Kaggle Whisper Large-v3 workflow (`scripts/kaggle/vellum_whisper_large_v3.ipynb`, `scripts/kaggle/transcribe_large_v3.py`, and `docs/KAGGLE_TRANSCRIPTION.md`) designed to consume Vellum's isolated FLAC and glossary hints and output a timestamped SRT ready for **Find Missing Speech → Vocal Split**.

### Fixed

- Studio keeps the existing transcript while processing. It applies a successful transcript as one undoable change and preserves the current cues on failure or cancellation.
- Automatic outputs write to new folders instead of overwriting files: subtitle splitting, track export, AI translation/proofreading, Multi-Language Localization, Batch Queue items, and Full Auto renders create a new sibling folder beside the source, and audio stems create a new folder in Vellum’s app data. Existing sidecars such as `{stem}.srt`, `{stem}.{lang}.srt`, and `{stem}.tr-{lang}.srt` stay untouched. Failed or cancelled automatic renders remove their empty folder, and failed writes preserve the previous destination. Dropping a folder with one episode and sidecar subtitles opens the episode; multiple media files are added to Batch Queue. Soft-Sub MP4 uses the selected track, and Translated Only skips cues that lack a translation.
- Test clip rendering handles cues near the clip’s end. Disconnected background jobs clear their busy state. Unreadable project files show an error and keep the saved data in place.
- Translation-only cues remain editable and count as filled. Dragging a subtitle edge edits its timing, and the timeline can add an empty subtitle at the playhead.
- Copy Diagnostics summarizes the local crash log without copying its contents or local storage paths.
- Locate a moved source from Projects while preserving the saved version and newer recovery draft. Retry a failed first save in the launcher before opening Studio.
- Project link import offers a verified yt-dlp build and uses an isolated, signed-out session by default. Update yt-dlp in place to the latest official release after verifying its published SHA-256 checksum, and see plain-language causes for stale-downloader errors. Tagged releases require native installer signatures, and candidate builds verify signed update metadata without publishing.
- Opening a project from the launcher maximizes Studio within the current monitor’s usable area so the controls stay on screen.
- URL import offers audio only or video with audio, uses Vellum’s resolved FFmpeg, and waits for the finished file before opening Studio. Progress, cancellation, and errors are shown in Projects.
- Page changes, file pickers, drops, recent projects, URL imports, and window close share the same Save, Discard, or Stay prompt. Failed saves stay visible and keep the current workspace open.
- Save and subtitle export have separate actions. Exporting a track no longer clears pending project edits, and reopening a standalone subtitle project restores its saved edits.
- Recovery offers newer project drafts, includes notes and project settings in checkpoints, and clears obsolete drafts when edits are reverted, saved, or discarded.
- Project and settings writes use private temporary files and preserve the previous version if replacement fails.

### Changed

- Managed downloads use pinned sources and SHA-256 verification. FFmpeg and FFprobe are staged and checked together before activation. Existing model checks show when they confirm file size only.
- Urdu font setup downloads Noto Nastaliq Urdu. Vellum can still use a licensed Jameel Noori Nastaleeq font installed by the user.
- Watch Folder scans subfolders and ignores hidden entries, `Processed`, and Vellum output folders. Completed nested inputs are marked and moved into `Processed`.
- Release jobs check the pinned Rust toolchain, verify signed metadata with the updater key, and test clean installs and upgrades before publication.
- Smart Auto reuses the loaded Whisper transcription engine during missing-speech gap rescue instead of reloading the model, and Whisper `initial_prompt` building deduplicates source terms (stripping `=>` / `->` targets) and truncates safely on UTF-8 boundaries.
- Audio export streams typed PCM frame chunks through vocal separation to tighten buffer handling.
- Updated CI and release workflow actions (`softprops/action-gh-release` v3, `actions/attest-build-provenance` v4, `actions/cache` v6, `actions/download-artifact` v8) and Rust dependencies (`libloading` 0.9.1, `ureq` 3.6.1).

## [2.1.0] - 2026-12-31

### Added

- **Signed, fail-closed in-app updater:** GitHub releases now require `SHA256SUMS` plus its Ed25519 signature (`SHA256SUMS.sig`), and custom CDN manifests require a detached `latest.json.sig`. The updater verifies the signature against an embedded public key before offering an update and refuses any download without a valid SHA-256 digest.
- **SLSA release provenance:** tagged releases attest Linux, Windows, and macOS installers with `actions/attest-build-provenance`, alongside the existing GPG signatures for `SHA256SUMS` and the Debian package.
- **OS-backed API key storage:** API keys are stored through the macOS Keychain, Linux Secret Service (`secret-tool`), or a DPAPI-protected file on Windows, with a `0600` fallback file when no secret store is available. Existing plaintext keys in `settings.json` are migrated automatically. API keys are excluded from `settings.json` and exported `.vellumprofile` bundles.
- **Legal and compliance documentation:** MIT `LICENSE`, `EULA.md`, `PRIVACY.md`, `SECURITY.md`, `THIRD_PARTY_NOTICES.md`, generated `THIRD_PARTY_CRATES.md` (from `Cargo.lock`), public release key `docs/keys/vellum-release-key.asc`, and dedicated `docs/DEPLOYMENT.md` and `docs/RELEASE_VERIFICATION.md` guides.
- **Expanded CI and supply-chain checks:** new `ci.yml` runs `rustfmt`, `cargo clippy -D warnings`, release builds, and full workspace tests on Linux, Windows, and macOS, plus `rustsec/audit-check` and an SPDX SBOM artifact. Added weekly Dependabot updates for Cargo, GitHub Actions, and Python scripts.
- **Linux desktop metadata:** AppStream metainfo (`assets/vellum.appdata.xml`) is now shipped in `.deb` and AppImage builds; license, EULA, privacy, security, and third-party notices are bundled in Linux, Windows, and macOS packages and the portable archive.

### Changed

- Packaging and UI copy now describe Vellum as a subtitle and localization suite without unsubstantiated "Enterprise" claims; managed deployment guidance remains in `docs/DEPLOYMENT.md`.
- Release workflow requires the `UPDATE_SIGNING_KEY` secret and fails if it is missing; `ring` is used for Ed25519 verification in the updater.
- Repository formatted with `cargo fmt --all`; remaining style-preference clippy lints are explicitly configured in the workspace manifest.

## [2.0.6] - 2026-12-31

### Fixed

- Live alert subtitles now wrap instead of clipping, so long paths such as a downloaded update installer stay readable next to the action button.

## [2.0.5] - 2026-12-31

### Fixed

- Vellum now sets the current Vellum app icon on its windows directly, so stale desktop icon caches no longer show the old pre-rebrand logo in the title bar or app switcher.
- Install App Menu now refreshes all icon sizes and the scalable icon, and restores the launcher to the app menu reliably.

## [2.0.4] - 2026-12-31

### Changed

- Update downloads now run fully inline in the Notifications Center: Download starts the download without navigating away, live progress and Cancel stay in the same alert, and a completed download offers Open Folder.
- Removed the duplicate update entry from Recent Activity so each available update appears once as an actionable notification.
- Settings shows Open Downloads Folder once an update installer has already been downloaded.

## [2.0.3] - 2026-12-31

### Added

- Added a Cancel button for update downloads in both Settings and the Notifications Center, with partial files cleaned up and a clear cancelled status.
- Update download progress now appears live in the Notifications Center with a progress bar and inline Cancel action.
- Vellum checks GitHub Releases automatically shortly after launch so update alerts appear in the Notifications Center without a manual check.

### Fixed

- Checking for updates no longer marks settings as unsaved when the CDN manifest URL is unchanged.

## [2.0.2] - 2026-12-30

### Fixed

- Fixed HTTPS requests for update checks, update downloads, model downloads, AI translation providers, and entity grounding by explicitly selecting the compiled-in native-tls provider for `ureq` 3.6.
- Guarded updater background threads so unexpected failures show an error instead of leaving the UI stuck on “Checking...” or “Downloading...”.
- Resolve installed models consistently after a checkout move or across the workspace and Vellum’s managed model folder.
- Check the selected Whisper model and FFmpeg before starting transcription or the batch queue. Show recovery actions on Dashboard and Downloads & Setup without clearing existing cues when setup is incomplete.
- Make failed component downloads retryable and show cancellation without an error banner.

## [2.0.1] - 2026-12-30

The first published Vellum release after CineSub Studio 1.3.1. It includes the 2.0 features listed below and the new branding.

### Added

- Expanded the ASSA Designer with controls for subtitle opacity, shadow, bilingual styling, safe-area guides, motion, and karaoke.
- Added a generated ASS preview and reset buttons for numeric controls. Revert restores the previous value, and Reset restores the default.

### Changed

- Adopted Vellum’s three staggered subtitle bars in blue and white across the app icon, desktop launchers, GitHub banner, and Windows installer art.
- Added a vector master and a script to regenerate the PNG sizes, Windows ICO, and installer bitmaps.
- Updated the installation and upgrade guides, signing guide, and project links for the Vellum GitHub repository.

### Fixed

- Load the in-app Vellum mark from the installed assets in Windows, macOS, AppImage, Debian, and portable layouts.
- Preserve the Slide Up animation in ASS exports when libass cannot measure subtitle bounds, including on Windows without a standalone libass DLL.

## [2.0.0] - 2026-12-30

This tag did not publish installers. Its changes are included in 2.0.1.

### Enterprise Rebrand — Vellum
- **Unified Brand Identity:** Rebranded CineSub Studio to **Vellum** across the desktop app, CLI (`vellum`, `vellum-cli`), Rust workspace crates (`vellum-core`, `vellum-desktop`, `vellum-cli`), desktop launchers, `.deb` (with `Replaces/Conflicts: cinesub-studio`), `.AppImage`, Windows NSIS Modern UI 2 installer, macOS `.app`/`.dmg` (`com.vellum.app`), and `.vellumprofile` exports.
- **Zero-Data-Loss Auto-Migration:** On first launch, Vellum automatically migrates existing `cinesub-studio` config, saved projects, glossaries, Living Series Memory, AI models, Translation Memory, and managed FFmpeg binaries into `~/.config/vellum` & `~/.local/share/vellum`, and maintains backward-compatible import of `.cinesubprofile`, `.diziprofile`, and `; CINESUB_STYLE_JSON:` templates.
- **4× HiDPI In-App UI Icon Kit:** Upgraded the custom SDF vector icon rasterizer in `ui/icons.rs` from `32×32` to `64×64` Retina resolution with optical `1.75` stroke weight and 36-segment arc precision.
- **Enterprise Asset Pipeline:** Added multi-size icon pipeline (`16–1024px` PNG, multi-res `vellum.ico`, `vellum.svg`), README hero banner, and NSIS installer sidebar/header artwork hooks.

### Added — Enterprise Pro ASSA Designer Controls
- **Typography & Opacity:** Live searchable installed-font filtering, independent **Text Opacity % (`\1a`)**, **Outline Opacity % (`\3a`)**, and independent **Box Border Color** with contextual inline HSV color pickers.
- **Box & Shadow Mastery:** **Full-Width Cinema Bar** (broadcast lower-third box spanning `MarginL..MarginR`), **Text Stroke in Box** (crisp text outline & shadow inside translucent boxes), **1-click Shadow Direction Presets** (`Off`, `Soft`, `Classic Drop`, `Hard 3D`, `Halo`), and **Exact Numeric Offset X / Y** controls synchronized with canvas drag.
- **3D Perspective, Slant & Case Transform:** Full ASSA V4+ **3D Tilt X/Y (`\frx`/`\fry`)**, **Faux-Italic Slant & Shear (`\fax`/`\fay`)** (enables crisp italic slant even on Regular-only Nastaleeq/Arabic fonts), non-destructive **Text Case Transform** (`Normal`, `UPPER`, `Title`, `lower`), and 1-click **Reset 3D**.
- **Bilingual, Music & Speaker Track Controls:** Dedicated **Translation Track Color**, **Translation Size Scale (50–130%)**, **Bilingual Track Gap (`-40..+160 px`)**, **Translation Above/Below toggle**, **Music Track Color**, **Wrap `♪` Notes toggle**, and **Speaker Color-Coding toggle**.
- **Pro Motion Effects & Karaoke:** Added **Slide Up (`\move`)** and **Typewriter (word alpha reveal)** effects alongside `Fade`, `Glow`, `Pop-In`, and `Karaoke`; configurable **Fade-In / Fade-Out (ms)**, **Edge Anti-Alias Softness (`\be`)**, **Karaoke Sweep Mode (`\kf` smooth vs `\k` jump)**, and customizable **Karaoke Upcoming Color**.
- **Broadcast Canvas Tooling & 8 Commercial Presets:** Added **Broadcast Safe Guides** overlay (Action-Safe 90%, Title-Safe 80%, Center Crosshair), **Custom Live Preview Test Text** bar, collapsible **Generated `[V4+ Styles]` `.ASS` Inspector + Copy**, and expanded built-in presets to 8 (`Cinema Gold`, `Cinema Box`, `Netflix Clean`, `Apple Glass`, `YouTube Bold`, `BBC Bar`, `Anime Classic`, `Ivory Glow`).
- **UI & Layout Refinements:** Redesigned **Edit & QC** into a unified 4-section structured grid with a top KPI telemetry strip, and eliminated empty vertical gaps in the `Provider & Model` card.

---

## [1.3.1] - 2026-12-30

### Fixed
- **Critical Vulkan Startup & CI/CD Crash Fix (`cinesub-core`):** Replaced simple shared-library existence probing with a safe raw C Vulkan 1.0 probe (`vkCreateInstance` + `vkEnumeratePhysicalDevices` + `vkDestroyInstance`) before invoking `whisper_rs::vulkan::list_devices()`. Prevents `SIGABRT` ("Rust cannot catch foreign exceptions") on headless CI runners, virtual machines, and Windows/Linux PCs that have `vulkan-1.dll` / `libvulkan.so.1` installed without an active Vulkan hardware driver.
- **Preset Naming:** Renamed legacy `TRT1 Gold` ASSA preset to universal `Cinema Gold`.

### Added
- **ASSA Line Spacing Control (`line_spacing_px`):** Added a `-160..+80 px` **Line Spacing (2-Line Gap)** slider/stepper in **ASSA Designer → Subtitle Lines**. Measures libass's exact native line advance and splits multi-line cues into tightly positioned per-line events with a tight background box—eliminating oversized vertical gaps on Nastaleeq, Arabic, and tall display fonts in both live preview and final FFmpeg MP4 burn-in.
- **Dynamic Interactive Notifications Center:** Upgraded the top-bar bell popover into a live Notifications & Activity Center featuring:
  - **Action Required** live alerts with 1-click inline actions (**Fix QC**, **Save**, **Download Update**, **Setup**) and individual dismiss (`×`) controls.
  - **Recent Activity Feed** logging timestamped completions and failures (transcriptions, AI translations, entity scouting, video renders, batch queue runs, model downloads, client review exports, and update checks) with unread badges, click-to-navigate, **Mark read**, and **Clear all**.
  - Built-in **Check Updates** button right inside the popover footer.
- **Automated Release Notes & Documentation:** Added comprehensive [README.md](README.md), full [CHANGELOG.md](CHANGELOG.md), and updated `.github/workflows/release.yml` to publish versioned changelog notes directly onto every GitHub Release.

---

## [1.3.0] - 2026-12-30

### Added
- **Multi-Model Whisper Switcher (5 Models):** Added `Whisper Medium (Q5_0)` alongside `Large-v3-Turbo`, `Large-v3 Ultra`, `Distil-Large-v3 (EN)`, and `Small (Q5_1)` with a searchable **Active Whisper Model** dropdown in `Settings → Whisper`, live `Ready` / `Download` status badges, and 1-click install/switch.
- **Word-Level Forced Alignment & Kinetic 9:16 Karaoke:** Captures frame-accurate per-word Whisper timestamps (`WordTimestamp`) during transcription (plus DTW presets for Medium/Small), feeds them directly into `build_vertical_karaoke_ass` for CapCut/Hormozi-style active-word pop animations, and adds a 1-click **Karaoke 9:16 (.ASS)** export button and alignment telemetry in `Export & Burn`.
- **Interactive Waveform CPS Heat Colors & Silence-Snap Cue Split:** Timeline subtitle clips now display live CPS readouts and color-coded timing health (red `OVL` for overlaps, amber for fast CPS/duration violations, teal for healthy voice, gold for `♪` music). Splitting a cue (`S`) inspects `waveform_peaks` within ±450 ms to snap cleanly onto the quietest silence dip and splits word timestamps accurately.
- **Client / Team Review Deliverables (`.HTML` & `.CSV`):** Added a self-contained **Interactive HTML5 Proof Sheet** (search, QC/untranslated/music filters, auto-RTL Urdu/Arabic layout, dark/light toggle, print-to-PDF, browser-saved editable reviewer notes with CSV download) and Excel-safe UTF-8 BOM **Review CSV** export.

---

## [1.2.0] - 2026-12-30

### Added
- **Unsaved-Changes Close Guard:** Intercepts window close when subtitles or settings have unsaved changes with a **Save & Close / Discard & Close / Cancel** confirmation modal.
- **Multi-Language Living Series Memory:** Extended `LearnedEntity` with `translations: BTreeMap<String, String>` so AI Entity Scout resolves and persists canonical character/place names in any of the 21 target languages.
- **App-Wide 6-Language UI Localization:** Extended `i18n.rs` (`English`, `Urdu`, `Arabic`, `Spanish`, `Turkish`, `French`) across top-bar actions, page titles, close-guard dialogs, status bar, and Settings.
- **Global Episode Consistency Auditor:** Added Arabic punctuation (`،` / `؟`) normalization, foreign-script leak detection across Urdu, Arabic, Hindi, Japanese, Korean, Chinese, and Russian, and universal double-whitespace cleanup.
- **Lossless Multi-Track Soft-Sub MP4 & Save 10s Test Clip As…:** Added `remux_multitrack_mp4` (`mov_text` Original + Translated tracks) and permanent export for ephemeral 10s test clips.
- **Waveform Shot-Cut Markers & Bulk Gender Tagging:** Renders detected video scene cuts as vertical amber dashed lines on the waveform and adds 1-click `(M)` / `(F)` bulk speaker tags in Studio.
- **Crash Diagnostics Log & Copy Diagnostics:** Installs a panic hook logging to `~/.cache/cinesub-studio/logs/crash.log` (auto-pruned by retention policy) with a 1-click **Copy Diagnostics** button in `Settings → Paths`.
- **Cross-Platform Polish & CI Workflow:** Native Windows WinRT toast notifications, 2-hour age guard for non-Linux scratch cleanup, dead mosaic/blur code removal, modularized `shortcuts/` and `state/poll/` submodules, and `.github/workflows/ci.yml`.

---

## [1.1.0] - 2026-12-29

### Added
- **Global Universalization:** Expanded CineSub Studio from Turkish series to global movies, anime, K-dramas, documentaries, and YouTube across 99 Whisper input languages and 21 AI target languages.
- **4-Tier OS-Standard Storage & Explicit Save Protection:** Separated permanent Config/Data from auto-expiring Cache/Scratch (`ScratchFile` / `ScratchDir` RAII), added retention cleanup manager UI, and enforced explicit Save across all studio pages.
- **Material 3 Google-Style Searchable Dropdowns:** Full keyboard navigation (`Up`/`Down`/`PageUp`/`PageDown`/`Enter`/`Esc`), instant type-to-filter search, and trigger-matched popover widths.
- **First-Run Onboarding & Interactive Walkthrough Tour:** Guided hardware/language setup wizard and step-by-step interactive studio tour.

---

## [1.0.1] - 2026-12-28

### Fixed
- Hardened Windows MSVC + Ninja + LunarG Vulkan SDK release workflow and Linux `.deb` / `.AppImage` packaging scripts.
- Improved universal CPU portability (`GGML_SSE42=ON`, AVX/AVX2 disabled for broad 64-bit compatibility) while retaining full Vulkan/Metal GPU speed.

---

## [1.0.0] - 2026-12-28

### Added
- Initial cross-platform commercial release of **CineSub Studio** for Linux (`.deb`, `.AppImage`, `.tar.gz`), Windows (`Setup.exe`, `.zip`), and macOS Apple Silicon (`.dmg`).
- Local Whisper Vulkan/Metal transcription, Silero VAD, `Kim_Vocal_2` vocal separation, AI episode proofreading & translation, Speaker Diarization, Watch Folder Automation, ASSA Designer, Logo Watermarks, Batch Queue, and built-in GitHub Releases Auto-Updater.
