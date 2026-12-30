use super::cache::{
    TranslationMemory, format_compact_payload, parse_pipe_or_json_combined,
    parse_pipe_or_json_pairs,
};
use super::pipeline::clean_cue_ai_output;
use super::*;
use crate::acp::AgentProtocolKind;
use crate::glossary::{SeriesPreset, normalize_turkish_text};
use crate::subtitle::TranscriptSegment;

    #[test]
    fn one_line_guidance_and_cleanup_preserve_meaning_and_isolate_cached_results() {
        let mut cfg = TranslateConfig {
            endpoint: String::new(),
            api_key: String::new(),
            model: String::new(),
            source_lang: SourceLanguage::Turkish,
            target: TargetLanguage::English,
            genre: GenreTone::OttomanHistorical,
            series: SeriesPreset::None,
            batch_size: 20,
            single_line_chars: None,
            custom_glossary: String::new(),
            episode_title: String::new(),
            episode_notes: String::new(),
        };
        let source = "On iki asker geri dönmedi.";
        let standard = cfg.cache_key(ProofreadScope::Translation, false, source);
        cfg.single_line_chars = Some(42);
        assert!(cfg.translation_line_guidance().contains("Exceed the target"));
        let compact = cfg.cache_key(ProofreadScope::Translation, false, source);
        assert_ne!(compact, standard);
        assert_ne!(compact, cfg.cache_key(ProofreadScope::OriginalAndTranslate, false, source));
        assert_eq!(cfg.clean_translation("Twelve soldiers\\N did not\ncome back."), "Twelve soldiers did not come back.");
        assert_eq!(cfg.clean_translation("="), "");
        assert_eq!(cfg.clean_source("On iki asker\\Ngeri dönmedi."), source);
        assert_eq!(
            clean_cue_ai_output("Twelve soldiers\ndid not\ncome back.", false, cfg.target, usize::MAX),
            "Twelve soldiers did not come back."
        );
    }

    #[test]
    fn test_normalize_urdu_subtitle_fixes_kaf_yeh_and_historical_terms() {
        // Arabic kaf/yeh + ASCII punctuation + common LLM mistakes
        let raw = "انشاءاللہ ہنکارم، قسطنطینیہ فتح كرينگے.";
        let fixed = normalize_urdu_subtitle(raw);
        assert!(fixed.contains("ان شاء اللہ"));
        assert!(fixed.contains("حضور"));
        assert!(fixed.contains("قسطنطنیہ"));
        assert!(!fixed.contains('\u{0643}'), "Arabic kaf must convert to Urdu ک");
        assert!(!fixed.contains('\u{064A}'), "Arabic yeh must convert to Urdu ی");
        assert!(fixed.ends_with('۔'), "Must end with Urdu dash full stop");
    }

    #[test]
    fn test_compact_pipe_delta_parsers_and_tm_cache() {
        let cues = vec![
            (1usize, false, None, "Sarıyer Kola sunar.".to_string(), None),
            (2, true, None, "Ne destanlar yazılır".to_string(), None),
            (3, false, Some("Bali Bey"), "Ömrüm feda olsun.".to_string(), None),
        ];
        let compact = format_compact_payload(&[], &[], &cues);
        assert!(compact.contains("1|Sarıyer Kola sunar."));
        assert!(compact.contains("2|[M] Ne destanlar yazılır"));
        assert!(compact.contains("3|[Bali Bey] Ömrüm feda olsun."));

        let delta_reply = "```\n1|=|ساریئر کولا پیش کرتا ہے۔\n3|Ömrüm yolunuza feda olsun, hünkarım.|حضور، میری جان آپ کی راہ میں قربان ہو۔\n```";
        let combined = parse_pipe_or_json_combined(delta_reply).unwrap();
        assert_eq!(combined.len(), 2);
        assert_eq!(combined[0], (1, "=".to_string(), "ساریئر کولا پیش کرتا ہے۔".to_string()));
        assert_eq!(combined[1].0, 3);
        assert_eq!(combined[1].1, "Ömrüm yolunuza feda olsun, hünkarım.");

        // Fallback JSON parsing still works seamlessly
        let json_reply = r#"[{"index": 1, "original": "Fixed", "translation": "ترجمہ"}]"#;
        let combined_json = parse_pipe_or_json_combined(json_reply).unwrap();
        assert_eq!(combined_json.len(), 1);
        assert_eq!(combined_json[0].2, "ترجمہ");

        // Delta NONE response for clean original proofread
        assert!(parse_pipe_or_json_pairs("NONE").unwrap().is_empty());

        // TM key normalization matches across whitespace/case variations
        let k1 = TranslationMemory::make_key(
            SeriesPreset::Mehmed,
            TargetLanguage::Urdu,
            false,
            "  Eyvallah   Hünkarım. ",
        );
        let k2 = TranslationMemory::make_key(
            SeriesPreset::Mehmed,
            TargetLanguage::Urdu,
            false,
            "eyvallah hünkarım.",
        );
        assert!(k1 == k2);
        assert!(crate::glossary::is_quran_or_religious_recitation(
            "İnnâ fetahnâ leke fethan mübînâ"
        ));
        assert!(crate::glossary::is_quran_or_religious_recitation(
            "Kostantiniyye elbette fetholunacaktır."
        ));
        assert!(!crate::glossary::is_quran_or_religious_recitation(
            "Ne destanlar yazılır, ey canım rinanay."
        ));
    }

    #[test]
    #[ignore]
    fn test_live_codex_cli_urdu_translation() {
        let segs = vec![
            TranscriptSegment {
                index: 1,
                start_ms: 960,
                end_ms: 4260,
                text: "Ömrüm yolunuza feda olsun hünkarım.".to_string(),
                translation: None,
                actor: None,
                is_music: false,
                no_speech_prob: 0.01,
                words: Vec::new(),
            },
            TranscriptSegment {
                index: 2,
                start_ms: 5100,
                end_ms: 9200,
                text: "Ne destanlar yazılır, ey canım rinanay.".to_string(),
                translation: None,
                actor: None,
                is_music: true,
                no_speech_prob: 0.02,
                words: Vec::new(),
            },
            TranscriptSegment {
                index: 3,
                start_ms: 10000,
                end_ms: 14000,
                text: "Gayrı kader kimin hükmünün yürüyeceğini göstermiştir.".to_string(),
                translation: None,
                actor: None,
                is_music: false,
                no_speech_prob: 0.01,
                words: Vec::new(),
            },
        ];
        let cfg = TranslateConfig {
            endpoint: "codex-cli".to_string(),
            api_key: String::new(),
            model: "default".to_string(),
            source_lang: SourceLanguage::Turkish,
            target: TargetLanguage::Urdu,
            genre: GenreTone::OttomanHistorical,
            series: SeriesPreset::Mehmed,
            batch_size: 20,
            single_line_chars: None,
            custom_glossary: String::new(),
            episode_title: String::new(),
            episode_notes: String::new(),
        };
        let out = translate_segments(&segs, &cfg, |_, _, _| {}).unwrap();
        println!("Codex CLI Urdu output: {out:#?}");
        assert_eq!(out.len(), 3);
        for (_, txt) in &out {
            assert!(
                txt.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c)),
                "Expected Urdu script, got: {txt}"
            );
        }
    }

    #[test]
    #[ignore]
    fn test_live_codex_cli_turkish_proofread() {
        // Real noisy Whisper ASR output from the user's Mehmed: Fetihler Sultanı 96. Bölüm trailer
        let segs = vec![
            TranscriptSegment {
                index: 1,
                start_ms: 960,
                end_ms: 4260,
                text: "Sarıyer Kola Mehmed Fetihler Sultanını sunar.".to_string(),
                translation: None,
                actor: None,
                is_music: false,
                no_speech_prob: 0.01,
                words: Vec::new(),
            },
            TranscriptSegment {
                index: 2,
                start_ms: 5100,
                end_ms: 8200,
                text: "binanayr, binanayr,".to_string(),
                translation: None,
                actor: None,
                is_music: true,
                no_speech_prob: 0.02,
                words: Vec::new(),
            },
            TranscriptSegment {
                index: 3,
                start_ms: 16630,
                end_ms: 19100,
                text: "binanayr, ömrüm yolunuza feda olsun hükarım.".to_string(),
                translation: None,
                actor: None,
                is_music: false,
                no_speech_prob: 0.01,
                words: Vec::new(),
            },
            TranscriptSegment {
                index: 4,
                start_ms: 46890,
                end_ms: 52700,
                text: "Mümleket sevdasından...".to_string(),
                translation: None,
                actor: None,
                is_music: true,
                no_speech_prob: 0.02,
                words: Vec::new(),
            },
            TranscriptSegment {
                index: 5,
                start_ms: 72620,
                end_ms: 75700,
                text: "Sarıyer Kola, Mehmed Fetihler Sultanımı sundu.".to_string(),
                translation: None,
                actor: None,
                is_music: false,
                no_speech_prob: 0.01,
                words: Vec::new(),
            },
        ];
        let cfg = TranslateConfig {
            endpoint: "codex-cli".to_string(),
            api_key: String::new(),
            model: "default".to_string(),
            source_lang: SourceLanguage::Turkish,
            target: TargetLanguage::Urdu,
            genre: GenreTone::OttomanHistorical,
            series: SeriesPreset::Mehmed,
            batch_size: 20,
            single_line_chars: None,
            custom_glossary: String::new(),
            episode_title: String::new(),
            episode_notes: String::new(),
        };
        let fixed = proofread_original_segments(&segs, &cfg, None, |_, _, _| {}).unwrap();
        println!("Codex CLI Turkish proofread output: {fixed:#?}");
        assert_eq!(fixed.len(), 5);
        let cue3 = &fixed.iter().find(|(i, _)| *i == 3).unwrap().1;
        assert!(
            cue3.to_lowercase().contains("hünkarım") && !cue3.to_lowercase().contains("binanayr"),
            "Expected leaked 'binanayr' removed and 'hükarım' fixed to 'hünkarım', got: {cue3}"
        );
        let cue4 = &fixed.iter().find(|(i, _)| *i == 4).unwrap().1;
        assert!(
            cue4.to_lowercase().contains("memleket"),
            "Expected 'Mümleket' fixed to 'Memleket', got: {cue4}"
        );
    }

    #[test]
    #[ignore]
    fn test_live_acp_discovery_and_opencode_urdu() {
        let oc_models = crate::acp::discover_models(AgentProtocolKind::OpenCodeAcp, "opencode-acp")
            .expect("OpenCode ACP model discovery should work");
        let agy_models =
            crate::acp::discover_models(AgentProtocolKind::AntigravityAcp, "antigravity-acp")
                .expect("Antigravity ACP model discovery should work");
        let cdx_models =
            crate::acp::discover_models(AgentProtocolKind::CodexAppServer, "codex-app-server")
                .expect("Codex App-Server model discovery should work");
        println!(
            "Discovered models: OpenCode={}, Antigravity={}, Codex={}",
            oc_models.len(),
            agy_models.len(),
            cdx_models.len()
        );
        assert!(!oc_models.is_empty());
        assert!(!agy_models.is_empty());
        assert!(!cdx_models.is_empty());

        let segs = vec![TranscriptSegment {
            index: 1,
            start_ms: 1000,
            end_ms: 4000,
            text: "Ömrüm yolunuza feda olsun hünkarım.".to_string(),
            translation: None,
            actor: None,
            is_music: false,
            no_speech_prob: 0.01,
            words: Vec::new(),
        }];
        let cfg = TranslateConfig {
            endpoint: "opencode-acp".to_string(),
            api_key: String::new(),
            model: "opencode/deepseek-v4.1-flash-free".to_string(),
            source_lang: SourceLanguage::Turkish,
            target: TargetLanguage::Urdu,
            genre: GenreTone::OttomanHistorical,
            series: SeriesPreset::Mehmed,
            batch_size: 20,
            single_line_chars: None,
            custom_glossary: String::new(),
            episode_title: String::new(),
            episode_notes: String::new(),
        };
        let out = translate_segments(&segs, &cfg, |_, _, _| {}).unwrap();
        println!("OpenCode ACP Urdu output: {out:#?}");
        assert_eq!(out.len(), 1);
        assert!(out[0].1.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c)));
    }

    #[test]
    fn test_scene_batching_entity_extraction_and_token_estimator() {
        // 1. Verify smart Bible pruning + conditional Quran protocol saves significant context tokens
        let short_segs = vec![
            TranscriptSegment {
                index: 1,
                start_ms: 960,
                end_ms: 4260,
                text: "Sarı Yerkola, Mehmed: Fetihler Sultanımı sunar.".to_string(),
                translation: None,
                actor: None,
                is_music: false,
                no_speech_prob: 0.01,
                words: Vec::new(),
            },
            TranscriptSegment {
                index: 2,
                start_ms: 5100,
                end_ms: 10050,
                text: "Çandarlo Halil Paşa ve Zağnos Paşa Divanı Hümayun'da bekliyor.".to_string(),
                translation: None,
                actor: Some("Bali Bey".to_string()),
                is_music: false,
                no_speech_prob: 0.01,
                words: Vec::new(),
            },
            TranscriptSegment {
                index: 3,
                start_ms: 10500,
                end_ms: 13200,
                text: "Ömrüm yolunuza feda olsun hükarım, Bali Bey hazırdır.".to_string(),
                translation: None,
                actor: Some("Bali Bey".to_string()),
                is_music: false,
                no_speech_prob: 0.01,
                words: Vec::new(),
            },
        ];
        // Free deterministic ASR fixes (0 tokens!)
        assert_eq!(
            normalize_turkish_text(&short_segs[0].text),
            "Sarıyer Kola, Mehmed: Fetihler Sultanı'nı sunar."
        );
        assert_eq!(
            normalize_turkish_text(&short_segs[1].text),
            "Çandarlı Halil Paşa ve Zağanos Paşa Divan-ı Hümayun'da bekliyor."
        );

        let cfg = TranslateConfig {
            endpoint: "opencode-acp".to_string(),
            api_key: String::new(),
            model: "opencode/deepseek-v4.1-flash-free".to_string(),
            source_lang: SourceLanguage::Turkish,
            target: TargetLanguage::Urdu,
            genre: GenreTone::OttomanHistorical,
            series: SeriesPreset::Mehmed,
            batch_size: 40,
            single_line_chars: None,
            custom_glossary: String::new(),
            episode_title: "Mehmed 96. Bölüm".to_string(),
            episode_notes: String::new(),
        };
        let full_tok = estimate_bpe_tokens(&cfg.full_context_block());
        let smart_ctx = cfg.smart_context_block_for(&short_segs);
        let smart_tok = estimate_bpe_tokens(&smart_ctx);
        assert!(smart_ctx.contains("Bali Bey"));
        assert!(smart_tok < full_tok, "Smart pruned context ({smart_tok}) should be smaller than full ({full_tok})");

        // 2. Verify scene-aware batching prefers a 4.0s scene pause over a mid-dialogue split
        let mut scene_segs = Vec::new();
        let mut t = 0i64;
        for i in 1..=25 {
            if i == 11 {
                t += 4500; // 4.5s natural scene break!
            }
            scene_segs.push(TranscriptSegment {
                index: i,
                start_ms: t,
                end_ms: t + 2000,
                text: format!("Satır {i} Çandarlı Paşa konuşuyor."),
                translation: None,
                actor: None,
                is_music: false,
                no_speech_prob: 0.01,
                words: Vec::new(),
            });
            t += 2200;
        }
        let batches = split_into_scene_batches(&scene_segs, 12);
        assert_eq!(batches.len(), 2);
        assert_eq!(batches[0].len(), 10, "Should split cleanly at the 4.5s scene break (index 10/11)");

        // 3. Verify token estimator produces sensible non-zero estimates
        let est = estimate_ai_job_tokens(&scene_segs, &cfg, ProofreadScope::OriginalAndTranslate);
        assert!(est.total_tokens() > 200);
        assert!(est.usd_gpt41_nano < 0.01);
    }

    #[test]
    #[ignore = "Live cheap-model token benchmark via OpenCode ACP"]
    fn test_live_cheap_model_token_benchmarks() {
        // Test A: Short Trailer Clip (12 cues — Mehmed Fatih real Whisper ASR + Music + Islamic phrase)
        let trailer_12: Vec<TranscriptSegment> = vec![
            (1, 960, 4260, false, None, "Sarı Yerkola, Mehmed: Fetihler Sultanımı sunar."),
            (2, 5100, 10050, true, None, "Ne destanlar yazılır, ey canım binanayr."),
            (3, 10060, 13210, true, None, "Ömrüm yolunuza feda olsun hükarım."),
            (4, 16510, 18350, false, Some("Bali Bey"), "Ömrüm yolunuza feda olsun hükarım."),
            (5, 18540, 22710, false, Some("Sultan Mehmed"), "Gayrı kader, kimin hükmünün yürüyeceğini göstermiştir."),
            (6, 22900, 27410, false, Some("Sultan Mehmed"), "Ben törebilirim; senin padişahının dindaşına ettiğini ben kâfire dahi etmem."),
            (7, 30100, 34200, false, Some("Çandarlı"), "Çandarlo Halil Paşa Divanı Hümayun'u topladı, Zağnos Paşa hazır."),
            (8, 34400, 38100, false, Some("Akşemseddin"), "İnna fetahna leke fethan mübina, Konstantiniye elbette fetholunacaktır."),
            (9, 48280, 54530, true, None, "Memleket sevdasından yanar bu yürek."),
            (10, 58720, 59860, false, None, "Eyvalah!"),
            (11, 64470, 69170, false, None, "Mehmed: Fetihler Sultanı, Salı günü TRT 1'de."),
            (12, 71690, 74840, false, None, "Sarı Yerkola, Mehmed: Fetihler Sultanı'nı sundu."),
        ]
        .into_iter()
        .map(|(i, s, e, m, a, t)| TranscriptSegment {
            index: i,
            start_ms: s,
            end_ms: e,
            text: t.to_string(),
            translation: None,
            actor: a.map(str::to_string),
            is_music: m,
            no_speech_prob: 0.02,
            words: Vec::new(),
        })
        .collect();

        // Test B: Dramatic 5-Minute Multi-Scene Clip (45 cues, 3 scenes with scene pauses + repeated Ottoman exclamations)
        let scene_templates = [
            ("Sultan Mehmed", false, "Divanı Hümayun toplansın, tüm paşalar huzura gelsin."),
            ("Çandarlı", false, "Hükarım, Konstantiniye surları çok güçlüdür, acele etmeyelim."),
            ("Zağanos", false, "Hayır Çandarlo! Bizans yardım almadan hücuma geçmeliyiz."),
            ("Sultan Mehmed", false, "Fermanım kesindir! Yeni çeri ordusu şafakta yola çıkacaktır."),
            ("Bali Bey", false, "Emredersiniz hünkarım, canımız feda olsun."),
            ("Akşemseddin", false, "Allah'ın izniyle fetih yakındır, sabır ve azimle yürüyün."),
            ("Sultan Mehmed", false, "Eyvalah hocam, duanız bizim en büyük silahımızdır."),
            ("İmparator Konstantinos", false, "Giustiniani, surları tahkim edin, Osmanlı topları yaklaşıyor!"),
            ("Notaras", false, "İmparatorum, Papa'dan henüz beklenen gemiler gelmedi."),
            ("Bahar Hatun", false, "Sultanım, Rabbim sizi ve ordumuzu muzaffer eylesin."),
            ("Bali Bey", false, "Destur hünkarım, Vlad'dan ulak geldi."),
            ("Sultan Mehmed", false, "Oku bakalım Bali Bey, Kazıklı Voyvoda ne cüretle mektup yazar?"),
            ("Zağanos", false, "Sancak kalktı, gaziler tekbir getiriyor!"),
            ("Akşemseddin", false, "Hasbunallahu ve ni'mel vekil, Allah bizimledir."),
            ("Bali Bey", false, "Eyvalah!"),
        ];
        let mut scene_45 = Vec::new();
        let mut t = 0i64;
        for i in 0..45usize {
            if i == 15 || i == 30 {
                t += 4500; // Scene change pause
            }
            let (sp, mus, txt) = scene_templates[i % scene_templates.len()];
            let variant = if i < 15 {
                txt.to_string()
            } else if i % 5 == 0 {
                txt.to_string() // Intentional repeat to measure real dedupe / TM savings!
            } else {
                format!("{txt} (Sahne {})", (i / 15) + 1)
            };
            scene_45.push(TranscriptSegment {
                index: i + 1,
                start_ms: t,
                end_ms: t + 3200,
                text: variant,
                translation: None,
                actor: Some(sp.to_string()),
                is_music: mus,
                no_speech_prob: 0.01,
                words: Vec::new(),
            });
            t += 3500;
        }

        let cfg = TranslateConfig {
            endpoint: "opencode-acp".to_string(),
            api_key: String::new(),
            model: "opencode/deepseek-v4.1-flash-free".to_string(),
            source_lang: SourceLanguage::Turkish,
            target: TargetLanguage::Urdu,
            genre: GenreTone::OttomanHistorical,
            series: SeriesPreset::Mehmed,
            batch_size: 40,
            single_line_chars: None,
            custom_glossary: "Bali Bey => بالی بے\nSarıyer Kola => ساریئر کولا".to_string(),
            episode_title: "Mehmed: Fetihler Sultanı - Ep 96".to_string(),
            episode_notes: "Sultan Mehmed prepares the siege of Constantinople; Çandarlı urges caution while Zağanos & Akşemseddin support the conquest.".to_string(),
        };

        let est_12 = estimate_ai_job_tokens(&trailer_12, &cfg, ProofreadScope::OriginalAndTranslate);
        let t0 = std::time::Instant::now();
        let mut last_status_12 = String::new();
        let res_12 = proofread_and_translate_segments(
            &trailer_12,
            &cfg,
            None,
            |_, _, _| {},
            |st| last_status_12 = st.to_string(),
        )
        .expect("12-cue trailer live run");
        let dur_12 = t0.elapsed().as_secs_f64();
        println!("\n=== TEST 1: SHORT TRAILER (12 cues, ~1.3 min) ===");
        println!("Time: {dur_12:.2}s | Status: {last_status_12}");
        println!(
            "Pre-Est: {} in / {} out ({} total) | gpt-4.1-nano: ${:.5} | gpt-4.1-mini: ${:.5}",
            est_12.est_input_tokens,
            est_12.est_output_tokens,
            est_12.total_tokens(),
            est_12.usd_gpt41_nano,
            est_12.usd_gpt41_mini
        );
        for (idx, tr_fixed, ur) in &res_12 {
            println!("  #{idx:02} TR: {tr_fixed}\n      UR: {ur}");
        }

        let est_45 = estimate_ai_job_tokens(&scene_45, &cfg, ProofreadScope::OriginalAndTranslate);
        let t1 = std::time::Instant::now();
        let mut last_status_45 = String::new();
        let res_45 = proofread_and_translate_segments(
            &scene_45,
            &cfg,
            None,
            |_, _, _| {},
            |st| last_status_45 = st.to_string(),
        )
        .expect("45-cue 5-min scene live run");
        let dur_45 = t1.elapsed().as_secs_f64();
        println!("\n=== TEST 2: 5-MIN MULTI-SCENE CLIP (45 cues, 3 scenes) ===");
        println!("Time: {dur_45:.2}s | Status: {last_status_45}");
        println!(
            "Pre-Est: {} batches | {} unique ({} TM + {} deduped) | {} in / {} out ({} total) | gpt-4.1-nano: ${:.5} | gpt-4.1-mini: ${:.5}",
            est_45.scene_batches,
            est_45.unique_llm_cues,
            est_45.tm_cache_hits,
            est_45.deduped_cues,
            est_45.est_input_tokens,
            est_45.est_output_tokens,
            est_45.total_tokens(),
            est_45.usd_gpt41_nano,
            est_45.usd_gpt41_mini
        );
        for (idx, tr_fixed, ur) in res_45.iter().take(6) {
            println!("  #{idx:02} TR: {tr_fixed}\n      UR: {ur}");
        }

        // Analytical scaling table for 15m (180 cues), 45m (600 cues), 2.5h (1800 cues)
        for &(label, cues_n) in &[
            ("15-min Scene (180 cues)", 180usize),
            ("45-min Episode (600 cues)", 600usize),
            ("2.5-hour Full Feature Episode (1800 cues)", 1800usize),
        ] {
            let mut synth = Vec::with_capacity(cues_n);
            let mut ts = 0i64;
            for i in 0..cues_n {
                if i % 38 == 0 {
                    ts += 4000;
                }
                let (sp, _, txt) = scene_templates[i % scene_templates.len()];
                // Realistic ~15% repetition in historical dramas (Eyvallah, Destur, Hünkarım, refrains)
                let text = if i % 7 == 0 {
                    txt.to_string()
                } else {
                    format!("{txt} #{i}")
                };
                synth.push(TranscriptSegment {
                    index: i + 1,
                    start_ms: ts,
                    end_ms: ts + 3500,
                    text,
                    translation: None,
                    actor: Some(sp.to_string()),
                    is_music: i % 25 == 0,
                    no_speech_prob: 0.01,
                    words: Vec::new(),
                });
                ts += 4800;
            }
            let e_acp = estimate_ai_job_tokens(&synth, &cfg, ProofreadScope::OriginalAndTranslate);
            let mut cfg_http = cfg.clone();
            cfg_http.endpoint = "https://api.openai.com/v1/chat/completions".to_string();
            let e_http =
                estimate_ai_job_tokens(&synth, &cfg_http, ProofreadScope::OriginalAndTranslate);
            println!(
                "\n=== SCALE: {label} ===\n  ACP Warm Session: {} batches | {} unique ({} saved) | {} in / {} out = {} tok\n  HTTP API (gpt-4.1-nano / flash-lite): {} in / {} out = {} tok -> ${:.4} (nano) | ${:.4} (gpt-4.1-mini) | ${:.4} (gpt-5-mini)",
                e_acp.scene_batches,
                e_acp.unique_llm_cues,
                e_acp.tm_cache_hits + e_acp.deduped_cues,
                e_acp.est_input_tokens,
                e_acp.est_output_tokens,
                e_acp.total_tokens(),
                e_http.est_input_tokens,
                e_http.est_output_tokens,
                e_http.total_tokens(),
                e_http.usd_gpt41_nano,
                e_http.usd_gpt41_mini,
                e_http.usd_gpt5_mini
            );
        }
    }

    #[test]
    fn test_clean_single_cue_ai_output_strips_wrappers_and_preserves_music() {
        let raw_voice = "```\nTranslation: \"حضور، میری جان آپ کی راہ میں قربان ہو.\"\n```";
        let cleaned = clean_single_cue_ai_output(raw_voice, false, TargetLanguage::Urdu);
        assert_eq!(cleaned, "حضور، میری جان آپ کی راہ میں قربان ہو۔");

        let raw_music = "02 | کیا کیا داستانیں رقم ہوتی ہیں";
        let cleaned_m = clean_single_cue_ai_output(raw_music, true, TargetLanguage::Urdu);
        assert_eq!(cleaned_m, "♪ کیا کیا داستانیں رقم ہوتی ہیں ♪");
    }
