use super::types::{DialogKind, run_native_file_dialog};
use super::video_export::{VideoExportDestination, VideoExportKind};
use super::{BgMessage, HistoryEntry, JobStatus, NavPage, State};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use vellum_core::edit::{
    CasingMode, ConsistencyAuditReport, QcReport, SortCriteria, SubtitleStats, adjust_duration_ms,
    analyze_qc_with_limits, apply_duration_limits, apply_min_gap, apply_multiple_replace_script,
    audit_episode_consistency_with_memory, auto_fix_episode_consistency, bridge_gaps,
    change_casing, change_speed_percent, compute_stats_for_track, convert_framerate,
    detect_shot_changes, extract_embedded_subtitles, find_and_replace_regex, fix_common_errors,
    merge_same_text, merge_short_lines, recalculate_optimal_duration, remove_formatting_tags,
    remove_hearing_impaired, remux_soft_subtitles_to_path, restore_latest_backup, save_auto_backup,
    shift_timestamps, snap_to_shot_changes, sort_segments, split_long_cues,
    split_subtitle_at_index, two_point_sync, unbreak_lines,
};
use vellum_core::subtitle::{BurnTrackMode, TranscriptSegment};
use vellum_core::translate::normalize_urdu_subtitle;

impl State {
    // ─── Subtitle Edit Full A-to-Z Operations ──────────────────────────────────

    pub fn push_undo(&mut self, label: &str) {
        self.undo_stack.push(HistoryEntry {
            label: label.to_string(),
            segments: self.segments.clone(),
        });
        if self.undo_stack.len() > 100 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    pub fn undo(&mut self) {
        let Some(prev) = self.undo_stack.pop() else {
            self.toast = Some("Nothing to undo.".to_string());
            return;
        };
        let lbl = prev.label.clone();
        self.redo_stack.push(HistoryEntry {
            label: lbl.clone(),
            segments: self.segments.clone(),
        });
        self.segments = prev.segments;
        self.dirty = true;
        self.reselect_after_mutation();
        self.toast = Some(format!("Undid \"{lbl}\" ({} left)", self.undo_stack.len()));
    }

    pub fn redo(&mut self) {
        let Some(next) = self.redo_stack.pop() else {
            self.toast = Some("Nothing to redo.".to_string());
            return;
        };
        let lbl = next.label.clone();
        self.undo_stack.push(HistoryEntry {
            label: lbl.clone(),
            segments: self.segments.clone(),
        });
        self.segments = next.segments;
        self.dirty = true;
        self.reselect_after_mutation();
        self.toast = Some(format!("Redid \"{lbl}\" ({} left)", self.redo_stack.len()));
    }

    pub fn restore_history_step(&mut self, stack_idx: usize) {
        if stack_idx >= self.undo_stack.len() {
            return;
        }
        let target = self.undo_stack[stack_idx].clone();
        self.push_undo(&format!("Restore: {}", target.label));
        self.segments = target.segments;
        self.dirty = true;
        self.reselect_after_mutation();
        self.toast = Some(format!("Restored snapshot \"{}\".", target.label));
    }

    pub(super) fn reselect_after_mutation(&mut self) {
        if let Some(sel) = self.selected_index {
            if self.segments.iter().any(|s| s.index == sel) {
                self.select_cue(sel);
            } else if let Some(first) = self.segments.first().map(|s| s.index) {
                self.select_cue(first);
            } else {
                self.selected_index = None;
                self.cue_editor.replace_text("");
                self.translation_editor.replace_text("");
                self.actor_editor.replace_text("");
            }
        }
    }

    pub fn qc_report(&self) -> QcReport {
        let (cps, translated) = self.qc_track_limits();
        analyze_qc_with_limits(
            &self.segments,
            self.settings.max_wrap_chars,
            cps,
            translated,
        )
    }

    pub fn stats(&self) -> SubtitleStats {
        let (cps, translated) = self.qc_track_limits();
        compute_stats_for_track(
            &self.segments,
            self.settings.max_wrap_chars,
            cps,
            translated,
        )
    }

    fn qc_track_limits(&self) -> (f64, bool) {
        let translated = self.settings.burn_track_mode == BurnTrackMode::TranslatedOnly
            || self.segments.iter().all(|seg| seg.text.trim().is_empty());
        let cps = if translated {
            self.settings.target_lang.netflix_max_cps() + 0.5
        } else {
            20.5
        };
        (cps, translated)
    }

    pub fn consistency_audit(&self) -> ConsistencyAuditReport {
        audit_episode_consistency_with_memory(
            &self.segments,
            self.settings.target_lang,
            &self.custom_glossary.text,
            Some(&self.series_memory),
        )
    }

    pub fn apply_consistency_autofix(&mut self) {
        if self.segments.is_empty() {
            return;
        }
        self.sync_selected_editor_to_cue();
        self.push_undo("Consistency Auto-Fix All");
        let sum = auto_fix_episode_consistency(&mut self.segments, self.settings.target_lang);
        if sum.total() > 0 {
            self.dirty = true;
            self.reselect_after_mutation();
            self.mark_project_unsaved();
            self.toast = Some(format!(
                "Corrected {} script, {} music, {} glossary · removed {} recitation tags (Ctrl+Z to undo)",
                sum.urdu_script_fixed,
                sum.music_cues_fixed,
                sum.glossary_fixed,
                sum.recitation_tags_removed
            ));
        } else {
            self.undo_stack.pop();
            self.toast = Some("All auto-fixable consistency checks already pass ✓".to_string());
        }
    }

    pub fn jump_to_audit_cue(&mut self, cue_index: usize) {
        self.select_cue(cue_index);
        self.page = NavPage::Studio;
    }

    pub fn add_selected_ayah_reference(&mut self) {
        if self.is_running() {
            return;
        }
        self.sync_selected_editor_to_cue();
        let Some(index) = self.selected_index else {
            return;
        };
        let Some(pos) = self.segments.iter().position(|seg| seg.index == index) else {
            return;
        };
        let cue = &self.segments[pos];
        let translation = cue.translation.as_deref().unwrap_or("").trim();
        let Some(reference) = vellum_core::subtitle::quran::inspect_ayah(&cue.text, translation)
            .and_then(|detected| detected.reference())
        else {
            return;
        };
        let translated = !translation.is_empty()
            && (self.settings.burn_track_mode != BurnTrackMode::OriginalOnly
                || cue.text.trim().is_empty());
        let body = cue.review_text(translated);
        if vellum_core::subtitle::quran::strip_ayah_citation(body) != body {
            return;
        }
        let updated = format!("{body}{}", reference.caption_suffix());
        self.push_undo("Add Qur’an reference");
        if translated {
            self.segments[pos].translation = Some(updated);
        } else {
            self.segments[pos].text = updated;
        }
        self.select_cue_no_seek(index);
        self.mark_project_unsaved();
    }

    /// Runs 100% local Rust YIN/CMNDF vocal pitch (F0) analysis on the loaded video/vocals
    /// to automatically tag Male `(M)` (~85–165 Hz) vs Female `(F)` (~180–300 Hz) speakers
    /// across all dialogue cues for accurate Urdu/Arabic verb gender translation.
    pub fn start_voice_gender_detection(&mut self, overwrite_existing: bool) {
        if self.is_running() {
            self.toast = Some("Wait for the current task to finish first.".to_string());
            return;
        }
        let raw = self.input_path.text.trim().to_string();
        if raw.is_empty() || !Path::new(&raw).exists() {
            self.toast =
                Some("Load a video or audio file first to detect voice pitch.".to_string());
            return;
        }
        if self.segments.is_empty() {
            self.toast =
                Some("Transcribe or load subtitles before detecting voice genders.".to_string());
            return;
        }
        self.sync_selected_editor_to_cue();
        let media_path = PathBuf::from(raw);
        let segs = self.segments.clone();
        self.status = JobStatus::Running {
            stage: "Detecting ♂/♀ Voice Pitch (Local DSP)...".to_string(),
            progress: 0.20,
            detail: format!("Analyzing F0 vocal pitch across {} cues...", segs.len()),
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
            let msg = match vellum_core::speaker::detect_voice_genders_for_segments(
                &media_path,
                &segs,
                overwrite_existing,
            ) {
                Ok((updates, report)) => BgMessage::VoiceGenderDone { updates, report },
                Err(e) => BgMessage::VoiceGenderFailed(format!("{e:#}")),
            };
            let _ = tx.send(msg);
            notify();
        });
    }

