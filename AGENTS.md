# CineSub Studio — Project Agent Context (`AGENTS.md`)

> **Project Root:** `/home/saad/Projects/cinesub-studio`  
> **Previous Initial Build Conversation:** [CineSub Studio Initial Build History](conversation://48fa9fc6-baa2-44c1-88c8-3ad2329785b6)  
> *(Formerly named "Dizi Studio" at `/home/saad/dizi-studio`; cleanly rebranded and moved to `/home/saad/Projects/cinesub-studio` for global movies, Hollywood cinema, and series localization.)*

---

## Architecture Overview

CineSub Studio is a 3-crate Rust workspace targeting native Linux Vulkan GPU acceleration via the **Rune** UI framework (`rune`), `whisper-rs` (Vulkan), `ort` (ONNX Runtime for Silero VAD & Kim_Vocal_2), and `ffmpeg`/`libass`.

### Crates
1. **`crates/cinesub-core`** (`cinesub_core`)
   - `transcribe.rs` — Whisper Vulkan transcription + Missing Speech Gap Rescue (`rescue_tests`)
   - `separate.rs` — Shared `OnceLock` ONNX Runtime vocal/music separation (`Kim_Vocal_2`)
   - `music.rs` — Breath-snapped lyrical `♪` cue slicing
   - `speaker.rs` — DSP pitch-based `♂/♀` speaker voice gender tagging
   - `series_memory.rs` — Persistent Living Series Memory (`~/.config/cinesub-studio/series_memory/<slug>.json`) + Stage-1 zero-token candidate & Levenshtein fuzzy Whisper ASR typo scanner
   - `translate/` — Multi-provider LLM engine (OpenCode ACP, Antigravity ACP, Codex App-Server, Gemini, OpenAI, Groq, OpenRouter, Ollama, Custom), scene batching, TM cache (`cache.rs`), token estimator, and Stage-2 1-shot AI Entity Scout (`entity_scout.rs`)
   - `subtitle/` — 9-format I/O (`.srt`, `.ass`, `.vtt`, `.sbv`, `.ttml`, `.csv`, `.txt`, `.json`), `.ASS` style engine & template export/import (`ass_style.rs`, `ass_writer.rs`), industry word-limit wrapping (`wrap.rs`)
   - `edit/` — FFmpeg hardware burn-in (`VAAPI H.264/HEVC`, `libx264`), platform presets (`16:9`, `1080p`, `9:16 Reels`, `720p`), `-14 LUFS`, intro/outro concat, multi-logo & moving mosaic mask filtergraphs, audio cross-correlation Auto-Sync, Netflix QC, word-diff Compare & Merge, and Memory-aware Episode Consistency Auditor (`audit.rs`)
   - `downloads.rs` & `ytdl.rs` — Streaming HTTP downloads with progress/cancel, portable FFmpeg suite, YouTube/direct URL importer

2. **`crates/cinesub-desktop`** (`bin/cinesub-studio`)
   - `state/` is cleanly split by domain:
     - `mod.rs`, `types.rs`, `poll.rs`, `project.rs`, `playback.rs`, `jobs.rs`, `ai_jobs.rs`, `batch_jobs.rs`, `edit_tools.rs`, `overlays.rs`, `video_export.rs`
     - `dashboard_ops.rs` — Notifications, dedicated `thumb_rx` thumbnails, 5-stage Full Auto pipeline, Batch Queue live controls
     - `studio_ops.rs` — Bulk cue actions + `AI Fix Sel`, inline find/jump, volume, Auto-Sync, shot-cut nav, QC jump, per-series replace rules
     - `media_ops.rs` — `.ASS` presets & templates, multi-logo layer controls + `extra_logo_pixels`, logo presets, mask keyframes, 10s test clip render
     - `glossary_ops.rs` — Missing-only translation, TM inspector & phrase locking, Living Series Memory & 2-stage Entity Scout, Custom Bibles CRUD
     - `system_ops.rs` — Recommended pack installer, model delete, desktop launcher installer, `.cinesubprofile` export/import
   - `ui/`, `ui_pages/`, `ui_tools/`, `ui_settings/` — 13 commercial tabs, 9 Studio layouts, interactive WYSIWYG canvas, and global/page-aware shortcuts (`shortcuts.rs`).

3. **`crates/cinesub-cli`** (`bin/cinesub-cli`)
   - Headless CLI frontend sharing `cinesub-core`.

---

## Build, Test & Visual Verification Rules

- **GitHub Remote & Auto-Push Rule (MANDATORY):**
  - Remote `origin` is `git@github.com:saadkhan2003/CineSub_Studio.git` (`main` branch).
  - After every verified code change, commit cleanly and push to `origin main` so GitHub is always up to date!
- **Build cache:** `.cargo/config.toml` points `target-dir` to `/home/saad/.cache/cinesub-studio-target` (fast incremental + `rust-lld`).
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
  /home/saad/Projects/cinesub-studio/bin/cinesub-studio --snap /tmp/snap.png --scene <scene> --size 1440x900
  ```
  Available scenes include: `dashboard`, `layout_classic`, `queue`, `page_assa`, `page_logo`, `page_burn`, `page_sync`, `page_edit_qc`, `page_compare`, `translator`, `glossaries`, `page_downloads`, `settings`.

## Rune UI Notes
- `ui::rgba(r, g, b, a)` expects `a: f32` in `0.0..=1.0`.
- Render `rune::Pixels` via `el().pixels_fit(px, SurfaceFit::Fill)`.
- Keep all modules small and single-responsibility; avoid monolithic state or UI files.
