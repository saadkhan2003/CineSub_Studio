use super::TranscriptSegment;
use super::ass_writer::{ass_header, box_text_style};
use serde::{Deserialize, Serialize};

pub fn format_ass_ts(ms: i64) -> String {
    let clamped = ms.max(0);
    let hours = clamped / 3_600_000;
    let minutes = (clamped % 3_600_000) / 60_000;
    let seconds = (clamped % 60_000) / 1_000;
    let centis = (clamped % 1_000) / 10;
    format!("{hours}:{minutes:02}:{seconds:02}.{centis:02}")
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AssColorPreset {
    White,
    Gold,
    Yellow,
    Cyan,
    Green,
    Rose,
}

impl AssColorPreset {
    pub const ALL: &'static [AssColorPreset] = &[
        Self::White,
        Self::Gold,
        Self::Yellow,
        Self::Cyan,
        Self::Green,
        Self::Rose,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::White => "White",
            Self::Gold => "Gold",
            Self::Yellow => "Yellow",
            Self::Cyan => "Cyan",
            Self::Green => "Green",
            Self::Rose => "Rose",
        }
    }

    pub fn rgb(self) -> (u8, u8, u8) {
        match self {
            Self::White => (255, 255, 255),
            Self::Gold => (255, 208, 56),
            Self::Yellow => (255, 234, 0),
            Self::Cyan => (96, 224, 248),
            Self::Green => (96, 240, 128),
            Self::Rose => (251, 113, 133),
        }
    }

    /// ASS color format is `&HAABBGGRR`.
    pub fn ass_hex(self) -> String {
        let (r, g, b) = self.rgb();
        format!("&H00{b:02X}{g:02X}{r:02X}")
    }
}

/// Full 9-point ASSA numpad alignment (`\an1`..`\an9`), backward-compatible with v1 `Bottom`/`Middle`/`Top`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AssAlignment {
    BottomLeft,
    #[serde(alias = "Bottom")]
    BottomCenter,
    BottomRight,
    MiddleLeft,
    #[serde(alias = "Middle")]
    MiddleCenter,
    MiddleRight,
    TopLeft,
    #[serde(alias = "Top")]
    TopCenter,
    TopRight,
}

impl AssAlignment {
    /// Ordered top-to-bottom, left-to-right for a 3×3 UI grid!
    pub const GRID: &'static [AssAlignment] = &[
        Self::TopLeft,
        Self::TopCenter,
        Self::TopRight,
        Self::MiddleLeft,
        Self::MiddleCenter,
        Self::MiddleRight,
        Self::BottomLeft,
        Self::BottomCenter,
        Self::BottomRight,
    ];

    pub fn label(self) -> &'static str {
        self.short_label()
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::TopLeft => "TL",
            Self::TopCenter => "TC",
            Self::TopRight => "TR",
            Self::MiddleLeft => "ML",
            Self::MiddleCenter => "MC",
            Self::MiddleRight => "MR",
            Self::BottomLeft => "BL",
            Self::BottomCenter => "BC",
            Self::BottomRight => "BR",
        }
    }

    pub fn ass_num(self) -> u8 {
        match self {
            Self::BottomLeft => 1,
            Self::BottomCenter => 2,
            Self::BottomRight => 3,
            Self::MiddleLeft => 4,
            Self::MiddleCenter => 5,
            Self::MiddleRight => 6,
            Self::TopLeft => 7,
            Self::TopCenter => 8,
            Self::TopRight => 9,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AssBorderStyle {
    OutlineAndShadow,
    OpaqueBox,
    UnifiedBox,
}

impl AssBorderStyle {
    pub fn label(self) -> &'static str {
        match self {
            Self::OutlineAndShadow => "Outline",
            Self::OpaqueBox => "Opaque Box",
            Self::UnifiedBox => "Unified Box",
        }
    }

    pub fn is_box(self) -> bool {
        matches!(self, Self::OpaqueBox | Self::UnifiedBox)
    }

    pub fn ass_num(self) -> u8 {
        match self {
            Self::OutlineAndShadow => 1,
            Self::OpaqueBox => 3,
            Self::UnifiedBox => 4,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AssEffect {
    None,
    Fade,
    BlurGlow,
    PopIn,
    SlideUp,
    Typewriter,
    Karaoke,
}

impl AssEffect {
    pub const ALL: &'static [AssEffect] = &[
        Self::None,
        Self::Fade,
        Self::BlurGlow,
        Self::PopIn,
        Self::SlideUp,
        Self::Typewriter,
        Self::Karaoke,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Fade => "Fade",
            Self::BlurGlow => "Glow",
            Self::PopIn => "Pop-In",
            Self::SlideUp => "Slide Up",
            Self::Typewriter => "Typewriter",
            Self::Karaoke => "Karaoke",
        }
    }
}

/// Non-destructive visual text casing transform applied at `.ASS` render / export time.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AssTextTransform {
    #[default]
    None,
    Uppercase,
    TitleCase,
    Lowercase,
}

impl AssTextTransform {
    pub const ALL: &'static [AssTextTransform] = &[
        Self::None,
        Self::Uppercase,
        Self::TitleCase,
        Self::Lowercase,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "Normal",
            Self::Uppercase => "UPPER",
            Self::TitleCase => "Title",
            Self::Lowercase => "lower",
        }
    }
}

