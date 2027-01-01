#![forbid(unsafe_code)]
#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod i18n;
mod settings;
mod shadcn;
mod shortcuts;
mod state;
mod ui;
mod ui_pages;
mod ui_settings;
mod ui_tools;

use rune::AppSpec;
use settings::{AccentColor, AppSettings, StudioLayout, ThemeMode};
use state::{
    JobStatus, LAUNCHER_SIZE, LauncherPage, NavPage, QueueItem, QueueItemStatus, SettingsTab,
    State, StudioDockTab, StyleSubTab, ToolsSubTab, load_logo_pixels_from_path, poll,
};
use std::path::PathBuf;
use ui::view;
use vellum_core::edit::{LOGO_BACKING_CHARCOAL, LogoPlacementMode, LogoSizeMode};
use vellum_core::glossary::SeriesPreset;
use vellum_core::subtitle::{
    AssAlignment, AssBorderStyle, AssColorPreset, AssEffect, AssStylePreset, BurnTrackMode,
    TranscriptSegment,
};
use vellum_core::translate::TargetLanguage;

fn seed_bilingual_segments() -> Vec<TranscriptSegment> {
    vec![
        TranscriptSegment {
            index: 1,
            start_ms: 960,
            end_ms: 4260,
            text: "Sarıyer Kola Mehmed Fetihler Sultanını sunar.".to_string(),
            translation: Some("Sarıyer Kola presents Mehmed: Sultan of Conquests.".to_string()),
            is_music: false,
            no_speech_prob: 0.02,
            actor: Some("Narrator".to_string()),
            words: Vec::new(),
        },
        TranscriptSegment {
            index: 2,
            start_ms: 5100,
            end_ms: 16630,
            text: "Ne destanlar yazılır, ey canım rinanay, rinanay.".to_string(),
            translation: Some("What epics are written, O my soul, rinanay, rinanay.".to_string()),
            is_music: true,
            no_speech_prob: 0.04,
            actor: None,
            words: Vec::new(),
        },
        TranscriptSegment {
            index: 3,
            start_ms: 16630,
            end_ms: 19110,
            text: "Ömrüm yolunuza feda olsun hünkarım.".to_string(),
            translation: Some("May my life be sacrificed in your path, My Sultan.".to_string()),
            is_music: false,
            no_speech_prob: 0.03,
            actor: Some("Bali Bey".to_string()),
            words: Vec::new(),
        },
        TranscriptSegment {
            index: 4,
            start_ms: 19130,
            end_ms: 22700,
            text: "Gayrı kader kimin hükmünün yürüyeceğini göstermiştir.".to_string(),
            translation: Some("Destiny has now shown whose decree shall prevail.".to_string()),
            is_music: false,
            no_speech_prob: 0.02,
            actor: Some("Sultan Mehmed".to_string()),
            words: Vec::new(),
        },
        TranscriptSegment {
            index: 5,
            start_ms: 22710,
            end_ms: 24320,
            text: "Ben töre bilirim.".to_string(),
            translation: Some("I know the ancient law.".to_string()),
            is_music: false,
            no_speech_prob: 0.02,
            actor: Some("Sultan Mehmed".to_string()),
            words: Vec::new(),
        },
        TranscriptSegment {
            index: 6,
            start_ms: 24330,
            end_ms: 29900,
            text: "Senin padişahının dindaşına ettiğini ben kafire dahi etmem.".to_string(),
            translation: Some(
                "What your Sultan did to his own coreligionist, I would not even do to an infidel."
                    .to_string(),
            ),
            is_music: false,
            no_speech_prob: 0.01,
            actor: Some("Sultan Mehmed".to_string()),
            words: Vec::new(),
        },
    ]
}

fn seed_queue() -> Vec<QueueItem> {
    vec![
        QueueItem {
            id: 1,
            path: PathBuf::from("/home/saad/Videos/Kurulus-Osman-Bolum-194.mp4"),
            series: SeriesPreset::KurulusOsman,
            status: QueueItemStatus::Done {
                cues: 1412,
                music: 18,
                outputs: Vec::new(),
            },
        },
        QueueItem {
            id: 2,
            path: PathBuf::from("/home/saad/Videos/Kurulus-Osman-Bolum-195.mp4"),
            series: SeriesPreset::KurulusOsman,
            status: QueueItemStatus::Running {
                progress: 0.68,
                stage: "Whisper 134/196".to_string(),
            },
        },
        QueueItem {
            id: 3,
            path: PathBuf::from("/home/saad/Videos/Kurulus-Osman-Bolum-196.mp4"),
            series: SeriesPreset::KurulusOsman,
            status: QueueItemStatus::Pending,
        },
        QueueItem {
            id: 4,
            path: PathBuf::from("/home/saad/Videos/Mehmed-Fetihler-Sultani-97.mp4"),
            series: SeriesPreset::Mehmed,
            status: QueueItemStatus::Pending,
        },
    ]
}