    /// Scans decoded waveform peaks (<2ms) for uncovered audio gaps (>= 1.8s) with active speech/audio energy.
    pub fn missing_speech_gaps(&self) -> Vec<vellum_core::transcribe::MissingSpeechGap> {
        let dur_s = self.effective_duration_s();
        vellum_core::transcribe::detect_missing_speech_gaps(
            &self.waveform_peaks,
            dur_s,
            &self.segments,
            1800,
        )
    }

    /// Jumps to Studio, highlights the uncovered audio gap on the GPU waveform, and seeks the video playhead there.
    pub fn focus_missing_gap_in_studio(&mut self, start_ms: i64, end_ms: i64) {
        let a = (start_ms.max(0) as f64) / 1000.0;
        let b = (end_ms.max(start_ms + 500) as f64) / 1000.0;
        self.waveform_selection = Some((a, b));
        self.seek_player_seconds(a);
        self.center_waveform_on(a);
        self.page = NavPage::Studio;
        self.toast = Some(format!(
            "Selected gap {:.2}s → {:.2}s — press P to listen or ⇧T to Rescue Transcribe",
            a, b
        ));
    }

    /// Re-scans the loaded waveform and reports uncovered audio gaps as a toast (non-destructive).
    pub fn scan_missing_speech_gaps(&mut self) {
        let raw = self.input_path.text.trim();
        if raw.is_empty() || self.waveform_peaks.is_empty() {
            self.toast = Some(
                "Load a video/audio file first so waveform peaks are available to scan."
                    .to_string(),
            );
            return;
        }
        let gaps = self.missing_speech_gaps();
        if gaps.is_empty() {
            self.toast = Some(
                "Find Missing Speech: no uncovered speech gaps detected on waveform ✓".to_string(),
            );
        } else {
            let total_s: f64 = gaps.iter().map(|g| g.duration_s()).sum();
            self.toast = Some(format!(
                "Find Missing Speech: {} uncovered gap(s) · {:.1}s of un-subtitled audio — click Listen / Rescue in the list",
                gaps.len(),
                total_s
            ));
        }
    }

    /// High-Sensitivity Whisper Rescue on the active cyan waveform selection (or ±2.5s around playhead if none).
    pub fn start_rescue_transcribe_selection(&mut self) {
        let region_ms = if let Some((a, b)) = self.waveform_selection {
            let lo = a.min(b).max(0.0);
            let hi = a.max(b);
            if hi - lo >= 0.4 {
                ((lo * 1000.0).round() as i64, (hi * 1000.0).round() as i64)
            } else {
                let s = (self.player_time_s - 2.5).max(0.0);
                let e = (self.player_time_s + 2.5).max(s + 1.0);
                ((s * 1000.0).round() as i64, (e * 1000.0).round() as i64)
            }
        } else {
            let s = (self.player_time_s - 2.5).max(0.0);
            let e = (self.player_time_s + 2.5).max(s + 1.0);
            ((s * 1000.0).round() as i64, (e * 1000.0).round() as i64)
        };
        self.start_rescue_transcribe_regions(vec![region_ms], "Selection");
    }

    /// Toggles optional on-the-fly Kim_Vocal_2 vocal separation before Whisper rescue.
    pub fn toggle_rescue_vocal_split(&mut self) {
        if self.rescue_vocal_split {
            self.rescue_vocal_split = false;
            self.toast = Some(
                "Vocal Split OFF — rescue uses the video's audio directly (or a saved _vocals stem)."
                    .to_string(),
            );
            return;
        }
        let model = self
            .settings
            .resolve_model_path(&self.project_root, &self.settings.vocal_model_path);
        if !model.is_file() {
            self.rescue_vocal_split = false;
            self.toast = Some(format!(
                "Vocal Split model missing at {} — download it from Downloads & Setup first.",
                model.display()
            ));
            return;
        }
        self.rescue_vocal_split = true;
        self.toast = Some(
            "Vocal Split ON — Kim_Vocal_2 isolates speech from music/drums on each rescued slice (slower, higher recall)."
                .to_string(),
        );
    }

