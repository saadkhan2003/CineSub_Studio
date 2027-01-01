use super::{BgMessage, JobStatus, State};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use vellum_core::glossary::SeriesPreset;
use vellum_core::subtitle::{
    OutputFormat, write_outputs_with_wrap, write_translated_srt_with_wrap,
};
use vellum_core::translate::{
    ProofreadScope, ProviderPreset, TranslateConfig, fix_single_cue_with_ai,
    polish_translated_segments_with_status, proofread_and_translate_segments,
    proofread_original_segments_with_status, translate_segments_with_status,
};

impl State {
    pub(super) fn build_translate_config(&self, series: SeriesPreset) -> TranslateConfig {
        let ep_title = {
            let raw = self.input_path.text.trim();
            if raw.is_empty() {
                String::new()
            } else {
                Path::new(raw)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or(raw)
                    .to_string()
            }
        };
        let mut custom_gloss = self.custom_glossary.text.clone();
        let mut ep_notes = self.episode_notes.text.clone();
        if let Some(ref cid) = self.active_custom_bible {
            if let Some(cb) = self.custom_bibles.iter().find(|b| &b.id == cid) {
                if !cb.bible_text.trim().is_empty() {
                    if !ep_notes.trim().is_empty() {
                        ep_notes.push('\n');
                    }
                    ep_notes.push_str(&cb.bible_text);
                }
                if !cb.custom_terms.trim().is_empty() && custom_gloss.trim().is_empty() {
                    custom_gloss = cb.custom_terms.clone();
                }
            }
        }
        TranslateConfig {
            endpoint: self.api_endpoint.text.trim().to_string(),
            api_key: self.api_key.text.trim().to_string(),
            model: self.api_model.text.trim().to_string(),
            source_lang: self.settings.source_lang,
            target: self.settings.target_lang,
            genre: self.settings.genre_tone,
            series,
            batch_size: self.settings.translate_batch_size,
            single_line_chars: self
                .settings
                .ass_style
                .single_line
                .then_some(self.settings.max_wrap_chars),
            custom_glossary: custom_gloss,
            episode_title: ep_title,
            episode_notes: ep_notes,
        }
    }

    pub fn cancel_ai_job(&mut self) {
        if let Some(ref flag) = self.ai_cancel {
            flag.store(true, Ordering::Relaxed);
        }
        // Immediately detach the channel and unlock UI controls (<1ms);
        // the background ACP/Codex child killer terminates the process within ~40ms.
        self.ai_cancel = None;
        self.ai_running = false;
        self.scout_running = false;
        self.multilang_running = false;
        self.cue_ai_running = false;
        self.cue_ai_target_idx = None;
        self.rx = None;
        self.status = JobStatus::Idle;
        self.toast = Some("AI job cancelled.".to_string());
    }

    /// Opens the Single-Cue AI Fix modal for the currently selected subtitle cue.
    pub fn open_single_cue_ai_modal(&mut self) {
        if self.segments.is_empty() {
            self.toast =
                Some("Load or transcribe subtitles first to fix a cue with AI.".to_string());
            return;
        }
        if self.selected_index.is_none() {
            if let Some(first_id) = self.segments.first().map(|seg| seg.index) {
                self.select_cue(first_id);
            }
        }
        self.sync_selected_editor_to_cue();
        self.cue_ai_open = true;
        // Auto-populate model browser so the user can pick any live model right inside the modal
        if self.discovered_models.is_empty() && !self.models_loading {
            self.fetch_provider_models();
        }
    }

