# Vellum Project Agent Context

> **Project Root:** `/home/saad/Projects/cinesub-studio`  
> **Previous Initial Build Conversation:** [CineSub Studio Initial Build History](conversation://48fa9fc6-baa2-44c1-88c8-3ad2329785b6)  
> The product is Vellum, formerly CineSub Studio and Dizi Studio. The local folder and GitHub repository retain their historical names.

---

## Architecture Overview

Vellum is a three-crate Rust workspace using the **Rune** desktop UI framework, `whisper-rs` with Vulkan or Metal, Silero VAD, `ort` for Kim_Vocal_2 separation, and FFmpeg and libass for media and subtitle rendering.

### Crates
1. **`crates/vellum-core`** (`vellum_core`)
   - `transcribe.rs` — Whisper Vulkan transcription + Missing Speech Gap Rescue (`rescue_tests`)
   - `separate.rs` — Shared `OnceLock` ONNX Runtime vocal/music separation (`Kim_Vocal_2`)
   - `music.rs` — Breath-snapped lyrical `♪` cue slicing
   - `speaker.rs` — DSP pitch-based `♂/♀` speaker voice gender tagging
   - `series_memory.rs` — Persistent Living Series Memory (`~/.config/vellum/series_memory/<slug>.json` on Linux by default) + Stage-1 zero-token candidate & Levenshtein fuzzy Whisper ASR typo scanner
   - `translate/` — Multi-provider LLM engine (OpenCode ACP, Antigravity ACP, Codex App-Server, Gemini, OpenAI, Groq, OpenRouter, Ollama, Custom), scene batching, TM cache (`cache.rs`), token estimator, and Stage-2 1-shot AI Entity Scout (`entity_scout.rs`)
   - `subtitle/` — Subtitle I/O, ASS styling and template exchange (`ass_style.rs`, `ass_writer.rs`), and line wrapping (`wrap.rs`)
   - `edit/` — FFmpeg hardware burn-in (`VAAPI H.264/HEVC`, `libx264`), platform presets (`16:9`, `1080p`, `9:16 Reels`, `720p`), `-14 LUFS`, intro/outro concat, multi-logo & moving mosaic mask filtergraphs, audio cross-correlation Auto-Sync, Netflix QC, word-diff Compare & Merge, and Memory-aware Episode Consistency Auditor (`audit.rs`)
   - `downloads.rs` & `ytdl.rs` — Streaming HTTP downloads with progress/cancel, portable FFmpeg suite, YouTube/direct URL importer

2. **`crates/vellum-desktop`** (`bin/vellum`)
   - `state/` is cleanly split by domain:
     - `mod.rs`, `types.rs`, `poll/`, `project.rs`, `playback.rs`, `jobs.rs`, `ai_jobs.rs`, `batch_jobs.rs`, `edit_tools.rs`, `overlays.rs`, `video_export.rs`
     - `dashboard_ops.rs` — Notifications, dedicated `thumb_rx` thumbnails, 5-stage Full Auto pipeline, Batch Queue live controls
     - `studio_ops.rs` — Bulk cue actions + `AI Fix Sel`, inline find/jump, volume, Auto-Sync, shot-cut nav, QC jump, per-series replace rules
     - `media_ops.rs` — `.ASS` presets & templates, multi-logo layer controls + `extra_logo_pixels`, logo presets, mask keyframes, 10s test clip render
     - `glossary_ops.rs` — Missing-only translation, TM inspector & phrase locking, Living Series Memory & 2-stage Entity Scout, Custom Bibles CRUD
     - `system_ops.rs` — Recommended pack installer, model deletion, desktop launcher installer, and `.vellumprofile` export/import with legacy profile support
   - `ui/`, `ui_pages/`, `ui_tools/`, `ui_settings/` — 12 pages, 9 Studio layouts, interactive ASSA canvas, and shortcuts (`shortcuts/`).
   - `ui_pages/assa_designer.rs`, `ui_pages/assa_pro.rs`, and `ui_tools/controls.rs` hold ASSA Designer controls, including numeric revert and reset.

3. **`crates/vellum-cli`** (`bin/vellum-cli`)
   - Headless CLI frontend sharing `vellum-core`.

## Brand Assets

Vellum uses three staggered bars with a blue center on a dark tile. Edit `assets/vellum.svg` as the master and run `scripts/generate-brand-assets.sh` to regenerate the icon sizes, README banner, and installer artwork.

---

## Build, Test & Visual Verification Rules

- **GitHub Remote & Auto-Push Rule (MANDATORY):**
  - Remote `origin` is `git@github.com:saadkhan2003/CineSub_Studio.git` (`main` branch).
  - After every verified code change, commit cleanly and push to `origin main` so GitHub is always up to date!
- **Build cache:** `scripts/build.sh` defaults `CARGO_TARGET_DIR` to `~/.cache/vellum-target`.
- **Build command:**
  ```bash
  /home/saad/Projects/cinesub-studio/scripts/build.sh --all --offline
  ```
- **Unit tests (keep at 100% pass & 0 warnings):**
  ```bash
  cd /home/saad/Projects/cinesub-studio && cargo test --offline --workspace --release
  ```
- **Headless UI screenshots (verify any UI change visually!):**
  ```bash
  /home/saad/Projects/cinesub-studio/bin/vellum --snap /tmp/snap.png --scene <scene> --size 1440x900
  ```
  Available scenes include: `dashboard`, `layout_classic`, `queue`, `page_assa`, `page_logo`, `page_burn`, `page_sync`, `page_edit_qc`, `page_compare`, `translator`, `glossaries`, `page_downloads`, `settings`.

## Rune UI Notes
- `ui::rgba(r, g, b, a)` expects `a: f32` in `0.0..=1.0`.
- Render `rune::Pixels` via `el().pixels_fit(px, SurfaceFit::Fill)`.
- Keep all modules small and single-responsibility; avoid monolithic state or UI files.