/// Numeric limits shared by the style editor, settings loader, preview and ASS writer.
pub mod ass_limits {
    use std::ops::RangeInclusive;

    pub const FONT_SIZE: RangeInclusive<u32> = 8..=360;
    pub const SCALE: RangeInclusive<u32> = 25..=300;
    pub const SPACING: RangeInclusive<f32> = -16.0..=64.0;
    pub const LINE_SPACING: RangeInclusive<i32> = -160..=80;
    pub const ANGLE: RangeInclusive<f32> = -180.0..=180.0;
    pub const TILT: RangeInclusive<f32> = -60.0..=60.0;
    pub const SHEAR: RangeInclusive<f32> = -0.60..=0.60;
    pub const MARGIN_H: RangeInclusive<u32> = 0..=900;
    pub const MARGIN_V: RangeInclusive<u32> = 0..=540;
    pub const OPACITY: RangeInclusive<u32> = 0..=100;
    pub const BOX_PAD_X: RangeInclusive<u32> = 0..=160;
    pub const BOX_PAD_Y: RangeInclusive<u32> = 0..=120;
    pub const BOX_RADIUS: RangeInclusive<u32> = 0..=120;
    pub const BOX_BORDER: RangeInclusive<f32> = 0.0..=24.0;
    pub const OUTLINE: RangeInclusive<f32> = 0.0..=48.0;
    pub const SHADOW_DEPTH: RangeInclusive<f32> = 0.0..=48.0;
    pub const SHADOW_OFFSET: RangeInclusive<f32> = -96.0..=96.0;
    pub const BLUR: RangeInclusive<f32> = 0.0..=24.0;
    pub const EDGE_BLUR: RangeInclusive<u32> = 0..=10;
    pub const FADE_MS: RangeInclusive<u32> = 0..=1500;
    pub const TRANSLATION_SCALE: RangeInclusive<u32> = 50..=130;
    pub const BILINGUAL_GAP: RangeInclusive<i32> = -40..=160;
    pub const OFFSET_X: RangeInclusive<i32> = -1920..=1920;
    pub const OFFSET_Y: RangeInclusive<i32> = -1080..=1080;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AssStyleConfig {
    pub font_name: String,
    pub font_size: u32,
    /// Fit each styled language track into one row.
    pub single_line: bool,
    pub primary_color: AssColorPreset,
    /// Optional `#RRGGBB` override (e.g. `#FFD038`). Empty uses `primary_color`.
    pub custom_hex: String,
    pub text_opacity_pct: u32,
    pub outline_color_hex: String,
    pub outline_opacity_pct: u32,
    pub back_color_hex: String,
    pub back_opacity_pct: u32,
    pub shadow_color_hex: String,
    pub shadow_opacity_pct: u32,
    pub shadow_x: f32,
    pub shadow_y: f32,
    pub blur: f32,
    /// ASS `\be` edge softness pass count (0..=10).
    pub edge_blur: u32,
    pub box_pad_x: u32,
    pub box_pad_y: u32,
    pub box_radius: u32,
    pub box_border_px: f32,
    /// Optional independent border color for Opaque/Unified Box. Empty falls back to `outline_color_hex`.
    pub box_border_color_hex: String,
    /// Span the background box across full frame width (between MarginL and MarginR) like a broadcast lower-third bar.
    pub box_full_width: bool,
    /// Keep crisp text outline & subtle drop-shadow ON top of the text even when Box mode is active.
    pub text_outline_in_box: bool,
    pub border_style: AssBorderStyle,
    pub outline_width: f32,
    pub shadow_depth: f32,
    pub alignment: AssAlignment,
    pub margin_l: u32,
    pub margin_r: u32,
    pub margin_v: u32,
    /// Free placement relative to the alignment anchor in 1920×1080 ASS pixels.
    pub position_offset_x: i32,
    pub position_offset_y: i32,
    pub scale_x: u32,
    pub scale_y: u32,
    pub spacing: f32,
    /// Extra vertical gap (in 1080p ASS px) between wrapped lines. Negative tightens tall fonts (e.g. Nastaleeq).
    pub line_spacing_px: i32,
    pub angle: f32,
    /// 3D perspective X-axis tilt (`\frx`, -60°..+60°).
    pub tilt_x: f32,
    /// 3D perspective Y-axis tilt (`\fry`, -60°..+60°).
    pub tilt_y: f32,
    /// Horizontal italic slant / shear (`\fax`, -0.60..+0.60) — works even on Regular-only fonts like Nastaleeq!
    pub shear_x: f32,
    /// Vertical kinetic shear (`\fay`, -0.60..+0.60).
    pub shear_y: f32,
    pub text_transform: AssTextTransform,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikeout: bool,
    pub music_italic_gold: bool,
    pub music_color_hex: String,
    pub music_notes_wrap: bool,
    pub color_code_speakers: bool,
    /// Bilingual secondary track color (`Style: Translation`).
    pub translation_color_hex: String,
    /// Bilingual secondary track font size as % of primary font size (50..=130%).
    pub translation_scale_pct: u32,
    /// Vertical pixel gap between Original and Translation tracks in Bilingual mode.
    pub bilingual_gap_px: i32,
    /// When true, swaps Translation to appear below Original at bottom alignment (or above at top).
    pub translation_below: bool,
    pub effect: AssEffect,
    pub fade_in_ms: u32,
    pub fade_out_ms: u32,
    /// Smooth Karaoke sweep (`\kf`) vs instant word jump (`\k`).
    pub karaoke_smooth: bool,
    /// Unfilled upcoming word color in Karaoke mode (`SecondaryColour`).
    pub karaoke_secondary_hex: String,
}

impl Default for AssStyleConfig {
    fn default() -> Self {
        Self {
            font_name: "DejaVu Sans".to_string(),
            font_size: 52,
            single_line: false,
            primary_color: AssColorPreset::White,
            custom_hex: String::new(),
            text_opacity_pct: 100,
            outline_color_hex: "#101014".to_string(),
            outline_opacity_pct: 100,
            back_color_hex: "#000000".to_string(),
            back_opacity_pct: 68,
            shadow_color_hex: "#000000".to_string(),
            shadow_opacity_pct: 65,
            shadow_x: 0.0,
            shadow_y: 2.0,
            blur: 0.0,
            edge_blur: 0,
            box_pad_x: 16,
            box_pad_y: 8,
            box_radius: 4,
            box_border_px: 0.0,
            box_border_color_hex: String::new(),
            box_full_width: false,
            text_outline_in_box: false,
            border_style: AssBorderStyle::OutlineAndShadow,
            outline_width: 2.6,
            shadow_depth: 1.2,
            alignment: AssAlignment::BottomCenter,
            margin_l: 60,
            margin_r: 60,
            margin_v: 48,
            position_offset_x: 0,
            position_offset_y: 0,
            scale_x: 100,
            scale_y: 100,
            spacing: 0.0,
            line_spacing_px: 0,
            angle: 0.0,
            tilt_x: 0.0,
            tilt_y: 0.0,
            shear_x: 0.0,
            shear_y: 0.0,
            text_transform: AssTextTransform::None,
            bold: true,
            italic: false,
            underline: false,
            strikeout: false,
            music_italic_gold: true,
            music_color_hex: "#FFD038".to_string(),
            music_notes_wrap: true,
            color_code_speakers: false,
            translation_color_hex: "#A0E0F8".to_string(),
            translation_scale_pct: 88,
            bilingual_gap_px: 18,
            translation_below: false,
            effect: AssEffect::None,
            fade_in_ms: 180,
            fade_out_ms: 180,
            karaoke_smooth: true,
            karaoke_secondary_hex: "#94A3B8".to_string(),
        }
    }
}

/// Which subtitle track or external file to burn into MP4 or remux into MKV.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum BurnTrackMode {
    #[default]
    OriginalOnly,
    TranslatedOnly,
    Bilingual,
    ExternalFile,
}