    /// Returns the effective `(ProviderPreset, model_name, is_custom_override)` that will be used
    /// when running Single-Cue AI Fix (falls back automatically to your pre-default selected model!).
    pub fn effective_single_cue_ai_target(&self) -> (ProviderPreset, String, bool) {
        let prov = self
            .cue_ai_provider_override
            .unwrap_or(self.settings.provider);
        let custom_m = self.cue_ai_model_override.text.trim();
        let is_override = self.cue_ai_provider_override.is_some() || !custom_m.is_empty();
        let model = if !custom_m.is_empty() {
            custom_m.to_string()
        } else if self.cue_ai_provider_override.is_some() && prov != self.settings.provider {
            prov.default_model().to_string()
        } else {
            let def = self.api_model.text.trim();
            if def.is_empty() {
                self.settings.api_model.trim().to_string()
            } else {
                def.to_string()
            }
        };
        (prov, model, is_override)
    }

    /// Resets Single-Cue AI model/provider override back to the Studio's pre-default selected LLM.
    pub fn reset_single_cue_ai_model_to_default(&mut self) {
        self.cue_ai_provider_override = None;
        self.cue_ai_model_override.replace_text(String::new());
    }

    /// Promotes the currently overridden Single-Cue AI provider/model to become the Studio default.
    pub fn promote_single_cue_ai_model_as_default(&mut self) {
        let (prov, model, _) = self.effective_single_cue_ai_target();
        if prov != self.settings.provider {
            self.set_provider(prov);
        }
        if !model.is_empty() {
            self.api_model.replace_text(model.clone());
            self.settings.api_model = model.clone();
            self.settings_dirty = true;
        }
        self.reset_single_cue_ai_model_to_default();
        self.save_settings();
        self.toast = Some(format!(
            "Default LLM updated → {} · {}",
            prov.label(),
            model
        ));
    }

    /// Fixes or re-translates ONLY the currently selected subtitle cue with AI, using optional
    /// extra prompt instructions (from `quick_instruction` and/or `self.cue_ai_prompt`) and either
    /// your pre-default selected LLM model or a per-cue model override.
    pub fn start_single_cue_ai_fix(&mut self, quick_instruction: Option<&str>) {
        if self.is_running() {
            self.toast =
                Some("Wait for the current job to finish or click Stop first.".to_string());
            return;
        }
        if self.segments.is_empty() {
            self.toast = Some("No subtitles loaded to fix.".to_string());
            return;
        }
        self.sync_selected_editor_to_cue();
        self.sync_text_settings();
        let target_pos = self
            .selected_index
            .and_then(|sel| self.segments.iter().position(|seg| seg.index == sel))
            .unwrap_or(0)
            .min(self.segments.len() - 1);
        let target_cue_id = self.segments[target_pos].index;

        let (prov, model, _) = self.effective_single_cue_ai_target();
        let mut cfg = self.build_translate_config(self.series);
        if prov != self.settings.provider {
            cfg.endpoint = prov.default_endpoint().to_string();
        }
        if !model.trim().is_empty() {
            cfg.model = model.clone();
        }

        if prov.requires_api_key() && cfg.api_key.is_empty() {
            self.status = JobStatus::Error(format!(
                "Enter an API key for {} (or switch provider to Antigravity ACP / OpenCode ACP / Codex / Ollama).",
                prov.label()
            ));
            return;
        }

        // Combine optional quick-action instruction + user's optional extra prompt box
        let user_prompt = self.cue_ai_prompt.text.trim();
        let combined_prompt: Option<String> = match (
            quick_instruction.map(str::trim).filter(|s| !s.is_empty()),
            !user_prompt.is_empty(),
        ) {
            (Some(q), true) => Some(format!("{q}. Also: {user_prompt}")),
            (Some(q), false) => Some(q.to_string()),
            (None, true) => Some(user_prompt.to_string()),
            (None, false) => None,
        };

        let segs = self.segments.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        self.ai_cancel = Some(Arc::clone(&cancel));
        self.ai_running = true;
        self.cue_ai_running = true;
        self.cue_ai_target_idx = Some(target_cue_id);
        self.toast = Some(format!(
            "Fixing Cue #{target_cue_id:02} with {} ({})...",
            cfg.model,
            prov.label()
        ));
        self.status = JobStatus::Running {
            stage: format!("AI Fix Cue #{target_cue_id:02}..."),
            progress: 0.25,
            detail: format!("{} · {}", prov.label(), cfg.model),
        };

        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let waker = Arc::clone(&self.waker);
        let model_used = cfg.model.clone();

        std::thread::spawn(move || {
            let notify = || {
                if let Ok(g) = waker.lock() {
                    if let Some(f) = g.as_ref() {
                        f();
                    }
                }
            };
            let tx_st = tx.clone();
            let res = fix_single_cue_with_ai(
                &segs,
                target_pos,
                combined_prompt.as_deref(),
                &cfg,
                Some(cancel.as_ref()),
                |msg| {
                    let _ = tx_st.send(BgMessage::AiStreamStatus(msg.to_string()));
                    notify();
                },
            );
            match res {
                Ok((translation, prompt_tokens, completion_tokens)) => {
                    let _ = tx.send(BgMessage::SingleCueAiDone {
                        index: target_cue_id,
                        translation,
                        model: model_used,
                        prompt_tokens,
                        completion_tokens,
                    });
                }
                Err(e) => {
                    let _ = tx.send(BgMessage::SingleCueAiFailed(format!("{e:#}")));
                }
            }
            notify();
        });
    }