fn scene_dashboard(s: &mut State) {
    s.launcher = None;
    s.settings.theme = ThemeMode::ZincDark;
    s.settings.accent = AccentColor::Indigo;
    s.settings.text_scale = 1.0;
    s.page = NavPage::Dashboard;
    s.series = SeriesPreset::Mehmed;
    s.segments = seed_bilingual_segments();
    s.queue = seed_queue();
    s.input_path
        .replace_text("/home/saad/Downloads/Mehmed-Fetihler-Sultani-96-Fragman.mp4");
}

fn seed_waveform() -> Vec<f32> {
    let n = 2400usize;
    let dur_s = 58.2_f32;
    (0..n)
        .map(|i| {
            let t = (i as f32 / n as f32) * dur_s;
            // Realistic Turkish drama speech syllables + full-bodied orchestral music cue (5.1..16.6s)
            let syll = (t * 17.3).sin().abs() * 0.55
                + (t * 31.7).cos().abs() * 0.30
                + (t * 63.1).sin().abs() * 0.15;
            let phrase = (0.55 + 0.45 * (t * 2.9).sin()).clamp(0.12, 1.0);
            let micro = 0.72 + 0.28 * (t * 113.0).sin().abs();
            if (5.10..=16.63).contains(&t) {
                // Rich orchestral drum + Ney + vocals music passage
                let beat = 0.65 + 0.35 * (t * 8.4).sin().abs().powf(0.6);
                let melody = 0.72 + 0.28 * (t * 21.5).cos().abs();
                (0.32 + 0.66 * beat * melody * micro).clamp(0.18, 0.98)
            } else if (0.96..=4.26).contains(&t)
                || (16.63..=19.11).contains(&t)
                || (19.13..=22.70).contains(&t)
                || (22.71..=24.32).contains(&t)
                || (24.33..=29.90).contains(&t)
            {
                // Dialogue speech bursts with crisp consonant peaks & brief word gaps
                let pause = if (t * 3.7).sin() > -0.68 { 1.0 } else { 0.16 };
                (0.08 + 0.76 * syll * phrase * pause * micro).clamp(0.05, 0.92)
            } else if (34.0..=48.0).contains(&t) {
                // Dramatic background score swell in trailer second half
                let swell = ((t - 34.0) / 14.0 * std::f32::consts::PI).sin().abs();
                (0.08 + 0.52 * swell * (0.6 + 0.4 * syll) * micro).clamp(0.04, 0.68)
            } else {
                // Quiet room tone / atmospheric wind
                (0.04 + 0.09 * syll * micro).clamp(0.03, 0.18)
            }
        })
        .collect()
}

fn scene_studio(s: &mut State) {
    s.settings = AppSettings::default();
    s.settings.theme = ThemeMode::ZincDark;
    s.settings.accent = AccentColor::Indigo;
    s.settings.text_scale = 1.0;
    s.settings.show_right_panel = true;
    s.settings.show_player = true;
    s.settings.show_waveform = true;
    s.settings.player_height = 200.0;
    s.page = NavPage::Studio;
    s.studio_dock = StudioDockTab::Cue;
    s.series = SeriesPreset::Mehmed;
    s.settings.target_lang = TargetLanguage::English;
    s.input_path
        .replace_text("/home/saad/Downloads/Mehmed-Fetihler-Sultani-96-Fragman.mp4");
    s.segments = seed_bilingual_segments();
    s.player = None;
    s.player_path = None;
    s.player_audio_only = false;
    s.player_duration_s = 58.2;
    s.waveform_peaks = seed_waveform();
    s.logo_pixels = None;
    s.settings.logo.enabled = false;
    s.select_cue(3);
    s.status = JobStatus::Done {
        summary: "6 cues (1 ♪ music) · 58.2s audio in 12.1s (4.81× real-time · Vulkan FP16)"
            .to_string(),
    };
}

fn scene_studio_subtitle_only(s: &mut State) {
    scene_studio(s);
    s.input_path.replace_text("/example/Episode 01.srt");
    s.player_duration_s = 0.0;
    s.waveform_peaks.clear();
    s.status = JobStatus::Idle;
}

fn scene_studio_empty(s: &mut State) {
    scene_studio(s);
    s.segments.clear();
    s.selected_index = None;
    s.cue_editor.replace_text("");
    s.translation_editor.replace_text("");
    s.status = JobStatus::Idle;
}

fn scene_launcher_new(s: &mut State) {
    s.launcher = Some(LauncherPage::NewProject);
}

fn scene_launcher_link(s: &mut State) {
    s.launcher = Some(LauncherPage::ImportLink);
}