    /// High-Sensitivity Whisper Rescue across ALL detected missing speech gaps using ONE model load!
    pub fn start_rescue_all_missing_gaps(&mut self) {
        let raw = self.input_path.text.trim();
        if raw.is_empty() || self.waveform_peaks.is_empty() {
            self.toast = Some(
                "Load a video or audio file first so waveform peaks are available to scan."
                    .to_string(),
            );
            return;
        }
        let gaps = self.missing_speech_gaps();
        if gaps.is_empty() {
            self.toast = Some("No uncovered speech gaps detected on waveform ✓".to_string());
            return;
        }
        let regions: Vec<(i64, i64)> = gaps.into_iter().map(|g| (g.start_ms, g.end_ms)).collect();
        let n = regions.len();
        self.start_rescue_transcribe_regions(regions, &format!("{n} Missing Gap(s)"));
    }

    /// Runs High-Sensitivity Whisper Vulkan/CPU (VAD OFF, beam >= 5, 4.5× quiet boost) on ONLY
    /// the specified `(start_ms, end_ms)` audio slices and merges rescued cues into the timeline.
    pub fn start_rescue_transcribe_regions(&mut self, regions_ms: Vec<(i64, i64)>, label: &str) {
        if self.is_running() {
            self.toast = Some("Wait for the current task to finish first.".to_string());
            return;
        }
        let raw = self.input_path.text.trim().to_string();
        if raw.is_empty() || !Path::new(&raw).exists() {
            self.toast =
                Some("Load a video or audio file first to rescue missed audio.".to_string());
            return;
        }
        let model_path = self
            .settings
            .resolve_model_path(&self.project_root, &self.settings.whisper_model_path);
        if !model_path.exists() {
            self.toast =
                Some("Whisper model missing — download it from Downloads & Setup.".to_string());
            return;
        }
        if regions_ms.is_empty() {
            return;
        }

        let media_path = PathBuf::from(raw);
        let extra_prompt = {
            let cleaned: Vec<&str> = self
                .custom_glossary
                .text
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .collect();
            if cleaned.is_empty() {
                None
            } else {
                Some(cleaned.join(", "))
            }
        };
        let prompt =
            vellum_core::glossary::build_initial_prompt(self.series, None, extra_prompt.as_deref())
                .ok()
                .flatten();
        let use_gpu = self.settings.use_gpu;
        let gpu_device = self.settings.gpu_device;
        let gpu_yield_ms = self.settings.gpu_yield_ms;
        let n_threads = self.settings.threads;
        let beam_size = self.settings.beam_size.max(5);
        let quiet_logs = self.settings.quiet_logs;
        let total_regions = regions_ms.len();
        let source_lang_code = self.settings.source_lang.whisper_code();
        let vocal_model_path = self
            .settings
            .resolve_model_path(&self.project_root, &self.settings.vocal_model_path);
        let separate_vocals = self.rescue_vocal_split;
        let vocal_use_gpu = self.settings.vocal_use_gpu;
        let vocal_gpu_device = self.settings.gpu_device;

        self.status = JobStatus::Running {
            stage: format!("Rescue Transcribing {label}..."),
            progress: 0.08,
            detail: format!(
                "High-sensitivity Whisper ({} · VAD OFF · beam {beam_size}{})",
                if use_gpu { "Vulkan GPU" } else { "CPU" },
                if separate_vocals {
                    " · Vocal Split ON"
                } else {
                    ""
                }
            ),
        };

        let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
        self.ai_cancel = Some(Arc::clone(&cancel));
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
            let cfg = vellum_core::transcribe::TranscribeConfig {
                model_path: &model_path,
                vad_model_path: None,
                language: source_lang_code,
                initial_prompt: prompt.as_deref(),
                use_gpu,
                gpu_device,
                gpu_yield_ms,
                n_threads,
                beam_size,
                enable_dtw: false,
                vad_threshold: 0.10,
                vad_min_speech_ms: 100,
                vad_min_silence_ms: 250,
                vad_speech_pad_ms: 200,
                no_speech_thold: 0.95,
                no_context: true,
                quiet_logs,
            };
            let vocal_opts = vellum_core::transcribe::RescueVocalOptions {
                separate_vocals,
                vocal_model_path: Some(vocal_model_path.as_path()),
                vocal_use_gpu,
                vocal_gpu_device,
            };
            let tx_p = tx.clone();
            let res = vellum_core::transcribe::rescue_transcribe_regions(
                &media_path,
                &regions_ms,
                &cfg,
                &vocal_opts,
                Some(cancel.as_ref()),
                |done, total, detail| {
                    let _ = tx_p.send(BgMessage::RescueProgress {
                        done,
                        total,
                        detail: detail.to_string(),
                    });
                    notify();
                },
            );
            let msg = match res {
                Ok(rescued) => BgMessage::RescueDone {
                    rescued,
                    regions_count: total_regions,
                },
                Err(e) => BgMessage::RescueFailed(format!("{e:#}")),
            };
            let _ = tx.send(msg);
            notify();
        });
    }

    pub fn insert_cue(&mut self, after: bool) {
        self.push_undo(if after {
            "Insert Cue After"
        } else {
            "Insert Cue Before"
        });
        if self.segments.is_empty() {
            let start = (self.player_time_s * 1000.0).round() as i64;
            self.segments.push(TranscriptSegment {
                index: 1,
                start_ms: start,
                end_ms: start + 2500,
                text: "New subtitle...".to_string(),
                translation: None,
                actor: None,
                is_music: false,
                no_speech_prob: 0.0,
                words: Vec::new(),
            });
            self.select_cue(1);
            self.dirty = true;
            self.toast = Some("Inserted cue #01.".to_string());
            return;
        }
        let pos = self
            .selected_index
            .and_then(|sel| self.segments.iter().position(|s| s.index == sel))
            .unwrap_or(self.segments.len() - 1);
        let cur = self.segments[pos].clone();
        let (start_ms, end_ms, insert_at) = if after {
            let s = cur.end_ms + 40;
            let e = self
                .segments
                .get(pos + 1)
                .map(|n| (n.start_ms - 40).max(s + 800))
                .unwrap_or(s + 2200)
                .min(s + 2500);
            (s, e, pos + 1)
        } else {
            let e = (cur.start_ms - 40).max(800);
            let s = self
                .segments
                .get(pos.saturating_sub(1))
                .filter(|_| pos > 0)
                .map(|p| (p.end_ms + 40).min(e.saturating_sub(800)))
                .unwrap_or(e.saturating_sub(2200))
                .max(0);
            (s, e.max(s + 800), pos)
        };
        self.segments.insert(
            insert_at,
            TranscriptSegment {
                index: insert_at + 1,
                start_ms,
                end_ms,
                text: String::new(),
                translation: None,
                actor: None,
                is_music: false,
                no_speech_prob: 0.0,
                words: Vec::new(),
            },
        );
        self.reindex();
        let new_id = self.segments[insert_at].index;
        self.select_cue(new_id);
        self.dirty = true;
        self.toast = Some(format!("Inserted cue #{new_id:02}."));
    }

    pub fn merge_selected_with_next(&mut self) {
        let Some(sel) = self.selected_index else {
            return;
        };
        let Some(pos) = self.segments.iter().position(|s| s.index == sel) else {
            return;
        };
        if pos + 1 >= self.segments.len() {
            self.toast = Some("No next cue to merge with.".to_string());
            return;
        }
        self.push_undo(&format!("Merge #{sel:02} + #{:02}", sel + 1));
        let next = self.segments.remove(pos + 1);
        let cur = &mut self.segments[pos];
        cur.end_ms = cur.end_ms.max(next.end_ms);
        if !next.text.trim().is_empty() {
            if !cur.text.trim().is_empty() {
                cur.text.push(' ');
            }
            cur.text.push_str(next.text.trim());
        }
        if let Some(nt) = next.translation {
            if !nt.trim().is_empty() {
                let merged_tr = match cur.translation.take() {
                    Some(mut ct) if !ct.trim().is_empty() => {
                        ct.push(' ');
                        ct.push_str(nt.trim());
                        ct
                    }
                    _ => nt,
                };
                cur.translation = Some(merged_tr);
            }
        }
        cur.is_music = cur.is_music || next.is_music;
        self.reindex();
        let new_id = self.segments[pos].index;
        self.select_cue(new_id);
        self.dirty = true;
        self.toast = Some(format!("Merged cues into #{new_id:02}."));
    }

    pub fn duplicate_selected_cue(&mut self) {
        let Some(sel) = self.selected_index else {
            return;
        };
        let Some(pos) = self.segments.iter().position(|s| s.index == sel) else {
            return;
        };
        self.push_undo(&format!("Duplicate #{sel:02}"));
        let mut copy = self.segments[pos].clone();
        let dur = (copy.end_ms - copy.start_ms).max(800);
        copy.start_ms = copy.end_ms + 40;
        copy.end_ms = copy.start_ms + dur;
        self.segments.insert(pos + 1, copy);
        self.reindex();
        let new_id = self.segments[pos + 1].index;
        self.select_cue(new_id);
        self.dirty = true;
        self.toast = Some(format!("Duplicated cue to #{new_id:02}."));
    }

    pub fn apply_fix_common_errors(&mut self) {
        if self.segments.is_empty() {
            return;
        }
        self.sync_selected_editor_to_cue();
        self.push_undo("Fix Common Errors");
        let sum = fix_common_errors(&mut self.segments);
        self.dirty = true;
        self.reselect_after_mutation();
        self.toast = Some(format!(
            "Fixed: {} ovl, {} short, {} gaps, {} spelling, {} empty.",
            sum.fixed_overlaps,
            sum.extended_short,
            sum.bridged_gaps,
            sum.normalized_text,
            sum.removed_empty
        ));
    }

    pub fn apply_fix_netflix_errors(&mut self) {
        if self.segments.is_empty() {
            return;
        }
        self.sync_selected_editor_to_cue();
        let lang = self.settings.target_lang;
        self.push_undo("Fix Netflix Errors");
        let use_tr = self.has_translations();
        let sum = vellum_core::edit::fix_netflix_errors_for_lang(&mut self.segments, lang, use_tr);
        self.dirty = true;
        self.reselect_after_mutation();
        self.toast = Some(format!(
            "Netflix QC ({} · {:.0} CPS / {} ch): {} ovl, {} short/CPS, {} long trimmed, {} gaps.",
            lang.short_code(),
            lang.netflix_max_cps(),
            lang.netflix_max_chars_per_line(),
            sum.fixed_overlaps,
            sum.extended_short,
            sum.trimmed_long,
            sum.bridged_gaps
        ));
    }

    pub fn apply_optimal_cps(&mut self, target_cps: f64) {
        if self.segments.is_empty() {
            return;
        }
        self.push_undo(&format!("Optimal Duration ({target_cps:.0} CPS)"));
        let n = recalculate_optimal_duration(&mut self.segments, target_cps, 1000, 6500, 84);
        self.dirty = true;
        self.toast = Some(format!("Recalculated {n} cues to {target_cps:.0} CPS."));
    }

    pub fn apply_adjust_duration(&mut self, delta_ms: i64) {
        if self.segments.is_empty() {
            return;
        }
        self.push_undo(&format!("Adjust Duration {delta_ms:+}ms"));
        let n = adjust_duration_ms(&mut self.segments, delta_ms);
        self.dirty = true;
        self.toast = Some(format!("Adjusted duration on {n} cues by {delta_ms:+} ms."));
    }

    pub fn apply_limits(&mut self) {
        if self.segments.is_empty() {
            return;
        }
        self.push_undo("Duration Limits (1–6s)");
        let n = apply_duration_limits(&mut self.segments, 1000, 6000);
        self.dirty = true;
        self.toast = Some(format!("Applied 1.0s–6.0s limits to {n} cues."));
    }

    pub fn apply_min_gap_ms(&mut self, min_gap_ms: i64) {
        if self.segments.is_empty() {
            return;
        }
        self.push_undo(&format!("Min Gap {min_gap_ms}ms"));
        let n = apply_min_gap(&mut self.segments, min_gap_ms);
        self.dirty = true;
        self.toast = Some(format!("Enforced ≥{min_gap_ms} ms gap on {n} cues."));
    }

    pub fn apply_shift(&mut self, from_selected: bool, delta_ms: i64) {
        if self.segments.is_empty() || delta_ms == 0 {
            return;
        }
        self.push_undo(&format!("Shift {delta_ms:+}ms"));
        let from_idx = if from_selected {
            self.selected_index
        } else {
            None
        };
        let count = shift_timestamps(&mut self.segments, delta_ms, from_idx);
        self.dirty = true;
        self.toast = Some(format!("Shifted {count} cues by {delta_ms:+} ms."));
    }

    pub fn apply_custom_shift(&mut self, from_selected: bool, sign: i64) {
        let Ok(ms) = self.shift_ms_input.text.trim().parse::<i64>() else {
            self.toast = Some("Enter shift milliseconds (e.g. 500).".to_string());
            return;
        };
        self.apply_shift(from_selected, ms.abs() * sign);
    }

    /// 1-click Point Sync: shifts all cues (or from selected onward) so the selected cue starts at the exact video playhead.
    pub fn sync_selected_to_playhead(&mut self, from_selected: bool) {
        let Some(seg) = self.selected_segment().cloned() else {
            self.toast =
                Some("Select a cue first, then scrub video to where it speaks.".to_string());
            return;
        };
        let target_ms = (self.player_time_s * 1000.0).round() as i64;
        let delta_ms = target_ms - seg.start_ms;
        if delta_ms == 0 {
            self.toast = Some("Cue already matches the current video playhead.".to_string());
            return;
        }
        self.apply_shift(from_selected, delta_ms);
    }

    pub fn clear_sync_points(&mut self) {
        self.sync_pt1_src_ms = None;
        self.sync_pt1_dst_ms = None;
        self.sync_pt2_src_ms = None;
        self.sync_pt2_dst_ms = None;
        self.toast = Some("Cleared 2-Point Sync anchors.".to_string());
    }

    pub fn set_sync_point(&mut self, point: u8) {
        let Some(seg) = self.selected_segment().cloned() else {
            self.toast = Some("Select a cue first to anchor a Sync Point.".to_string());
            return;
        };
        let dst = (self.player_time_s * 1000.0).round() as i64;
        if point == 1 {
            self.sync_pt1_src_ms = Some(seg.start_ms);
            self.sync_pt1_dst_ms = Some(dst);
            self.toast = Some(format!(
                "Sync Point 1: cue #{:02} ({:.2}s) → playhead {:.2}s",
                seg.index,
                seg.start_ms as f64 / 1000.0,
                self.player_time_s
            ));
        } else {
            self.sync_pt2_src_ms = Some(seg.start_ms);
            self.sync_pt2_dst_ms = Some(dst);
            self.toast = Some(format!(
                "Sync Point 2: cue #{:02} ({:.2}s) → playhead {:.2}s",
                seg.index,
                seg.start_ms as f64 / 1000.0,
                self.player_time_s
            ));
        }
    }

    pub fn apply_two_point_sync(&mut self) {
        let (Some(s1), Some(d1), Some(s2), Some(d2)) = (
            self.sync_pt1_src_ms,
            self.sync_pt1_dst_ms,
            self.sync_pt2_src_ms,
            self.sync_pt2_dst_ms,
        ) else {
            self.toast = Some("Set both Sync Point 1 and Sync Point 2 first.".to_string());
            return;
        };
        self.push_undo("2-Point Visual Sync");
        match two_point_sync(&mut self.segments, s1, d1, s2, d2) {
            Ok((scale, off)) => {
                self.dirty = true;
                self.sync_pt1_src_ms = None;
                self.sync_pt1_dst_ms = None;
                self.sync_pt2_src_ms = None;
                self.sync_pt2_dst_ms = None;
                self.toast = Some(format!(
                    "2-Point Sync applied (scale {scale:.5}×, offset {off:+.0} ms)."
                ));
            }
            Err(e) => {
                self.undo_stack.pop();
                self.toast = Some(format!("2-Point Sync failed: {e}"));
            }
        }
    }

    pub fn apply_fps_convert(&mut self, from_fps: f64, to_fps: f64) {
        if self.segments.is_empty() {
            return;
        }
        self.push_undo(&format!("FPS {from_fps:.2}→{to_fps:.2}"));
        convert_framerate(&mut self.segments, from_fps, to_fps);
        self.dirty = true;
        self.toast = Some(format!("Converted timing {from_fps:.3} → {to_fps:.3} fps."));
    }

    pub fn apply_speed_percent(&mut self) {
        if self.segments.is_empty() {
            return;
        }
        let Ok(pct) = self.speed_pct_input.text.trim().parse::<f64>() else {
            self.toast = Some("Enter speed % (e.g. 104.27 or 95.9).".to_string());
            return;
        };
        self.push_undo(&format!("Speed {pct:.2}%"));
        change_speed_percent(&mut self.segments, pct);
        self.dirty = true;
        self.toast = Some(format!("Changed subtitle speed to {pct:.2}%."));
    }

    pub fn apply_bridge_gaps(&mut self, max_gap_ms: i64) {
        if self.segments.is_empty() {
            return;
        }
        self.push_undo(&format!("Bridge Gaps ≤{max_gap_ms}ms"));
        let n = bridge_gaps(&mut self.segments, max_gap_ms);
        self.dirty = true;
        self.toast = Some(format!("Bridged {n} gaps ≤ {max_gap_ms} ms."));
    }

    pub fn apply_sort(&mut self, by: SortCriteria) {
        if self.segments.is_empty() {
            return;
        }
        self.push_undo(&format!("Sort by {}", by.label()));
        sort_segments(&mut self.segments, by);
        self.dirty = true;
        self.toast = Some(format!("Sorted cues by {}.", by.label()));
    }

    pub fn apply_casing(&mut self, mode: CasingMode) {
        if self.segments.is_empty() {
            return;
        }
        self.sync_selected_editor_to_cue();
        self.push_undo(&format!("Casing: {}", mode.label()));
        let n = change_casing(&mut self.segments, mode);
        self.dirty = true;
        self.reselect_after_mutation();
        self.toast = Some(format!("Applied {} casing to {n} cues.", mode.label()));
    }

    pub fn apply_remove_hi(&mut self) {
        if self.segments.is_empty() {
            return;
        }
        self.sync_selected_editor_to_cue();
        self.push_undo("Remove HI / SDH");
        let n = remove_hearing_impaired(&mut self.segments);
        self.dirty = true;
        self.reselect_after_mutation();
        self.toast = Some(format!("Removed HI/SDH annotations on {n} cue(s)."));
    }

    pub fn apply_remove_tags(&mut self) {
        if self.segments.is_empty() {
            return;
        }
        self.sync_selected_editor_to_cue();
        self.push_undo("Strip HTML/ASS Tags");
        let n = remove_formatting_tags(&mut self.segments);
        self.dirty = true;
        self.reselect_after_mutation();
        self.toast = Some(format!("Stripped formatting tags on {n} cue(s)."));
    }

    pub fn apply_split_long(&mut self) {
        if self.segments.is_empty() {
            return;
        }
        self.sync_selected_editor_to_cue();
        self.push_undo("Split Long Lines");
        let n = split_long_cues(&mut self.segments, self.settings.max_wrap_chars);
        self.dirty = true;
        self.reselect_after_mutation();
        self.toast = Some(format!("Auto-split {n} oversized cue(s)."));
    }

    pub fn apply_split_by_max_words(&mut self) {
        if self.segments.is_empty() {
            return;
        }
        self.sync_selected_editor_to_cue();
        let max_w = if self.settings.max_words_per_cue >= 3 {
            self.settings.max_words_per_cue
        } else {
            vellum_core::subtitle::DEFAULT_MAX_WORDS_PER_CUE
        };
        self.push_undo(&format!("Split >{max_w} Words"));
        let before = self.segments.len();
        let taken = std::mem::take(&mut self.segments);
        self.segments = vellum_core::subtitle::split_segments_by_max_words(taken, max_w);
        let added = self.segments.len().saturating_sub(before);
        self.dirty = true;
        self.reselect_after_mutation();
        self.toast = Some(format!(
            "Split long cues to ≤{max_w} words/cue (+{added} new cue(s))."
        ));
    }

    pub fn apply_unbreak(&mut self) {
        if self.segments.is_empty() {
            return;
        }
        self.push_undo("Unbreak Lines");
        let n = unbreak_lines(&mut self.segments);
        self.dirty = true;
        self.reselect_after_mutation();
        self.toast = Some(format!("Unbroke {n} cue(s)."));
    }

    pub fn apply_merge_short(&mut self) {
        if self.segments.is_empty() {
            return;
        }
        self.push_undo("Merge Short Lines");
        let n = merge_short_lines(&mut self.segments, self.settings.max_wrap_chars, 500);
        self.dirty = true;
        self.reselect_after_mutation();
        self.toast = Some(format!("Merged {n} short cue pair(s)."));
    }

    pub fn apply_merge_same(&mut self) {
        if self.segments.is_empty() {
            return;
        }
        self.push_undo("Merge Duplicate Cues");
        let n = merge_same_text(&mut self.segments, 1000);
        self.dirty = true;
        self.reselect_after_mutation();
        self.toast = Some(format!("Merged {n} identical consecutive cue(s)."));
    }

    /// Cleans dangling trailing commas/semicolons, orphaned leading split punctuation,
    /// spacing, duplicate punctuation, and sentence-start casing across all cues.
    pub fn apply_clean_punctuation(&mut self) {
        if self.segments.is_empty() {
            return;
        }
        self.sync_selected_editor_to_cue();
        self.push_undo("Clean Broadcast Punctuation");
        let changed = vellum_core::subtitle::clean_segments_punctuation(&mut self.segments);
        if changed > 0 {
            self.dirty = true;
            self.reselect_after_mutation();
            self.mark_project_unsaved();
            self.toast = Some(format!(
                "Cleaned punctuation & trailing commas across {changed} cue(s)."
            ));
        } else {
            self.undo_stack.pop();
            self.toast = Some("All cues already have clean broadcast punctuation.".to_string());
        }
    }

    /// Normalizes Urdu Nastaleeq script (`ك→ک`, `ي→ی`, `۔`, `؟`, Ottoman/Islamic spelling fixes)
    /// across both translations and Urdu main cues so Jameel Noori Nastaleeq renders cleanly.
    pub fn apply_fix_urdu_script(&mut self) {
        if self.segments.is_empty() {
            return;
        }
        self.sync_selected_editor_to_cue();
        self.push_undo("Fix Urdu Nastaleeq Script");
        let mut changed = 0usize;
        for seg in &mut self.segments {
            let has_ur_main = seg
                .text
                .chars()
                .any(|c| ('\u{0600}'..='\u{06FF}').contains(&c));
            if has_ur_main {
                let fixed = normalize_urdu_subtitle(&seg.text);
                if fixed != seg.text {
                    seg.text = fixed;
                    changed += 1;
                }
            }
            if let Some(ref mut tr) = seg.translation {
                let has_ur_tr = tr.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c));
                if has_ur_tr {
                    let fixed = normalize_urdu_subtitle(tr);
                    if fixed != *tr {
                        *tr = fixed;
                        changed += 1;
                    }
                }
            }
        }
        if changed == 0 {
            self.undo_stack.pop();
            self.toast = Some("Urdu script & spelling already clean.".to_string());
        } else {
            self.dirty = true;
            self.reselect_after_mutation();
            self.toast = Some(format!(
                "Normalized Urdu Nastaleeq script in {changed} cue(s)."
            ));
        }
    }

    pub fn apply_find_replace(&mut self) {
        let find = self.find_input.text.clone();
        if find.is_empty() {
            self.toast = Some("Enter text or regex to find.".to_string());
            return;
        }
        let replace = self.replace_input.text.clone();
        self.sync_selected_editor_to_cue();
        self.push_undo(&format!("Replace \"{find}\""));
        match find_and_replace_regex(
            &mut self.segments,
            &find,
            &replace,
            self.find_regex,
            self.find_case_sensitive,
            self.replace_in_translations,
        ) {
            Ok(0) => {
                self.undo_stack.pop();
                self.toast = Some(format!("No matches for \"{find}\"."));
            }
            Ok(n) => {
                self.dirty = true;
                self.reselect_after_mutation();
                self.toast = Some(format!("Replaced {n} occurrence(s) of \"{find}\"."));
            }
            Err(e) => {
                self.undo_stack.pop();
                self.toast = Some(format!("{e}"));
            }
        }
    }

    pub fn apply_multiple_replace(&mut self) {
        if self.segments.is_empty() {
            return;
        }
        let script = self.multi_replace_input.text.clone();
        self.sync_selected_editor_to_cue();
        self.push_undo("Multiple Replace Batch");
        match apply_multiple_replace_script(
            &mut self.segments,
            &script,
            self.replace_in_translations,
        ) {
            Ok((rules, hits)) => {
                if hits == 0 {
                    self.undo_stack.pop();
                } else {
                    self.dirty = true;
                    self.reselect_after_mutation();
                }
                self.toast = Some(format!("Ran {rules} rule(s) → {hits} replacement(s)."));
            }
            Err(e) => {
                self.undo_stack.pop();
                self.toast = Some(format!("Multiple Replace error: {e}"));
            }
        }
    }

    pub fn start_append_subtitle_picker(&mut self) {
        if self.is_running() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let waker = Arc::clone(&self.waker);
        std::thread::spawn(move || {
            let picked = run_native_file_dialog(DialogKind::Subtitle)
                .into_iter()
                .next();
            let _ = tx.send(BgMessage::PickedAppendSub(picked));
            if let Ok(g) = waker.lock() {
                if let Some(ref w) = *g {
                    w();
                }
            }
        });
    }

    pub fn split_subtitle_files(&mut self) {
        let Some(sel) = self.selected_index else {
            self.toast = Some("Select a cue (#2+) where Part 2 should begin.".to_string());
            return;
        };
        self.sync_selected_editor_to_cue();
        let raw = self.input_path.text.trim().to_string();
        let source = (!raw.is_empty()).then(|| PathBuf::from(raw));
        let directory = match super::export_folder::create_for_source(
            source.as_deref(),
            "subtitles",
            "split",
        ) {
            Ok(directory) => directory,
            Err(error) => {
                self.toast = Some(format!("Cannot create a split output folder: {error}"));
                return;
            }
        };
        let base = source
            .as_deref()
            .map(|anchor| super::export_folder::base_in(directory.path(), anchor))
            .unwrap_or_else(|| directory.path().join("subtitles.srt"));
        match split_subtitle_at_index(&self.segments, sel, &base, self.settings.max_wrap_chars) {
            Ok((p1, p2)) => {
                let folder = directory.path().to_path_buf();
                let _ = directory.keep();
                for path in [&p1, &p2] {
                    if !self.saved_files.iter().any(|existing| existing == path) {
                        self.saved_files.push(path.clone());
                    }
                }
                self.toast = Some(format!(
                    "Split into {} and {} (folder {})",
                    p1.file_name().and_then(|n| n.to_str()).unwrap_or("part 1"),
                    p2.file_name().and_then(|n| n.to_str()).unwrap_or("part 2"),
                    folder.display()
                ));
            }
            Err(e) => self.toast = Some(format!("Split failed: {e}")),
        }
    }

    pub fn save_backup_now(&mut self) {
        self.sync_selected_editor_to_cue();
        let lbl = self.active_filename();
        match save_auto_backup(&self.segments, &lbl) {
            Ok(p) => {
                self.toast = Some(format!(
                    "Saved backup {}",
                    p.file_name().and_then(|n| n.to_str()).unwrap_or("backup")
                ))
            }
            Err(e) => self.toast = Some(format!("Backup failed: {e}")),
        }
    }

    pub fn restore_backup_now(&mut self) {
        match restore_latest_backup() {
            Ok((p, segs)) => {
                self.push_undo("Restore Auto-Backup");
                let count = segs.len();
                self.segments = segs;
                self.dirty = true;
                self.reselect_after_mutation();
                self.toast = Some(format!(
                    "Restored {count} cues from {}",
                    p.file_name().and_then(|n| n.to_str()).unwrap_or("backup")
                ));
            }
            Err(e) => self.toast = Some(format!("{e}")),
        }
    }

    pub fn start_detect_shot_changes(&mut self) {
        if self.is_running() {
            return;
        }
        let raw = self.input_path.text.trim().to_string();
        if raw.is_empty() || !Path::new(&raw).exists() {
            self.toast = Some("Load a video file first to detect shot changes.".to_string());
            return;
        }
        let path = PathBuf::from(raw);
        self.status = JobStatus::Running {
            stage: "Detecting video shot changes (scene cuts)...".to_string(),
            progress: 0.40,
            detail: "FFmpeg scene-cut analysis (2 CPU threads)".to_string(),
        };
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let waker = Arc::clone(&self.waker);
        std::thread::spawn(move || {
            let msg = match detect_shot_changes(&path, 0.35) {
                Ok(shots_ms) => BgMessage::ShotChangesReady { path, shots_ms },
                Err(e) => BgMessage::ShotChangesFailed(format!("{e:#}")),
            };
            let _ = tx.send(msg);
            if let Ok(g) = waker.lock() {
                if let Some(ref w) = *g {
                    w();
                }
            }
        });
    }

    pub fn apply_snap_to_shots(&mut self) {
        if self.shot_changes_ms.is_empty() {
            self.toast = Some("Run Detect Shots first to find scene cuts.".to_string());
            return;
        }
        self.push_undo("Snap to Shot Changes");
        let n = snap_to_shot_changes(&mut self.segments, &self.shot_changes_ms, 260);
        self.dirty = true;
        self.toast = Some(format!(
            "Snapped {n} cue edge(s) cleanly to {} detected shot cuts.",
            self.shot_changes_ms.len()
        ));
    }

    pub fn start_remux_mkv(&mut self) {
        self.choose_video_export_destination(VideoExportKind::Mkv);
    }

    pub(super) fn render_remux_mkv(&mut self, destination: VideoExportDestination) {
        let raw = self.input_path.text.trim().to_string();
        let track = self.settings.burn_track_mode;
        self.sync_selected_editor_to_cue();
        self.sync_text_settings();
        let media = PathBuf::from(raw);
        let segs = self.segments.clone();
        let ext_sub = if self.settings.burn_external_sub_path.trim().is_empty() {
            None
        } else {
            Some(PathBuf::from(self.settings.burn_external_sub_path.trim()))
        };
        let apply_ext_style = self.settings.burn_apply_style_to_external;
        let wrap = self.settings.max_wrap_chars;
        let style = self.settings.ass_style.clone();

        self.burn_cancel = None;
        self.burn_running = true;
        self.status = JobStatus::Running {
            stage: format!(
                "Remuxing lossless Soft-Sub MKV ({})...",
                track.short_label()
            ),
            progress: 0.50,
            detail: "Stream-copy (zero video re-encoding)".to_string(),
        };
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let waker = Arc::clone(&self.waker);
        std::thread::spawn(move || {
            let result = destination.write(|temporary_path| {
                remux_soft_subtitles_to_path(
                    &media,
                    temporary_path,
                    &segs,
                    track,
                    ext_sub.as_deref(),
                    apply_ext_style,
                    wrap,
                    &style,
                )
                .map(|_| ())
                .map_err(|err| format!("{err:#}"))
            });
            let msg = match result {
                Ok(out) => BgMessage::BurnDone(out),
                Err(err) => BgMessage::BurnFailed(err),
            };
            let _ = tx.send(msg);
            if let Ok(g) = waker.lock() {
                if let Some(ref w) = *g {
                    w();
                }
            }
        });
    }

    pub fn start_extract_embedded_subs(&mut self) {
        if self.is_running() {
            return;
        }
        let raw = self.input_path.text.trim().to_string();
        if raw.is_empty() || !Path::new(&raw).exists() {
            self.toast = Some("Load an .mkv or .mp4 video first.".to_string());
            return;
        }
        let media = PathBuf::from(raw);
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let waker = Arc::clone(&self.waker);
        std::thread::spawn(move || {
            let msg = match extract_embedded_subtitles(&media) {
                Ok(segs) => BgMessage::ExtractedSubs(segs),
                Err(e) => BgMessage::ExtractedSubsFailed(format!("{e:#}")),
            };
            let _ = tx.send(msg);
            if let Ok(g) = waker.lock() {
                if let Some(ref w) = *g {
                    w();
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cue(index: usize, start_ms: i64, end_ms: i64, text: &str) -> TranscriptSegment {
        TranscriptSegment {
            index,
            start_ms,
            end_ms,
            text: text.into(),
            translation: None,
            actor: None,
            is_music: false,
            no_speech_prob: 0.0,
            words: Vec::new(),
        }
    }

    #[test]
    fn split_writes_into_a_new_folder_and_preserves_existing_sidecar() {
        let directory = tempfile::tempdir().unwrap();
        let media = directory.path().join("episode.mp4");
        let sidecar = directory.path().join("episode.srt");
        std::fs::write(&media, []).unwrap();
        std::fs::write(&sidecar, "existing sidecar").unwrap();

        let mut state = State::new();
        state
            .input_path
            .replace_text(media.to_string_lossy().into_owned());
        state.segments = vec![
            cue(1, 0, 1_000, "First"),
            cue(2, 1_000, 2_000, "Second"),
            cue(3, 2_000, 3_000, "Third"),
        ];
        state.selected_index = Some(2);
        state.split_subtitle_files();

        assert_eq!(
            std::fs::read_to_string(&sidecar).unwrap(),
            "existing sidecar"
        );
        assert!(!directory.path().join("episode_part1.srt").exists());
        assert!(!directory.path().join("episode_part2.srt").exists());
        let folders: Vec<PathBuf> = std::fs::read_dir(directory.path())
            .unwrap()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.is_dir())
            .collect();
        assert_eq!(folders.len(), 1);
        let folder = &folders[0];
        assert!(
            folder
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("episode-split-"))
        );
        let part1 = folder.join("episode_part1.srt");
        let part2 = folder.join("episode_part2.srt");
        assert!(part1.is_file());
        assert!(part2.is_file());
        assert_eq!(state.saved_files.len(), 2);
        assert!(state.saved_files.contains(&part1));
        assert!(state.saved_files.contains(&part2));
    }

    #[test]
    fn failed_split_removes_the_empty_output_folder() {
        let directory = tempfile::tempdir().unwrap();
        let media = directory.path().join("episode.mp4");
        std::fs::write(&media, []).unwrap();
        let mut state = State::new();
        state
            .input_path
            .replace_text(media.to_string_lossy().into_owned());
        state.segments = vec![cue(1, 0, 1_000, "First"), cue(2, 1_000, 2_000, "Second")];
        state.selected_index = Some(1);
        state.split_subtitle_files();

        assert!(
            std::fs::read_dir(directory.path())
                .unwrap()
                .flatten()
                .all(|entry| entry.path().is_file())
        );
        assert!(state.saved_files.is_empty());
        assert!(
            state
                .toast
                .as_deref()
                .is_some_and(|toast| toast.contains("Split failed"))
        );
    }
}