impl BurnTrackMode {
    pub const ALL: &'static [BurnTrackMode] = &[
        Self::OriginalOnly,
        Self::TranslatedOnly,
        Self::Bilingual,
        Self::ExternalFile,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::OriginalOnly => "Original Only",
            Self::TranslatedOnly => "Translated Only",
            Self::Bilingual => "Bilingual (Both)",
            Self::ExternalFile => "External .SRT/.ASS",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::OriginalOnly => "Original",
            Self::TranslatedOnly => "Translated",
            Self::Bilingual => "Bilingual",
            Self::ExternalFile => "External",
        }
    }

    pub fn file_suffix(self) -> &'static str {
        match self {
            Self::OriginalOnly => "subbed",
            Self::TranslatedOnly => "translated",
            Self::Bilingual => "bilingual",
            Self::ExternalFile => "burned",
        }
    }
}

/// Built-in cinema `.ASS` style templates for 1-click starting points in the ASSA Designer.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AssStylePreset {
    UrduNastaleeq,
    NetflixClean,
    TrtGold,
    OttomanBox,
    YoutubeViral,
    KaraokeGold,
}

pub const JAMEEL_NOORI_NASTALEEQ: &str = "Jameel Noori Nastaleeq";

impl AssStylePreset {
    pub const ALL: &'static [AssStylePreset] = &[
        Self::UrduNastaleeq,
        Self::NetflixClean,
        Self::TrtGold,
        Self::OttomanBox,
        Self::YoutubeViral,
        Self::KaraokeGold,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::UrduNastaleeq => "Urdu Nastaleeq",
            Self::NetflixClean => "Netflix Clean",
            Self::TrtGold => "TRT Gold",
            Self::OttomanBox => "Ottoman Box",
            Self::YoutubeViral => "Viral Bold",
            Self::KaraokeGold => "Karaoke ♪",
        }
    }

    pub fn to_config(self) -> AssStyleConfig {
        let mut s = AssStyleConfig::default();
        match self {
            Self::UrduNastaleeq => {
                s.font_name = JAMEEL_NOORI_NASTALEEQ.to_owned();
                s.font_size = 74;
                s.primary_color = AssColorPreset::Yellow;
                s.custom_hex = "#FFF275".to_string();
                s.outline_color_hex = "#08080A".to_string();
                s.back_color_hex = "#08080A".to_string();
                s.back_opacity_pct = 76;
                s.shadow_color_hex = "#000000".to_string();
                s.shadow_opacity_pct = 55;
                s.shadow_x = 0.0;
                s.shadow_y = 2.0;
                s.blur = 0.5;
                s.box_pad_x = 18;
                s.box_pad_y = 8;
                s.box_radius = 4;
                s.box_border_px = 0.0;
                s.border_style = AssBorderStyle::OpaqueBox;
                s.outline_width = 10.0;
                s.shadow_depth = 1.0;
                s.alignment = AssAlignment::BottomCenter;
                s.margin_l = 80;
                s.margin_r = 80;
                s.margin_v = 42;
                s.bold = false;
                s.italic = false;
                s.music_italic_gold = false;
                s.effect = AssEffect::None;
            }
            Self::NetflixClean => {
                s.font_name = "DejaVu Sans".to_string();
                s.font_size = 50;
                s.primary_color = AssColorPreset::White;
                s.outline_width = 2.2;
                s.shadow_depth = 1.2;
                s.border_style = AssBorderStyle::OutlineAndShadow;
                s.alignment = AssAlignment::BottomCenter;
                s.margin_v = 52;
                s.bold = true;
                s.effect = AssEffect::None;
            }
            Self::TrtGold => {
                s.font_name = "DejaVu Serif".to_string();
                s.font_size = 54;
                s.primary_color = AssColorPreset::Gold;
                s.outline_color_hex = "#140D05".to_string();
                s.outline_width = 3.0;
                s.shadow_depth = 1.8;
                s.border_style = AssBorderStyle::OutlineAndShadow;
                s.alignment = AssAlignment::BottomCenter;
                s.margin_v = 48;
                s.bold = true;
                s.effect = AssEffect::Fade;
            }
            Self::OttomanBox => {
                s.font_name = "DejaVu Sans".to_string();
                s.font_size = 50;
                s.primary_color = AssColorPreset::White;
                s.back_color_hex = "#08080D".to_string();
                s.back_opacity_pct = 76;
                s.border_style = AssBorderStyle::OpaqueBox;
                s.outline_width = 8.0;
                s.shadow_depth = 0.0;
                s.alignment = AssAlignment::BottomCenter;
                s.margin_v = 50;
                s.bold = true;
                s.effect = AssEffect::Fade;
            }
            Self::YoutubeViral => {
                s.font_name = "DejaVu Sans".to_string();
                s.font_size = 64;
                s.primary_color = AssColorPreset::Yellow;
                s.outline_color_hex = "#000000".to_string();
                s.outline_width = 4.2;
                s.shadow_depth = 2.4;
                s.border_style = AssBorderStyle::OutlineAndShadow;
                s.alignment = AssAlignment::BottomCenter;
                s.margin_v = 72;
                s.bold = true;
                s.effect = AssEffect::PopIn;
            }
            Self::KaraokeGold => {
                s.font_name = "DejaVu Sans".to_string();
                s.font_size = 54;
                s.primary_color = AssColorPreset::Gold;
                s.outline_color_hex = "#120F18".to_string();
                s.outline_width = 2.8;
                s.shadow_depth = 1.6;
                s.border_style = AssBorderStyle::OutlineAndShadow;
                s.alignment = AssAlignment::BottomCenter;
                s.margin_v = 54;
                s.bold = true;
                s.effect = AssEffect::Karaoke;
            }
        }
        s
    }
}

