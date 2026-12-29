# CineSub Studio

Commercial-grade, native Rust + Vulkan GPU desktop studio for **movies, Hollywood films, Turkish series, anime, and social clips** — combining local Whisper GPU transcription, vocal/music separation, AI proofreading & localization, Living Series Memory, broadcast `.ASS` subtitle design, logo & mosaic masking, and hardware-accelerated MP4/MKV mastering.

## Workspace Layout

```text
/home/saad/Projects/cinesub-studio/
├── crates/
│   ├── cinesub-core/       # Core engine: Whisper Vulkan, Silero VAD, Kim_Vocal_2, AI translation,
│   │                       # Living Series Memory & Entity Scout, .ASS/.SRT/9-format I/O, FFmpeg burn/QC
│   ├── cinesub-desktop/    # Native Rune GPU desktop app (13 studio tabs, 9 layouts, WYSIWYG canvas)
│   └── cinesub-cli/        # Headless CLI frontend
├── assets/                 # App icons (cinesub-studio-*.png / .svg) and bundled fonts
├── bin/                    # Compiled release binaries (cinesub-studio, cinesub-cli)
├── models/                 # Local AI models (Whisper Turbo/Large-v3, Silero VAD, Kim_Vocal_2)
└── scripts/
    ├── build.sh            # Fast incremental release builder (uses /home/saad/.cache/cinesub-studio-target)
    ├── install-desktop.sh  # Installs Linux desktop launcher + icon
    └── package-release.sh  # Builds portable release archive
```

## Quick Commands

```bash
# Fast desktop-only release build (recommended for UI changes)
./scripts/build.sh --offline

# Full workspace release build (cinesub-studio + cinesub-cli)
./scripts/build.sh --all --offline

# Run full workspace unit test suite
cargo test --offline --workspace --release

# Launch CineSub Studio
./bin/cinesub-studio

# Install into Linux application menu
./scripts/install-desktop.sh
```

## User Data & Persistence

- **Settings, Projects & Memory:** `~/.config/cinesub-studio/`
  - `settings.json` — Global preferences, AI provider config, custom shortcuts, presets
  - `projects/<hash>.json` — Per-video isolated subtitles, `.ASS` design, logo, extra watermarks & mosaic masks
  - `series_memory/<slug>.json` — Persistent Living Series Memory (learned characters, places & Whisper ASR typo fixes)
  - `tm_cache.json` — Persistent Translation Memory cache
  - `custom_bibles.json` — User-created Series / Movie Bibles
- **Portable Profile Backups:** `.cinesubprofile` (also imports legacy `.diziprofile`)
- **Portable FFmpeg Suite:** `~/.local/share/cinesub-studio/bin/`