fn scene_launcher_browser_cookies(s: &mut State) {
    scene_launcher_link(s);
    s.toggle_dropdown(
        crate::ui::dropdown::DropdownKind::YouTubeCookies,
        "dash-url-cookie-browser".into(),
    );
}

fn scene_launcher_setup(s: &mut State) {
    s.launcher = Some(LauncherPage::Setup);
}

fn scene_studio_media_setup(s: &mut State) {
    scene_studio_empty(s);
    s.onboarding_open = false;
    s.launcher = Some(LauncherPage::Projects);
    s.local_media_choice = Some(std::path::PathBuf::from("/example/Episode 01.mp4"));
}

fn scene_studio_stacked(s: &mut State) {
    scene_studio(s);
    s.settings.studio_layout = StudioLayout::Stacked;
    s.settings.player_height = 248.0;
}

fn scene_studio_140(s: &mut State) {
    scene_studio(s);
    s.settings.text_scale = 1.40;
    s.settings.show_player = false;
    s.settings.show_right_panel = true;
    s.select_cue(2);
}

fn scene_studio_tools(s: &mut State) {
    scene_studio(s);
    s.studio_dock = StudioDockTab::Tools;
    s.tools_sub_tab = ToolsSubTab::Edit;
    let logo_path = s.project_root.join("assets/vellum-256.png");
    if let Some((px, aspect, bounds)) = load_logo_pixels_from_path(&logo_path, 256) {
        s.logo_pixels = Some(px);
        s.logo_aspect = aspect;
        s.settings.logo.logo_path = logo_path.to_string_lossy().into_owned();
        s.settings.logo.logo_visible_bounds = bounds;
        s.settings.logo.enabled = true;
    }
    if let Some(c4) = s.segments.get_mut(3) {
        c4.end_ms = 23_100;
    }
    s.select_cue(2);
}

fn scene_studio_style_logo(s: &mut State) {
    scene_studio_tools(s);
    s.studio_dock = StudioDockTab::Style;
    s.style_sub_tab = StyleSubTab::Logo;
    s.settings.logo.placement_mode = LogoPlacementMode::Pixels;
    s.settings.logo.x_px = 1580;
    s.settings.logo.y_px = 64;
    s.settings.logo.size_mode = LogoSizeMode::ExactPixels;
    s.settings.logo.width_px = 260;
    s.settings.logo.height_px = 260;
    s.settings.logo.rotation_deg = -6.0;
    s.settings.logo.opacity_pct = 92;
    s.sync_logo_inputs_from_settings();
    s.select_cue(3);
}

fn scene_studio_style_assa(s: &mut State) {
    scene_studio_tools(s);
    s.studio_dock = StudioDockTab::Style;
    s.style_sub_tab = StyleSubTab::Assa;
    s.settings.ass_style.primary_color = AssColorPreset::Gold;
    s.settings.ass_style.alignment = AssAlignment::BottomCenter;
    s.settings.ass_style.border_style = AssBorderStyle::OpaqueBox;
    s.settings.ass_style.back_opacity_pct = 72;
    s.settings.ass_style.effect = AssEffect::Fade;
    s.select_cue(4);
}

fn scene_studio_sync(s: &mut State) {
    scene_studio_tools(s);
    s.studio_dock = StudioDockTab::Tools;
    s.tools_sub_tab = ToolsSubTab::Sync;
    s.shot_changes_ms = vec![4_300, 16_600, 24_300, 38_500, 49_100];
    s.select_cue(3);
}

fn scene_studio_qc(s: &mut State) {
    scene_studio_tools(s);
    s.studio_dock = StudioDockTab::Tools;
    s.tools_sub_tab = ToolsSubTab::Qc;
    s.select_cue(4);
}

fn scene_studio_export(s: &mut State) {
    scene_studio_tools(s);
    s.studio_dock = StudioDockTab::Tools;
    s.tools_sub_tab = ToolsSubTab::Stats;
    s.select_cue(3);
}

fn scene_studio_audio(s: &mut State) {
    scene_studio(s);
    s.player_audio_only = true;
    s.input_path
        .replace_text("/home/saad/Downloads/Mehmed-Fetihler-Sultani-OST.mp3");
    s.select_cue(2);
}

fn scene_studio_light(s: &mut State) {
    scene_studio(s);
    s.settings.theme = ThemeMode::CrispLight;
    s.settings.accent = AccentColor::Indigo;
}

fn scene_settings(s: &mut State) {
    scene_studio(s);
    s.page = NavPage::Settings;
    s.settings_tab = SettingsTab::Appearance;
}

fn scene_unsaved_navigation(s: &mut State) {
    scene_settings(s);
    s.onboarding_open = false;
    s.walkthrough_active = false;
    s.toggle_theme();
    s.open_page(NavPage::BatchQueue);
}