/// Returns a track-projected copy of segments for single-track export (`.srt`, `.vtt`, `.sbv`, etc.).
pub fn segments_for_track(
    segments: &[TranscriptSegment],
    track: BurnTrackMode,
) -> Vec<TranscriptSegment> {
    match track {
        BurnTrackMode::TranslatedOnly => segments
            .iter()
            .filter_map(|seg| {
                let translation = seg.translation.as_deref()?.trim();
                if translation.is_empty() {
                    return None;
                }
                let mut cue = seg.clone();
                cue.text = translation.to_owned();
                cue.translation = None;
                Some(cue)
            })
            .collect(),
        BurnTrackMode::Bilingual => segments
            .iter()
            .map(|seg| {
                let mut c = seg.clone();
                if let Some(ref tr) = seg.translation {
                    if !tr.trim().is_empty() {
                        c.text = [seg.text.trim(), tr.trim()]
                            .into_iter()
                            .filter(|line| !line.is_empty())
                            .collect::<Vec<_>>()
                            .join("\n");
                    }
                }
                c
            })
            .collect(),
        BurnTrackMode::OriginalOnly | BurnTrackMode::ExternalFile => segments.to_vec(),
    }
}

impl AssStyleConfig {
    pub fn position_offset(&self) -> (i32, i32) {
        (self.position_offset_x, self.position_offset_y)
    }

