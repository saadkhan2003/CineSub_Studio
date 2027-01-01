use super::{BgMessage, JobStatus, State};
use crate::i18n::UiLocale;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use vellum_core::edit::remux_multilang_mkv;
use vellum_core::languages::{GenreTone, SourceLanguage, TargetLanguage};
use vellum_core::subtitle::{
    BurnTrackMode, SocialCaptionStyle, write_ass_for_track, write_translated_srt_with_wrap,
};
use vellum_core::translate::translate_segments_with_status;

impl State {
    pub fn source_lang_code(&self) -> &'static str {
        self.settings.source_lang.short_code()
    }

    pub fn source_lang_label(&self) -> &'static str {
        self.settings.source_lang.label()
    }

    pub fn target_lang_code(&self) -> &'static str {
        self.settings.target_lang.short_code()
    }

    pub fn select_source_language(&mut self, lang: SourceLanguage) {
        self.settings.source_lang = lang;
        self.settings_dirty = true;
        self.toast = Some(format!("Source language → {}", lang.label()));
    }

    pub fn select_genre_tone(&mut self, genre: GenreTone) {
        self.settings.genre_tone = genre;
        self.settings_dirty = true;
        self.toast = Some(format!("Genre & tone preset → {}", genre.label()));
    }

    pub fn select_ui_locale(&mut self, locale: UiLocale) {
        self.settings.ui_locale = locale;
        self.settings_dirty = true;
        self.toast = Some(format!("Interface language → {}", locale.label()));
    }

    pub fn set_social_caption_style(&mut self, style: SocialCaptionStyle) {
        self.settings.social_caption_style = style;
        self.settings_dirty = true;
        self.toast = Some(format!("9:16 Social Karaoke style → {}", style.label()));
    }

    pub fn toggle_social_karaoke_on_9x16(&mut self) {
        self.settings.use_social_karaoke_on_9x16 = !self.settings.use_social_karaoke_on_9x16;
        self.settings_dirty = true;
    }

    pub fn toggle_multilang_target(&mut self, lang: TargetLanguage) {
        if let Some(pos) = self.multilang_targets.iter().position(|&l| l == lang) {
            self.multilang_targets.remove(pos);
        } else {
            self.multilang_targets.push(lang);
        }
    }

    pub fn open_onboarding(&mut self) {
        self.onboarding_step = 0;
        self.walkthrough_active = false;
        self.onboarding_open = true;
    }

    /// Applies one of 5 1-click onboarding creator profiles (auto-tunes Source Lang, Genre,
    /// Series Bible, Word Limits, and 9:16 Karaoke defaults).
    pub fn apply_onboarding_profile(&mut self, profile_id: u8) {
        self.onboarding_profile = profile_id;
        match profile_id {
            0 => {
                // Hollywood / Global Cinema
                self.settings.source_lang = SourceLanguage::Auto;
                self.settings.genre_tone = GenreTone::HollywoodCinema;
                self.series = vellum_core::glossary::SeriesPreset::HollywoodCinema;
                self.settings.default_series = self.series;
                self.settings.export_platform =
                    vellum_core::edit::ExportPlatformPreset::Standard16x9;
                self.apply_word_limit_preset(7, 14, 42, "Netflix Cinema");
            }
            1 => {
                // Turkish Historical Series
                self.settings.source_lang = SourceLanguage::Turkish;
                self.settings.target_lang = TargetLanguage::Urdu;
                self.settings.genre_tone = GenreTone::OttomanHistorical;
                self.series = vellum_core::glossary::SeriesPreset::Mehmed;
                self.settings.default_series = self.series;
                self.settings.ass_style.font_name = TargetLanguage::Urdu.default_font().to_string();
                self.settings.export_platform =
                    vellum_core::edit::ExportPlatformPreset::Standard16x9;
                self.apply_word_limit_preset(7, 14, 42, "Broadcast Drama");
            }
            2 => {
                // Anime & K-Drama
                self.settings.source_lang = SourceLanguage::Auto;
                self.settings.genre_tone = GenreTone::AnimeKDrama;
                self.series = vellum_core::glossary::SeriesPreset::AnimeJapanese;
                self.settings.default_series = self.series;
                self.settings.export_platform =
                    vellum_core::edit::ExportPlatformPreset::Standard16x9;
                self.apply_word_limit_preset(7, 14, 42, "Anime / K-Drama");
            }
            3 => {
                // YouTube Shorts / TikTok / Reels (9:16)
                self.settings.source_lang = SourceLanguage::Auto;
                self.settings.genre_tone = GenreTone::DocumentaryYouTube;
                self.series = vellum_core::glossary::SeriesPreset::DocumentaryYouTube;
                self.settings.default_series = self.series;
                self.settings.export_platform =
                    vellum_core::edit::ExportPlatformPreset::Vertical9x16;
                self.settings.use_social_karaoke_on_9x16 = true;
                self.apply_word_limit_preset(5, 10, 32, "Reels / Shorts");
            }
            _ => {
                // Documentary / Podcast / Custom
                self.settings.source_lang = SourceLanguage::Auto;
                self.settings.genre_tone = GenreTone::DocumentaryYouTube;
                self.series = vellum_core::glossary::SeriesPreset::None;
                self.settings.default_series = self.series;
                self.settings.export_platform =
                    vellum_core::edit::ExportPlatformPreset::Standard16x9;
                self.apply_word_limit_preset(7, 14, 42, "Documentary");
            }
        }
        self.reload_series_memory();
        self.settings_dirty = true;
    }

    pub fn start_walkthrough_tour(&mut self) {
        self.onboarding_open = false;
        self.settings.onboarding_completed = true;
        self.settings_dirty = true;
        self.walkthrough_active = true;
        self.walkthrough_step = 0;
        self.navigate_for_walkthrough_step(0);
    }

    pub fn walkthrough_set_step(&mut self, step: usize) {
        let clamped = step.min(5);
        self.walkthrough_step = clamped;
        self.navigate_for_walkthrough_step(clamped);
    }

    pub fn walkthrough_next(&mut self) {
        if self.walkthrough_step >= 5 {
            self.finish_walkthrough_tour();
        } else {
            self.walkthrough_set_step(self.walkthrough_step + 1);
        }
    }

    pub fn walkthrough_prev(&mut self) {
        if self.walkthrough_step > 0 {
            self.walkthrough_set_step(self.walkthrough_step - 1);
        }
    }

    pub fn finish_walkthrough_tour(&mut self) {
        self.walkthrough_active = false;
        self.settings.walkthrough_completed = true;
        self.settings_dirty = true;
        self.page = super::NavPage::Studio;
        self.toast = Some(
            "Guided tour complete — you're ready to produce! (Press F1 anytime for shortcuts)"
                .into(),
        );
    }

    fn navigate_for_walkthrough_step(&mut self, step: usize) {
        self.close_dropdown();
        self.page = match step {
            0 => super::NavPage::Dashboard,
            1 => super::NavPage::Studio,
            2 => super::NavPage::Translator,
            3 => super::NavPage::Glossaries,
            4 => super::NavPage::AssaDesigner,
            _ => super::NavPage::ExportBurn,
        };
    }

    pub fn toggle_dropdown(&mut self, kind: crate::ui::dropdown::DropdownKind, anchor_key: String) {
        self.sidebar_notifs_open = false;
        if self.open_dropdown == Some(kind)
            && self.open_dropdown_anchor.as_deref() == Some(anchor_key.as_str())
        {
            self.open_dropdown = None;
            self.open_dropdown_anchor = None;
            self.open_dropdown_rect = None;
            self.dropdown_hover_idx = 0;
        } else {
            if kind == crate::ui::dropdown::DropdownKind::YouTubeCookies {
                if self.url_downloading {
                    return;
                }
                self.url_installed_browsers = vellum_core::ytdl::installed_cookie_browsers();
                self.url_cookie_browser = self
                    .url_cookie_browser
                    .filter(|browser| self.url_installed_browsers.contains(browser));
            }
            self.open_dropdown = Some(kind);
            self.open_dropdown_anchor = Some(anchor_key);
            self.open_dropdown_rect = None;
            self.dropdown_search.replace_text(String::new());
            self.dropdown_hover_idx = crate::ui::dropdown::initial_dropdown_focus_idx(self, kind);
        }
    }

    pub fn close_dropdown(&mut self) {
        self.open_dropdown = None;
        self.open_dropdown_anchor = None;
        self.open_dropdown_rect = None;
        self.dropdown_hover_idx = 0;
        self.dropdown_search.replace_text(String::new());
    }

    pub fn complete_onboarding(&mut self) {
        self.onboarding_open = false;
        self.settings.onboarding_completed = true;
        if let Err(error) = self.persist_settings() {
            self.toast = Some(error);
            return;
        }
        self.toast = Some(format!(
            "Vellum configured: {} → {} ({})",
            self.settings.source_lang.label(),
            self.settings.target_lang.label(),
            self.settings.genre_tone.label()
        ));
    }

    /// Translates the active episode into ALL selected `multilang_targets` sequentially in a
    /// background worker, writing `<stem>.<lang>.srt` and `<stem>.<lang>.ass` for each language,
    /// and optionally muxing all tracks into a single multi-track `.mkv` container!
    pub fn start_multilang_translate_and_export(&mut self) {
        if self.is_running() || self.multilang_running {
            return;
        }
        if self.segments.is_empty() {
            self.toast =
                Some("Load or transcribe subtitles first before multi-language export.".into());
            return;
        }
        if self.multilang_targets.is_empty() {
            self.toast =
                Some("Select at least one target language in Multi-Language Studio.".into());
            return;
        }
        self.sync_selected_editor_to_cue();
        self.sync_text_settings();

        let base_cfg = self.build_translate_config(self.series);
        if self.settings.provider.requires_api_key() && base_cfg.api_key.is_empty() {
            self.status = JobStatus::Error(format!(
                "Enter an API key for {} before running Multi-Language export.",
                self.settings.provider.label()
            ));
            return;
        }

        let targets = self.multilang_targets.clone();
        let segs_orig = self.segments.clone();
        let raw_media = self.input_path.text.trim().to_string();
        let source_path = (!raw_media.is_empty() && Path::new(&raw_media).exists())
            .then(|| PathBuf::from(&raw_media));
        let mux_source = source_path
            .as_deref()
            .filter(|path| !super::types::is_subtitle_file(path))
            .map(Path::to_path_buf);
        let stem = source_path
            .as_deref()
            .and_then(|p| p.file_stem())
            .and_then(|s| s.to_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("vellum_episode")
            .to_string();
        let mux_mkv = self.multilang_mux_mkv && mux_source.is_some();
        let ass_base_style = self.settings.ass_style.clone();

        let cancel = Arc::new(AtomicBool::new(false));
        self.ai_cancel = Some(Arc::clone(&cancel));
        self.ai_running = true;
        self.multilang_running = true;
        let total_langs = targets.len();
        self.status = JobStatus::Running {
            stage: format!("Multi-Language Localization (0/{total_langs})..."),
            progress: 0.04,
            detail: format!(
                "{} → {}",
                self.settings.source_lang.short_code(),
                targets
                    .iter()
                    .map(|l| l.short_code())
                    .collect::<Vec<_>>()
                    .join(", ")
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

            let out_dir = match super::export_folder::create_for_source(
                source_path.as_deref(),
                &stem,
                "multilang",
            ) {
                Ok(directory) => directory,
                Err(error) => {
                    let _ = tx.send(BgMessage::MultiLangFailed(format!(
                        "Cannot create the output folder: {error}"
                    )));
                    notify();
                    return;
                }
            };
            let mut exported_files: Vec<PathBuf> = Vec::new();
            let mut mkv_tracks: Vec<(TargetLanguage, PathBuf)> = Vec::new();

            for (lang_idx, lang) in targets.iter().copied().enumerate() {
                if cancel.load(Ordering::Relaxed) {
                    let _ = tx.send(BgMessage::MultiLangFailed("Cancelled by user".into()));
                    notify();
                    return;
                }
                let _ = tx.send(BgMessage::MultiLangProgress {
                    lang_idx: lang_idx + 1,
                    total_langs,
                    lang_label: lang.label().to_string(),
                    detail: format!(
                        "Translating {} cues to {}...",
                        segs_orig.len(),
                        lang.label()
                    ),
                });
                notify();

                let mut cfg = base_cfg.clone();
                cfg.target = lang;
                let mut segs_lang = segs_orig.clone();
                let res = translate_segments_with_status(
                    &segs_orig,
                    &cfg,
                    Some(cancel.as_ref()),
                    |done, total, pairs| {
                        for &(idx, ref tr) in pairs {
                            if let Some(s) = segs_lang.iter_mut().find(|x| x.index == idx) {
                                s.translation = Some(tr.clone());
                            }
                        }
                        let _ = tx.send(BgMessage::MultiLangProgress {
                            lang_idx: lang_idx + 1,
                            total_langs,
                            lang_label: lang.label().to_string(),
                            detail: format!(
                                "{}: {done}/{total} cues translated",
                                lang.short_code()
                            ),
                        });
                        notify();
                    },
                    |status_msg| {
                        let _ = tx.send(BgMessage::AiStreamStatus(format!(
                            "[{}] {status_msg}",
                            lang.short_code()
                        )));
                        notify();
                    },
                );

                match res {
                    Ok(_) => {
                        let wrap = lang.netflix_max_chars_per_line();
                        let srt_base = out_dir.path().join(format!("{stem}.srt"));
                        if let Ok(srt_path) = write_translated_srt_with_wrap(
                            &segs_lang,
                            &srt_base,
                            lang.code(),
                            false,
                            wrap,
                        ) {
                            exported_files.push(srt_path);
                        }
                        let mut lang_style = ass_base_style.clone();
                        lang_style.font_name = lang.default_font().to_string();
                        let ass_path = out_dir.path().join(format!("{stem}.{}.ass", lang.code()));
                        if write_ass_for_track(
                            &segs_lang,
                            &ass_path,
                            BurnTrackMode::TranslatedOnly,
                            wrap,
                            &lang_style,
                        )
                        .is_ok()
                        {
                            mkv_tracks.push((lang, ass_path.clone()));
                            exported_files.push(ass_path);
                        }
                    }
                    Err(e) => {
                        let _ = tx.send(BgMessage::MultiLangFailed(format!(
                            "{} failed: {e:#}",
                            lang.label()
                        )));
                        notify();
                        return;
                    }
                }
            }

            let mut mkv_out: Option<PathBuf> = None;
            if mux_mkv
                && !mkv_tracks.is_empty()
                && let Some(ref mp) = mux_source
            {
                let _ = tx.send(BgMessage::MultiLangProgress {
                    lang_idx: total_langs,
                    total_langs,
                    lang_label: "MKV Mux".to_string(),
                    detail: format!("Muxing {} language tracks into MKV...", mkv_tracks.len()),
                });
                notify();
                let out_mkv = out_dir.path().join(format!("{stem}_multilang.mkv"));
                if let Ok(path) = remux_multilang_mkv(mp, &out_mkv, &mkv_tracks) {
                    mkv_out = Some(path);
                }
            }

            if !exported_files.is_empty() || mkv_out.is_some() {
                let _ = out_dir.keep();
            }
            let _ = tx.send(BgMessage::MultiLangDone {
                languages_done: total_langs,
                exported_files,
                mkv_path: mkv_out,
            });
            notify();
        });
    }
}