fn scene_settings_zoomed(s: &mut State) {
    scene_studio(s);
    s.page = NavPage::Settings;
    s.settings_tab = SettingsTab::AudioVad;
    s.settings.text_scale = 1.25;
}

fn scene_queue(s: &mut State) {
    scene_studio(s);
    s.page = NavPage::BatchQueue;
    s.queue = seed_queue();
    s.settings.auto_translate_after = true;
    s.status = JobStatus::Running {
        stage: "Stage 2/2 · Transcribing Turkish on Vulkan GPU".to_string(),
        progress: 0.68,
        detail: "Episode 2/4 · Chunk 134/196 · ETA 8m 12s".to_string(),
    };
}

fn scene_translator(s: &mut State) {
    scene_studio(s);
    s.page = NavPage::Translator;
    s.settings.target_lang = TargetLanguage::Urdu;
    s.settings.provider = vellum_core::translate::ProviderPreset::AntigravityAcp;
    s.settings.api_endpoint = "antigravity-acp".to_string();
    s.settings.api_model = "gemini-4-carbon-low".to_string();
    s.api_endpoint.replace_text("antigravity-acp");
    s.api_model.replace_text("gemini-4-carbon-low");
    s.episode_notes.replace_text(
        "Episode 96 Trailer: Sultan Mehmed confronts enemy envoy; TRT 1 broadcast Urdu tone.",
    );
    s.custom_glossary
        .replace_text("Bali Bey => بالی بے\nFerrante => فرنانڈینو");
    let urdu_lines = [
        "ساریئر کولا پیش کرتا ہے، محمد: سلطانِ فتوحات۔",
        "کیا کیا داستانیں رقم ہوتی ہیں، اے جانِ من، ری نا نائے۔",
        "حضور، میری جان آپ کی راہ میں قربان ہو۔",
        "اب تقدیر نے دکھا دیا ہے کہ کس کا حکم چلے گا۔",
        "میں رسم و رواج کا پابند ہوں۔",
        "تمہارے سلطان نے اپنے ہم مذہب کے ساتھ جو کیا، میں کسی کافر کے ساتھ بھی نہ کروں۔",
    ];
    for (seg, ur) in s.segments.iter_mut().zip(urdu_lines.iter()) {
        seg.translation = Some((*ur).to_string());
    }
    s.models_loading = false;
    s.discovered_models = vec![
        vellum_core::acp::DiscoveredModel {
            id: "gemini-4-carbon-low".to_string(),
            name: "Gemini Carbon (Low)".to_string(),
        },
        vellum_core::acp::DiscoveredModel {
            id: "gemini-helium-low".to_string(),
            name: "Gemini Helium (Low)".to_string(),
        },
        vellum_core::acp::DiscoveredModel {
            id: "claude-sonnet-5-5-low".to_string(),
            name: "Claude Sonnet 5.5 (Low)".to_string(),
        },
        vellum_core::acp::DiscoveredModel {
            id: "gemini-helium-high".to_string(),
            name: "Gemini Helium (High)".to_string(),
        },
        vellum_core::acp::DiscoveredModel {
            id: "gemini-4-neon-high".to_string(),
            name: "Gemini Neon (High)".to_string(),
        },
    ];
    s.model_search.replace_text("");
}

fn scene_studio_pipeline(s: &mut State) {
    scene_studio(s);
    s.studio_dock = StudioDockTab::Pipeline;
}

fn scene_studio_display(s: &mut State) {
    scene_studio(s);
    s.studio_dock = StudioDockTab::Display;
}

fn scene_page_assa_fonts(s: &mut State) {
    scene_page_assa_designer(s);
    s.font_picker.open = true;
}

fn scene_page_assa_designer(s: &mut State) {
    scene_studio_style_assa(s);
    s.page = NavPage::AssaDesigner;
    s.settings.ass_style = AssStylePreset::UrduNastaleeq.to_config();
    s.sync_ass_inputs_from_settings();
    s.settings.burn_track_mode = BurnTrackMode::TranslatedOnly;
    s.ass_preview_bilingual = false;
    for seg in &mut s.segments {
        seg.translation = Some("روم کا دفاع فرنانڈینو کے سوا کوئی نہیں کر سکتا۔".to_string());
    }
    s.translation_editor
        .replace_text("روم کا دفاع فرنانڈینو کے سوا کوئی نہیں کر سکتا۔");
}

fn scene_page_assa_layout(s: &mut State) {
    scene_page_assa_designer(s);
    s.open_assa_tab(crate::state::AssaDesignTab::Layout);
}

fn scene_page_assa_effects(s: &mut State) {
    scene_page_assa_designer(s);
    s.open_assa_tab(crate::state::AssaDesignTab::Effects);
}

fn scene_page_assa_styles(s: &mut State) {
    scene_page_assa_designer(s);
    s.open_assa_tab(crate::state::AssaDesignTab::Styles);
    s.ass_show_code_preview = true;
}