    pub fn set_position_offset(&mut self, x: i32, y: i32) {
        self.position_offset_x =
            x.clamp(*ass_limits::OFFSET_X.start(), *ass_limits::OFFSET_X.end());
        self.position_offset_y =
            y.clamp(*ass_limits::OFFSET_Y.start(), *ass_limits::OFFSET_Y.end());
    }

    pub fn clamp_numbers(&mut self) {
        use ass_limits::*;

        self.font_size = self.font_size.clamp(*FONT_SIZE.start(), *FONT_SIZE.end());
        self.scale_x = self.scale_x.clamp(*SCALE.start(), *SCALE.end());
        self.scale_y = self.scale_y.clamp(*SCALE.start(), *SCALE.end());
        self.spacing = self.spacing.clamp(*SPACING.start(), *SPACING.end());
        self.line_spacing_px = self
            .line_spacing_px
            .clamp(*LINE_SPACING.start(), *LINE_SPACING.end());
        self.angle = self.angle.clamp(*ANGLE.start(), *ANGLE.end());
        self.tilt_x = self.tilt_x.clamp(*TILT.start(), *TILT.end());
        self.tilt_y = self.tilt_y.clamp(*TILT.start(), *TILT.end());
        self.shear_x = self.shear_x.clamp(*SHEAR.start(), *SHEAR.end());
        self.shear_y = self.shear_y.clamp(*SHEAR.start(), *SHEAR.end());
        self.margin_l = self.margin_l.clamp(*MARGIN_H.start(), *MARGIN_H.end());
        self.margin_r = self.margin_r.clamp(*MARGIN_H.start(), *MARGIN_H.end());
        self.margin_v = self.margin_v.clamp(*MARGIN_V.start(), *MARGIN_V.end());
        self.text_opacity_pct = self
            .text_opacity_pct
            .clamp(*OPACITY.start(), *OPACITY.end());
        self.outline_opacity_pct = self
            .outline_opacity_pct
            .clamp(*OPACITY.start(), *OPACITY.end());
        self.back_opacity_pct = self
            .back_opacity_pct
            .clamp(*OPACITY.start(), *OPACITY.end());
        self.shadow_opacity_pct = self
            .shadow_opacity_pct
            .clamp(*OPACITY.start(), *OPACITY.end());
        self.box_pad_x = self.box_pad_x.clamp(*BOX_PAD_X.start(), *BOX_PAD_X.end());
        self.box_pad_y = self.box_pad_y.clamp(*BOX_PAD_Y.start(), *BOX_PAD_Y.end());
        self.box_radius = self
            .box_radius
            .clamp(*BOX_RADIUS.start(), *BOX_RADIUS.end());
        self.box_border_px = self
            .box_border_px
            .clamp(*BOX_BORDER.start(), *BOX_BORDER.end());
        self.outline_width = self.outline_width.clamp(*OUTLINE.start(), *OUTLINE.end());
        self.shadow_depth = self
            .shadow_depth
            .clamp(*SHADOW_DEPTH.start(), *SHADOW_DEPTH.end());
        self.shadow_x = self
            .shadow_x
            .clamp(*SHADOW_OFFSET.start(), *SHADOW_OFFSET.end());
        self.shadow_y = self
            .shadow_y
            .clamp(*SHADOW_OFFSET.start(), *SHADOW_OFFSET.end());
        self.blur = self.blur.clamp(*BLUR.start(), *BLUR.end());
        self.edge_blur = self.edge_blur.clamp(*EDGE_BLUR.start(), *EDGE_BLUR.end());
        self.fade_in_ms = self.fade_in_ms.clamp(*FADE_MS.start(), *FADE_MS.end());
        self.fade_out_ms = self.fade_out_ms.clamp(*FADE_MS.start(), *FADE_MS.end());
        self.translation_scale_pct = self
            .translation_scale_pct
            .clamp(*TRANSLATION_SCALE.start(), *TRANSLATION_SCALE.end());
        self.bilingual_gap_px = self
            .bilingual_gap_px
            .clamp(*BILINGUAL_GAP.start(), *BILINGUAL_GAP.end());
        self.set_position_offset(self.position_offset_x, self.position_offset_y);
    }

    pub fn resolved_primary_rgb(&self) -> (u8, u8, u8) {
        parse_rgb_hex(&self.custom_hex).unwrap_or_else(|| self.primary_color.rgb())
    }

    pub fn resolved_outline_rgb(&self) -> (u8, u8, u8) {
        parse_rgb_hex(&self.outline_color_hex).unwrap_or((16, 16, 20))
    }

    pub fn resolved_box_border_rgb(&self) -> (u8, u8, u8) {
        parse_rgb_hex(&self.box_border_color_hex).unwrap_or_else(|| self.resolved_outline_rgb())
    }