    pub fn start_translation(&mut self) {
        if self.is_running() {
            return;
        }
        if self.segments.is_empty() {
            self.status = JobStatus::Error(
                "Transcribe an episode or open an .SRT file before translating.".to_string(),
            );
            return;
        }
        self.sync_selected_editor_to_cue();
        self.sync_text_settings();

        let cfg = self.build_translate_config(self.series);
        if self.settings.provider.requires_api_key() && cfg.api_key.is_empty() {
            self.status = JobStatus::Error(format!(
                "Enter an API key for {} (or switch provider to Codex CLI (Plus) / Ollama Local).",
                self.settings.provider.label()
            ));
            return;
        }

        self.push_undo(&format!("AI Translate → {}", cfg.target.short_label()));
        let segs = self.segments.clone();
        let save_input = (!self.input_path.text.trim().is_empty())
            .then(|| PathBuf::from(self.input_path.text.trim()));
        let output_dir = save_input
            .as_deref()
            .and_then(|anchor| super::export_folder::create_dir(anchor, "translated").ok());
        let base_out = output_dir
            .as_ref()
            .zip(save_input.as_deref())
            .map(|(directory, anchor)| super::export_folder::base_in(directory.path(), anchor));
        let bilingual = self.settings.bilingual_export;
        let wrap = self.settings.max_wrap_chars;

        let cancel = Arc::new(AtomicBool::new(false));
        self.ai_cancel = Some(Arc::clone(&cancel));
        self.ai_running = true;
        self.toast = None;
        self.status = JobStatus::Running {
            stage: format!("Translating into {}...", cfg.target.display_name()),
            progress: 0.05,
            detail: format!(
                "{} · {} ({} cues · episode context ON)",
                self.settings.provider.label(),
                cfg.model,
                segs.len()
            ),
        };

        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let waker = Arc::clone(&self.waker);

        std::thread::spawn(move || {
            let notify = || {
                if let Ok(g) = waker.lock() {
                    if let Some(ref w) = *g {
                        w();
                    }
                }
            };

            let res = translate_segments_with_status(
                &segs,
                &cfg,
                Some(cancel.as_ref()),
                |done, total, batch| {
                    let _ = tx.send(BgMessage::TranslateBatch {
                        done,
                        total,
                        pairs: batch.to_vec(),
                    });
                    notify();
                },
                |status_msg| {
                    let _ = tx.send(BgMessage::AiStreamStatus(status_msg.to_string()));
                    notify();
                },
            );

            match res {
                Ok(all_pairs) => {
                    let mut merged = segs;
                    for (idx, tr) in &all_pairs {
                        if let Some(s) = merged.iter_mut().find(|x| x.index == *idx) {
                            s.translation = Some(tr.clone());
                        }
                    }
                    let saved = base_out.and_then(|base| {
                        write_translated_srt_with_wrap(
                            &merged,
                            &base,
                            cfg.target.code(),
                            bilingual,
                            wrap,
                        )
                        .ok()
                    });
                    if saved.is_some()
                        && let Some(directory) = output_dir
                    {
                        let _ = directory.keep();
                    }
                    let _ = tx.send(BgMessage::TranslateFinished {
                        lang: cfg.target,
                        count: all_pairs.len(),
                        saved,
                    });
                }
                Err(e) => {
                    let _ = tx.send(BgMessage::TranslateFailed(format!("{e:#}")));
                }
            }
            notify();
        });
    }

