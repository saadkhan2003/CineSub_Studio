# Changelog

All notable changes to **CineSub Studio** are documented in this file.
This project adheres to [Semantic Versioning](https://semver.org/).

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