    pub fn resolved_back_rgb(&self) -> (u8, u8, u8) {
        parse_rgb_hex(&self.back_color_hex).unwrap_or((8, 8, 12))
    }

    pub fn resolved_shadow_rgb(&self) -> (u8, u8, u8) {
        parse_rgb_hex(&self.shadow_color_hex).unwrap_or((0, 0, 0))
    }

    pub fn resolved_translation_rgb(&self) -> (u8, u8, u8) {
        parse_rgb_hex(&self.translation_color_hex).unwrap_or((160, 224, 248))
    }

    pub fn resolved_music_rgb(&self) -> (u8, u8, u8) {
        parse_rgb_hex(&self.music_color_hex).unwrap_or((255, 208, 56))
    }

    pub fn resolved_karaoke_secondary_rgb(&self) -> (u8, u8, u8) {
        parse_rgb_hex(&self.karaoke_secondary_hex).unwrap_or((148, 163, 184))
    }

    fn ass_color_with_opacity((r, g, b): (u8, u8, u8), opacity_pct: u32) -> String {
        // ASS alpha is inverted: 00 = opaque, FF = transparent
        let op = opacity_pct.clamp(0, 100) as f32 / 100.0;
        let alpha = ((1.0 - op) * 255.0).round().clamp(0.0, 255.0) as u8;
        format!("&H{alpha:02X}{b:02X}{g:02X}{r:02X}")
    }

    pub fn resolved_primary_ass(&self) -> String {
        Self::ass_color_with_opacity(self.resolved_primary_rgb(), self.text_opacity_pct)
    }

    pub fn resolved_outline_ass(&self) -> String {
        Self::ass_color_with_opacity(self.resolved_outline_rgb(), self.outline_opacity_pct)
    }

    pub fn resolved_back_ass(&self) -> String {
        Self::ass_color_with_opacity(self.resolved_back_rgb(), self.back_opacity_pct)
    }

    pub fn resolved_shadow_ass(&self) -> String {
        Self::ass_color_with_opacity(self.resolved_shadow_rgb(), self.shadow_opacity_pct)
    }

    pub fn resolved_translation_ass(&self) -> String {
        Self::ass_color_with_opacity(self.resolved_translation_rgb(), self.text_opacity_pct)
    }

    pub fn resolved_music_ass(&self) -> String {
        Self::ass_color_with_opacity(self.resolved_music_rgb(), self.text_opacity_pct)
    }

    pub fn resolved_karaoke_secondary_ass(&self) -> String {
        Self::ass_color_with_opacity(self.resolved_karaoke_secondary_rgb(), self.text_opacity_pct)
    }

    /// Emits 3D perspective & shear transform tags (`\frx`, `\fry`, `\fax`, `\fay`) shared by both text and boxes.
    pub fn transform_override_tags(&self) -> String {
        let mut tags = String::new();
        if self.tilt_x.abs() > 0.05 {
            tags.push_str(&format!("\\frx{:.1}", self.tilt_x));
        }
        if self.tilt_y.abs() > 0.05 {
            tags.push_str(&format!("\\fry{:.1}", self.tilt_y));
        }
        if self.shear_x.abs() > 0.005 {
            tags.push_str(&format!("\\fax{:.2}", self.shear_x));
        }
        if self.shear_y.abs() > 0.005 {
            tags.push_str(&format!("\\fay{:.2}", self.shear_y));
        }
        tags
    }

    /// Emits custom ASS override tags for independent box X/Y padding, directional shadow X/Y, blur, edge blur, and 3D transforms.
    pub fn style_override_tags(&self) -> String {
        let mut tags = String::new();
        if self.border_style.is_box() {
            let px = self.box_pad_x;
            let py = self.box_pad_y;
            tags.push_str(&format!("\\xbord{px}\\ybord{py}"));
        }
        if (!self.border_style.is_box() || self.text_outline_in_box)
            && (self.shadow_x.abs() > 0.05 || self.shadow_y.abs() > 0.05)
        {
            tags.push_str(&format!(
                "\\xshad{:.1}\\yshad{:.1}",
                self.shadow_x, self.shadow_y
            ));
        }
        if self.blur > 0.05 {
            tags.push_str(&format!("\\blur{:.1}", self.blur));
        }
        if self.edge_blur > 0 {
            tags.push_str(&format!("\\be{}", self.edge_blur));
        }
        tags.push_str(&self.transform_override_tags());
        tags
    }

    /// Generates the live `[V4+ Styles]` lines for inspection in the visual ASSA Designer.
    pub fn preview_style_lines(&self) -> String {
        let mut style = self.clone();
        style.clamp_numbers();
        let text_style = if style.border_style.is_box() {
            box_text_style(&style)
        } else {
            style.clone()
        };
        let style_line = ass_header(&text_style)
            .ok()
            .and_then(|header| String::from_utf8(header).ok())
            .and_then(|header| {
                header
                    .lines()
                    .find(|line| line.starts_with("Style: Default,"))
                    .map(str::to_owned)
            })
            .unwrap_or_default();
        let details = if style.border_style.is_box() {
            format!(
                "  |  {} drawn behind text · {}×{} padding · {}px radius · {:.1}px border",
                style.border_style.label(),
                style.box_pad_x,
                style.box_pad_y,
                style.box_radius,
                style.box_border_px
            )
        } else {
            let tags = style.style_override_tags();
            if tags.is_empty() {
                String::new()
            } else {
                format!("  |  Tags: {{{tags}}}")
            }
        };
        format!(
            "{style_line}\nEffect: {}  |  Alignment: \\an{} ({}){details}",
            style.effect.label(),
            style.alignment.ass_num(),
            style.alignment.label(),
        )
    }

