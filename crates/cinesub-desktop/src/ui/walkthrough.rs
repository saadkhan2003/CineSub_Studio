use crate::shadcn::{self as ui, BadgeVariant, BtnVariant, Palette};
use crate::state::State;
use rune::{El, col, el, row, spacer, text};

struct TourStep {
    page_tag: &'static str,
    title: &'static str,
    body: &'static str,
    tip: &'static str,
    shortcut: &'static str,
}

const TOUR_STEPS: &[TourStep] = &[
    TourStep {
        page_tag: "1/6 · DASHBOARD",
        title: "Import Any Video, Audio or YouTube URL",
        body: "Drag & drop any MP4, MKV, MOV, or audio file anywhere on the window — or paste a YouTube / TRT1 URL to download and open automatically. Every video keeps its own isolated project, subtitles, logo, and .ASS style.",
        tip: "Pro tip: Use '⚡ Full Auto' for 1-click Transcribe → Rescue Gaps → AI Translate → QC → Burn MP4.",
        shortcut: "Ctrl+O Open Media",
    },
    TourStep {
        page_tag: "2/6 · STUDIO",
        title: "Transcribe, Edit Cues & Precision Waveform",
        body: "Click '▶ Transcribe' to run 99-language GPU Whisper + Vocal Separation. Drag subtitle edges directly on the bottom waveform, highlight missing speech to 'Transcribe Sel', or cycle 9 Studio layouts.",
        tip: "Pro tip: Hold Ctrl at any time inside Studio to reveal every button's keyboard shortcut badge!",
        shortcut: "Ctrl+L 9 Layouts · Space Play",
    },
    TourStep {
        page_tag: "3/6 · AI FIX & TRANSLATE",
        title: "21-Language AI Localization & Multi-Track MKV",
        body: "Pick Source Audio, Target Language, Genre/Tone, and AI Provider from the clean dropdowns. Fix ASR typos + translate in one token-optimized pass, click 'Re-AI' on any single cue, or batch-export multiple languages into one .mkv.",
        tip: "Pro tip: Diarize Voices clusters speakers automatically so you can label characters & color-code subtitles.",
        shortcut: "Ctrl+Enter Run AI",
    },
    TourStep {
        page_tag: "4/6 · GLOSSARIES",
        title: "Character Bibles, Official Cast Fetch & Name Scout",
        body: "Choose a Global Cinema, Anime, K-Drama, or Historical preset, or click '🌐 Fetch Official Cast' to pull verified character names from TVmaze & Wikipedia. '✨ AI Scout New Names' permanently learns new episode names & fixes Whisper typos.",
        tip: "Pro tip: Learned entities automatically feed into future Whisper prompts and AI translations!",
        shortcut: "Alt+G Glossaries",
    },
    TourStep {
        page_tag: "5/6 · ASSA DESIGNER",
        title: "Live 1:1 Broadcast Typography & Watermarks",
        body: "Design broadcast .ASS subtitles (including authentic Urdu Nastaleeq calligraphy, custom borders, shadows & opaque boxes) by dragging directly on the live 1:1 video canvas. Switch to Logo & Mosaic (Alt+5) for animated watermarks & pixelate masks.",
        tip: "Pro tip: Every visual parameter supports instant Undo/Redo (Ctrl+Z / Ctrl+Y) and per-field reset.",
        shortcut: "Alt+4 ASSA · Alt+5 Logo",
    },
    TourStep {
        page_tag: "6/6 · EXPORT & BURN",
        title: "GPU Hardware Render, 9:16 Reels Karaoke & 9 Formats",
        body: "Export 9 subtitle formats (.SRT, .ASS, .VTT, .TTML, .SBV, .CSV, .TXT, .JSON) or burn subtitles & logos into MP4 using Auto GPU (NVENC, AMF, VAAPI, QSV, VideoToolbox). Pick '9:16 Reels' for viral word-pop karaoke captions!",
        tip: "You're all set! Press F1 anytime for the full Keyboard Shortcuts sheet, or click 'Tour' in the status bar to replay.",
        shortcut: "F1 Shortcuts · Ctrl+S Save",
    },
];

/// Non-blocking floating 6-step Interactive Walkthrough Coachmark Card rendered over live pages.
pub(super) fn walkthrough_coachmark(s: &State, p: &Palette) -> Option<El> {
    if !s.walkthrough_active || s.onboarding_open {
        return None;
    }
    let idx = s.walkthrough_step.min(TOUR_STEPS.len() - 1);
    let st = &TOUR_STEPS[idx];
    let is_last = idx + 1 == TOUR_STEPS.len();

    let mut dots = row().gap(5.0).center_y();
    for i in 0..TOUR_STEPS.len() {
        let active = i == idx;
        let done = i < idx;
        dots = dots.child(
            el().key(format!("wt-dot-{i}"))
                .w(if active { 22.0 } else { 8.0 })
                .h(6.0)
                .radius(3.0)
                .cursor(rune::Cursor::Pointer)
                .fill(if active {
                    p.accent
                } else if done {
                    p.success
                } else {
                    p.border_strong
                })
                .on_press(move |s: &mut State| s.walkthrough_set_step(i)),
        );
    }

    let card = col()
        .key("walkthrough-coachmark-card")
        .w(p.sz(490.0))
        .padding(16.0)
        .gap(10.0)
        .radius(p.r_md)
        .fill(p.popover)
        .border(1.5, p.accent)
        .on_press(|_s: &mut State| {})
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(ui::badge(p, st.page_tag, BadgeVariant::Accent))
                .child(ui::badge(p, st.shortcut, BadgeVariant::Secondary))
                .child(spacer())
                .child(
                    ui::button_sm(p, "wt-skip", "Skip Tour", BtnVariant::Ghost)
                        .on_press(|s: &mut State| s.finish_walkthrough_tour()),
                ),
        )
        .child(
            text(st.title)
                .font(p.font_h2())
                .color(p.fg)
                .w_full()
                .wrap(),
        )
        .child(
            text(st.body)
                .font(p.font_small())
                .color(p.fg_secondary)
                .w_full()
                .wrap(),
        )
        .child(
            el().w_full()
                .px(9.0)
                .py(7.0)
                .radius(p.r_sm)
                .fill(p.accent_soft)
                .border(1.0, p.accent_border)
                .child(
                    text(st.tip)
                        .font(p.font_micro())
                        .color(p.fg)
                        .w_full()
                        .wrap(),
                ),
        )
        .child(
            row()
                .w_full()
                .pt(2.0)
                .gap(8.0)
                .center_y()
                .child(dots)
                .child(spacer())
                .child(if idx > 0 {
                    ui::button_sm(p, "wt-prev", "← Back", BtnVariant::Outline)
                        .on_press(|s: &mut State| s.walkthrough_prev())
                } else {
                    el()
                })
                .child(
                    ui::button_sm(
                        p,
                        "wt-next",
                        if is_last { "Finish Tour ✓" } else { "Next →" },
                        BtnVariant::Primary,
                    )
                    .on_press(|s: &mut State| s.walkthrough_next()),
                ),
        );

    Some(
        el().key("walkthrough-anchor")
            .pin_frac(None, None, Some(0.018), Some(0.055))
            .child(card),
    )
}