    /// Runs episode-wide AI proofreading/correction using the active provider (Codex CLI Plus, Ollama, Gemini, OpenAI, etc.)
    /// with sliding cross-batch episode context and active Series + Custom Glossary enforcement.
    pub fn start_ai_proofread(&mut self, scope: ProofreadScope) {
        if self.is_running() {
            return;
        }
        if self.segments.is_empty() {
            self.status = JobStatus::Error(
                "Transcribe an episode or open an .SRT file before running AI Proofread."
                    .to_string(),
            );
            return;
        }
        if scope == ProofreadScope::Translation && !self.has_translations() {
            self.status = JobStatus::Error(
                "Translate the episode first (or use 'Fix Original + Translate') before polishing translations.".to_string(),
            );
            return;
        }
        self.sync_selected_editor_to_cue();
        self.sync_text_settings();

        let cfg = self.build_translate_config(self.series);
        if self.settings.provider.requires_api_key() && cfg.api_key.is_empty() {
            self.status = JobStatus::Error(format!(
                "Enter an API key for {} (or switch provider to Codex CLI (Plus) / Ollama Local).",
                self.settings.provider.label()
            ));
            return;
        }

        self.push_undo(scope.label());
        let segs = self.segments.clone();
        let save_input = (!self.input_path.text.trim().is_empty())
            .then(|| PathBuf::from(self.input_path.text.trim()));
        let output_dir = save_input
            .as_deref()
            .and_then(|anchor| super::export_folder::create_dir(anchor, "proofread").ok());
        let base_out = output_dir
            .as_ref()
            .zip(save_input.as_deref())
            .map(|(directory, anchor)| super::export_folder::base_in(directory.path(), anchor));
        let bilingual = self.settings.bilingual_export;
        let wrap = self.settings.max_wrap_chars;
        let provider_label = self.settings.provider.label();

        let cancel = Arc::new(AtomicBool::new(false));
        self.ai_cancel = Some(Arc::clone(&cancel));
        self.ai_running = true;
        self.toast = None;
        self.status = JobStatus::Running {
            stage: format!("{}...", scope.label()),
            progress: 0.04,
            detail: format!(
                "{provider_label} · {} ({} cues · episode context + glossary ON)",
                cfg.model,
                segs.len()
            ),
        };

        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let waker = Arc::clone(&self.waker);

        std::thread::spawn(move || {
            let notify = || {
                if let Ok(g) = waker.lock() {
                    if let Some(ref w) = *g {
                        w();
                    }
                }
            };

            let mut working = segs;
            let mut original_changed = 0usize;
            let mut translated_count = 0usize;
            let mut saved_paths: Vec<PathBuf> = Vec::new();

            if scope == ProofreadScope::OriginalAndTranslate {
                match proofread_and_translate_segments(
                    &working,
                    &cfg,
                    Some(cancel.as_ref()),
                    |done, total, batch| {
                        let _ = tx.send(BgMessage::ProofreadCombinedBatch {
                            done,
                            total,
                            triples: batch.to_vec(),
                        });
                        notify();
                    },
                    |status_msg| {
                        let _ = tx.send(BgMessage::AiStreamStatus(status_msg.to_string()));
                        notify();
                    },
                ) {
                    Ok(triples) => {
                        for (idx, fixed_orig, tr) in triples {
                            if let Some(seg) = working.iter_mut().find(|x| x.index == idx) {
                                if !fixed_orig.is_empty() && seg.text != fixed_orig {
                                    seg.text = fixed_orig;
                                    original_changed += 1;
                                }
                                if !tr.is_empty() {
                                    seg.translation = Some(tr);
                                    translated_count += 1;
                                }
                            }
                        }
                        if let Some(ref base) = base_out {
                            if let Ok(files) =
                                write_outputs_with_wrap(&working, base, OutputFormat::Srt, wrap)
                            {
                                saved_paths.extend(files);
                            }
                            if let Ok(p) = write_translated_srt_with_wrap(
                                &working,
                                base,
                                cfg.target.code(),
                                bilingual,
                                wrap,
                            ) {
                                saved_paths.push(p);
                            }
                        }
                    }
                    Err(e) => {
                        let _ = tx.send(BgMessage::ProofreadFailed(format!("{e:#}")));
                        notify();
                        return;
                    }
                }
            } else if scope == ProofreadScope::Original {
                match proofread_original_segments_with_status(
                    &working,
                    &cfg,
                    Some(cancel.as_ref()),
                    |done, total, batch| {
                        let _ = tx.send(BgMessage::ProofreadOriginalBatch {
                            done,
                            total,
                            pairs: batch.to_vec(),
                            two_stage: false,
                        });
                        notify();
                    },
                    |status_msg| {
                        let _ = tx.send(BgMessage::AiStreamStatus(status_msg.to_string()));
                        notify();
                    },
                ) {
                    Ok(pairs) => {
                        for (idx, fixed_text) in pairs {
                            if let Some(seg) = working.iter_mut().find(|x| x.index == idx) {
                                if seg.text != fixed_text {
                                    seg.text = fixed_text;
                                    original_changed += 1;
                                }
                            }
                        }
                        if let Some(ref base) = base_out {
                            if let Ok(files) =
                                write_outputs_with_wrap(&working, base, OutputFormat::Srt, wrap)
                            {
                                saved_paths.extend(files);
                            }
                        }
                    }
                    Err(e) => {
                        let _ = tx.send(BgMessage::ProofreadFailed(format!("{e:#}")));
                        notify();
                        return;
                    }
                }
            } else if scope == ProofreadScope::Translation {
                match polish_translated_segments_with_status(
                    &working,
                    &cfg,
                    Some(cancel.as_ref()),
                    |done, total, batch| {
                        let _ = tx.send(BgMessage::TranslateBatch {
                            done,
                            total,
                            pairs: batch.to_vec(),
                        });
                        notify();
                    },
                    |status_msg| {
                        let _ = tx.send(BgMessage::AiStreamStatus(status_msg.to_string()));
                        notify();
                    },
                ) {
                    Ok(pairs) => {
                        for (idx, tr) in pairs {
                            if let Some(seg) = working.iter_mut().find(|x| x.index == idx) {
                                if seg.translation.as_deref() != Some(tr.as_str()) {
                                    translated_count += 1;
                                }
                                seg.translation = Some(tr);
                            }
                        }
                        if let Some(ref base) = base_out {
                            if let Ok(p) = write_translated_srt_with_wrap(
                                &working,
                                base,
                                cfg.target.code(),
                                bilingual,
                                wrap,
                            ) {
                                saved_paths.push(p);
                            }
                        }
                    }
                    Err(e) => {
                        let _ = tx.send(BgMessage::ProofreadFailed(format!("{e:#}")));
                        notify();
                        return;
                    }
                }
            }

            if !saved_paths.is_empty()
                && let Some(directory) = output_dir
            {
                let _ = directory.keep();
            }
            let _ = tx.send(BgMessage::ProofreadFinished {
                scope,
                original_changed,
                translated_count,
                saved: saved_paths,
            });
            notify();
        });
    }
}