    /// 8 built-in commercial broadcast & streaming presets ready for 1-click apply in ASSA Designer.
    pub fn builtin_commercial_presets() -> Vec<(&'static str, &'static str, Self)> {
        let nastaleeq_base = || {
            let mut s = Self::default();
            s.font_name = "Jameel Noori Nastaleeq".to_string();
            s.font_size = 74;
            s.margin_v = 48;
            s.outline_width = 2.2;
            s.shadow_depth = 2.0;
            s
        };
        let mut trt_gold = nastaleeq_base();
        trt_gold.custom_hex = "#FFE066".to_string();
        trt_gold.border_style = AssBorderStyle::OpaqueBox;
        trt_gold.back_color_hex = "#08080C".to_string();
        trt_gold.back_opacity_pct = 72;
        trt_gold.box_radius = 12;
        trt_gold.box_pad_x = 22;
        trt_gold.box_pad_y = 10;

        let mut urdu_cinema = nastaleeq_base();
        urdu_cinema.custom_hex = "#FFFFFF".to_string();
        urdu_cinema.border_style = AssBorderStyle::OpaqueBox;
        urdu_cinema.back_color_hex = "#0A0C12".to_string();
        urdu_cinema.back_opacity_pct = 78;
        urdu_cinema.box_radius = 14;
        urdu_cinema.box_pad_x = 26;
        urdu_cinema.box_pad_y = 12;

        let mut netflix = Self::default();
        netflix.font_name = "Noto Sans".to_string();
        netflix.font_size = 54;
        netflix.custom_hex = "#FFFFFF".to_string();
        netflix.border_style = AssBorderStyle::OutlineAndShadow;
        netflix.outline_width = 2.4;
        netflix.shadow_depth = 2.2;
        netflix.margin_v = 56;

        let mut apple_glass = Self::default();
        apple_glass.font_name = "Noto Sans".to_string();
        apple_glass.font_size = 52;
        apple_glass.bold = false;
        apple_glass.custom_hex = "#F8FAFC".to_string();
        apple_glass.border_style = AssBorderStyle::OpaqueBox;
        apple_glass.back_color_hex = "#0B1220".to_string();
        apple_glass.back_opacity_pct = 58;
        apple_glass.box_radius = 18;
        apple_glass.box_pad_x = 26;
        apple_glass.box_pad_y = 11;
        apple_glass.box_border_px = 1.5;
        apple_glass.box_border_color_hex = "#3B82F6".to_string();
        apple_glass.text_outline_in_box = true;
        apple_glass.outline_width = 1.0;
        apple_glass.effect = AssEffect::Fade;

        let mut yt_bold = Self::default();
        yt_bold.font_name = "DejaVu Sans".to_string();
        yt_bold.font_size = 64;
        yt_bold.bold = true;
        yt_bold.text_transform = AssTextTransform::Uppercase;
        yt_bold.custom_hex = "#FFF275".to_string();
        yt_bold.border_style = AssBorderStyle::OutlineAndShadow;
        yt_bold.outline_width = 4.2;
        yt_bold.shadow_depth = 3.0;
        yt_bold.effect = AssEffect::PopIn;

        let mut bbc_bar = Self::default();
        bbc_bar.font_name = "Noto Sans".to_string();
        bbc_bar.font_size = 50;
        bbc_bar.bold = true;
        bbc_bar.custom_hex = "#FFFFFF".to_string();
        bbc_bar.border_style = AssBorderStyle::UnifiedBox;
        bbc_bar.back_color_hex = "#07090F".to_string();
        bbc_bar.back_opacity_pct = 82;
        bbc_bar.box_full_width = true;
        bbc_bar.box_radius = 0;
        bbc_bar.box_pad_y = 14;
        bbc_bar.margin_l = 0;
        bbc_bar.margin_r = 0;
        bbc_bar.margin_v = 28;
        bbc_bar.effect = AssEffect::SlideUp;

        let mut anime_classic = Self::default();
        anime_classic.font_name = "DejaVu Sans".to_string();
        anime_classic.font_size = 58;
        anime_classic.bold = true;
        anime_classic.custom_hex = "#FFFFFF".to_string();
        anime_classic.outline_color_hex = "#141824".to_string();
        anime_classic.outline_width = 3.4;
        anime_classic.shadow_depth = 2.0;
        anime_classic.edge_blur = 1;
        anime_classic.margin_v = 44;

        let mut minimal_urdu = nastaleeq_base();
        minimal_urdu.custom_hex = "#F8F4E6".to_string();
        minimal_urdu.border_style = AssBorderStyle::OutlineAndShadow;
        minimal_urdu.outline_width = 2.6;
        minimal_urdu.shadow_depth = 2.5;
        minimal_urdu.blur = 0.8;

        vec![
            (
                "Cinema Gold",
                "Warm gold Nastaleeq with rounded cinema box",
                trt_gold,
            ),
            (
                "Cinema Box",
                "Crisp white Nastaleeq on frosted dark pill",
                urdu_cinema,
            ),
            (
                "Netflix Clean",
                "Clean broadcast sans outline + drop shadow",
                netflix,
            ),
            (
                "Apple Glass",
                "Translucent frosted glass pill with subtle sapphire rim",
                apple_glass,
            ),
            (
                "YouTube Bold",
                "High-contrast ALL-CAPS yellow pop-in for mobile",
                yt_bold,
            ),
            (
                "BBC Bar",
                "Full-width broadcast lower-third cinema bar with slide-up",
                bbc_bar,
            ),
            (
                "Anime Classic",
                "Bold fansub stroke with smooth edge anti-aliasing",
                anime_classic,
            ),
            (
                "Ivory Glow",
                "Minimalist ivory outline with soft cinema halo",
                minimal_urdu,
            ),
        ]
    }
}

