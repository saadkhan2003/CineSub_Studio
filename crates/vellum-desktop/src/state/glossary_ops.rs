use super::types::{pick_dialog, save_dialog};
use super::{BgMessage, JobStatus, State};
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, mpsc};
use vellum_core::glossary::{
    CustomSeriesBible, export_bible_json, extract_candidate_names, import_bible_json,
    save_custom_bibles,
};
use vellum_core::series_memory::{LearnedEntity, SeriesMemory, scout_episode_candidates};
use vellum_core::translate::{
    TranslationMemory, resolve_entities_with_grounding, translate_segments_with_status,
};

impl State {
    // ─── Tab 10: Translate Missing Only & Translation Memory Inspector ───────

    pub fn missing_translation_count(&self) -> usize {
        self.segments
            .iter()
            .filter(|s| {
                s.translation
                    .as_deref()
                    .map(str::trim)
                    .unwrap_or("")
                    .is_empty()
            })
            .count()
    }

    pub fn start_translate_missing_only(&mut self) {
        if self.is_running() {
            return;
        }
        let missing: Vec<_> = self
            .segments
            .iter()
            .filter(|s| {
                s.translation
                    .as_deref()
                    .map(str::trim)
                    .unwrap_or("")
                    .is_empty()
            })
            .cloned()
            .collect();
        if missing.is_empty() {
            self.toast = Some("All cues are already translated ✓".into());
            return;
        }
        self.sync_selected_editor_to_cue();
        self.sync_text_settings();

        let cfg = self.build_translate_config(self.series);
        let target_lang = cfg.target;
        let total = missing.len();
        self.ai_running = true;
        let cancel_flag = Arc::new(AtomicBool::new(false));
        self.ai_cancel = Some(Arc::clone(&cancel_flag));
        self.status = JobStatus::Running {
            stage: format!(
                "Translating {total} Missing Cues → {}...",
                target_lang.short_label()
            ),
            progress: 0.05,
            detail: format!("Skipping already-translated lines · {}", cfg.model),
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
                &missing,
                &cfg,
                Some(cancel_flag.as_ref()),
                |done, tot, pairs| {
                    let _ = tx.send(BgMessage::TranslateBatch {
                        done,
                        total: tot,
                        pairs: pairs.to_vec(),
                    });
                    notify();
                },
                |msg| {
                    let _ = tx.send(BgMessage::AiStreamStatus(msg.to_string()));
                    notify();
                },
            );
            match res {
                Ok(translated) => {
                    let _ = tx.send(BgMessage::TranslateFinished {
                        lang: target_lang,
                        count: translated.len(),
                        saved: None,
                    });
                }
                Err(e) => {
                    let _ = tx.send(BgMessage::TranslateFailed(format!("{e:#}")));
                }
            }
            notify();
        });
    }

    pub fn refresh_tm_inspector(&mut self) {
        let tm = TranslationMemory::load();
        self.tm_total_count = tm.len();
        self.tm_entries = tm.list_entries(&self.tm_search.text, 60);
    }

    pub fn add_locked_tm_entry(&mut self) {
        let src = self.tm_add_src.text.trim().to_string();
        let dst = self.tm_add_dst.text.trim().to_string();
        if src.is_empty() || dst.is_empty() {
            self.toast = Some("Enter both source phrase and target translation.".into());
            return;
        }
        let mut tm = TranslationMemory::load();
        tm.put_manual(self.series, self.settings.target_lang, false, &src, &dst);
        self.tm_add_src.replace_text(String::new());
        self.tm_add_dst.replace_text(String::new());
        self.refresh_tm_inspector();
        self.toast = Some(format!(
            "Locked phrase in Translation Memory: {src} => {dst}"
        ));
    }

    pub fn remove_tm_entry(&mut self, key: &str) {
        let mut tm = TranslationMemory::load();
        if tm.remove_entry(key) {
            self.tm_total_count = tm.len();
            self.tm_entries = tm.list_entries(&self.tm_search.text, 60);
            self.toast = Some("Removed cached phrase from Translation Memory.".into());
        }
    }

    pub fn clear_tm_cache(&mut self) {
        let mut tm = TranslationMemory::load();
        let n = tm.clear_all();
        self.tm_total_count = 0;
        self.tm_entries.clear();
        self.toast = Some(format!(
            "Cleared {n} cached phrases from Translation Memory."
        ));
    }

    // ─── Tab 11: Living Series Memory & 2-Stage AI Entity Scout ──────────────

    pub fn reload_series_memory(&mut self) {
        let slug = self
            .active_custom_bible
            .as_deref()
            .unwrap_or_else(|| self.series.cli_slug());
        self.series_memory = SeriesMemory::load_for_series(slug);
    }

    /// Builds the combined Whisper `initial_prompt` from the active series preset or custom
    /// bible, custom glossary terms, and Living Series Memory for external transcribers.
    pub fn whisper_initial_prompt_text(&self) -> Option<String> {
        let custom_prompt = self.active_custom_bible.as_ref().and_then(|id| {
            let text = self
                .custom_bibles
                .iter()
                .find(|bible| &bible.id == id)
                .map(|bible| bible.whisper_prompt.as_str())
                .unwrap_or_default();
            (!text.trim().is_empty()).then_some(text)
        });
        let custom_terms = self.custom_glossary.text.trim();
        let mem_additions = self.series_memory.whisper_prompt_additions();
        vellum_core::glossary::build_initial_prompt_with_options(
            self.series,
            custom_prompt,
            None,
            (!custom_terms.is_empty()).then_some(custom_terms),
            (!mem_additions.is_empty()).then_some(mem_additions.as_str()),
        )
        .ok()
        .flatten()
    }

    fn active_bible_text_for_scout(&self) -> String {
        if let Some(ref id) = self.active_custom_bible {
            self.custom_bibles
                .iter()
                .find(|b| &b.id == id)
                .map(|b| b.bible_text.clone())
                .unwrap_or_default()
        } else {
            self.series
                .llm_context_bible(self.settings.target_lang.code())
        }
    }

    /// Stage 1 (Instant Zero-Token Scan): scans active episode transcript + pasted synopsis/cast
    /// for unknown character names, forts, cities, titles, and fuzzy Whisper ASR misspellings!
    pub fn run_local_entity_scout(&mut self) -> usize {
        self.reload_series_memory();
        let texts: Vec<&str> = self.segments.iter().map(|s| s.text.as_str()).collect();
        let syn = self.synopsis_input.text.clone();
        if texts.is_empty() && syn.trim().is_empty() {
            self.toast = Some(
                "Load an episode or paste an episode cast/summary first to scan for new names."
                    .into(),
            );
            return 0;
        }
        let bible = self.active_bible_text_for_scout();
        self.scouted_candidates = scout_episode_candidates(
            &texts,
            &syn,
            self.series,
            &bible,
            &self.custom_glossary.text,
            &self.series_memory,
        );
        let n = self.scouted_candidates.len();
        let typos = self
            .scouted_candidates
            .iter()
            .filter(|c| c.fuzzy_match_known.is_some())
            .count();
        self.toast = Some(if n == 0 {
            "All names & places in this episode are already covered in the Series Bible & Memory ✓"
                .into()
        } else {
            format!(
                "Found {n} new name/place candidate(s) ({typos} possible Whisper ASR typo(s)) — click '✨ AI Resolve'!"
            )
        });
        n
    }

    /// Stage 2 (1-Shot Cheap AI Resolver): sends discovered unknown names + 1 sample dialogue line
    /// each (~300 tokens total) to the active LLM to resolve canonical Turkish, Urdu Nastaleeq,
    /// English, gender, and role note!
    pub fn start_ai_entity_scout(&mut self) {
        if self.is_running() || self.scout_running {
            return;
        }
        let count = self.run_local_entity_scout();
        if count == 0 {
            return;
        }
        self.sync_text_settings();
        let candidates = self.scouted_candidates.clone();
        let cfg = self.build_translate_config(self.series);
        let synopsis = self.synopsis_input.text.clone();
        let web_grounding = self.scout_web_grounding;
        let cancel_flag = Arc::new(AtomicBool::new(false));
        self.ai_cancel = Some(Arc::clone(&cancel_flag));
        self.scout_running = true;
        self.ai_running = true;
        self.status = JobStatus::Running {
            stage: format!("AI Entity Scout · Resolving {count} new name(s)..."),
            progress: 0.25,
            detail: if web_grounding {
                format!("Web Grounding + 1-shot AI via {}", cfg.model)
            } else {
                format!("1-shot low-token discovery via {}", cfg.model)
            },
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
            let res = resolve_entities_with_grounding(
                &candidates,
                &cfg,
                &synopsis,
                web_grounding,
                Some(cancel_flag.as_ref()),
                |msg| {
                    let _ = tx.send(BgMessage::AiStreamStatus(msg.to_string()));
                    notify();
                },
            );
            match res {
                Ok(entities) => {
                    let _ = tx.send(BgMessage::EntityScoutDone(entities));
                }
                Err(e) => {
                    let _ = tx.send(BgMessage::EntityScoutFailed(format!("{e:#}")));
                }
            }
            notify();
        });
    }

    /// Fetches official cast names & synopsis from TVmaze + EN & Source Wikipedia in parallel (zero API key!).
    pub fn start_online_cast_fetch(&mut self) {
        if self.cast_fetch_running {
            return;
        }
        let query = if self.cast_query_input.text.trim().is_empty() {
            self.series.display_name().to_string()
        } else {
            self.cast_query_input.text.trim().to_string()
        };
        let sec_wiki = if self.series.is_turkish_historical() {
            "tr".to_string()
        } else {
            self.settings.source_lang.wiki_subdomain().to_string()
        };
        let cancel_flag = Arc::new(AtomicBool::new(false));
        self.cast_fetch_cancel = Some(Arc::clone(&cancel_flag));
        self.cast_fetch_running = true;
        self.toast = Some(format!(
            "Fetching official cast & synopsis for \"{query}\"..."
        ));
        let (tx, rx) = mpsc::channel();
        self.cast_fetch_rx = Some(rx);
        let waker = Arc::clone(&self.waker);
        std::thread::spawn(move || {
            let res = vellum_core::entity_grounding::fetch_official_cast_and_synopsis_for_lang(
                &query,
                &sec_wiki,
                Some(cancel_flag.as_ref()),
            );
            match res {
                Ok(ctx) => {
                    let _ = tx.send(BgMessage::CastFetchDone(ctx));
                }
                Err(e) => {
                    let _ = tx.send(BgMessage::CastFetchFailed(format!("{e:#}")));
                }
            }
            if let Ok(g) = waker.lock() {
                if let Some(ref w) = *g {
                    w();
                }
            }
        });
    }

    /// Immediately cancels an active official cast fetch (<1ms UI unlock).
    pub fn cancel_online_cast_fetch(&mut self) {
        if let Some(ref flag) = self.cast_fetch_cancel {
            flag.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        self.cast_fetch_cancel = None;
        self.cast_fetch_running = false;
        self.cast_fetch_rx = None;
        self.toast = Some("Cast fetch cancelled.".into());
    }

    /// Reads sibling `.description` (from yt-dlp) or embedded MP4/MKV metadata tags into Synopsis Hint.
    pub fn load_video_description_hint(&mut self) {
        let raw = self.input_path.text.trim().to_string();
        if raw.is_empty() {
            self.toast = Some("Open a video or episode file first.".into());
            return;
        }
        let p = std::path::PathBuf::from(raw);
        if let Some(desc) = vellum_core::entity_grounding::extract_media_metadata_hint(&p) {
            self.synopsis_input.replace_text(desc);
            let _ = self.run_local_entity_scout();
            self.toast = Some("Loaded episode description from video metadata ✓".into());
        } else {
            self.toast = Some(
                "No .description sidecar or embedded synopsis tag found for this video.".into(),
            );
        }
    }

    pub fn verify_learned_entity(&mut self, canonical_tr: &str) {
        if self.series_memory.verify_entity(canonical_tr) {
            let _ = self.series_memory.save();
            self.toast = Some(format!("Verified & locked '{canonical_tr}' ✓"));
        }
    }

    pub fn approve_scouted_entity(&mut self, idx: usize, fix_transcript: bool) {
        if idx >= self.scouted_entities.len() {
            return;
        }
        let mut ent = self.scouted_entities.remove(idx);
        ent.needs_review = false;
        if ent.source_note.is_empty() || ent.source_note == "AI Inferred" {
            ent.source_note = "User Verified".to_string();
        }
        let name = ent.canonical_tr.clone();
        self.series_memory.upsert_entity(ent);
        let _ = self.series_memory.save();
        let fixed = if fix_transcript {
            let n = self.series_memory.apply_asr_alias_fixes(&mut self.segments);
            if n > 0 {
                self.dirty = true;
                self.mark_project_unsaved();
            }
            n
        } else {
            0
        };
        self.toast = Some(if fixed > 0 {
            format!("Learned '{name}' into Series Memory & fixed {fixed} cue(s) ✓")
        } else {
            format!("Learned '{name}' into Series Memory (active for Whisper + AI) ✓")
        });
    }

    pub fn approve_all_scouted_entities(&mut self, fix_transcript: bool) {
        if self.scouted_entities.is_empty() {
            return;
        }
        let count = self.scouted_entities.len();
        let drained: Vec<LearnedEntity> = std::mem::take(&mut self.scouted_entities);
        for ent in drained {
            self.series_memory.upsert_entity(ent);
        }
        let _ = self.series_memory.save();
        self.scouted_candidates.clear();
        let fixed = if fix_transcript && !self.segments.is_empty() {
            self.push_undo("Apply Learned Series Memory ASR Fixes");
            let n = self.series_memory.apply_asr_alias_fixes(&mut self.segments);
            if n > 0 {
                self.dirty = true;
                self.mark_project_unsaved();
            } else {
                self.undo_stack.pop();
            }
            n
        } else {
            0
        };
        self.toast = Some(if fixed > 0 {
            format!("Saved {count} new entities to Series Memory & fixed {fixed} ASR typo cue(s) ✓")
        } else {
            format!("Saved {count} new entities to Living Series Memory (Whisper + AI updated) ✓")
        });
    }

    pub fn dismiss_scouted_entity(&mut self, idx: usize) {
        if idx < self.scouted_entities.len() {
            self.scouted_entities.remove(idx);
        }
    }

    pub fn remove_learned_entity(&mut self, canonical_tr: &str) {
        if self.series_memory.remove_entity(canonical_tr) {
            let _ = self.series_memory.save();
            self.toast = Some(format!("Removed '{canonical_tr}' from Series Memory."));
        }
    }

    pub fn apply_learned_asr_fixes_now(&mut self) {
        if self.segments.is_empty() {
            return;
        }
        self.push_undo("Fix Whisper ASR Names from Series Memory");
        let fixed = self.series_memory.apply_asr_alias_fixes(&mut self.segments);
        if fixed > 0 {
            self.dirty = true;
            self.mark_project_unsaved();
            self.toast = Some(format!("Corrected Whisper ASR typos in {fixed} cue(s) ✓"));
        } else {
            self.undo_stack.pop();
            self.toast = Some("No matching ASR misspellings found in current episode ✓".into());
        }
    }

    // ─── Custom Series Bibles CRUD ───────────────────────────────────────────

    pub fn create_custom_bible(&mut self, duplicate_active: bool) {
        let n = self.custom_bibles.len() + 1;
        let id = format!("custom-{n}-{}", std::process::id());
        let bible = if duplicate_active {
            CustomSeriesBible {
                id: id.clone(),
                name: format!("{} (Custom)", self.series.display_name()),
                whisper_prompt: self.series.initial_prompt().unwrap_or("").to_string(),
                bible_text: self
                    .series
                    .llm_context_bible(self.settings.target_lang.code()),
                custom_terms: self.custom_glossary.text.clone(),
            }
        } else {
            CustomSeriesBible {
                id: id.clone(),
                name: format!("Custom Series {n}"),
                ..CustomSeriesBible::default()
            }
        };
        self.custom_bibles.push(bible);
        let _ = save_custom_bibles(&self.custom_bibles);
        self.select_custom_bible(Some(id));
        self.toast = Some("Created editable Custom Series Bible.".into());
    }

    pub fn select_custom_bible(&mut self, id: Option<String>) {
        self.active_custom_bible = id.clone();
        if let Some(ref target_id) = id {
            if let Some(b) = self.custom_bibles.iter().find(|x| &x.id == target_id) {
                self.bible_name_input.replace_text(b.name.clone());
                self.bible_prompt_input
                    .replace_text(b.whisper_prompt.clone());
                self.bible_body_input.replace_text(b.bible_text.clone());
                if !b.custom_terms.trim().is_empty() {
                    self.custom_glossary.replace_text(b.custom_terms.clone());
                }
            }
        }
        self.reload_series_memory();
    }

    pub fn save_active_custom_bible(&mut self) {
        let Some(ref id) = self.active_custom_bible.clone() else {
            return;
        };
        if let Some(b) = self.custom_bibles.iter_mut().find(|x| &x.id == id) {
            let nm = self.bible_name_input.text.trim();
            if !nm.is_empty() {
                b.name = nm.to_string();
            }
            b.whisper_prompt = self.bible_prompt_input.text.clone();
            b.bible_text = self.bible_body_input.text.clone();
            b.custom_terms = self.custom_glossary.text.clone();
        }
        match save_custom_bibles(&self.custom_bibles) {
            Ok(()) => self.toast = Some("Saved Custom Series Bible ✓".into()),
            Err(e) => self.toast = Some(format!("Save failed: {e}")),
        }
    }

    pub fn delete_active_custom_bible(&mut self) {
        let Some(ref id) = self.active_custom_bible.clone() else {
            return;
        };
        self.custom_bibles.retain(|b| &b.id != id);
        self.active_custom_bible = None;
        let _ = save_custom_bibles(&self.custom_bibles);
        self.reload_series_memory();
        self.toast = Some("Deleted Custom Series Bible.".into());
    }

    pub fn pick_export_bible(&mut self) {
        if self.rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let waker = Arc::clone(&self.waker);
        std::thread::spawn(move || {
            let picked = save_dialog("Export Series Bible JSON", "series-bible.json", &["*.json"]);
            let _ = tx.send(BgMessage::PickedBibleExport(picked));
            if let Ok(g) = waker.lock() {
                if let Some(ref w) = *g {
                    w();
                }
            }
        });
    }

    pub fn pick_import_bible(&mut self) {
        if self.rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let waker = Arc::clone(&self.waker);
        std::thread::spawn(move || {
            let picked = pick_dialog("Import Series Bible JSON", false, &["JSON | *.json"])
                .into_iter()
                .next();
            let _ = tx.send(BgMessage::PickedBibleImport(picked));
            if let Ok(g) = waker.lock() {
                if let Some(ref w) = *g {
                    w();
                }
            }
        });
    }

    pub(super) fn finish_bible_export(&mut self, path: &Path) {
        let bible = if let Some(id) = self.active_custom_bible.clone() {
            self.save_active_custom_bible();
            self.custom_bibles
                .iter()
                .find(|b| b.id == id)
                .cloned()
                .unwrap_or_default()
        } else {
            CustomSeriesBible {
                id: self.series.cli_slug().to_string(),
                name: self.series.display_name().to_string(),
                whisper_prompt: self.series.initial_prompt().unwrap_or("").to_string(),
                bible_text: self
                    .series
                    .llm_context_bible(self.settings.target_lang.code()),
                custom_terms: self.custom_glossary.text.clone(),
            }
        };
        match export_bible_json(&bible, path) {
            Ok(()) => self.toast = Some(format!("Exported Series Bible to {}", path.display())),
            Err(e) => self.toast = Some(format!("Export failed: {e}")),
        }
    }

    pub(super) fn finish_bible_import(&mut self, path: &Path) {
        match import_bible_json(path) {
            Ok(mut b) => {
                if b.id.trim().is_empty() || self.custom_bibles.iter().any(|x| x.id == b.id) {
                    b.id = format!("imported-{}", self.custom_bibles.len() + 1);
                }
                let id = b.id.clone();
                let name = b.name.clone();
                self.custom_bibles.push(b);
                let _ = save_custom_bibles(&self.custom_bibles);
                self.select_custom_bible(Some(id));
                self.toast = Some(format!("Imported Series Bible: {name}"));
            }
            Err(e) => self.toast = Some(format!("Import failed: {e}")),
        }
    }

    pub fn extract_episode_candidate_names(&mut self) {
        if self.segments.is_empty() {
            self.toast = Some("Load or transcribe an episode first to scan for new names.".into());
            return;
        }
        let texts: Vec<&str> = self.segments.iter().map(|s| s.text.as_str()).collect();
        let active_bible = self.active_bible_text_for_scout();
        self.extracted_names =
            extract_candidate_names(&texts, &active_bible, &self.custom_glossary.text);
        self.toast = Some(if self.extracted_names.is_empty() {
            "All names in this episode are already covered in the Series Bible ✓".into()
        } else {
            format!(
                "Found {} candidate character/place name(s) — click any chip to add!",
                self.extracted_names.len()
            )
        });
    }

    pub fn add_candidate_name_to_custom(&mut self, name: &str) {
        let mut cur = self.custom_glossary.text.trim_end().to_string();
        if !cur.is_empty() {
            cur.push('\n');
        }
        cur.push_str(&format!("{name} => {name}"));
        self.custom_glossary.replace_text(cur);
        self.extracted_names.retain(|(n, _)| n != name);
        self.toast = Some(format!(
            "Added '{name}' to Custom Terms (edit target spelling)."
        ));
    }
}
