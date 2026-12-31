<div align="center">

![Vellum wordmark beside the three-bar app icon](assets/vellum-hero.png)

# Vellum

**Subtitle editing, localization, and video mastering for film and television**

[![CI](https://github.com/saadkhan2003/Vellum/actions/workflows/ci.yml/badge.svg)](https://github.com/saadkhan2003/Vellum/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/saadkhan2003/Vellum?display_name=tag&color=257efe)](https://github.com/saadkhan2003/Vellum/releases/latest)
[![Platforms](https://img.shields.io/badge/platforms-Linux%20%7C%20Windows%20%7C%20macOS-10b981)](#download--installation)
[![License: MIT](https://img.shields.io/badge/license-MIT-6366f1)](LICENSE)

[Changelog](CHANGELOG.md)

*Local 99-language Whisper GPU transcription · Kim_Vocal_2 stem separation · 21-language AI localization & Living Series Memory · Professional `libass` WYSIWYG `.ASS` Designer (3D tilt/shear, bilingual tracks, safe guides, motion & karaoke) · Hardware-accelerated MP4/MKV Mastering · Client Review Proof Sheets*

</div>

---

## Why Vellum?

**Vellum** (formerly CineSub Studio) is a single, self-contained native desktop suite built in **Rust** for film subtitlers, localization studios, TV/drama translators, anime fansubbers, and short-form content creators (YouTube Shorts, TikTok, Instagram Reels).

Vellum runs Whisper transcription locally with Vulkan on Linux and Windows, Metal on Apple Silicon, and a CPU fallback. For AI localization, choose a local model or connect a provider.

---

## Download & Installation

Download [Vellum 2.1.0](https://github.com/saadkhan2003/Vellum/releases/tag/v2.1.0) or view the [latest release](https://github.com/saadkhan2003/Vellum/releases/latest). Choose the package for your operating system and CPU. See the [installation and upgrade guide](docs/INSTALL.md) for setup and upgrades, and the [release verification guide](docs/RELEASE_VERIFICATION.md) to check signatures and checksums before installing.

| Platform | Package | Notes |
| --- | --- | --- |
| **Linux (Debian / Ubuntu)** | `vellum_<ver>_amd64.deb` | Installs binary, icons & app-menu entry (`sudo apt install ./vellum_*.deb`; auto-replaces `cinesub-studio`) |
| **Linux (x86_64 AppImage)** | `Vellum-<ver>-x86_64.AppImage` | Single executable (`chmod +x *.AppImage && ./*.AppImage`) |
| **Linux (Portable)** | `vellum-v<ver>-linux-x86_64.tar.gz` | Extract & run `./bin/vellum` |
| **Windows 10/11 (x64)** | `Vellum-<ver>-windows-x86_64-setup.exe` or `Vellum-<ver>-windows-x86_64-portable.zip` | NSIS installer or portable ZIP with CPU fallback |
| **macOS (Apple Silicon)** | `Vellum-<ver>-macos-arm64.dmg` | Native arm64 Metal GPU acceleration |

> **Upgrading from CineSub Studio v1.x:** Vellum looks for your existing settings, glossaries, series memory, saved projects, AI models, and managed FFmpeg binaries on startup and migrates them to its own folders. It also accepts legacy profile imports.

### Built-In Auto-Updater

1. Open **Settings → Paths & Shortcuts** (or click the **Notifications Bell → Check Updates**).
2. Vellum checks `https://api.github.com/repos/saadkhan2003/Vellum/releases/latest` (or a custom CDN `latest.json` URL).
3. Vellum verifies the release's Ed25519-signed `SHA256SUMS` metadata and refuses to offer an update whose signature or manifest is missing or invalid. When a newer semantic version is available, an alert appears in the **Notifications Center** and in Settings.
4. Click **Download Update** to stream the exact installer for your OS directly into **`~/Downloads/`** with live progress and mandatory SHA-256 verification, then automatically open your file manager to run it.

---

## Key Capabilities

### 1. Local GPU Transcription & Multi-Model Whisper Switcher
- **5 Built-In Whisper Models** selectable via searchable dropdown in **Settings → Whisper** or **Downloads & Setup**:
  - `Large-v3-Turbo (Q5_0)` — Fast 99-language default (~548 MB)
  - `Large-v3 Ultra (Q5_0)` — Maximum accuracy for noisy/accented cinema & CJK/Arabic (~1.03 GB)
  - `Distil-Large-v3` — 2× faster English-only model for Hollywood films & podcasts (~750 MB)
  - `Medium (Q5_0)` — Balanced 99-language accuracy for 6–8 GB laptops (~539 MB)
  - `Small (Q5_1)` — Ultra-lightweight 99-language model for 4 GB RAM / CPU-only PCs (~190 MB)
- **Word-Level Forced Alignment:** Automatically captures per-word timestamps (`WordTimestamp`) from Whisper tokens at zero extra runtime cost.
- **Smart Vocal Isolation (`Kim_Vocal_2`) & Silero VAD:** Cleanly separates dialogue and sung `♪` lyrics from heavy cinema soundtracks, plus a **Missing Speech Gap Scanner** to rescue quiet or missed lines.

### 2. AI Localization, Living Series Memory & Consistency QC
- **21 Target Languages & 7 Genre Presets:** Language-specific reading-speed rules, CJK line wrapping, and right-to-left support for Urdu, Arabic, and Persian.
- **Flexible AI Backends:** Works with **Ollama (100% offline/free)**, **OpenCode / Antigravity / Codex ACP (no API key needed)**, or **Gemini / OpenAI / Groq / OpenRouter APIs**.
- **Living Series Memory & AI Entity Scout:** Automatically scouts new character names, places, and Whisper ASR mishearings per series/film, stores multi-language canonical spellings (`translations` per language code), and enforces them in future episodes.
- **Global Episode Consistency Auditor:** Flags and auto-fixes Urdu Nastaleeq `ک`/`ی`/punctuation, Arabic `،`/`؟`, foreign-script leaks (Urdu, Arabic, Hindi, Japanese, Korean, Chinese, Russian), `♪` music / religious recitation rules, and double whitespace.

### 3. NLE Studio Waveform & Timeline Editor
- **9 Customizable Studio Layouts** (`Ctrl+L`) + interactive splitters + embedded video player with frame stepping and external `mpv` launch.
- **Live CPS & Overlap Heat Coding:** Timeline blocks highlight overlaps (`OVL` in red), fast CPS / duration warnings (amber), healthy voice (teal), and `♪` music (gold) with inline CPS badges.
- **Silence-Snap Cue Split (`S`):** Automatically snaps cue splits to the quietest audio breath/silence valley within ±450 ms and partitions Whisper word timestamps cleanly.
- **Shot-Cut Markers & Audio Auto-Sync:** Detects video scene changes directly on the waveform as amber dashed markers with 1-click Snap-to-Shots and 2-point linear drift sync.
- **Speaker Diarization & Bulk Actions:** Acoustic voice embedding clustering + 1-click `(M)` / `(F)` bulk speaker gender tagging.

### 4. Professional `libass` ASSA Designer & 9:16 Kinetic Karaoke
- **1:1 WYSIWYG Canvas + Broadcast Safe Guides:** Drag, resize, rotate, toggle Action-Safe (90%) / Title-Safe (80%) / Center Crosshair guides, type live custom test text, and inspect generated `[V4+ Styles]` `.ASS` code on the fly.
- **Complete ASSA V4+ Styling Suite:** Live searchable installed fonts, independent Text/Outline/Box/Shadow/Box-Border colors & alpha opacities, **Text Stroke inside Box**, **Full-Width Cinema Bar**, **Line Spacing (2-Line Gap)**, 1-click Shadow presets, exact `Offset X / Y`, **3D Perspective Tilt (`\frx`/`\fry`) & Faux-Italic Shear (`\fax`/`\fay`)**, non-destructive Case Transform (`UPPER`/`Title`/`lower`), **Bilingual/Music/Speaker Track Styling**, 7 Motion Effects (`Fade`, `Glow`, `Pop-In`, `Slide Up`, `Typewriter`, `Karaoke \kf/\k`) with custom Fade-In/Out ms & `\be` edge softness, and 8 built-in presets.
- **Logo Watermark Studio:** Multi-layer PNG/WebP logos with drag, resize, rotation, and timed fades. Each layer can use a background plate fitted to the logo’s visible pixels or positioned independently. Set its color, size, padding, opacity, and corner radius in the live preview before exporting.
- **Vertical 9:16 Kinetic Karaoke (`.ASS` & MP4):** Frame-accurate active-word pop animations driven directly by Whisper word timestamps (`Hormozi Pop`, `Neon Glow`, `Cinema Clean`, `Urdu Vertical`).

### 5. Broadcast Mastering, Automation & Client Deliverables
- **Hardware GPU Encoding:** Auto-detects **NVENC**, **VAAPI**, **AMF**, **Intel QSV**, and **Apple VideoToolbox** with 10s Test Clip Preview (+ **Save Clip As…**), lossless **Soft-Sub MKV**, and multi-track `mov_text` **Soft-Sub MP4**.
- **Client & Team Review Deliverables:** Export a standalone, interactive **HTML5 Proof Sheet** (search, QC filters, auto-RTL, print-to-PDF, editable reviewer notes persisted in browser storage with CSV export) and Excel-ready UTF-8 BOM **Review CSV**, alongside subtitle formats such as SRT, ASS, and WebVTT.
- **Batch Queue & Watch Folder Automation:** Drop episodes into a watched folder for unattended overnight transcription, translation, QC, and mastering.
- **6-Language App UI & Dynamic Notifications Center:** Localized interface (`English`, `Urdu`, `Arabic`, `Spanish`, `Turkish`, `French`), explicit Save protection with unsaved-changes close guard, 4-tier OS-standard storage with configurable auto-cleanup retention, and privacy-safe crash diagnostics.

---

## Building from Source

### Prerequisites
- **Rust** stable toolchain (`rustup.rs`)
- **CMake**, **Clang / libclang**, **pkg-config**, **FFmpeg**
- **Linux (Ubuntu / Debian):**
  ```bash
  sudo apt-get install -y \
    build-essential cmake pkg-config clang libclang-dev lld \
    libvulkan-dev glslc glslang-tools libass-dev libasound2-dev \
    libxkbcommon-dev libwayland-dev libgtk-3-dev libssl-dev ffmpeg
  ```
- **Windows:** Visual Studio 2022 Build Tools (C++), Ninja, LunarG Vulkan SDK (`1.4.x`), `libass` / `ffmpeg` via vcpkg or bundled libs.
- **macOS:** Xcode Command Line Tools + `brew install cmake pkg-config libass ffmpeg`.

### Build & Test Commands

```bash
# Fast desktop release build (Linux)
./scripts/build.sh --offline

# Full workspace release build (vellum + vellum-cli)
./scripts/build.sh --all --offline

# Or standard Cargo build on any OS
cargo build --release --workspace

# Run full workspace unit test suite
cargo test --release --workspace

# Launch Vellum
./bin/vellum
```

### Headless CLI Usage

```bash
./bin/vellum-cli run episode.mp4 --model models/ggml-large-v3-turbo-q5_0.bin --format all
```

---

## Workspace Architecture

```text
vellum/
├── crates/
│   ├── vellum-core/        # Core engine: Whisper Vulkan/Metal, Silero VAD, Kim_Vocal_2,
│   │                       # AI translation & Living Series Memory, .ASS/libass renderer,
│   │                       # 9:16 karaoke, QC/consistency auditor, client HTML/CSV export,
│   │                       # FFmpeg hardware mastering, 4-tier storage & auto-updater
│   ├── vellum-desktop/     # Native Rune GPU desktop UI (12 studio pages, 9 layouts,
│   │                       # NLE waveform, ASSA Designer, dynamic Notifications Center)
│   └── vellum-cli/         # Headless CLI for scripting & automation
├── assets/                 # Vellum icon suite (SVG/PNG/ICO), hero banner, NSIS art & fonts
├── docs/                   # Install, deployment, signing & release verification guides
├── scripts/                # Build, desktop installer, .deb / .AppImage / release packagers
└── .github/workflows/      # CI (fmt/clippy/tests/audit/SBOM) + signed release pipeline
```

The editable [Vellum icon](assets/vellum.svg) is the source for the PNG sizes, Windows ICO, GitHub banner, and installer artwork. To regenerate them, run `./scripts/generate-brand-assets.sh` with ImageMagick 7 and DejaVu Sans installed. Platform packaging uses the checked-in assets. See the [release signing guide](docs/SIGNING.md) for installer signing and notarization, and the [managed deployment guide](docs/DEPLOYMENT.md) for silent installs and fleet rollout.

---

## Storage & Diagnostics

Vellum follows OS-standard 4-tier storage (configurable in **Settings → Paths & Shortcuts**):

| Tier | Linux Path | Contents | Lifecycle |
| --- | --- | --- | --- |
| **Config** | `~/.config/vellum/` | `settings.json`, `custom_bibles.json`, `series_memory/` | Permanent |
| **User Data** | `~/.local/share/vellum/` | Saved projects, managed models and FFmpeg, and `tm_cache.json` | Permanent |
| **Cache** | `~/.cache/vellum/` | Unsaved crash drafts (`drafts/`), thumbnails, 10s previews, `logs/crash.log` | Auto-pruned by retention policy |
| **Scratch** | `<temp>/vellum/run_<pid>/` | Transient WAV/FFmpeg work files | RAII auto-deleted on drop/exit |

Need to report a bug? Open **Settings → Paths & Shortcuts → Copy Diagnostics** to copy a privacy-safe system, GPU, storage, and crash-log summary to your clipboard.

---

## License, Privacy & Security

- **Source code:** [MIT License](LICENSE)
- **Binary distributions:** [End User License Agreement](EULA.md) (template — see the review notice in the file)
- **Privacy:** [Privacy Policy](PRIVACY.md)
- **Security:** [Security Policy](SECURITY.md) and vulnerability reporting instructions
- **Third-party components:** [Third-Party Notices](THIRD_PARTY_NOTICES.md) and the generated [Rust crate inventory](THIRD_PARTY_CRATES.md)
- **Release integrity:** [Verifying a release](docs/RELEASE_VERIFICATION.md) (SHA-256, Ed25519 update signatures, GPG signatures, SLSA attestations)
- **Managed deployment:** [Deployment guide](docs/DEPLOYMENT.md)

API keys are stored in the OS secret store (Keychain, Secret Service, or DPAPI) rather than `settings.json` or exported profiles, and AI provider keys are never sent to Vellum project infrastructure.
