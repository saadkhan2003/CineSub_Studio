use super::{BgMessage, CueDragMode, State};
use rune::Player;
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use vellum_core::edit::{extract_waveform_peaks, is_audio_only_path, probe_video_dimensions};
use vellum_core::subtitle::TranscriptSegment;

impl State {
    // ─── Embedded Video & Audio Player Controls ────────────────────────────────

    pub fn load_media_player(&mut self, path: &Path) {
        if !path.exists() {
            return;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        if matches!(
            ext.as_str(),
            "srt" | "vtt" | "ass" | "ssa" | "sbv" | "sub" | "ttml" | "xml" | "csv" | "txt" | "json"
        ) {
            return;
        }
        if self.player_path.as_deref() == Some(path) && self.player.is_some() {
            return;
        }
        let audio_only = is_audio_only_path(path);
        let player = if audio_only {
            Player::audio(path)
        } else {
            let p = Player::file(path);
            p.set_muted(false);
            p
        };
        player.preload();
        self.player = Some(player);
        self.player_path = Some(path.to_path_buf());
        self.player_audio_only = audio_only;
        self.player_time_s = 0.0;
        self.player_duration_s = 0.0;
        self.waveform_peaks.clear();
        self.waveform_zoom = 1.0;
        self.waveform_scroll_s = 0.0;
        self.waveform_auto_zoomed = false;
        self.waveform_selection = None;
        self.waveform_play_stop_s = None;
        self.shot_changes_ms.clear();

        // Extract high-resolution waveform (16000 peaks for razor-sharp zoomed editing) + video resolution asynchronously
        let (tx, rx) = mpsc::channel();
        self.waveform_rx = Some(rx);
        let p_clone = path.to_path_buf();
        let waker = Arc::clone(&self.waker);
        std::thread::spawn(move || {
            let video_size = probe_video_dimensions(&p_clone);
            if let Ok((peaks, duration_s)) = extract_waveform_peaks(&p_clone, 16000) {
                let _ = tx.send(BgMessage::WaveformReady {
                    path: p_clone,
                    peaks,
                    duration_s,
                    video_size,
                });
                if let Ok(g) = waker.lock() {
                    if let Some(ref w) = *g {
                        w();
                    }
                }
            }
        });
    }

    pub fn toggle_play(&mut self) {
        if self.player.is_none() {
            let raw = self.input_path.text.trim().to_string();
            if !raw.is_empty() {
                let p = PathBuf::from(raw);
                if p.exists() {
                    self.load_media_player(&p);
                }
            }
        }
        if let Some(ref p) = self.player {
            if p.is_playing() {
                p.pause();
            } else {
                p.play();
            }
        }
    }

    #[allow(dead_code)]
    pub fn play_selected_cue(&mut self) {
        if let Some(seg) = self.selected_segment().cloned() {
            self.seek_player_ms(seg.start_ms);
            if let Some(ref p) = self.player {
                p.play();
            }
        }
    }

    pub fn seek_player_ms(&mut self, ms: i64) {
        let secs = (ms.max(0) as f64) / 1000.0;
        self.player_time_s = secs;
        if let Some(ref p) = self.player {
            p.seek(secs);
        }
    }

    pub fn seek_player_delta_s(&mut self, delta_s: f64) {
        let dur = self.effective_duration_s();
        let next = (self.player_time_s + delta_s).clamp(0.0, dur.max(0.1));
        self.player_time_s = next;
        if let Some(ref p) = self.player {
            p.seek(next);
        }
    }

    pub fn step_player_frames(&mut self, frames: i32) {
        if let Some(ref p) = self.player {
            if p.is_playing() {
                p.pause();
            }
            p.step(frames);
            self.player_time_s = p.time();
        } else {
            self.seek_player_delta_s(frames as f64 * 0.04);
        }
    }

    pub fn cycle_playback_rate(&mut self) {
        let rates = [0.5_f32, 0.75, 1.0, 1.25, 1.5, 2.0];
        let cur = self.player.as_ref().map(|p| p.rate()).unwrap_or(1.0);
        let idx = rates
            .iter()
            .position(|&r| (r - cur).abs() < 0.05)
            .map(|i| (i + 1) % rates.len())
            .unwrap_or(2);
        let next = rates[idx];
        if let Some(ref p) = self.player {
            p.set_rate(next);
        }
        self.toast = Some(format!("Playback speed: {next:.2}×"));
    }

    pub fn toggle_mute(&mut self) {
        if let Some(ref p) = self.player {
            let muted = !p.muted();
            p.set_muted(muted);
        }
    }

    pub fn effective_duration_s(&self) -> f64 {
        let player_d = self
            .player
            .as_ref()
            .and_then(|p| p.duration())
            .unwrap_or(0.0);
        let seg_d = self
            .segments
            .iter()
            .map(|s| s.end_ms as f64 / 1000.0)
            .fold(0.0_f64, f64::max);
        player_d.max(self.player_duration_s).max(seg_d).max(1.0)
    }

    // ─── Subtitle Edit Pro Interactive Waveform: Zoom, Vertical Gain, Auto-Follow, Pan & Snap ───

    /// Maximum zoom allows zooming right down to a 2-second window even on 2.5-hour episodes.
    pub fn waveform_max_zoom(&self) -> f64 {
        let total = self.effective_duration_s();
        (total / 2.0).clamp(16.0, 4500.0)
    }

    /// Returns the currently visible `(view_start_s, view_end_s)` waveform viewport in seconds.
    pub fn waveform_window(&self) -> (f64, f64) {
        let total = self.effective_duration_s();
        let max_z = self.waveform_max_zoom();
        let zoom = self.waveform_zoom.clamp(1.0, max_z);
        let span = (total / zoom).clamp(2.0_f64.min(total), total);
        let max_start = (total - span).max(0.0);
        let start = self.waveform_scroll_s.clamp(0.0, max_start);
        (start, (start + span).min(total))
    }

    /// Sets the waveform zoom to show approximately `span_s` seconds (Subtitle Edit style),
    /// centered around the current playhead.
    pub fn set_waveform_span_s(&mut self, span_s: f64) {
        let total = self.effective_duration_s();
        if total <= span_s + 0.5 {
            self.waveform_zoom = 1.0;
            self.waveform_scroll_s = 0.0;
        } else {
            let max_z = self.waveform_max_zoom();
            self.waveform_zoom = (total / span_s.max(2.0)).clamp(1.0, max_z);
            let anchor = self.player_time_s;
            self.center_waveform_on(anchor);
        }
        self.waveform_auto_zoomed = true;
    }

    pub fn zoom_waveform(&mut self, factor: f64, anchor_frac: f64) {
        let total = self.effective_duration_s();
        let max_z = self.waveform_max_zoom();
        let (old_start, old_end) = self.waveform_window();
        let anchor_t = old_start + (old_end - old_start) * anchor_frac.clamp(0.0, 1.0);
        let new_zoom = (self.waveform_zoom * factor).clamp(1.0, max_z);
        self.waveform_zoom = new_zoom;
        let new_span = (total / new_zoom).clamp(2.0_f64.min(total), total);
        let max_start = (total - new_span).max(0.0);
        self.waveform_scroll_s =
            (anchor_t - new_span * anchor_frac.clamp(0.0, 1.0)).clamp(0.0, max_start);
        self.waveform_auto_zoomed = true;
    }

    pub fn reset_waveform_zoom(&mut self) {
        self.waveform_zoom = 1.0;
        self.waveform_scroll_s = 0.0;
        self.waveform_auto_zoomed = true;
    }

    pub fn apply_studio_layout(&mut self, layout: crate::settings::StudioLayout) {
        use crate::settings::StudioLayout;
        self.settings.studio_layout = layout;
        match layout {
            StudioLayout::CleanEditor => {
                self.settings.show_player = false;
                self.settings.show_timeline = false;
                self.settings.show_right_panel = true;
            }
            StudioLayout::WaveformMaster => {
                self.settings.show_player = true;
                self.settings.show_timeline = true;
                self.settings.show_right_panel = true;
                self.settings.timeline_height = self.settings.timeline_height.max(210.0);
            }
            _ => {
                self.settings.show_player = true;
                self.settings.show_timeline = true;
                self.settings.show_right_panel = true;
                if self.settings.timeline_height > 180.0 {
                    self.settings.timeline_height = 118.0;
                }
            }
        }
        self.layout_picker_open = false;
        self.settings_dirty = true;
        self.toast = Some(format!(
            "Studio Layout {}/9: {}",
            layout.number(),
            layout.label()
        ));
    }

    pub fn reset_studio_splitters(&mut self) {
        self.settings.sidebar_width = 196.0;
        self.settings.right_panel_width = 348.0;
        self.settings.monitor_width = 420.0;
        self.settings.player_height = 230.0;
        self.settings.timeline_height =
            if self.settings.studio_layout == crate::settings::StudioLayout::WaveformMaster {
                210.0
            } else {
                118.0
            };
        self.settings.editor_bar_height = 148.0;
        self.settings_dirty = true;
        self.toast = Some("Reset all Studio panel dividers to default sizes".to_string());
    }

    pub fn cycle_waveform_vzoom(&mut self) {
        self.waveform_vzoom = if self.waveform_vzoom < 1.3 {
            1.6
        } else if self.waveform_vzoom < 2.1 {
            2.4
        } else if self.waveform_vzoom < 3.2 {
            3.6
        } else {
            1.0
        };
    }

    pub fn adjust_waveform_vzoom(&mut self, factor: f32) {
        self.waveform_vzoom = (self.waveform_vzoom * factor).clamp(0.5, 4.5);
    }

    /// Keeps the playhead smoothly inside the zoomed waveform viewport (Subtitle Edit style).
    pub fn follow_playhead_in_waveform(&mut self) {
        if !self.waveform_follow_playhead || self.waveform_zoom <= 1.05 {
            return;
        }
        let total = self.effective_duration_s();
        let (vs, ve) = self.waveform_window();
        let span = (ve - vs).max(0.5);
        let t = self.player_time_s;
        // Page forward cleanly when playhead crosses 85% of the visible window, or jumps outside
        if t < vs || t > vs + span * 0.85 {
            let max_start = (total - span).max(0.0);
            self.waveform_scroll_s = (t - span * 0.15).clamp(0.0, max_start);
        }
    }

    pub fn pan_waveform(&mut self, delta_frac: f64) {
        let total = self.effective_duration_s();
        let (start, end) = self.waveform_window();
        let span = (end - start).max(0.5);
        let max_start = (total - span).max(0.0);
        self.waveform_scroll_s = (start + span * delta_frac).clamp(0.0, max_start);
    }

    pub fn center_waveform_on(&mut self, time_s: f64) {
        let total = self.effective_duration_s();
        let (start, end) = self.waveform_window();
        let span = (end - start).max(0.5);
        let max_start = (total - span).max(0.0);
        self.waveform_scroll_s = (time_s - span * 0.5).clamp(0.0, max_start);
    }

    /// Plays the active dragged waveform selection (or currently selected cue) and auto-stops at its end.
    pub fn play_waveform_selection_or_cue(&mut self) {
        let range = if let Some((a, b)) = self.waveform_selection {
            let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
            if (hi - lo) >= 0.15 {
                Some((lo, hi))
            } else {
                None
            }
        } else {
            None
        }
        .or_else(|| {
            self.selected_segment()
                .map(|c| (c.start_ms as f64 / 1000.0, c.end_ms as f64 / 1000.0))
        });

        let Some((start_s, end_s)) = range else {
            self.toggle_play();
            return;
        };
        if self.player.is_none() {
            let raw = self.input_path.text.trim().to_string();
            if !raw.is_empty() {
                let p = PathBuf::from(raw);
                if p.exists() {
                    self.load_media_player(&p);
                }
            }
        }
        self.player_time_s = start_s;
        self.waveform_play_stop_s = if self.loop_selected_cue {
            None
        } else {
            Some(end_s)
        };
        if let Some(ref p) = self.player {
            p.seek(start_s);
            p.play();
        }
    }

    /// Creates a new cue from the dragged waveform range selection (if active), or at the playhead.
    pub fn insert_cue_from_selection_or_playhead(&mut self) {
        if let Some((a, b)) = self.waveform_selection.take() {
            let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
            if (hi - lo) >= 0.20 {
                let start_ms = self.snap_ms_to_shot_cut((lo * 1000.0).round() as i64);
                let end_ms = self
                    .snap_ms_to_shot_cut((hi * 1000.0).round() as i64)
                    .max(start_ms + 300);
                self.push_undo("Insert Cue from Waveform Selection");
                let pos = self
                    .segments
                    .iter()
                    .position(|s| s.start_ms > start_ms)
                    .unwrap_or(self.segments.len());
                self.segments.insert(
                    pos,
                    TranscriptSegment {
                        index: pos + 1,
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
                for (i, seg) in self.segments.iter_mut().enumerate() {
                    seg.index = i + 1;
                }
                self.dirty = true;
                self.select_cue_no_seek(pos + 1);
                self.toast = Some(format!(
                    "Inserted cue #{:02} ({:.2}s → {:.2}s) from waveform selection.",
                    pos + 1,
                    start_ms as f64 / 1000.0,
                    end_ms as f64 / 1000.0
                ));
                return;
            }
        }
        self.insert_cue_at_playhead();
    }

    /// Searches `waveform_peaks` within `±450 ms` of `target_ms` (clamped to `min_ms..=max_ms`)
    /// for the quietest audio breath/silence valley so cue splits never chop mid-word.
    pub fn snap_split_ms_to_silence(
        &self,
        target_ms: i64,
        min_ms: i64,
        max_ms: i64,
    ) -> (i64, bool) {
        let clamped = target_ms.clamp(min_ms, max_ms);
        let n = self.waveform_peaks.len();
        let dur_ms = (self.effective_duration_s() * 1000.0).round() as i64;
        if n < 32 || dur_ms < 500 || max_ms <= min_ms + 80 {
            return (clamped, false);
        }
        let lo_ms = (clamped - 450).max(min_ms);
        let hi_ms = (clamped + 450).min(max_ms);
        let b_lo = (((lo_ms as f64 / dur_ms as f64) * n as f64).floor() as usize).min(n - 1);
        let b_hi = (((hi_ms as f64 / dur_ms as f64) * n as f64).ceil() as usize).min(n - 1);
        if b_hi <= b_lo + 2 {
            return (clamped, false);
        }
        let mut sum_all = 0.0_f32;
        for &v in &self.waveform_peaks[b_lo..=b_hi] {
            sum_all += v;
        }
        let avg = sum_all / ((b_hi - b_lo + 1) as f32).max(1.0);
        let mut best_bin = b_lo;
        let mut best_energy = f32::MAX;
        for i in b_lo..=b_hi {
            let l = self.waveform_peaks[i.saturating_sub(1)];
            let c = self.waveform_peaks[i];
            let r = self.waveform_peaks[(i + 1).min(n - 1)];
            let e = (l + c * 2.0 + r) * 0.25;
            if e < best_energy {
                best_energy = e;
                best_bin = i;
            }
        }
        if best_energy < (avg * 0.65).max(0.10) {
            let snapped_ms = (((best_bin as f64 + 0.5) / n as f64) * dur_ms as f64).round() as i64;
            let final_ms = snapped_ms.clamp(min_ms, max_ms);
            let moved = (final_ms - clamped).abs() >= 25;
            (final_ms, moved)
        } else {
            (clamped, false)
        }
    }

    /// Splits the selected cue at the video/waveform playhead (snapping cleanly to nearby silence
    /// & Whisper word boundaries when available); falls back to smart silence-midpoint split.
    pub fn split_selected_cue_at_playhead(&mut self) {
        let Some(sel_idx) = self.selected_index else {
            return;
        };
        let Some(pos) = self.segments.iter().position(|c| c.index == sel_idx) else {
            return;
        };
        let cur_ms = (self.player_time_s * 1000.0).round() as i64;
        let seg = self.segments[pos].clone();
        if cur_ms > seg.start_ms + 200 && cur_ms < seg.end_ms - 200 {
            self.sync_selected_editor_to_cue();
            self.push_undo("Split Cue at Playhead");
            let updated = self.segments[pos].clone();
            let (split_ms, snapped) =
                self.snap_split_ms_to_silence(cur_ms, updated.start_ms + 180, updated.end_ms - 180);
            let words: Vec<&str> = updated.text.split_whitespace().collect();
            let split_w = if words.len() >= 2 && updated.words.len() == words.len() {
                let by_ts = updated
                    .words
                    .iter()
                    .position(|w| (w.start_ms + w.end_ms) / 2 >= split_ms)
                    .unwrap_or(words.len() / 2);
                by_ts.clamp(1, words.len() - 1)
            } else {
                let frac = ((split_ms - updated.start_ms) as f64
                    / (updated.end_ms - updated.start_ms).max(1) as f64)
                    .clamp(0.15, 0.85);
                ((words.len() as f64 * frac).round() as usize)
                    .clamp(1, words.len().saturating_sub(1).max(1))
            };
            let (w1, w2) = if updated.words.len() == words.len() && words.len() >= 2 {
                (
                    updated.words[..split_w].to_vec(),
                    updated.words[split_w..].to_vec(),
                )
            } else {
                (Vec::new(), Vec::new())
            };
            let (t1, t2) = if words.len() >= 2 {
                vellum_core::subtitle::clean_split_pair(
                    &words[..split_w].join(" "),
                    &words[split_w..].join(" "),
                )
            } else {
                (
                    vellum_core::subtitle::clean_cue_punctuation(&updated.text),
                    String::new(),
                )
            };
            self.segments[pos].end_ms = (split_ms - 30).max(updated.start_ms + 120);
            self.segments[pos].text = t1;
            self.segments[pos].words = w1;
            self.segments.insert(
                pos + 1,
                TranscriptSegment {
                    index: pos + 2,
                    start_ms: (split_ms + 30).min(updated.end_ms - 120),
                    end_ms: updated.end_ms,
                    text: t2,
                    translation: None,
                    actor: updated.actor.clone(),
                    is_music: updated.is_music,
                    no_speech_prob: updated.no_speech_prob,
                    words: w2,
                },
            );
            for (i, c) in self.segments.iter_mut().enumerate() {
                c.index = i + 1;
            }
            self.dirty = true;
            self.select_cue_no_seek(pos + 2);
            self.toast = Some(format!(
                "Split cue #{:02} at {:.2}s{}.",
                pos + 1,
                split_ms as f64 / 1000.0,
                if snapped { " (snapped to silence)" } else { "" }
            ));
        } else {
            self.split_selected_cue();
        }
    }

    pub fn seek_player_seconds(&mut self, target_s: f64) {
        let total = self.effective_duration_s();
        let clamped = target_s.clamp(0.0, total);
        self.player_time_s = clamped;
        if let Some(ref p) = self.player {
            p.seek(clamped);
        }
    }

    fn snap_ms_to_shot_cut(&self, ms: i64) -> i64 {
        if !self.waveform_snap_shots || self.shot_changes_ms.is_empty() {
            return ms;
        }
        const SNAP_TOL_MS: i64 = 180;
        let mut best = ms;
        let mut best_dist = SNAP_TOL_MS + 1;
        for &cut in &self.shot_changes_ms {
            let d = (cut - ms).abs();
            if d < best_dist {
                best_dist = d;
                best = cut;
            }
        }
        best
    }

    pub fn begin_cue_drag(&mut self, cue_idx: usize) {
        if self.is_running() {
            return;
        }
        self.sync_selected_editor_to_cue();
        self.waveform_selection = None;
        self.select_cue_no_seek(cue_idx);
        self.waveform_drag_orig = self
            .segments
            .iter()
            .find(|s| s.index == cue_idx)
            .map(|seg| (cue_idx, seg.start_ms, seg.end_ms));
    }

    pub fn update_cue_drag(&mut self, cue_idx: usize, mode: CueDragMode, delta_ms: i64) {
        let Some((orig_idx, orig_start, orig_end)) = self.waveform_drag_orig else {
            return;
        };
        if orig_idx != cue_idx {
            return;
        }
        let max_ms = (self.effective_duration_s() * 1000.0).round() as i64;
        let min_duration = (orig_end - orig_start).clamp(1, 200);

        let (new_start, new_end) = match mode {
            CueDragMode::Move => {
                let dur = (orig_end - orig_start).max(min_duration);
                let raw_s = (orig_start + delta_ms).clamp(0, (max_ms - dur).max(0));
                let snapped_s = self
                    .snap_ms_to_shot_cut(raw_s)
                    .clamp(0, (max_ms - dur).max(0));
                (snapped_s, snapped_s + dur)
            }
            CueDragMode::ResizeStart => {
                let raw_s = (orig_start + delta_ms).clamp(0, (orig_end - min_duration).max(0));
                let snapped_s = self
                    .snap_ms_to_shot_cut(raw_s)
                    .clamp(0, (orig_end - min_duration).max(0));
                (snapped_s, orig_end)
            }
            CueDragMode::ResizeEnd => {
                let raw_e = (orig_end + delta_ms).clamp(
                    orig_start + min_duration,
                    max_ms.max(orig_start + min_duration),
                );
                let snapped_e = self.snap_ms_to_shot_cut(raw_e).clamp(
                    orig_start + min_duration,
                    max_ms.max(orig_start + min_duration),
                );
                (orig_start, snapped_e)
            }
        };

        if let Some(seg) = self.segments.iter_mut().find(|s| s.index == cue_idx) {
            seg.start_ms = new_start;
            seg.end_ms = new_end;
        }
    }

    pub fn end_cue_drag(&mut self, mode: CueDragMode, cancelled: bool) {
        let Some((idx, orig_start, orig_end)) = self.waveform_drag_orig.take() else {
            return;
        };
        let Some(pos) = self.segments.iter().position(|s| s.index == idx) else {
            return;
        };
        let (start, end) = (self.segments[pos].start_ms, self.segments[pos].end_ms);
        if (start, end) == (orig_start, orig_end) {
            return;
        }
        self.segments[pos].start_ms = orig_start;
        self.segments[pos].end_ms = orig_end;
        if cancelled {
            return;
        }

        let label = match mode {
            CueDragMode::Move => format!("Move Cue #{idx:02}"),
            CueDragMode::ResizeStart => format!("Trim Start #{idx:02}"),
            CueDragMode::ResizeEnd => format!("Trim End #{idx:02}"),
        };
        self.push_undo(&label);
        self.segments[pos].start_ms = start;
        self.segments[pos].end_ms = end;
        self.segments.sort_by_key(|s| (s.start_ms, s.end_ms));
        let new_pos = self
            .segments
            .iter()
            .position(|s| s.index == idx)
            .unwrap_or(pos);
        vellum_core::edit::reindex_segments(&mut self.segments);
        if new_pos != pos {
            self.selected_indices.clear();
            self.select_cue_no_seek(new_pos + 1);
        }
        self.mark_project_unsaved();
    }

    pub fn insert_cue_at_playhead(&mut self) {
        if self.is_running() {
            return;
        }
        self.sync_selected_editor_to_cue();
        self.push_undo("Add Subtitle at Playhead");
        let max_ms = (self.effective_duration_s() * 1000.0).round() as i64;
        let start_ms = ((self.player_time_s * 1000.0).round() as i64).clamp(0, max_ms - 1);
        let end_ms = (start_ms + 2500).min(max_ms);
        let pos = self
            .segments
            .partition_point(|seg| (seg.start_ms, seg.end_ms) <= (start_ms, end_ms));
        self.segments.insert(
            pos,
            TranscriptSegment {
                index: 0,
                start_ms,
                end_ms,
                text: String::new(),
                translation: None,
                is_music: false,
                no_speech_prob: 0.0,
                actor: None,
                words: Vec::new(),
            },
        );
        vellum_core::edit::reindex_segments(&mut self.segments);
        self.selected_indices.clear();
        self.waveform_selection = None;
        self.select_cue_no_seek(pos + 1);
        self.mark_project_unsaved();
        self.toast = Some(format!(
            "Added subtitle #{:02} at {:.2}s",
            pos + 1,
            start_ms as f64 / 1000.0
        ));
    }

    pub fn active_cue_at_playhead(&self) -> Option<&TranscriptSegment> {
        let t_ms = (self.player_time_s * 1000.0).round() as i64;
        if let Some(seg) = self
            .segments
            .iter()
            .find(|s| t_ms >= s.start_ms && t_ms < s.end_ms)
        {
            return Some(seg);
        }
        let is_playing = self.player.as_ref().is_some_and(|p| p.is_playing());
        if !is_playing {
            return self.selected_segment();
        }
        None
    }

    pub fn set_selected_in_from_playhead(&mut self) {
        let Some(sel) = self.selected_index else {
            return;
        };
        let t_ms = (self.player_time_s * 1000.0).round() as i64;
        self.push_undo(&format!("Set In #{sel:02}"));
        if let Some(seg) = self.segments.iter_mut().find(|s| s.index == sel) {
            seg.start_ms = t_ms.clamp(0, (seg.end_ms - 200).max(0));
            if seg.end_ms <= seg.start_ms {
                seg.end_ms = seg.start_ms + 1000;
            }
            self.dirty = true;
            self.toast = Some(format!(
                "Set cue #{sel:02} In → {:.2}s",
                seg.start_ms as f64 / 1000.0
            ));
        }
    }

    pub fn set_selected_out_from_playhead(&mut self) {
        let Some(sel) = self.selected_index else {
            return;
        };
        let t_ms = (self.player_time_s * 1000.0).round() as i64;
        self.push_undo(&format!("Set Out #{sel:02}"));
        if let Some(seg) = self.segments.iter_mut().find(|s| s.index == sel) {
            seg.end_ms = t_ms.max(seg.start_ms + 200);
            self.dirty = true;
            self.toast = Some(format!(
                "Set cue #{sel:02} Out → {:.2}s",
                seg.end_ms as f64 / 1000.0
            ));
        }
    }
}
