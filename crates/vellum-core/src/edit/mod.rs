mod audit;
mod compare;
mod ffmpeg_burn;
mod hw_encode;
mod overlays;
mod qc;
mod review_export;
mod sidecar;
mod tools;

pub use audit::*;
pub use compare::*;
pub use ffmpeg_burn::*;
pub use hw_encode::*;
pub use overlays::*;
pub use qc::*;
pub use review_export::*;
pub use sidecar::player_autoload_subtitles;
pub use tools::*;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::subtitle::{
        AssAlignment, AssBorderStyle, AssEffect, AssStyleConfig, BurnTrackMode, OutputFormat,
        TranscriptSegment, parse_any_subtitle, write_ass_for_track, write_ass_styled,
        write_outputs_with_wrap,
    };

    fn sample_cues() -> Vec<TranscriptSegment> {
        vec![
            TranscriptSegment {
                index: 1,
                start_ms: 1000,
                end_ms: 2500,
                text: "SULTAN: [dramatic music] Merhaba  hünkarım .".to_string(),
                translation: Some("Hello my sultan.".to_string()),
                actor: Some("Mehmed".to_string()),
                is_music: false,
                no_speech_prob: 0.02,
                words: Vec::new(),
            },
            TranscriptSegment {
                index: 2,
                start_ms: 2400, // intentional 100ms overlap!
                end_ms: 2900,   // intentional short 500ms!
                text: "<i>Eyvallah</i> canım".to_string(),
                translation: None,
                actor: None,
                is_music: true,
                no_speech_prob: 0.03,
                words: Vec::new(),
            },
            TranscriptSegment {
                index: 3,
                start_ms: 3000,
                end_ms: 12000, // intentional long 9s!
                text: "Gayrı kader kimin hükmünün yürüyeceğini göstermiştir.".to_string(),
                translation: None,
                actor: None,
                is_music: false,
                no_speech_prob: 0.01,
                words: Vec::new(),
            },
        ]
    }

    #[test]
    fn test_logo_resolve_rect_all_modes() {
        let mut cfg = LogoOverlayConfig::default();
        cfg.placement_mode = LogoPlacementMode::Anchor;
        cfg.position = LogoPosition::TopRight;
        cfg.scale_pct = 10;
        cfg.margin_px = 20;
        cfg.offset_x_px = -10;
        cfg.offset_y_px = 5;
        let (x, y, w, h) = cfg.resolve_rect(1920, 1080, 2.0);
        assert_eq!((w, h), (192, 96));
        assert_eq!((x, y), (1920 - 192 - 20 - 10, 20 + 5));

        cfg.placement_mode = LogoPlacementMode::Pixels;
        cfg.x_px = 420;
        cfg.y_px = 180;
        cfg.size_mode = LogoSizeMode::ExactPixels;
        cfg.width_px = 300;
        cfg.height_px = 120;
        cfg.lock_aspect = false;
        assert_eq!(cfg.resolve_rect(1920, 1080, 1.0), (420, 180, 300, 120));

        cfg.placement_mode = LogoPlacementMode::Percent;
        cfg.x_pct = 50.0;
        cfg.y_pct = 50.0;
        let (px, py, pw, ph) = cfg.resolve_rect(1920, 1080, 1.0);
        assert_eq!((pw, ph), (300, 120));
        assert_eq!(px, (1920 - 300) / 2);
        assert_eq!(py, (1080 - 120) / 2);
    }

    #[test]
    fn test_two_point_sync_linear_drift() {
        let mut segs = sample_cues();
        let (scale, offset) = two_point_sync(&mut segs, 1000, 2000, 11000, 13000).unwrap();
        assert!((scale - 1.1).abs() < 1e-6);
        assert!((offset - 900.0).abs() < 1e-6);
        assert_eq!(segs[0].start_ms, 2000);
    }

    #[test]
    fn test_netflix_qc_and_tools() {
        let mut segs = sample_cues();
        assert_eq!(remove_hearing_impaired(&mut segs), 1);
        assert!(!segs[0].text.contains('['));
        assert!(!segs[0].text.contains("SULTAN:"));

        assert_eq!(remove_formatting_tags(&mut segs), 1);
        assert_eq!(segs[1].text, "Eyvallah canım");

        let sum = fix_netflix_errors(&mut segs);
        assert!(sum.fixed_overlaps >= 1);
        assert!(sum.trimmed_long >= 1);
        assert!(segs[0].end_ms <= segs[1].start_ms - 84);
        assert!(segs[2].end_ms - segs[2].start_ms <= 7000);

        let hits = find_and_replace_regex(&mut segs, r"hünkar\w+", "Sultanım", true, false, false)
            .unwrap();
        assert_eq!(hits, 1);
        assert!(segs[0].text.contains("Sultanım"));
    }

    #[test]
    fn test_turkish_casing_and_multiple_replace() {
        let mut segs = sample_cues();
        change_casing(&mut segs, CasingMode::Upper);
        assert!(segs[0].text.contains('İ') || segs[0].text.contains("MERHABA"));
        change_casing(&mut segs, CasingMode::Sentence);
        let (rules, hits) = apply_multiple_replace_script(
            &mut segs,
            "eyvallah => çok yaşa\nre:gösterm\\w+ => bildirmiştir",
            false,
        )
        .unwrap();
        assert_eq!(rules, 2);
        assert_eq!(hits, 2);
    }

    #[test]
    fn test_shot_change_snap_and_stats() {
        let mut segs = sample_cues();
        let snapped = snap_to_shot_changes(&mut segs, &[1120, 2950], 200);
        assert!(snapped >= 2);
        assert_eq!(segs[0].start_ms, 1120);
        let st = compute_stats(&segs, 42);
        assert_eq!(st.total_cues, 3);
        assert_eq!(st.music_cues, 1);
    }

    #[test]
    fn test_all_format_roundtrips() {
        let segs = sample_cues();
        let dir = std::env::temp_dir().join("vellum_core_fmt_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let base = dir.join("ep");

        for fmt in [
            OutputFormat::Srt,
            OutputFormat::Vtt,
            OutputFormat::Sbv,
            OutputFormat::Ttml,
            OutputFormat::Csv,
            OutputFormat::Txt,
        ] {
            let paths = write_outputs_with_wrap(&segs, &base, fmt, 42).unwrap();
            let parsed = parse_any_subtitle(&paths[0]).unwrap();
            assert_eq!(parsed.len(), 3, "Round-trip failed for {fmt:?}");
        }

        let ass_path = dir.join("styled.ass");
        let mut style = AssStyleConfig::default();
        style.alignment = AssAlignment::TopLeft;
        style.border_style = AssBorderStyle::OpaqueBox;
        style.effect = AssEffect::Fade;
        style.custom_hex = "#FFD038".to_string();
        write_ass_styled(&segs, &ass_path, true, 42, &style).unwrap();
        let parsed_ass = parse_any_subtitle(&ass_path).unwrap();
        assert!(parsed_ass.len() >= 3);
        assert_eq!(parsed_ass[0].actor.as_deref(), Some("Mehmed"));

        // Verify TranslatedOnly mode emits translated text without original or Translation bilingual layer
        let tr_ass = dir.join("translated_only.ass");
        write_ass_for_track(&segs, &tr_ass, BurnTrackMode::TranslatedOnly, 42, &style).unwrap();
        let tr_raw = std::fs::read_to_string(&tr_ass).unwrap();
        assert!(tr_raw.contains("Hello my sultan."));
        assert!(!tr_raw.contains("Merhaba"));
        assert!(!tr_raw.contains(",Translation,"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore]
    fn test_live_ffmpeg_burn_remux_and_shots() {
        let clip = std::path::PathBuf::from("/tmp/cinesub_qa_clip.mp4");
        let logo_png =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/vellum-256.png");
        assert!(
            clip.exists(),
            "Create /tmp/cinesub_qa_clip.mp4 before running"
        );
        assert!(logo_png.exists());

        // 1. Video resolution probe
        let (vw, vh) = probe_video_dimensions(&clip);
        println!("Probed clip: {vw}x{vh}");
        assert!(vw >= 640 && vh >= 360);

        // 2. Shot-change detection
        let shots = detect_shot_changes(&clip, 0.25).unwrap();
        println!("Detected {} shot changes: {:?}", shots.len(), shots);

        // 3. Soft-sub MKV remux + embedded subtitle extraction round-trip
        let segs = vec![TranscriptSegment {
            index: 1,
            start_ms: 400,
            end_ms: 4_800,
            text: "Ömrüm yolunuza feda olsun hünkarım.".to_string(),
            translation: Some("May my life be sacrificed in your path, My Sultan.".to_string()),
            is_music: false,
            no_speech_prob: 0.01,
            actor: Some("Bali Bey".to_string()),
            words: Vec::new(),
        }];
        let mut style = AssStyleConfig::default();
        style.primary_color = crate::subtitle::AssColorPreset::Gold;
        style.border_style = AssBorderStyle::OpaqueBox;
        style.back_opacity_pct = 72;
        style.alignment = AssAlignment::BottomCenter;
        style.effect = AssEffect::Fade;

        let mkv_out = remux_soft_subtitles_mkv(&clip, &segs, true, 42, &style).unwrap();
        println!("Remuxed MKV: {}", mkv_out.display());
        assert!(mkv_out.exists() && std::fs::metadata(&mkv_out).unwrap().len() > 10_000);

        let extracted = extract_embedded_subtitles(&mkv_out).unwrap();
        println!("Extracted {} cues from MKV soft-sub", extracted.len());
        assert!(!extracted.is_empty());

        let out_mp4 = std::path::Path::new("/tmp/cinesub_qa_translated_softsub.mp4");
        let mut cues = segs.clone();
        let mut untranslated = segs[0].clone();
        untranslated.index = 2;
        untranslated.start_ms = 4_800;
        untranslated.end_ms = 5_500;
        untranslated.text = "SOURCE ONLY".into();
        untranslated.translation = None;
        cues.push(untranslated);
        let projected = crate::subtitle::segments_for_track(&cues, BurnTrackMode::TranslatedOnly);
        remux_soft_subtitles_mp4(
            &clip,
            out_mp4,
            &projected,
            42,
            Some("en"),
            &std::sync::atomic::AtomicBool::new(false),
        )
        .unwrap();
        let extracted = extract_embedded_subtitles(out_mp4).unwrap();
        assert_eq!(extracted.len(), 1);
        assert!(extracted[0].text.contains("May my life"));
        assert!(!extracted[0].text.contains("SOURCE ONLY"));

        // 4. Pixel-exact rotated + timed Logo + Styled Opaque-Box .ASS Burn-In MP4
        let mut logo = LogoOverlayConfig::default();
        logo.enabled = true;
        logo.logo_path = logo_png.to_string_lossy().into_owned();
        logo.placement_mode = LogoPlacementMode::Pixels;
        logo.x_px = (vw as i32) - 310;
        logo.y_px = 56;
        logo.size_mode = LogoSizeMode::ExactPixels;
        logo.width_px = 240;
        logo.height_px = 240;
        logo.rotation_deg = -6.0;
        logo.opacity_pct = 90;
        logo.start_sec = Some(0.0);
        logo.end_sec = Some(10.0);

        let burned_mp4 =
            burn_subtitles_and_logo_mp4(&clip, &segs, true, 42, &style, &logo, 1.0, 3).unwrap();
        assert!(burned_mp4.exists() && std::fs::metadata(&burned_mp4).unwrap().len() > 20_000);
        println!("Burned MP4 successfully: {}", burned_mp4.display());
        std::fs::copy(&burned_mp4, "/tmp/cinesub_qa_burned.mp4").unwrap();
    }

    #[test]
    #[ignore]
    fn test_live_urdu_nastaleeq_burn() {
        let clip = std::path::PathBuf::from("/tmp/cinesub_qa_clip.mp4");
        let logo_png =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/vellum-256.png");
        assert!(clip.exists());

        let segs = vec![TranscriptSegment {
            index: 1,
            start_ms: 400,
            end_ms: 4_800,
            text: "Ömrüm yolunuza feda olsun hünkarım.".to_string(),
            translation: Some(crate::translate::normalize_urdu_subtitle(
                "روم کا دفاع فرنانڈینو كے سوا كوئی نہیں کر سکتا.",
            )),
            is_music: false,
            no_speech_prob: 0.01,
            actor: Some("Pope".to_string()),
            words: Vec::new(),
        }];

        let style = crate::subtitle::AssStylePreset::UrduNastaleeq.to_config();
        let mut logo = LogoOverlayConfig::default();
        logo.enabled = true;
        logo.logo_path = logo_png.to_string_lossy().into_owned();
        logo.placement_mode = LogoPlacementMode::Pixels;
        logo.x_px = 56;
        logo.y_px = 46;
        logo.size_mode = LogoSizeMode::ExactPixels;
        logo.width_px = 160;
        logo.height_px = 160;
        logo.opacity_pct = 95;

        let out_mp4 = burn_subtitles_and_logo_with_track(
            &clip,
            &segs,
            BurnTrackMode::TranslatedOnly,
            None,
            true,
            52,
            &style,
            &logo,
            1.0,
            3,
        )
        .unwrap();
        assert!(out_mp4.exists());
        std::fs::copy(&out_mp4, "/tmp/cinesub_qa_urdu_nastaleeq.mp4").unwrap();
        println!("Burned Urdu Nastaleeq MP4: {}", out_mp4.display());
    }

    #[test]
    fn test_source_view_roundtrip_and_compare_merge() {
        use crate::subtitle::{
            AssStyleConfig, SourceViewFormat, parse_source_text, render_source_text,
        };
        let cues = sample_cues();
        let style = AssStyleConfig::default();

        // Source View roundtrip across SRT, ASS, VTT
        for fmt in SourceViewFormat::ALL {
            let raw = render_source_text(&cues, *fmt, BurnTrackMode::OriginalOnly, 42, &style);
            assert!(
                !raw.trim().is_empty(),
                "Source View render empty for {fmt:?}"
            );
            let parsed = parse_source_text(&raw, *fmt).unwrap();
            assert_eq!(parsed.len(), cues.len(), "Cue count mismatch for {fmt:?}");
        }

        // Compare two tracks with a text diff and timing diff
        let mut modified = cues.clone();
        modified[0].text = "Merhaba hünkarım.".to_string();
        modified[1].start_ms += 180;
        let cmp = compare_subtitles(&cues, &modified);
        assert_eq!(cmp.rows.len(), cues.len());
        assert_eq!(cmp.rows[0].status, DiffStatus::TextChanged);
        assert_eq!(cmp.rows[1].status, DiffStatus::TimingChanged);
        assert!(cmp.total_diffs() >= 2);

        // Merge secondary Urdu track as translation by timecode overlap
        let urdu = vec![TranscriptSegment {
            index: 1,
            start_ms: 1050,
            end_ms: 2450,
            text: "سلام حضور۔".to_string(),
            translation: None,
            actor: None,
            is_music: false,
            no_speech_prob: 0.0,
            words: Vec::new(),
        }];
        let (merged, matched) =
            merge_subtitles_by_timecode(&cues, &urdu, MergeSubMode::AttachAsTranslation);
        assert_eq!(matched, 1);
        assert_eq!(merged[0].translation.as_deref(), Some("سلام حضور۔"));
    }

    #[test]
    fn test_blur_masks_resolve_and_filtergraph() {
        let mut glass = VideoBlurMask::default();
        glass.style = BlurEffectStyle::FrostedGlass;
        glass.blur_strength = 24;
        glass.corner_radius = 14;
        glass.x_px = 1850;
        glass.y_px = -10;
        glass.width_px = 260;
        glass.height_px = 100;
        glass.start_sec = Some(1.5);
        glass.end_sec = Some(10.0);
        // Clamped strictly inside 1920x1080
        assert_eq!(glass.resolve_rect(1920, 1080), (1660, 0, 260, 100));
        assert!(!glass.visible_at(1.0));
        assert!(glass.visible_at(5.0));
        assert!(!glass.visible_at(10.5));
        assert_eq!(glass.resolved_tint_rgb(), (226, 232, 240));

        let mut mosaic = VideoBlurMask {
            id: 2,
            label: "Bottom Hardsub".to_string(),
            enabled: true,
            style: BlurEffectStyle::Pixelate,
            mosaic_quality: MosaicQuality::GridTiles,
            mosaic_shape: MosaicShape::WideBricks,
            x_px: 260,
            y_px: 900,
            width_px: 1400,
            height_px: 120,
            blur_strength: 20,
            tint_hex: "#0A0D14".to_string(),
            tint_opacity_pct: 25,
            corner_radius: 0,
            border_enabled: false,
            start_sec: None,
            end_sec: None,
            ..VideoBlurMask::default()
        };
        let mut disabled = VideoBlurMask::default();
        disabled.id = 3;
        disabled.enabled = false;

        let (parts, out_pad) =
            build_blur_masks_filtergraph("[0:v]", &[glass, mosaic.clone(), disabled], 1920, 1080);
        let fc = parts.join(";");
        assert_eq!(out_pad, "[bm_v1]");
        assert!(fc.contains("gblur=sigma=24:steps=2"));
        assert!(fc.contains("alphamerge=shortest=1"));
        assert!(fc.contains("enable='between(t,1.500,10.000)'"));
        assert!(fc.contains("flags=neighbor"));
        assert!(!fc.contains("[bm_v2]"));

        mosaic.style = BlurEffectStyle::SolidCover;
        let (solid_parts, solid_pad) =
            build_blur_masks_filtergraph("[0:v]", &[mosaic.clone()], 1920, 1080);
        assert_eq!(solid_pad, "[bm_v0]");
        assert!(solid_parts.join(";").contains("0x0A0D14@0.25"));

        // Verify all 12 Premiere/Resolve Mosaic versions + Ellipse + Feather + Sharp Colors OFF + Opacity
        assert_eq!(MosaicQuality::ALL.len(), 12);
        for &mq in MosaicQuality::ALL {
            let mut m = VideoBlurMask::default();
            m.style = BlurEffectStyle::Pixelate;
            m.mosaic_quality = mq;
            m.mask_shape = MaskShape::Ellipse;
            m.feather_px = 12;
            m.mask_opacity_pct = 85;
            m.h_blocks_override = 14;
            m.v_blocks_override = 8;
            let (p, out) = build_blur_masks_filtergraph("[0:v]", &[m], 1920, 1080);
            let joined = p.join(";");
            assert_eq!(out, "[bm_v0]");
            assert!(
                joined.contains("alphamerge=shortest=1"),
                "Missing ellipse+feather alphamerge for {mq:?}"
            );
            assert!(
                joined.contains("colorchannelmixer=aa=0.85"),
                "Missing opacity for {mq:?}"
            );
        }
    }

    #[test]
    fn test_commercial_engines_diff_autosync_keyframes_presets_and_bible() {
        // 1. Word-level inline diff
        let (lt, rt) = word_diff(
            "Benim adım Sultan Mehmed",
            "Benim adım Fatih Sultan Mehmed Han",
        );
        assert!(lt.iter().all(|t| t.kind == DiffTokenKind::Equal));
        assert!(
            rt.iter()
                .any(|t| t.text == "Fatih" && t.kind == DiffTokenKind::Added)
        );
        assert!(
            rt.iter()
                .any(|t| t.text == "Han" && t.kind == DiffTokenKind::Added)
        );

        // 2. Auto-sync subtitles to audio peaks (detect +1.5s shift)
        let mut peaks = vec![0.02_f32; 400]; // 20s @ 20 bars/sec
        // Speech active at 3.5s..7.5s (bars 70..150) and 11.5s..14.5s (bars 230..290)
        for p in &mut peaks[70..150] {
            *p = 0.85;
        }
        for p in &mut peaks[230..290] {
            *p = 0.90;
        }
        let mut segs = vec![
            TranscriptSegment {
                index: 1,
                start_ms: 2000,
                end_ms: 6000,
                text: "A".into(),
                translation: None,
                actor: None,
                is_music: false,
                no_speech_prob: 0.0,
                words: Vec::new(),
            },
            TranscriptSegment {
                index: 2,
                start_ms: 10000,
                end_ms: 13000,
                text: "B".into(),
                translation: None,
                actor: None,
                is_music: false,
                no_speech_prob: 0.0,
                words: Vec::new(),
            },
        ];
        let (offset_ms, conf) = auto_sync_subtitles_to_peaks(&mut segs, &peaks, 20.0, 4.0);
        assert!(
            (offset_ms - 1500).abs() <= 150,
            "expected ~+1500ms, got {offset_ms}ms"
        );
        assert!(conf > 0.1, "expected positive confidence, got {conf}");

        // 3. Mask keyframes + fades filtergraph
        let mut km = VideoBlurMask::default();
        km.fade_in_ms = 300;
        km.fade_out_ms = 400;
        km.start_sec = Some(1.0);
        km.end_sec = Some(10.0);
        km.keyframes.push(MaskKeyframe {
            time_s: 5.0,
            x_px: 80,
            y_px: 60,
        });
        assert_eq!(km.resolve_rect_at(1920, 1080, 2.0).0, 1620);
        assert_eq!(km.resolve_rect_at(1920, 1080, 6.0).0, 80);
        let (parts, _) = build_blur_masks_filtergraph("[0:v]", &[km], 1920, 1080);
        let fc = parts.join(";");
        assert!(fc.contains("fade=t=in:st=1.000:d=0.300:alpha=1"));
        assert!(fc.contains("if(gte(t,5.000),80,1620)"));

        // 4. Logo opacity_at fade curve
        let mut lg = LogoOverlayConfig::default();
        lg.opacity_pct = 100;
        lg.start_sec = Some(2.0);
        lg.end_sec = Some(10.0);
        lg.fade_in_ms = 1000;
        lg.fade_out_ms = 1000;
        assert_eq!(lg.opacity_at(1.0, 20.0), 0.0);
        assert!((lg.opacity_at(2.5, 20.0) - 0.5).abs() < 0.05);
        assert!((lg.opacity_at(6.0, 20.0) - 1.0).abs() < 0.01);
        assert!((lg.opacity_at(9.5, 20.0) - 0.5).abs() < 0.05);

        // 5. Commercial ASSA presets + template roundtrip
        let presets = AssStyleConfig::builtin_commercial_presets();
        assert_eq!(presets.len(), 8);
        let tmp = std::env::temp_dir().join("vellum_test_style_template.ass");
        crate::subtitle::export_ass_style_template(&presets[0].2, &tmp).unwrap();
        let loaded = crate::subtitle::import_ass_style_template(&tmp).unwrap();
        assert_eq!(loaded.custom_hex, presets[0].2.custom_hex);
        assert_eq!(loaded.box_radius, presets[0].2.box_radius);
        let _ = std::fs::remove_file(&tmp);

        // 6. Auto-extract candidate character names
        let lines = vec![
            "Bugün Zağanos Paşa ile görüştük.",
            "Karaman Beyi İbrahim Bey geldi ve Zağanos Paşa konuştu.",
        ];
        let cands = crate::glossary::extract_candidate_names(&lines, "Sultan Mehmed", "");
        assert!(cands.iter().any(|(n, _)| n == "Zağanos Paşa"));
        assert!(cands.iter().any(|(n, _)| n == "İbrahim Bey"));
    }

    #[test]
    fn test_enterprise_assa_pro_controls_render_and_roundtrip() {
        use crate::subtitle::{
            AssBorderStyle, AssEffect, AssTextTransform, BurnTrackMode, write_ass_for_track,
        };
        let segs = vec![TranscriptSegment {
            index: 1,
            start_ms: 1000,
            end_ms: 4000,
            text: "Hello world from Vellum".to_string(),
            translation: Some("Hola mundo desde Vellum".to_string()),
            actor: Some("Elena".to_string()),
            is_music: false,
            no_speech_prob: 0.0,
            words: Vec::new(),
        }];

        // 1. 3D tilt, shear, edge blur, text/outline opacity, uppercase, full-width bar, SlideUp
        let mut style = AssStyleConfig::default();
        style.text_opacity_pct = 80;
        style.outline_opacity_pct = 50;
        style.tilt_x = 12.0;
        style.tilt_y = -8.0;
        style.shear_x = -0.22;
        style.edge_blur = 2;
        style.text_transform = AssTextTransform::Uppercase;
        style.border_style = AssBorderStyle::OpaqueBox;
        style.box_full_width = true;
        style.text_outline_in_box = true;
        style.box_border_px = 2.0;
        style.box_border_color_hex = "#3B82F6".to_string();
        style.translation_color_hex = "#FFAA22".to_string();
        style.translation_scale_pct = 75;
        style.bilingual_gap_px = 30;
        style.effect = AssEffect::SlideUp;
        style.fade_in_ms = 240;
        style.fade_out_ms = 160;

        let out = std::env::temp_dir().join("vellum_pro_assa_test.ass");
        write_ass_for_track(&segs, &out, BurnTrackMode::Bilingual, 42, &style).unwrap();
        let raw = std::fs::read_to_string(&out).unwrap();
        let _ = std::fs::remove_file(&out);
        assert!(raw.contains("Title: Vellum Subtitles"));
        assert!(raw.contains("\\frx12.0"));
        assert!(raw.contains("\\fry-8.0"));
        assert!(raw.contains("\\fax-0.22"));
        assert!(raw.contains("\\be2"));
        assert!(raw.contains("\\move("));
        assert!(raw.contains("\\fad(240,160)"));
        assert!(raw.contains("HELLO WORLD FROM VELLUM"));
        assert!(raw.contains("HOLA MUNDO DESDE VELLUM"));

        // 2. Typewriter & Smooth Karaoke (\kf)
        style.border_style = AssBorderStyle::OutlineAndShadow;
        style.text_transform = AssTextTransform::None;
        style.effect = AssEffect::Typewriter;
        write_ass_for_track(&segs, &out, BurnTrackMode::OriginalOnly, 42, &style).unwrap();
        let tw = std::fs::read_to_string(&out).unwrap();
        assert!(tw.contains("\\alpha&HFF&\\t("));

        style.effect = AssEffect::Karaoke;
        style.karaoke_smooth = true;
        style.karaoke_secondary_hex = "#94A3B8".to_string();
        write_ass_for_track(&segs, &out, BurnTrackMode::OriginalOnly, 42, &style).unwrap();
        let kar = std::fs::read_to_string(&out).unwrap();
        let _ = std::fs::remove_file(&out);
        assert!(kar.contains("\\kf"));
    }
}