fn scene_page_logo_studio(s: &mut State) {
    scene_studio_style_logo(s);
    s.page = NavPage::AssaDesigner;
    s.open_assa_tab(crate::state::AssaDesignTab::LogoWatermark);
}

fn scene_page_logo_backing(s: &mut State) {
    scene_page_logo_studio(s);
    s.settings.logo.backing_enabled = true;
    s.settings.logo.backing_color_hex = LOGO_BACKING_CHARCOAL.to_string();
    s.settings.logo.backing_auto_fit = Some(true);
    s.settings.logo.backing_padding_pct = 18.0;
    s.settings.logo.backing_radius_pct = 22.0;
    s.sync_plate_color();
    s.settings.logo.backing_opacity_pct = 100;
    s.settings.logo.backing_offset_x_pct = 2.0;
    s.settings.logo.backing_offset_y_pct = 1.0;
}

fn scene_page_export_burn(s: &mut State) {
    scene_studio_style_logo(s);
    s.page = NavPage::ExportBurn;
    s.settings.burn_track_mode = BurnTrackMode::TranslatedOnly;
    s.burn_running = true;
    let eta_s = 4329.0;
    s.burn_progress = Some(vellum_core::edit::BurnProgress {
        percent: 0.64,
        out_time_s: 49.1,
        total_s: 76.7,
        fps: 58.4,
        speed: "2.41x".to_string(),
        eta_s,
        size_kb: 14_540,
        output_path: PathBuf::from(
            "/home/saad/Downloads/Mehmed-Fetihler-Sultani-96_translated.mp4",
        ),
    });
    s.status = JobStatus::Running {
        stage: "Rendering MP4 · 64%".to_string(),
        progress: 0.64,
        detail: format!(
            "49.1s / 76.7s · 2.41x · 58 fps · 14.2 MB · ETA {}",
            vellum_core::format_eta(eta_s)
        ),
    };
    s.saved_files = vec![
        PathBuf::from("/home/saad/Downloads/Mehmed-Fetihler-Sultani-96.ur.srt"),
        PathBuf::from("/home/saad/Downloads/Mehmed-Fetihler-Sultani-96.ur.ass"),
    ];
}

fn scene_page_sync_timing(s: &mut State) {
    scene_studio_sync(s);
    s.page = NavPage::SyncTiming;
}

fn scene_page_edit_qc(s: &mut State) {
    scene_studio_qc(s);
    s.page = NavPage::EditQc;
    s.settings.target_lang = vellum_core::translate::TargetLanguage::Urdu;
    s.custom_glossary
        .replace_text("Bali Bey => بالی بے\nHünkarım => حضور");
    if let Some(c0) = s.segments.get_mut(0) {
        c0.actor = Some("Sultan (M)".to_string());
        c0.translation = Some("ہنکارم، سلطان محمد فاتح پیش کرتا ہے.".to_string());
    }
    if let Some(c1) = s.segments.get_mut(1) {
        c1.is_music = true;
        c1.translation = Some("کیا کیا داستانیں رقم ہوتی ہیں".to_string());
    }
    if let Some(c2) = s.segments.get_mut(2) {
        c2.actor = Some("Hatun (F)".to_string());
        c2.translation = Some("My Sultan میری جان قربان ہو۔".to_string());
    }
}

fn scene_page_downloads(s: &mut State) {
    scene_studio(s);
    s.page = NavPage::Downloads;
    s.download_running = true;
    let eta_s = 411.0;
    s.download_progress = Some(vellum_core::downloads::DownloadProgress {
        id: vellum_core::downloads::DownloadableId::WhisperLargeV3,
        label: "Whisper Large-v3 Ultra (Q5_0)".to_string(),
        downloaded_bytes: 492 * 1024 * 1024,
        total_bytes: 1054 * 1024 * 1024,
        percent: 0.47,
        speed_mbps: 18.6,
        eta_s,
        status_text: "Downloading...".to_string(),
    });
    s.status = JobStatus::Running {
        stage: "Downloading Whisper Large-v3 Ultra (Q5_0) · 47%".to_string(),
        progress: 0.47,
        detail: format!(
            "492.0 / 1054.0 MB · 18.6 MB/s · ETA {}",
            vellum_core::format_eta(eta_s)
        ),
    };
}

fn scene_studio_background_download(s: &mut State) {
    scene_page_downloads(s);
    s.page = NavPage::Studio;
}

fn scene_page_downloads_setup(s: &mut State) {
    scene_dashboard(s);
    s.page = NavPage::Downloads;
}

fn scene_studio_source(s: &mut State) {
    scene_studio(s);
    s.switch_studio_view_mode(state::StudioViewMode::Source);
}

