use super::{BgMessage, JobStatus, NavPage, SegmentFilter, State};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, mpsc};
use vellum_core::edit::auto_sync_subtitles_to_peaks;
use vellum_core::translate::translate_segments_with_status;

impl State {
    // ─── Tab 2: Studio Multi-Cue Bulk Operations, Inline Find & Volume ───────

    pub fn toggle_cue_in_bulk_set(&mut self, index: usize) {
        if !self.selected_indices.remove(&index) {
            if self.selected_indices.is_empty() {
                if let Some(cur) = self.selected_index {
                    self.selected_indices.insert(cur);
                }
            }
            self.selected_indices.insert(index);
        }
    }

    pub fn clear_multi_selection(&mut self) {
        self.selected_indices.clear();
    }

    pub fn toggle_select_all_cues(&mut self) {
        if self.segments.is_empty() {
            return;
        }
        if self.selected_indices.len() == self.segments.len() {
            self.selected_indices.clear();
            self.toast = Some("Cleared cue selection.".into());
        } else {
            self.selected_indices = self.segments.iter().map(|s| s.index).collect();
            self.toast = Some(format!(
                "Selected all {} cues for bulk action.",
                self.selected_indices.len()
            ));
        }
    }

    pub fn jump_next_qc_or_find(&mut self, delta: isize) {
        if self.studio_find_open && !self.find_input.text.trim().is_empty() {
            self.jump_find_match(delta);
            return;
        }
        let qc = self.qc_report();
        let mut issue_ids: Vec<usize> = qc.cue_issues.iter().map(|(idx, _)| *idx).collect();
        issue_ids.sort_unstable();
        if issue_ids.is_empty() {
            self.toast = Some("No QC issues to jump to ✓".into());
            return;
        }
        let cur = self.selected_index.unwrap_or(0);
        let next = if delta >= 0 {
            issue_ids
                .iter()
                .copied()
                .find(|&i| i > cur)
                .unwrap_or(issue_ids[0])
        } else {
            issue_ids
                .iter()
                .rev()
                .copied()
                .find(|&i| i < cur)
                .unwrap_or(*issue_ids.last().unwrap())
        };
        self.select_cue(next);
    }

    pub fn bulk_shift_selected(&mut self, delta_ms: i64) {
        if self.selected_indices.is_empty() {
            return;
        }
        let n = self.selected_indices.len();
        self.push_undo(&format!("Shift {n} selected cues {delta_ms:+}ms"));
        for seg in &mut self.segments {
            if self.selected_indices.contains(&seg.index) {
                seg.start_ms = (seg.start_ms + delta_ms).max(0);
                seg.end_ms = (seg.end_ms + delta_ms).max(seg.start_ms + 100);
            }
        }
        self.dirty = true;
        self.mark_project_unsaved();
        self.toast = Some(format!("Shifted {n} selected cues by {delta_ms:+}ms."));
    }

    pub fn bulk_set_music_selected(&mut self, is_music: bool) {
        if self.selected_indices.is_empty() {
            return;
        }
        let n = self.selected_indices.len();
        self.push_undo(if is_music {
            "Mark selected Music"
        } else {
            "Mark selected Voice"
        });
        for seg in &mut self.segments {
            if self.selected_indices.contains(&seg.index) {
                seg.is_music = is_music;
            }
        }
        self.dirty = true;
        self.mark_project_unsaved();
        self.toast = Some(format!(
            "Marked {n} selected cues as {}.",
            if is_music { "♪ Music" } else { "Voice" }
        ));
    }

    pub fn bulk_delete_selected(&mut self) {
        if self.selected_indices.is_empty() {
            return;
        }
        let n = self.selected_indices.len();
        self.push_undo(&format!("Delete {n} selected cues"));
        self.segments
            .retain(|s| !self.selected_indices.contains(&s.index));
        for (i, seg) in self.segments.iter_mut().enumerate() {
            seg.index = i + 1;
        }
        self.selected_indices.clear();
        self.selected_index = self.segments.first().map(|s| s.index);
        self.dirty = true;
        self.mark_project_unsaved();
        self.toast = Some(format!("Deleted {n} selected cues (Ctrl+Z to undo)."));
    }