/// Export an `AssStyleConfig` as a portable `.ass` template file (with embedded JSON metadata comment
/// so re-importing restores every studio setting 1:1, while remaining valid in Aegisub/FFmpeg).
pub fn export_ass_style_template(
    style: &AssStyleConfig,
    path: &std::path::Path,
) -> anyhow::Result<()> {
    let mut header = String::from_utf8(ass_header(style)?)?;
    if let Ok(json) = serde_json::to_string(style) {
        header.push_str(&format!("; VELLUM_STYLE_JSON:{json}\n"));
    }
    std::fs::write(path, header)?;
    Ok(())
}

/// Import an `.ass` style template exported by Vellum (or parse `[V4+ Styles]` from any `.ass`).
pub fn import_ass_style_template(path: &std::path::Path) -> anyhow::Result<AssStyleConfig> {
    let raw = std::fs::read_to_string(path)?;
    for line in raw.lines() {
        if let Some(json) = line
            .strip_prefix("; VELLUM_STYLE_JSON:")
            .or_else(|| line.strip_prefix("; CINESUB_STYLE_JSON:"))
            .or_else(|| line.strip_prefix("; DIZI_STYLE_JSON:"))
        {
            if let Ok(mut cfg) = serde_json::from_str::<AssStyleConfig>(json.trim()) {
                cfg.clamp_numbers();
                return Ok(cfg);
            }
        }
    }
    let mut cfg = AssStyleConfig::default();
    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix("Style:") {
            let parts: Vec<&str> = rest.split(',').map(str::trim).collect();
            if parts.len() >= 22 {
                if !parts[1].is_empty() {
                    cfg.font_name = parts[1].to_string();
                }
                if let Ok(sz) = parts[2].parse::<u32>() {
                    cfg.font_size = sz;
                }
                cfg.bold = parts[7] == "-1" || parts[7] == "1";
                cfg.italic = parts[8] == "-1" || parts[8] == "1";
                cfg.underline = parts[9] == "-1" || parts[9] == "1";
                cfg.strikeout = parts[10] == "-1" || parts[10] == "1";
                if let Ok(sx) = parts[11].parse::<u32>() {
                    cfg.scale_x = sx;
                }
                if let Ok(sy) = parts[12].parse::<u32>() {
                    cfg.scale_y = sy;
                }
                if let Ok(sp) = parts[13].parse::<f32>() {
                    cfg.spacing = sp;
                }
                if let Ok(ang) = parts[14].parse::<f32>() {
                    cfg.angle = ang;
                }
                if let Ok(bs) = parts[15].parse::<u8>() {
                    cfg.border_style = match bs {
                        3 => AssBorderStyle::OpaqueBox,
                        4 => AssBorderStyle::UnifiedBox,
                        _ => AssBorderStyle::OutlineAndShadow,
                    };
                }
                if let Ok(ow) = parts[16].parse::<f32>() {
                    cfg.outline_width = ow;
                }
                if let Ok(sh) = parts[17].parse::<f32>() {
                    cfg.shadow_depth = sh;
                }
                if let Ok(ml) = parts[19].parse::<u32>() {
                    cfg.margin_l = ml;
                }
                if let Ok(mr) = parts[20].parse::<u32>() {
                    cfg.margin_r = mr;
                }
                if let Ok(mv) = parts[21].parse::<u32>() {
                    cfg.margin_v = mv;
                }
                cfg.clamp_numbers();
                return Ok(cfg);
            }
        }
    }
    anyhow::bail!("No valid [V4+ Styles] line found in {}", path.display())
}

pub fn parse_rgb_hex(raw: &str) -> Option<(u8, u8, u8)> {
    let s = raw.trim().trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some((r, g, b))
}