fn scene_studio_processing(s: &mut State) {
    scene_studio_empty(s);
    s.input_path
        .replace_text("/home/saad/Downloads/Mehmed-Fetihler-Sultani-96-Fragman.mp4");
    s.status = JobStatus::Running {
        stage: "Stage 1/2 · Kim_Vocal_2 (Fast 6-Core)".to_string(),
        progress: 0.28,
        detail: "Chunk 4/14 · 11s · ETA 27s".to_string(),
    };
}

fn scene_page_compare(s: &mut State) {
    scene_studio(s);
    s.page = NavPage::CompareMerge;
    let mut before_ai = s.segments.clone();
    if let Some(c0) = before_ai.get_mut(0) {
        c0.text = "Sarıyer Kola Mehmed Fetihler Sultanımı sunar.".to_string();
    }
    if let Some(c2) = before_ai.get_mut(2) {
        c2.text = "binanayr, ömrüm yolunuza feda olsun hükarım.".to_string();
        c2.start_ms += 140;
    }
    s.compare_label = "Snapshot before \"AI Fix Original (Turkish)\"".to_string();
    s.compare_segments = before_ai;
}

fn scene_glossaries(s: &mut State) {
    scene_studio(s);
    s.page = NavPage::Glossaries;
    s.settings.target_lang = TargetLanguage::Urdu;
    s.custom_glossary
        .replace_text("Bali Bey => بالی بے\nFerrante => فرنانڈینو\nHünkarım => حضور");
}

fn scene_layout_picker(s: &mut State) {
    scene_studio(s);
    s.layout_picker_open = true;
}

fn scene_shortcuts_modal(s: &mut State) {
    scene_studio(s);
    s.shortcuts_modal_open = true;
}

fn scene_layout_classic(s: &mut State) {
    scene_studio(s);
    s.apply_studio_layout(StudioLayout::ClassicSe);
    s.settings.target_lang = TargetLanguage::Urdu;
    s.settings.burn_track_mode = BurnTrackMode::TranslatedOnly;
    s.settings.ass_style = AssStylePreset::UrduNastaleeq.to_config();
    s.sync_ass_inputs_from_settings();
    if let Some(c) = s.segments.get_mut(5) {
        c.text = "Ben töre bilirim; senin padişahının dindaşına ettiğini ben kâfire dahi etmem."
            .to_string();
        c.translation = Some(
            "میں رسم و رواج کا پابند ہوں؛ تمہارے سلطان نے اپنے ہم مذہب کے ساتھ جو سلوک کیا..."
                .to_string(),
        );
    }
    s.select_cue(6);
}

fn scene_layout_video_left(s: &mut State) {
    scene_studio(s);
    s.apply_studio_layout(StudioLayout::VideoLeft);
}

fn scene_layout_top_mon(s: &mut State) {
    scene_studio(s);
    s.apply_studio_layout(StudioLayout::TopVideoInspector);
}

fn scene_layout_wave_pro(s: &mut State) {
    scene_studio(s);
    s.apply_studio_layout(StudioLayout::WaveformMaster);
}

fn scene_layout_wave_pro_zoomed(s: &mut State) {
    scene_studio(s);
    s.apply_studio_layout(StudioLayout::WaveformMaster);
    s.set_waveform_span_s(15.0);
    s.center_waveform_on(17.5);
    s.waveform_selection = Some((20.0, 22.4));
}

fn scene_cue_ai_modal(s: &mut State) {
    scene_layout_classic(s);
    s.settings.provider = vellum_core::translate::ProviderPreset::AntigravityAcp;
    s.api_model.replace_text("gemini-4-carbon-low".to_string());
    s.settings.api_model = "gemini-4-carbon-low".to_string();
    s.discovered_models = vec![
        vellum_core::acp::DiscoveredModel {
            id: "gemini-4-carbon-low".to_string(),
            name: "Gemini Carbon (Low)".to_string(),
        },
        vellum_core::acp::DiscoveredModel {
            id: "gemini-helium-low".to_string(),
            name: "Gemini Helium (Low)".to_string(),
        },
        vellum_core::acp::DiscoveredModel {
            id: "claude-sonnet-5.5-low".to_string(),
            name: "Claude Sonnet 5.5".to_string(),
        },
    ];
    s.cue_ai_open = true;
}

fn scene_onboarding(s: &mut State) {
    scene_studio(s);
    s.onboarding_step = 0;
    s.onboarding_open = true;
}

fn scene_export_9x16(s: &mut State) {
    scene_page_export_burn(s);
    s.settings.export_platform = vellum_core::edit::ExportPlatformPreset::Vertical9x16;
    s.settings.use_social_karaoke_on_9x16 = true;
}

fn scene_translator_dd(s: &mut State) {
    scene_translator(s);
    s.open_dropdown = Some(crate::ui::dropdown::DropdownKind::TargetLanguage);
    s.open_dropdown_anchor = Some("tr-dd-tgt".to_string());
}