    /// Translates / re-fixes ONLY the multi-selected cues in Studio (saves tokens on targeted edits!).
    pub fn start_ai_fix_selected_cues(&mut self) {
        if self.is_running() || self.selected_indices.is_empty() {
            return;
        }
        self.sync_selected_editor_to_cue();
        self.sync_text_settings();
        let subset: Vec<_> = self
            .segments
            .iter()
            .filter(|s| self.selected_indices.contains(&s.index))
            .cloned()
            .collect();
        if subset.is_empty() {
            return;
        }
        let cfg = self.build_translate_config(self.series);
        let target_lang = cfg.target;
        let total = subset.len();
        self.ai_running = true;
        let cancel_flag = Arc::new(AtomicBool::new(false));
        self.ai_cancel = Some(Arc::clone(&cancel_flag));
        self.status = JobStatus::Running {
            stage: format!(
                "AI Fixing {total} Selected Cues → {}...",
                target_lang.short_label()
            ),
            progress: 0.08,
            detail: format!("Targeted bulk AI pass · {}", cfg.model),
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
                &subset,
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

    pub fn find_match_indices(&self) -> Vec<usize> {
        let needle = self.find_input.text.trim();
        if needle.is_empty() {
            return Vec::new();
        }
        let low = needle.to_lowercase();
        self.segments
            .iter()
            .filter(|seg| {
                let hit_orig = if self.find_case_sensitive {
                    seg.text.contains(needle)
                } else {
                    seg.text.to_lowercase().contains(&low)
                };
                let hit_tr = self.replace_in_translations
                    && seg.translation.as_deref().is_some_and(|tr| {
                        if self.find_case_sensitive {
                            tr.contains(needle)
                        } else {
                            tr.to_lowercase().contains(&low)
                        }
                    });
                hit_orig || hit_tr
            })
            .map(|seg| seg.index)
            .collect()
    }

    pub fn jump_find_match(&mut self, delta: isize) {
        let matches = self.find_match_indices();
        if matches.is_empty() {
            self.toast = Some("No matches for Find query.".into());
            return;
        }
        let cur = self.selected_index.unwrap_or(0);
        let next = if delta >= 0 {
            matches
                .iter()
                .copied()
                .find(|&idx| idx > cur)
                .unwrap_or(matches[0])
        } else {
            matches
                .iter()
                .rev()
                .copied()
                .find(|&idx| idx < cur)
                .unwrap_or(*matches.last().unwrap())
        };
        self.select_cue(next);
    }

    pub fn set_player_volume(&mut self, vol: f32) {
        let v = vol.clamp(0.0, 1.0);
        self.player_volume = v;
        if let Some(ref pl) = self.player {
            pl.set_volume(v);
            if v > 0.01 && pl.muted() {
                pl.set_muted(false);
            }
        }
    }

    // ─── Tab 7: Auto-Sync to Audio & Shot-Cut Navigator ──────────────────────

    pub fn run_auto_sync_to_audio(&mut self) {
        if self.segments.is_empty() {
            self.toast = Some("Load subtitles first to auto-sync.".into());
            return;
        }
        if self.waveform_peaks.len() < 32 {
            self.toast = Some("Wait for video audio waveform to finish loading first.".into());
            return;
        }
        let dur = self.effective_duration_s();
        let max_off = self.sync_max_offset_s.clamp(5.0, 30.0);
        self.push_undo("Auto-Sync Subtitles to Audio");
        let (offset_ms, conf) =
            auto_sync_subtitles_to_peaks(&mut self.segments, &self.waveform_peaks, dur, max_off);
        if offset_ms == 0 {
            self.undo_stack.pop();
            self.toast = Some(format!(
                "Subtitles already aligned with video audio (0ms shift · {:.0}% confidence).",
                conf * 100.0
            ));
        } else {
            self.dirty = true;
            self.mark_project_unsaved();
            self.toast = Some(format!(
                "Auto-Synced subtitles by {offset_ms:+}ms (±{max_off:.0}s window · {:.0}% confidence · Ctrl+Z to undo).",
                conf * 100.0
            ));
        }
    }

    pub fn jump_shot_cut(&mut self, delta: isize) {
        if self.shot_changes_ms.is_empty() {
            self.toast = Some("Click 'Detect Shots' first to navigate scene cuts.".into());
            return;
        }
        let cur_ms = (self.player_time_s * 1000.0).round() as i64;
        let target = if delta > 0 {
            self.shot_changes_ms
                .iter()
                .copied()
                .find(|&c| c > cur_ms + 80)
                .or_else(|| self.shot_changes_ms.first().copied())
        } else {
            self.shot_changes_ms
                .iter()
                .rev()
                .copied()
                .find(|&c| c < cur_ms - 80)
                .or_else(|| self.shot_changes_ms.last().copied())
        };
        if let Some(ms) = target {
            self.seek_player_ms(ms);
            self.toast = Some(format!("Jumped to shot cut at {:.2}s", ms as f64 / 1000.0));
        }
    }

    // ─── Tab 8: Clickable QC Jump & Saved Per-Series Replace Rules ───────────

    pub fn jump_to_qc_category(&mut self, category: &'static str) {
        let qc = self.qc_report();
        let found = self.segments.iter().find(|seg| {
            qc.issues_for(seg.index).iter().any(|iss| {
                let s = iss.label().to_lowercase();
                match category {
                    "overlap" => s.contains("overlap"),
                    "cps" => s.contains("cps") || s.contains("fast"),
                    "short" => s.contains("short"),
                    "long" => s.contains("long"),
                    "wide" => s.contains("wide") || s.contains("line"),
                    _ => true,
                }
            })
        });
        if let Some(idx) = found.map(|s| s.index) {
            self.filter = SegmentFilter::Issues;
            self.select_cue(idx);
            self.page = NavPage::Studio;
            self.toast = Some(format!("Jumped to QC issue in Cue #{idx:02}"));
        } else {
            self.toast = Some("No issues in that QC category ✓".into());
        }
    }

    pub fn save_series_replace_rules(&mut self) {
        let key = self.series.cli_slug().to_string();
        let rules = self.multi_replace_input.text.clone();
        self.settings.series_replace_rules.insert(key, rules);
        self.settings_dirty = true;
        self.toast = Some(format!(
            "Saved batch replace rules for {}.",
            self.series.display_name()
        ));
    }

    pub fn load_series_replace_rules(&mut self) {
        let key = self.series.cli_slug();
        if let Some(rules) = self.settings.series_replace_rules.get(key).cloned() {
            self.multi_replace_input.replace_text(rules);
            self.toast = Some(format!(
                "Loaded saved replace rules for {}.",
                self.series.display_name()
            ));
        } else {
            self.toast =
                Some("No saved rules for this series yet — click Save Rules first.".into());
        }
    }

    // ─── Tab 9: Compare & Merge Adopt All ────────────────────────────────────

    pub fn adopt_all_compare_diffs(&mut self) {
        let report = self.compare_report();
        let to_adopt: Vec<_> = report
            .rows
            .into_iter()
            .filter(|r| r.status.is_diff() && r.right.is_some())
            .collect();
        if to_adopt.is_empty() {
            self.toast = Some("No differences left to adopt ✓".into());
            return;
        }
        let n = to_adopt.len();
        self.push_undo(&format!("Adopt All {n} Compare Diffs"));
        for row_item in to_adopt {
            let right_seg = row_item.right.unwrap();
            if let Some(left_idx) = row_item.left.as_ref().map(|l| l.index) {
                if let Some(seg) = self.segments.iter_mut().find(|s| s.index == left_idx) {
                    seg.text = right_seg.text;
                    seg.start_ms = right_seg.start_ms;
                    seg.end_ms = right_seg.end_ms;
                    seg.is_music = right_seg.is_music;
                }
            } else {
                self.segments.push(right_seg);
            }
        }
        self.segments.sort_by_key(|s| (s.start_ms, s.end_ms));
        for (i, seg) in self.segments.iter_mut().enumerate() {
            seg.index = i + 1;
        }
        self.dirty = true;
        self.mark_project_unsaved();
        self.toast = Some(format!("Adopted all {n} compare diff(s) (Ctrl+Z to undo)."));
    }

    /// Bulk-applies `(M)` or `(F)` gender tag to all multi-selected cues in Studio.
    pub fn bulk_tag_gender_selected(&mut self, gender: char) {
        if self.selected_indices.is_empty() {
            return;
        }
        self.push_undo(&format!("Bulk Tag ({gender})"));
        let suffix = format!("({gender})");
        let mut count = 0usize;
        for seg in &mut self.segments {
            if !self.selected_indices.contains(&seg.index) {
                continue;
            }
            let base = seg
                .actor
                .as_deref()
                .unwrap_or("")
                .trim()
                .trim_end_matches("(M)")
                .trim_end_matches("(F)")
                .trim()
                .to_string();
            seg.actor = Some(if base.is_empty() {
                suffix.clone()
            } else {
                format!("{base} {suffix}")
            });
            count += 1;
        }
        self.mark_project_unsaved();
        self.toast = Some(format!("Tagged {count} selected cue(s) as {suffix}."));
    }
}