fn scene_settings_dd(s: &mut State) {
    scene_settings(s);
    s.open_dropdown = Some(crate::ui::dropdown::DropdownKind::SourceLanguage);
    s.open_dropdown_anchor = Some("set-dd-src".to_string());
}

fn scene_settings_dd_light(s: &mut State) {
    scene_settings_dd(s);
    s.settings.theme = ThemeMode::CrispLight;
    s.settings.accent = AccentColor::Indigo;
}

fn scene_onboarding_step3(s: &mut State) {
    scene_studio(s);
    s.onboarding_step = 2;
    s.onboarding_open = true;
}

fn scene_onboarding_step4(s: &mut State) {
    scene_studio(s);
    s.onboarding_step = 3;
    s.onboarding_open = true;
}

fn scene_onboarding_step5(s: &mut State) {
    scene_studio(s);
    s.onboarding_step = 4;
    s.onboarding_open = true;
}

fn scene_walkthrough(s: &mut State) {
    scene_studio(s);
    s.onboarding_open = false;
    s.walkthrough_active = true;
    s.walkthrough_step = 1;
}

fn scene_dashboard_dd(s: &mut State) {
    scene_dashboard(s);
    s.settings.text_scale = 1.1;
    s.open_dropdown = Some(crate::ui::dropdown::DropdownKind::SourceLanguage);
    s.open_dropdown_anchor = Some("dash-dd-src".to_string());
}

fn scene_sidebar_notifs(s: &mut State) {
    scene_page_edit_qc(s);
    s.settings.text_scale = 1.2;
    s.settings.logo.enabled = true;
    s.settings.logo.logo_path = "/tmp/logo.png".to_string();
    s.update_available = Some(vellum_core::updater::ReleaseInfo {
        version: "1.2.0".to_string(),
        tag_name: "v1.2.0".to_string(),
        notes: "New commercial sidebar & timeline".to_string(),
        published_at: "2026-12-30".to_string(),
        html_url: "https://github.com/saadkhan2003/Vellum/releases/tag/v1.2.0".to_string(),
        asset_name: "vellum.deb".to_string(),
        asset_url: String::new(),
        asset_size: 0,
        expected_sha256: None,
        sha256sums_url: String::new(),
        sha256sums_sig_url: String::new(),
    });
}

fn update_downloading_release() -> vellum_core::updater::ReleaseInfo {
    vellum_core::updater::ReleaseInfo {
        version: "2.1.0".to_string(),
        tag_name: "v2.1.0".to_string(),
        notes: "Fixed HTTPS update checks and downloads".to_string(),
        published_at: "2026-12-30".to_string(),
        html_url: "https://github.com/saadkhan2003/Vellum/releases/tag/v2.1.0".to_string(),
        asset_name: "Vellum-2.1.0-x86_64.AppImage".to_string(),
        asset_url: String::new(),
        asset_size: 0,
        expected_sha256: None,
        sha256sums_url: String::new(),
        sha256sums_sig_url: String::new(),
    }
}

fn scene_update_downloading(s: &mut State) {
    scene_settings(s);
    s.settings_tab = SettingsTab::Paths;
    s.update_available = Some(update_downloading_release());
    s.update_downloading = true;
    s.update_download_pct = 0.42;
    s.update_status = Some("Downloading update: 23.4 / 55.6 MB (42%)".to_string());
}

fn scene_update_downloading_notifs(s: &mut State) {
    scene_sidebar_notifs(s);
    s.update_available = Some(update_downloading_release());
    s.update_downloading = true;
    s.update_download_pct = 0.42;
    s.update_status = Some("Downloading update: 23.4 / 55.6 MB (42%)".to_string());
    s.sidebar_notifs_open = true;
}

fn scene_update_ready_notifs(s: &mut State) {
    scene_sidebar_notifs(s);
    s.update_available = Some(update_downloading_release());
    s.update_downloaded_path = Some(std::path::PathBuf::from(
        "/home/saad/Downloads/Vellum-2.1.0-x86_64.AppImage",
    ));
    s.update_status = Some(
        "Downloaded update installer to /home/saad/Downloads/Vellum-2.1.0-x86_64.AppImage"
            .to_string(),
    );
    s.sidebar_notifs_open = true;
}

fn scene_sidebar_ctrl(s: &mut State) {
    scene_sidebar_notifs(s);
    s.shortcut_hints_held = true;
}

fn scene_sidebar_drawer(s: &mut State) {
    scene_sidebar_notifs(s);
    s.page = NavPage::Studio;
    s.sidebar_notifs_open = true;
}

fn main() {
    vellum_core::storage::install_crash_log_hook(env!("CARGO_PKG_VERSION"));
    rune::set_app_id("vellum");
    let _ = rune::set_app_icon(include_bytes!("../../../assets/vellum-256.png").to_vec());
    let app = rune::App::new(AppSpec::<State> {
        scenes: &[
            ("default", |_| {}),
            ("launcher_new", scene_launcher_new),
            ("launcher_link", scene_launcher_link),
            ("launcher_browser_cookies", scene_launcher_browser_cookies),
            ("launcher_setup", scene_launcher_setup),
            ("dashboard", scene_dashboard),
            ("studio", scene_studio),
            ("studio_source", scene_studio_source),
            ("studio_processing", scene_studio_processing),
            (
                "studio_background_download",
                scene_studio_background_download,
            ),
            ("studio_subtitle_only", scene_studio_subtitle_only),
            ("studio_empty", scene_studio_empty),
            ("studio_media_setup", scene_studio_media_setup),
            ("studio_stacked", scene_studio_stacked),
            ("studio_140", scene_studio_140),
            ("studio_tools", scene_studio_tools),
            ("studio_style_logo", scene_studio_style_logo),
            ("studio_style_assa", scene_studio_style_assa),
            ("studio_sync", scene_studio_sync),
            ("studio_qc", scene_studio_qc),
            ("studio_export", scene_studio_export),
            ("page_assa", scene_page_assa_designer),
            ("page_assa_fonts", scene_page_assa_fonts),
            ("page_assa_layout", scene_page_assa_layout),
            ("page_assa_effects", scene_page_assa_effects),
            ("page_assa_styles", scene_page_assa_styles),
            ("page_logo", scene_page_logo_studio),
            ("page_logo_backing", scene_page_logo_backing),
            ("page_burn", scene_page_export_burn),
            ("page_sync", scene_page_sync_timing),
            ("page_edit_qc", scene_page_edit_qc),
            ("page_compare", scene_page_compare),
            ("page_downloads", scene_page_downloads),
            ("page_downloads_setup", scene_page_downloads_setup),
            ("studio_audio", scene_studio_audio),
            ("studio_light", scene_studio_light),
            ("studio_pipeline", scene_studio_pipeline),
            ("studio_display", scene_studio_display),
            ("settings", scene_settings),
            ("unsaved_navigation", scene_unsaved_navigation),
            ("settings_zoomed", scene_settings_zoomed),
            ("queue", scene_queue),
            ("translator", scene_translator),
            ("glossaries", scene_glossaries),
            ("layout_picker", scene_layout_picker),
            ("shortcuts_modal", scene_shortcuts_modal),
            ("cue_ai_modal", scene_cue_ai_modal),
            ("layout_classic", scene_layout_classic),
            ("layout_video_left", scene_layout_video_left),
            ("layout_top_mon", scene_layout_top_mon),
            ("layout_wave_pro", scene_layout_wave_pro),
            ("layout_wave_pro_zoomed", scene_layout_wave_pro_zoomed),
            ("onboarding", scene_onboarding),
            ("onboarding_step3", scene_onboarding_step3),
            ("onboarding_step4", scene_onboarding_step4),
            ("onboarding_step5", scene_onboarding_step5),
            ("walkthrough", scene_walkthrough),
            ("export_9x16", scene_export_9x16),
            ("translator_dd", scene_translator_dd),
            ("settings_dd", scene_settings_dd),
            ("settings_dd_light", scene_settings_dd_light),
            ("dashboard_dd", scene_dashboard_dd),
            ("sidebar_notifs", scene_sidebar_notifs),
            ("update_downloading", scene_update_downloading),
            ("update_downloading_notifs", scene_update_downloading_notifs),
            ("update_ready_notifs", scene_update_ready_notifs),
            ("sidebar_ctrl", scene_sidebar_ctrl),
            ("sidebar_drawer", scene_sidebar_drawer),
        ],
        setup: Some(|s: &mut State, waker| {
            if let Ok(mut g) = s.waker.lock() {
                *g = Some(Box::new(move || waker()));
            }
        }),
        poll: Some(poll),
        ..AppSpec::new("Vellum", LAUNCHER_SIZE, State::new_launcher, view)
    });
    let handle = app.handle();
    app.on_ready(move |window| {
        window.center();
        let window = window.clone();
        handle.update(move |s, _| s.main_window = Some(window));
    })
    .on_close_request(|s, _tx| {
        if s.request_workspace_action(state::WorkspaceAction::Close) {
            rune::CloseResponse::Close
        } else {
            rune::CloseResponse::Defer
        }
    })
    .on_window_event(|s, event, _| {
        let held = match event {
            rune::WindowEvent::ModifiersChanged(mods) => mods.ctrl,
            rune::WindowEvent::Focused(false) => false,
            _ => return false,
        };
        if s.shortcut_hints_held == held {
            return false;
        }
        s.shortcut_hints_held = held;
        true
    })
    .run();
    vellum_core::storage::cleanup_on_exit(true);
}
