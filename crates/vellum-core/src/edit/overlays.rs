use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::process::Command;

// ─── Flexible Pixel / Percent / 9-Point Anchor Logo & Watermark Engine ───────

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LogoPlacementMode {
    Anchor,
    Pixels,
    Percent,
}

impl LogoPlacementMode {
    pub const ALL: &'static [LogoPlacementMode] = &[Self::Anchor, Self::Pixels, Self::Percent];

    pub fn label(self) -> &'static str {
        match self {
            Self::Anchor => "Anchor",
            Self::Pixels => "Pixels",
            Self::Percent => "Percent",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LogoSizeMode {
    PercentWidth,
    ExactPixels,
}

impl LogoSizeMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::PercentWidth => "% Width",
            Self::ExactPixels => "Exact px",
        }
    }
}

/// Full 9-point anchor grid for fast snapping + fine X/Y pixel offsets.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LogoPosition {
    TopLeft,
    TopCenter,
    TopRight,
    MiddleLeft,
    Center,
    MiddleRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

impl LogoPosition {
    pub const GRID: &'static [LogoPosition] = &[
        Self::TopLeft,
        Self::TopCenter,
        Self::TopRight,
        Self::MiddleLeft,
        Self::Center,
        Self::MiddleRight,
        Self::BottomLeft,
        Self::BottomCenter,
        Self::BottomRight,
    ];

    pub fn short_label(self) -> &'static str {
        match self {
            Self::TopLeft => "TL",
            Self::TopCenter => "TC",
            Self::TopRight => "TR",
            Self::MiddleLeft => "ML",
            Self::Center => "Ctr",
            Self::MiddleRight => "MR",
            Self::BottomLeft => "BL",
            Self::BottomCenter => "BC",
            Self::BottomRight => "BR",
        }
    }
}

/// Default solid charcoal backing plate color for covering an existing logo.
pub const LOGO_BACKING_CHARCOAL: &str = "#1E1E22";
/// Alternate solid crimson backing plate color for covering an existing logo.
pub const LOGO_BACKING_CRIMSON: &str = "#B91C1C";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LogoOverlayConfig {
    pub enabled: bool,
    pub logo_path: String,
    pub placement_mode: LogoPlacementMode,
    pub position: LogoPosition,
    /// Fine X/Y pixel offsets in Anchor mode (can be negative!)
    pub offset_x_px: i32,
    pub offset_y_px: i32,
    /// Exact video-canvas coordinates in Pixels mode (`0..video_w`, `0..video_h`)
    pub x_px: i32,
    pub y_px: i32,
    /// Exact percentage position in Percent mode (`0.0..=100.0`, top-left of logo)
    pub x_pct: f32,
    pub y_pct: f32,
    /// Sizing controls (% of video width OR exact pixel width/height)
    pub size_mode: LogoSizeMode,
    pub scale_pct: u32,
    pub width_px: u32,
    pub height_px: u32,
    pub lock_aspect: bool,
    /// Visual & timing properties
    pub opacity_pct: u32,
    pub rotation_deg: f32,
    pub margin_px: u32,
    /// Optional time range (seconds) when watermark appears on the video
    pub start_sec: Option<f64>,
    pub end_sec: Option<f64>,
    /// Optional smooth fade-in / fade-out durations in milliseconds (0 = instant cut)
    #[serde(default)]
    pub fade_in_ms: u32,
    #[serde(default)]
    pub fade_out_ms: u32,
    /// Draw a solid background plate behind this logo layer.
    pub backing_enabled: bool,
    /// `#RRGGBB` color of the backing plate (charcoal or crimson presets by default).
    pub backing_color_hex: String,
    /// None preserves the full logo-box fit used by older projects.
    #[serde(default)]
    pub backing_auto_fit: Option<bool>,
    /// Attach the plate to the logo transform. When detached, its center, size and
    /// rotation are relative to the video frame.
    pub backing_follow_logo: bool,
    pub backing_rotation_deg: f32,
    /// Padding added around the plate, as a percentage of the plate base width/height.
    pub backing_padding_pct: f32,
    /// Custom width (% of visible logo width when attached, % of video width when detached).
    pub backing_width_pct: f32,
    /// Custom height (% of visible logo height when attached, % of video height when detached).
    pub backing_height_pct: f32,
    /// Horizontal offset from the visible logo center, or absolute center X, in % of video width.
    pub backing_offset_x_pct: f32,
    /// Vertical offset from the visible logo center, or absolute center Y, in % of video height.
    pub backing_offset_y_pct: f32,
    /// Independent plate opacity percentage (`0..=100`; 100 is fully opaque).
    pub backing_opacity_pct: u32,
    /// Corner radius as a percentage of the plate's shorter side (`0..=50`).
    pub backing_radius_pct: f32,
    /// Normalized `[x, y, w, h]` visible alpha bounds of the logo image.
    pub logo_visible_bounds: [f32; 4],
}

impl Default for LogoOverlayConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            logo_path: String::new(),
            placement_mode: LogoPlacementMode::Anchor,
            position: LogoPosition::TopRight,
            offset_x_px: 0,
            offset_y_px: 0,
            x_px: 1640,
            y_px: 32,
            x_pct: 84.0,
            y_pct: 4.0,
            size_mode: LogoSizeMode::PercentWidth,
            scale_pct: 10,
            width_px: 192,
            height_px: 192,
            lock_aspect: true,
            opacity_pct: 88,
            rotation_deg: 0.0,
            margin_px: 28,
            start_sec: None,
            end_sec: None,
            fade_in_ms: 0,
            fade_out_ms: 0,
            backing_enabled: false,
            backing_color_hex: LOGO_BACKING_CHARCOAL.to_string(),
            backing_auto_fit: Some(true),
            backing_follow_logo: true,
            backing_rotation_deg: 0.0,
            backing_padding_pct: 0.0,
            backing_width_pct: 100.0,
            backing_height_pct: 100.0,
            backing_offset_x_pct: 0.0,
            backing_offset_y_pct: 0.0,
            backing_opacity_pct: 100,
            backing_radius_pct: 0.0,
            logo_visible_bounds: [0.0, 0.0, 1.0, 1.0],
        }
    }
}

impl LogoOverlayConfig {
    /// Returns the backing plate RGB when enabled, falling back to charcoal if invalid.
    pub fn resolved_backing_rgb(&self) -> Option<(u8, u8, u8)> {
        if !self.backing_enabled {
            return None;
        }
        Some(self.backing_rgb_or_fallback())
    }

    /// Parses the configured backing color, falling back to charcoal when invalid.
    pub fn backing_rgb_or_fallback(&self) -> (u8, u8, u8) {
        Self::parse_backing_color(&self.backing_color_hex).unwrap_or((30, 30, 34))
    }

    pub fn parse_backing_color(hex: &str) -> Option<(u8, u8, u8)> {
        let hex = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let rgb = u32::from_str_radix(hex, 16).ok()?;
        Some(((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8))
    }

    /// Sanitized normalized `[x, y, w, h]` visible bounds of the logo image.
    pub fn sanitized_visible_bounds(&self) -> [f32; 4] {
        let b = self.logo_visible_bounds;
        if b.iter().any(|v| !v.is_finite()) {
            return [0.0, 0.0, 1.0, 1.0];
        }
        let x = b[0].clamp(0.0, 1.0);
        let y = b[1].clamp(0.0, 1.0);
        let w = b[2].clamp(0.0, 1.0 - x);
        let h = b[3].clamp(0.0, 1.0 - y);
        [x, y, w, h]
    }

    /// Independent backing-plate opacity multiplier (`0.0..=1.0`).
    pub fn backing_opacity(&self) -> f32 {
        (self.backing_opacity_pct.min(100) as f32) / 100.0
    }

    /// Corner radius of a `w×h` backing plate in video pixels.
    pub fn backing_radius_px(&self, w: u32, h: u32) -> f32 {
        let min_side = w.min(h).max(1) as f32;
        let pct = self.backing_radius_pct.clamp(0.0, 50.0) / 100.0;
        (min_side * pct).clamp(0.0, min_side * 0.5)
    }

    pub fn rotation_radians(&self) -> f32 {
        self.rotation_deg.clamp(-180.0, 180.0).to_radians()
    }

    pub fn backing_rotation_radians(&self) -> f32 {
        if self.backing_follow_logo {
            self.rotation_radians()
        } else {
            self.backing_rotation_deg.clamp(-180.0, 180.0).to_radians()
        }
    }

    /// Center and size in video pixels, after transforming the visible bounds
    /// around the logo's image center.
    fn visible_logo_box(&self, video: (u32, u32), aspect: f32) -> ([f32; 2], [f32; 2]) {
        let (x, y, w, h) = self.resolve_rect(video.0, video.1, aspect);
        let [bx, by, bw, bh] = if self.backing_auto_fit.is_none() {
            [0.0, 0.0, 1.0, 1.0]
        } else {
            self.sanitized_visible_bounds()
        };
        let w = w as f32;
        let h = h as f32;
        let dx = (bx + bw * 0.5 - 0.5) * w;
        let dy = (by + bh * 0.5 - 0.5) * h;
        let (sin, cos) = self.rotation_radians().sin_cos();
        (
            [
                x as f32 + w * 0.5 + dx * cos - dy * sin,
                y as f32 + h * 0.5 + dx * sin + dy * cos,
            ],
            [(bw * w).max(1.0), (bh * h).max(1.0)],
        )
    }

    pub fn resolve_backing_rect(
        &self,
        video_w: u32,
        video_h: u32,
        logo_aspect: f32,
    ) -> Option<(i32, i32, u32, u32)> {
        if !self.backing_enabled {
            return None;
        }
        let frame = [video_w.max(1) as f32, video_h.max(1) as f32];
        let (origin, reference_size) = if self.backing_follow_logo {
            self.visible_logo_box((video_w, video_h), logo_aspect)
        } else {
            ([0.0, 0.0], frame)
        };
        let size_pct = if self.backing_follow_logo && self.backing_auto_fit != Some(false) {
            [100.0, 100.0]
        } else {
            [self.backing_width_pct, self.backing_height_pct]
        };
        let pad_factor = 1.0 + 2.0 * self.backing_padding_pct.clamp(0.0, 100.0) / 100.0;
        let size = std::array::from_fn::<_, 2, _>(|axis| {
            (reference_size[axis] * size_pct[axis] / 100.0 * pad_factor)
                .round()
                .clamp(1.0, 2.0 * frame[axis]) as u32
        });
        let offsets = [self.backing_offset_x_pct, self.backing_offset_y_pct];
        let pos = std::array::from_fn::<_, 2, _>(|axis| {
            (origin[axis] + frame[axis] * offsets[axis].clamp(-200.0, 200.0) / 100.0
                - size[axis] as f32 * 0.5)
                .round() as i32
        });
        Some((pos[0], pos[1], size[0], size[1]))
    }

    /// Changes the attachment mode without moving or resizing the current plate.
    pub fn set_backing_follow_logo(&mut self, follow: bool, video: (u32, u32), aspect: f32) {
        if self.backing_follow_logo == follow {
            return;
        }
        let rect = self.resolve_backing_rect(video.0, video.1, aspect);
        self.backing_follow_logo = follow;
        self.backing_auto_fit = Some(false);
        let Some((x, y, w, h)) = rect else {
            return;
        };
        let frame = [video.0.max(1) as f32, video.1.max(1) as f32];
        let (origin, reference_size) = if follow {
            self.visible_logo_box(video, aspect)
        } else {
            self.backing_rotation_deg = self.rotation_deg;
            ([0.0, 0.0], frame)
        };
        let pad_factor = 1.0 + 2.0 * self.backing_padding_pct.clamp(0.0, 100.0) / 100.0;
        self.backing_width_pct = w as f32 * 100.0 / (reference_size[0] * pad_factor);
        self.backing_height_pct = h as f32 * 100.0 / (reference_size[1] * pad_factor);
        self.backing_offset_x_pct = (x as f32 + w as f32 * 0.5 - origin[0]) * 100.0 / frame[0];
        self.backing_offset_y_pct = (y as f32 + h as f32 * 0.5 - origin[1]) * 100.0 / frame[1];
    }

    /// Base opacity multiplier from `opacity_pct` alone `(0.10..=1.0)`.
    pub fn base_opacity(&self) -> f32 {
        (self.opacity_pct.clamp(10, 100) as f32) / 100.0
    }

    /// Timing/fade multiplier `(0.0..=1.0)` at playback time `t_s`,
    /// honoring the visible time range plus `fade_in_ms` / `fade_out_ms`.
    pub fn fade_multiplier_at(&self, t_s: f64, total_dur_s: f64) -> f32 {
        let st = self.start_sec.unwrap_or(0.0).max(0.0);
        let en = self.end_sec.unwrap_or(total_dur_s.max(st + 0.1));
        if t_s < st || (self.end_sec.is_some() && t_s > en) {
            return 0.0;
        }
        let mut mul = 1.0_f32;
        if self.fade_in_ms > 0 {
            let fi = (self.fade_in_ms as f64) / 1000.0;
            if t_s < st + fi {
                mul *= ((t_s - st) / fi).clamp(0.0, 1.0) as f32;
            }
        }
        if self.fade_out_ms > 0 && en > st {
            let fo = (self.fade_out_ms as f64) / 1000.0;
            if t_s > en - fo {
                mul *= ((en - t_s) / fo).clamp(0.0, 1.0) as f32;
            }
        }
        mul.clamp(0.0, 1.0)
    }

    /// Effective opacity multiplier `(0.0..=1.0)` at playback time `t_s`, honoring `fade_in_ms` / `fade_out_ms`.
    pub fn opacity_at(&self, t_s: f64, total_dur_s: f64) -> f32 {
        (self.base_opacity() * self.fade_multiplier_at(t_s, total_dur_s)).clamp(0.0, 1.0)
    }

    /// Single source of truth for exact `(x, y, w, h)` on a `(video_w, video_h)` frame.
    /// Used identically by the live Rune 16:9 Monitor preview AND FFmpeg burn-in!
    pub fn resolve_rect(
        &self,
        video_w: u32,
        video_h: u32,
        logo_aspect: f32,
    ) -> (i32, i32, u32, u32) {
        let vw = video_w.max(160);
        let vh = video_h.max(90);
        let aspect = if logo_aspect.is_finite() && logo_aspect > 0.05 {
            logo_aspect
        } else {
            1.0
        };

        let (w, h) = match self.size_mode {
            LogoSizeMode::PercentWidth => {
                let pct = self.scale_pct.clamp(2, 80) as f32 / 100.0;
                let w = ((vw as f32) * pct).round().clamp(16.0, vw as f32) as u32;
                let h = ((w as f32) / aspect).round().clamp(16.0, vh as f32) as u32;
                (w, h)
            }
            LogoSizeMode::ExactPixels => {
                let w = self.width_px.clamp(16, vw);
                let h = if self.lock_aspect {
                    ((w as f32) / aspect).round().clamp(16.0, vh as f32) as u32
                } else {
                    self.height_px.clamp(16, vh)
                };
                (w, h)
            }
        };

        let m = self.margin_px.min(400) as i32;
        let vw_i = vw as i32;
        let vh_i = vh as i32;
        let w_i = w as i32;
        let h_i = h as i32;

        let (x, y) = match self.placement_mode {
            LogoPlacementMode::Anchor => {
                let bx = match self.position {
                    LogoPosition::TopLeft | LogoPosition::MiddleLeft | LogoPosition::BottomLeft => {
                        m
                    }
                    LogoPosition::TopCenter | LogoPosition::Center | LogoPosition::BottomCenter => {
                        (vw_i - w_i) / 2
                    }
                    LogoPosition::TopRight
                    | LogoPosition::MiddleRight
                    | LogoPosition::BottomRight => vw_i - w_i - m,
                };
                let by = match self.position {
                    LogoPosition::TopLeft | LogoPosition::TopCenter | LogoPosition::TopRight => m,
                    LogoPosition::MiddleLeft | LogoPosition::Center | LogoPosition::MiddleRight => {
                        (vh_i - h_i) / 2
                    }
                    LogoPosition::BottomLeft
                    | LogoPosition::BottomCenter
                    | LogoPosition::BottomRight => vh_i - h_i - m,
                };
                (bx + self.offset_x_px, by + self.offset_y_px)
            }
            LogoPlacementMode::Pixels => (self.x_px, self.y_px),
            LogoPlacementMode::Percent => {
                let fx = self.x_pct.clamp(0.0, 100.0) / 100.0;
                let fy = self.y_pct.clamp(0.0, 100.0) / 100.0;
                let max_x = (vw_i - w_i).max(0) as f32;
                let max_y = (vh_i - h_i).max(0) as f32;
                ((fx * max_x).round() as i32, (fy * max_y).round() as i32)
            }
        };

        let clamped_x = x.clamp(-(w_i / 2), vw_i - (w_i / 2).max(1));
        let clamped_y = y.clamp(-(h_i / 2), vh_i - (h_i / 2).max(1));
        (clamped_x, clamped_y, w, h)
    }

    pub fn visible_at(&self, time_s: f64) -> bool {
        if !self.enabled {
            return false;
        }
        if let Some(st) = self.start_sec {
            if time_s < st {
                return false;
            }
        }
        if let Some(en) = self.end_sec {
            if en > 0.0 && time_s > en {
                return false;
            }
        }
        true
    }
}

/// Visual style for a localized video privacy / watermark-cover blur region.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlurEffectStyle {
    /// Frosted glass: Gaussian blur + translucent glass tint + crisp specular rim + rounded corners.
    FrostedGlass,
    /// Pure clean Gaussian blur with optional rounded edges (no tint or border).
    GaussianBlur,
    /// Mosaic / censor pixel blocks (downscale + nearest-neighbor upscale).
    Pixelate,
    /// Clean solid / translucent color patch (e.g. covering hardcoded banners or bars).
    SolidCover,
}

impl BlurEffectStyle {
    pub const ALL: &'static [Self] = &[
        Self::Pixelate,
        Self::FrostedGlass,
        Self::GaussianBlur,
        Self::SolidCover,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Pixelate => "Mosaic",
            Self::FrostedGlass => "Frosted Glass",
            Self::GaussianBlur => "Gaussian Blur",
            Self::SolidCover => "Solid Patch",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Pixelate => "Mosaic",
            Self::FrostedGlass => "Glass",
            Self::GaussianBlur => "Blur",
            Self::SolidCover => "Solid",
        }
    }
}

/// Visual quality & stylistic look for Mosaic (`BlurEffectStyle::Pixelate`) masks — modeled
/// after Adobe Premiere Pro, After Effects, DaVinci Resolve, CapCut Pro, and TV broadcast censors.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MosaicQuality {
    /// Classic Adobe Premiere Pro crisp square pixel blocks (Sharp Colors ON, zero blur).
    #[default]
    Crystal,
    /// High-density fine HD micro-mosaic tiles (bicubic downscale).
    FineHd,
    /// Premiere Pro "Sharp Colors OFF" smooth optical mosaic with soft-blended tile transitions.
    SoftBlend,
    /// Textured frosted glass blocks (pixel tiles + optical diffusion + translucent glass sheen).
    GlassBlock,
    /// Outlined ceramic/cyber mosaic grid with crisp translucent gridlines between tiles.
    GridTiles,
    /// Heavy bold coarse censor blocks (2× block size) for maximum privacy/logo concealment.
    HeavyBlock,
    /// Stylized vibrant cinema mosaic with rich color boost so masked areas blend warmly.
    CinemaPop,
    /// After Effects / Resolve diagonal 45° diamond crystal facet mosaic.
    Diamond,
    /// DaVinci / Photoshop Crystallize high-contrast faceted stained-glass tiles.
    Crystallize,
    /// Retro broadcast CRT TV censor mosaic with crisp horizontal scanlines & broadcast grain.
    ScanlineTv,
    /// Documentary monochrome B&W privacy censor mosaic (desaturated high-contrast silver blocks).
    NoirMono,
    /// CapCut Pro / Resolve hybrid: pixel mosaic softened with silky Gaussian blur diffusion.
    MosaicBlur,
}

impl MosaicQuality {
    pub const ALL: &'static [Self] = &[
        Self::Crystal,
        Self::FineHd,
        Self::SoftBlend,
        Self::GlassBlock,
        Self::GridTiles,
        Self::HeavyBlock,
        Self::CinemaPop,
        Self::Diamond,
        Self::Crystallize,
        Self::ScanlineTv,
        Self::NoirMono,
        Self::MosaicBlur,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Crystal => "Premiere Sharp",
            Self::FineHd => "Fine HD",
            Self::SoftBlend => "Soft Blend",
            Self::GlassBlock => "Glass Block",
            Self::GridTiles => "Grid Tiles",
            Self::HeavyBlock => "Heavy Censor",
            Self::CinemaPop => "Cinema Pop",
            Self::Diamond => "Diamond 45°",
            Self::Crystallize => "Crystallize",
            Self::ScanlineTv => "Scanline TV",
            Self::NoirMono => "Noir B&W",
            Self::MosaicBlur => "Mosaic + Blur",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Crystal => "Adobe Premiere classic sharp pixel blocks (Sharp Colors ON)",
            Self::FineHd => "High-density fine HD micro-mosaic tiles",
            Self::SoftBlend => "Premiere Sharp Colors OFF — smooth optically blended mosaic tiles",
            Self::GlassBlock => "Frosted glass block mosaic with soft diffusion & specular grid",
            Self::GridTiles => "Crisp ceramic mosaic blocks with subtle translucent tile grout",
            Self::HeavyBlock => "Extra-bold coarse broadcast censor blocks (2× size)",
            Self::CinemaPop => "Vibrant color-boosted mosaic for warm cinema scenes",
            Self::Diamond => "After Effects 45° diagonal diamond crystal facet mosaic",
            Self::Crystallize => "DaVinci Crystallize — crisp high-contrast faceted glass tiles",
            Self::ScanlineTv => "Broadcast CRT TV censor mosaic with horizontal scanlines",
            Self::NoirMono => "Documentary monochrome B&W privacy censor mosaic",
            Self::MosaicBlur => "CapCut / Resolve hybrid mosaic softened with Gaussian blur",
        }
    }
}

/// Mask boundary geometry (Adobe Premiere Pro Rectangle vs Ellipse Mask).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MaskShape {
    /// 4-point rectangle (with optional rounded corner radius).
    #[default]
    Rectangle,
    /// Smooth elliptical / oval mask (ideal for circular channel emblems, badges, and faces).
    Ellipse,
}

impl MaskShape {
    pub const ALL: &'static [Self] = &[Self::Rectangle, Self::Ellipse];

    pub fn label(self) -> &'static str {
        match self {
            Self::Rectangle => "Rectangle",
            Self::Ellipse => "Ellipse / Oval",
        }
    }
}

/// Pixel tile aspect shape for Mosaic filters.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MosaicShape {
    /// Classic 1:1 square pixels.
    #[default]
    Square,
    /// Horizontal 2:1 bricks (ideal for wide logos & bottom hardcoded subtitle bars).
    WideBricks,
    /// Vertical 1:2 strips (architectural ribbed glass / vertical censor look).
    TallStrips,
}

impl MosaicShape {
    pub const ALL: &'static [Self] = &[Self::Square, Self::WideBricks, Self::TallStrips];

    pub fn label(self) -> &'static str {
        match self {
            Self::Square => "Square 1:1",
            Self::WideBricks => "Wide 2:1",
            Self::TallStrips => "Tall 1:2",
        }
    }

    pub fn block_xy(self, base_px: u32, quality: MosaicQuality) -> (u32, u32) {
        let eff = match quality {
            MosaicQuality::FineHd => (base_px / 2).max(5),
            MosaicQuality::HeavyBlock => (base_px.saturating_mul(2)).min(80),
            _ => base_px.clamp(4, 64),
        };
        match self {
            Self::Square => (eff, eff),
            Self::WideBricks => ((eff * 2).min(96), (eff * 3 / 4).max(4)),
            Self::TallStrips => ((eff * 3 / 4).max(4), (eff * 2).min(96)),
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_opacity_100() -> u8 {
    100
}

/// A timed position switch for a mosaic/blur mask (handles broadcast logos that hop corners).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MaskKeyframe {
    pub time_s: f64,
    pub x_px: i32,
    pub y_px: i32,
}

/// A single localized region filter on the video canvas (e.g. Adobe Premiere-style Mosaic
/// pixelation, frosted glass, Gaussian blur, or solid cover over a logo or hardcoded subtitles).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VideoBlurMask {
    pub id: u32,
    pub label: String,
    pub enabled: bool,
    pub style: BlurEffectStyle,
    /// Mosaic quality & look when `style == BlurEffectStyle::Pixelate` (12 studio versions).
    #[serde(default)]
    pub mosaic_quality: MosaicQuality,
    /// Mosaic tile aspect shape (`Square`, `WideBricks`, `TallStrips`).
    #[serde(default)]
    pub mosaic_shape: MosaicShape,
    /// Mask boundary geometry (`Rectangle` or `Ellipse` like Premiere Pro).
    #[serde(default)]
    pub mask_shape: MaskShape,
    /// Premiere Pro "Sharp Colors" toggle (`true` = crisp hard pixel edges, `false` = smooth blend).
    #[serde(default = "default_true")]
    pub sharp_colors: bool,
    /// Premiere Pro "Mask Feather" in video pixels (0..=48 px soft edge fade into video).
    #[serde(default)]
    pub feather_px: u32,
    /// Premiere Pro "Mask Opacity" (10..=100% blend with underlying video).
    #[serde(default = "default_opacity_100")]
    pub mask_opacity_pct: u8,
    /// Optional Premiere Pro explicit Horizontal Blocks count (`0` = auto from Tile Size & Shape).
    #[serde(default)]
    pub h_blocks_override: u32,
    /// Optional Premiere Pro explicit Vertical Blocks count (`0` = auto from Tile Size & Shape).
    #[serde(default)]
    pub v_blocks_override: u32,
    /// Exact video-canvas pixel rectangle (`0..video_w`, `0..video_h`).
    pub x_px: i32,
    pub y_px: i32,
    pub width_px: u32,
    pub height_px: u32,
    /// Mosaic tile size (4..=64 px) or Gaussian blur sigma.
    pub blur_strength: u32,
    /// `#RRGGBB` frosted glass or solid patch tint.
    pub tint_hex: String,
    /// Glass tint opacity (0..=100%).
    pub tint_opacity_pct: u8,
    /// Rounded corner radius in video pixels (0..=64).
    pub corner_radius: u32,
    /// Subtle edge highlight border.
    pub border_enabled: bool,
    /// Optional start/end seconds when the mask is active (`None` = entire video).
    pub start_sec: Option<f64>,
    pub end_sec: Option<f64>,
    /// Optional smooth fade-in / fade-out durations in milliseconds (0 = instant cut).
    #[serde(default)]
    pub fade_in_ms: u32,
    #[serde(default)]
    pub fade_out_ms: u32,
    /// Optional timed position keyframes (sorted by `time_s`) for corner-switching watermarks.
    #[serde(default)]
    pub keyframes: Vec<MaskKeyframe>,
}

impl Default for VideoBlurMask {
    fn default() -> Self {
        Self {
            id: 1,
            label: "Mosaic 1".to_string(),
            enabled: true,
            style: BlurEffectStyle::Pixelate,
            mosaic_quality: MosaicQuality::Crystal,
            mosaic_shape: MosaicShape::Square,
            mask_shape: MaskShape::Rectangle,
            sharp_colors: true,
            feather_px: 0,
            mask_opacity_pct: 100,
            h_blocks_override: 0,
            v_blocks_override: 0,
            x_px: 1620,
            y_px: 44,
            width_px: 248,
            height_px: 96,
            blur_strength: 18,
            tint_hex: "#E2E8F0".to_string(),
            tint_opacity_pct: 18,
            corner_radius: 0,
            border_enabled: false,
            start_sec: None,
            end_sec: None,
            fade_in_ms: 0,
            fade_out_ms: 0,
            keyframes: Vec::new(),
        }
    }
}

impl VideoBlurMask {
    /// Clamps `(x, y, w, h)` strictly inside `(video_w, video_h)` with even `>= 16px` dimensions
    /// so FFmpeg `yuv420p` `crop` and `alphamerge` always agree 1:1 and never fail on odd sizes.
    pub fn resolve_rect(&self, video_w: u32, video_h: u32) -> (i32, i32, u32, u32) {
        let vw = (video_w.max(64)) & !1;
        let vh = (video_h.max(64)) & !1;
        let w = (self.width_px.clamp(16, vw) & !1).max(16);
        let h = (self.height_px.clamp(16, vh) & !1).max(16);
        let max_x = (vw - w) as i32;
        let max_y = (vh - h) as i32;
        let x = self.x_px.clamp(0, max_x) & !1;
        let y = self.y_px.clamp(0, max_y) & !1;
        (x, y, w, h)
    }

    /// Resolves `(x, y, w, h)` at a specific playback time `t_s`, applying the latest active keyframe.
    pub fn resolve_rect_at(&self, video_w: u32, video_h: u32, t_s: f64) -> (i32, i32, u32, u32) {
        let (_, _, w, h) = self.resolve_rect(video_w, video_h);
        let vw = (video_w.max(64)) & !1;
        let vh = (video_h.max(64)) & !1;
        let max_x = (vw - w) as i32;
        let max_y = (vh - h) as i32;
        let (rx, ry) = self
            .keyframes
            .iter()
            .filter(|kf| kf.time_s <= t_s + 0.001)
            .max_by(|a, b| {
                a.time_s
                    .partial_cmp(&b.time_s)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|kf| (kf.x_px, kf.y_px))
            .unwrap_or((self.x_px, self.y_px));
        ((rx.clamp(0, max_x)) & !1, (ry.clamp(0, max_y)) & !1, w, h)
    }

    /// Computes effective `(horizontal_blocks, vertical_blocks)` for Mosaic rendering — matching
    /// Adobe Premiere Pro's Horizontal Blocks × Vertical Blocks model!
    pub fn resolve_mosaic_blocks(&self, w: u32, h: u32) -> (u32, u32) {
        let sigma = self.blur_strength.clamp(4, 64);
        let (bx, by) = self.mosaic_shape.block_xy(sigma, self.mosaic_quality);
        let auto_pw = (w / bx).clamp(2, w / 2);
        let auto_ph = (h / by).clamp(2, h / 2);
        let pw = if self.h_blocks_override >= 2 {
            self.h_blocks_override.clamp(2, (w / 2).max(2))
        } else {
            auto_pw
        };
        let ph = if self.v_blocks_override >= 2 {
            self.v_blocks_override.clamp(2, (h / 2).max(2))
        } else {
            auto_ph
        };
        (pw, ph)
    }

    pub fn visible_at(&self, time_s: f64) -> bool {
        if !self.enabled {
            return false;
        }
        if let Some(st) = self.start_sec {
            if time_s < st {
                return false;
            }
        }
        if let Some(en) = self.end_sec {
            if en > 0.0 && time_s > en {
                return false;
            }
        }
        true
    }

    pub fn resolved_tint_rgb(&self) -> (u8, u8, u8) {
        let s = self.tint_hex.trim().trim_start_matches('#');
        if s.len() == 6 {
            if let (Ok(r), Ok(g), Ok(b)) = (
                u8::from_str_radix(&s[0..2], 16),
                u8::from_str_radix(&s[2..4], 16),
                u8::from_str_radix(&s[4..6], 16),
            ) {
                return (r, g, b);
            }
        }
        (226, 232, 240)
    }
}

/// Builds the FFmpeg `-filter_complex` prefix that applies all enabled `VideoBlurMask` regions
/// (12 Premiere/Resolve Mosaic versions, Frosted Glass, Gaussian Blur, or Solid Cover, with
/// Rectangle/Ellipse geometry, Mask Feather, Sharp Colors, and Opacity) onto `input_pad`, returning
/// `(filter_segments, output_pad)` so Logo watermark and `.ASS` subtitles composite cleanly ON TOP.
pub fn build_blur_masks_filtergraph(
    input_pad: &str,
    masks: &[VideoBlurMask],
    vw: u32,
    vh: u32,
) -> (Vec<String>, String) {
    let mut parts = Vec::new();
    let mut cur = input_pad.to_string();

    for (i, mask) in masks.iter().filter(|m| m.enabled).enumerate() {
        let (x, y, w, h) = mask.resolve_rect(vw, vh);
        let (tr, tg, tb) = mask.resolved_tint_rgb();
        let tint_alpha = (mask.tint_opacity_pct.min(100) as f32) / 100.0;
        let sigma = mask.blur_strength.clamp(2, 60);
        let max_r = (w.min(h) / 2).saturating_sub(1);
        let radius = mask.corner_radius.min(max_r);
        let feather = mask.feather_px.min(48).min(w.min(h) / 3);
        let mask_op = (mask.mask_opacity_pct.clamp(10, 100) as f32) / 100.0;

        let enable_expr = match (mask.start_sec, mask.end_sec) {
            (Some(st), Some(en)) if en > st => format!(":enable='between(t,{st:.3},{en:.3})'"),
            (Some(st), None) if st > 0.0 => format!(":enable='gte(t,{st:.3})'"),
            (None, Some(en)) if en > 0.0 => format!(":enable='lte(t,{en:.3})'"),
            _ => String::new(),
        };

        let base_pad = format!("[bm_b{i}]");
        let src_pad = format!("[bm_s{i}]");
        let fg_pad = format!("[bm_fg{i}]");
        let final_pad = format!("[bm_f{i}]");
        let next_pad = format!("[bm_v{i}]");

        parts.push(format!("{cur}split{base_pad}{src_pad}"));

        let mut fx = format!("{src_pad}crop=w={w}:h={h}:x={x}:y={y}");
        match mask.style {
            BlurEffectStyle::FrostedGlass => {
                fx.push_str(&format!(",gblur=sigma={sigma}:steps=2,format=rgba"));
                if tint_alpha > 0.005 {
                    fx.push_str(&format!(
                        ",drawbox=x=0:y=0:w=iw:h=ih:color=0x{tr:02X}{tg:02X}{tb:02X}@{tint_alpha:.2}:t=fill"
                    ));
                }
                if mask.border_enabled {
                    fx.push_str(",drawbox=x=0:y=0:w=iw:h=ih:color=0xFFFFFF@0.32:t=2");
                }
            }
            BlurEffectStyle::GaussianBlur => {
                fx.push_str(&format!(",gblur=sigma={sigma}:steps=2,format=rgba"));
            }
            BlurEffectStyle::Pixelate => {
                let (pw, ph) = mask.resolve_mosaic_blocks(w, h);
                let down_flags = if mask.mosaic_quality == MosaicQuality::FineHd {
                    "bicubic"
                } else {
                    "area"
                };
                // Premiere Pro "Sharp Colors": ON = hard neighbor pixels, OFF (or SoftBlend) = smooth bilinear
                let up_flags =
                    if !mask.sharp_colors || mask.mosaic_quality == MosaicQuality::SoftBlend {
                        "bilinear"
                    } else {
                        "neighbor"
                    };

                if mask.mosaic_quality == MosaicQuality::Diamond {
                    // 45° diagonal diamond crystal mosaic: scale down -> rotate 45° -> scale back -> counter-rotate
                    // Uses mirrored upscale margin so even corner masks at (0,0) have zero black triangles!
                    let diag = (((w * w + h * h) as f64).sqrt().ceil() as u32 + 4) & !1;
                    let d_pw = ((diag * pw) / w.max(1)).clamp(3, diag / 2);
                    let d_ph = ((diag * ph) / h.max(1)).clamp(3, diag / 2);
                    fx.push_str(&format!(
                        ",scale=w={diag}:h={diag}:flags=bilinear,rotate=PI/4:ow={diag}:oh={diag}:c=black@0,scale=w={d_pw}:h={d_ph}:flags=area,scale=w={diag}:h={diag}:flags={up_flags},rotate=-PI/4:ow={w}:oh={h}:c=black@0,format=rgba"
                    ));
                } else {
                    fx.push_str(&format!(
                        ",scale=w={pw}:h={ph}:flags={down_flags},scale=w={w}:h={h}:flags={up_flags}"
                    ));
                    match mask.mosaic_quality {
                        MosaicQuality::Crystal
                        | MosaicQuality::FineHd
                        | MosaicQuality::SoftBlend
                        | MosaicQuality::HeavyBlock
                        | MosaicQuality::Diamond => {
                            fx.push_str(",format=rgba");
                        }
                        MosaicQuality::GlassBlock => {
                            let gx = (w / pw).max(4);
                            let gy = (h / ph).max(4);
                            fx.push_str(&format!(
                                ",gblur=sigma=2.2:steps=1,format=rgba,drawbox=x=0:y=0:w=iw:h=ih:color=0xFFFFFF@0.12:t=fill,drawgrid=w={gx}:h={gy}:t=1:c=0xFFFFFF@0.22"
                            ));
                        }
                        MosaicQuality::GridTiles => {
                            let gx = (w / pw).max(4);
                            let gy = (h / ph).max(4);
                            fx.push_str(&format!(
                                ",format=rgba,drawgrid=w={gx}:h={gy}:t=1:c=0xFFFFFF@0.24"
                            ));
                        }
                        MosaicQuality::CinemaPop => {
                            fx.push_str(",eq=saturation=1.38:contrast=1.10,format=rgba");
                        }
                        MosaicQuality::Crystallize => {
                            let gx = (w / pw).max(4);
                            let gy = (h / ph).max(4);
                            fx.push_str(&format!(
                                ",unsharp=5:5:1.6:5:5:0.0,eq=contrast=1.18:saturation=1.22,format=rgba,drawgrid=w={gx}:h={gy}:t=1:c=0x000000@0.22"
                            ));
                        }
                        MosaicQuality::ScanlineTv => {
                            fx.push_str(
                                ",noise=alls=8:allf=t,format=rgba,drawgrid=w=0:h=3:t=1:c=0x000000@0.32",
                            );
                        }
                        MosaicQuality::NoirMono => {
                            fx.push_str(",hue=s=0,eq=contrast=1.14,format=rgba");
                        }
                        MosaicQuality::MosaicBlur => {
                            let blur_s = ((sigma / 3).clamp(2, 12)) as f32;
                            fx.push_str(&format!(",gblur=sigma={blur_s:.1}:steps=2,format=rgba"));
                        }
                    }
                }
                if mask.border_enabled {
                    fx.push_str(",drawbox=x=0:y=0:w=iw:h=ih:color=0xFFFFFF@0.28:t=1");
                }
            }
            BlurEffectStyle::SolidCover => {
                let solid_a = tint_alpha.max(0.08);
                fx.push_str(&format!(
                    ",format=rgba,drawbox=x=0:y=0:w=iw:h=ih:color=0x{tr:02X}{tg:02X}{tb:02X}@{solid_a:.2}:t=fill"
                ));
                if mask.border_enabled {
                    fx.push_str(",drawbox=x=0:y=0:w=iw:h=ih:color=0xFFFFFF@0.28:t=2");
                }
            }
        }

        // Premiere Pro Mask Opacity (< 100% blends mask smoothly over underlying video)
        if mask_op < 0.995 {
            fx.push_str(&format!(",colorchannelmixer=aa={mask_op:.2}"));
        }
        // Smooth Fade-In / Fade-Out alpha ramps on timed masks
        if mask.fade_in_ms > 0 {
            let st = mask.start_sec.unwrap_or(0.0).max(0.0);
            let d = (mask.fade_in_ms as f64) / 1000.0;
            fx.push_str(&format!(
                ",format=rgba,fade=t=in:st={st:.3}:d={d:.3}:alpha=1"
            ));
        }
        if mask.fade_out_ms > 0 {
            if let Some(en) = mask.end_sec.filter(|&e| e > 0.0) {
                let d = (mask.fade_out_ms as f64) / 1000.0;
                let fo_st = (en - d).max(0.0);
                fx.push_str(&format!(
                    ",format=rgba,fade=t=out:st={fo_st:.3}:d={d:.3}:alpha=1"
                ));
            }
        }

        // Timed position keyframe expression for overlay x/y (when corner-switch keyframes exist)
        let (x_expr, y_expr) = if mask.keyframes.is_empty() {
            (x.to_string(), y.to_string())
        } else {
            let mut kfs = mask.keyframes.clone();
            kfs.sort_by(|a, b| {
                a.time_s
                    .partial_cmp(&b.time_s)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            let vw_e = (vw.max(64)) & !1;
            let vh_e = (vh.max(64)) & !1;
            let max_x = (vw_e - w) as i32;
            let max_y = (vh_e - h) as i32;
            let mut ex = x.to_string();
            let mut ey = y.to_string();
            for kf in kfs.iter().rev() {
                let kx = (kf.x_px.clamp(0, max_x)) & !1;
                let ky = (kf.y_px.clamp(0, max_y)) & !1;
                ex = format!("if(gte(t,{:.3}),{kx},{ex})", kf.time_s.max(0.0));
                ey = format!("if(gte(t,{:.3}),{ky},{ey})", kf.time_s.max(0.0));
            }
            (format!("'{ex}'"), format!("'{ey}'"))
        };

        let needs_alpha_mask = mask.mask_shape == MaskShape::Ellipse || radius >= 2 || feather >= 2;
        if needs_alpha_mask {
            // Compute anti-aliased Ellipse / Rounded-Rect / Feathered alpha mask ONCE and loop it
            // (`loop=-1:size=1:start=0`) so 2.5-hour renders stay full-speed with zero per-frame geq overhead!
            let am_pad = format!("[bm_am{i}]");
            let inset = if feather >= 2 {
                (feather / 2).min(w.min(h) / 4)
            } else {
                0
            };
            let geq_expr = match mask.mask_shape {
                MaskShape::Ellipse => {
                    let rx = ((w / 2).saturating_sub(inset)).max(4);
                    let ry = ((h / 2).saturating_sub(inset)).max(4);
                    let r_scale = rx.min(ry).max(2);
                    format!("clip((1-hypot((X-W/2)/{rx},(Y-H/2)/{ry}))*{r_scale}*255,0,255)")
                }
                MaskShape::Rectangle => {
                    let iw = w.saturating_sub(inset * 2).max(4);
                    let ih = h.saturating_sub(inset * 2).max(4);
                    let r = radius.max(1).min((iw.min(ih) / 2).saturating_sub(1).max(1));
                    let r_sub = r + 1;
                    format!(
                        "clip(({r}-hypot(max(0,max({r}-(X-{inset}),(X-{inset})-({iw}-{r_sub}))),max(0,max({r}-(Y-{inset}),(Y-{inset})-({ih}-{r_sub})))))*255,0,255)"
                    )
                }
            };
            let feather_suffix = if feather >= 2 {
                let f_sig = (feather as f32) * 0.45;
                format!(",gblur=sigma={f_sig:.1}:steps=2")
            } else {
                String::new()
            };
            // Scale alpha mask brightness by mask_op too when combined with alphamerge!
            let op_suffix = if mask_op < 0.995 {
                format!(",lut=y='val*{mask_op:.2}'")
            } else {
                String::new()
            };
            parts.push(format!("{fx}{fg_pad}"));
            parts.push(format!(
                "color=c=black:s={w}x{h}:r=25:d=0.04,format=gray,geq=lum='{geq_expr}'{feather_suffix}{op_suffix},loop=-1:size=1:start=0{am_pad}"
            ));
            parts.push(format!("{fg_pad}{am_pad}alphamerge=shortest=1{final_pad}"));
            parts.push(format!(
                "{base_pad}{final_pad}overlay=x={x_expr}:y={y_expr}:shortest=1{enable_expr}{next_pad}"
            ));
        } else {
            parts.push(format!("{fx}{final_pad}"));
            parts.push(format!(
                "{base_pad}{final_pad}overlay=x={x_expr}:y={y_expr}{enable_expr}{next_pad}"
            ));
        }

        cur = next_pad;
    }

    (parts, cur)
}

pub fn is_audio_only_path(path: &Path) -> bool {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    matches!(
        ext.as_str(),
        "mp3" | "wav" | "m4a" | "flac" | "ogg" | "aac" | "opus" | "wma"
    )
}

/// Probes natural video `(width, height)` via `ffprobe`. Returns `(1920, 1080)` for audio-only or fallback.
pub fn probe_video_dimensions(path: &Path) -> (u32, u32) {
    if !path.exists() || is_audio_only_path(path) {
        return (1920, 1080);
    }
    let out = Command::new(crate::downloads::resolve_ffprobe_bin())
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=width,height",
            "-of",
            "csv=p=0:s=x",
        ])
        .arg(path)
        .output();
    if let Ok(o) = out {
        let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
        if let Some((ws, hs)) = s.split_once('x') {
            if let (Ok(w), Ok(h)) = (ws.parse::<u32>(), hs.parse::<u32>()) {
                if w >= 160 && h >= 90 {
                    return (w, h);
                }
            }
        }
    }
    (1920, 1080)
}

/// Returns normalized `[x, y, w, h]` bounds of pixels with nonzero alpha.
pub fn visible_bounds_from_rgba(w: u32, h: u32, rgba: &[u8]) -> [f32; 4] {
    let full = [0.0, 0.0, 1.0, 1.0];
    let Some(stride) = (w as usize).checked_mul(4).filter(|&n| n != 0) else {
        return full;
    };
    let Some(len) = stride.checked_mul(h as usize) else {
        return full;
    };
    let Some(pixels) = rgba.get(..len) else {
        return full;
    };
    let (mut min_x, mut min_y) = (w, h);
    let (mut max_x, mut max_y) = (0, 0);
    for (y, row) in pixels.chunks_exact(stride).enumerate() {
        let y = y as u32;
        for (x, pixel) in row.as_chunks::<4>().0.iter().enumerate() {
            if pixel[3] != 0 {
                let x = x as u32;
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    if min_x == w {
        return full;
    }
    [
        min_x as f32 / w as f32,
        min_y as f32 / h as f32,
        (max_x - min_x + 1) as f32 / w as f32,
        (max_y - min_y + 1) as f32 / h as f32,
    ]
}

/// Decodes an image into straight RGBA8, scaled to fit within `max_dim × max_dim`.
pub fn decode_image_rgba(path: &Path, max_dim: u32) -> Result<(u32, u32, Vec<u8>)> {
    let image = decode_image(path, max_dim, false)?;
    Ok((image.width, image.height, image.rgba))
}

pub struct LogoImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub aspect: f32,
    pub visible_bounds: [f32; 4],
}

/// Measures the original alpha channel before scaling the preview texture.
pub fn decode_logo_image(path: &Path, max_dim: u32) -> Result<LogoImage> {
    decode_image(path, max_dim, true)
}

fn decode_image(path: &Path, max_dim: u32, measure_bounds: bool) -> Result<LogoImage> {
    if !path.exists() {
        bail!("Image not found: {}", path.display());
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    let tmp_png_guard = crate::storage::scratch_file("logo_svg", "png");
    let tmp_png = tmp_png_guard.path();
    let source_path = if ext == "svg" {
        let st = Command::new("convert")
            .args(["-background", "none"])
            .arg(path)
            .args(["-resize", &format!("{max_dim}x{max_dim}")])
            .arg(tmp_png)
            .status()
            .context("Failed to rasterize SVG logo with `convert`")?;
        if !st.success() {
            bail!("Failed to convert SVG logo");
        }
        tmp_png
    } else {
        path
    };

    let probe = Command::new(crate::downloads::resolve_ffprobe_bin())
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=width,height",
            "-of",
            "csv=p=0:s=x",
        ])
        .arg(source_path)
        .output()
        .context("Failed to run ffprobe on logo image")?;

    let dims = String::from_utf8_lossy(&probe.stdout).trim().to_string();
    let (nat_w, nat_h) = dims
        .split_once('x')
        .and_then(|(w, h)| Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?)))
        .unwrap_or((128, 128));

    let (w, h) = if nat_w >= nat_h && nat_w > max_dim {
        let nh = ((nat_h as f64 * max_dim as f64) / nat_w.max(1) as f64)
            .round()
            .max(1.0) as u32;
        (max_dim, nh)
    } else if nat_h > max_dim {
        let nw = ((nat_w as f64 * max_dim as f64) / nat_h.max(1) as f64)
            .round()
            .max(1.0) as u32;
        (nw, max_dim)
    } else {
        (nat_w.max(1), nat_h.max(1))
    };

    let mut cmd = Command::new(crate::downloads::resolve_ffmpeg_bin());
    cmd.args([
        "-hide_banner",
        "-loglevel",
        if measure_bounds { "info" } else { "error" },
    ])
    .arg("-i")
    .arg(source_path);
    if measure_bounds {
        cmd.args([
            "-filter_complex_threads",
            "1",
            "-filter_complex",
            &format!(
                "[0:v]format=rgba,split[alpha][preview];[alpha]alphaextract,bbox=min_val=0,nullsink;[preview]scale={w}:{h}[pixels]"
            ),
            "-map",
            "[pixels]",
        ]);
    } else {
        cmd.args(["-vf", &format!("scale={w}:{h}")]);
    }
    let out = cmd
        .args(["-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "rgba", "-"])
        .output()
        .context("Failed to decode image via ffmpeg")?;

    if ext == "svg" {
        let _ = std::fs::remove_file(&tmp_png);
    }

    let expected = (w as usize) * (h as usize) * 4;
    if !out.status.success() || out.stdout.len() != expected {
        bail!(
            "Image decode size mismatch ({} vs {})",
            out.stdout.len(),
            expected
        );
    }
    let visible_bounds = if measure_bounds {
        alpha_bounds_from_bbox(&String::from_utf8_lossy(&out.stderr), nat_w, nat_h)
            .unwrap_or_else(|| visible_bounds_from_rgba(w, h, &out.stdout))
    } else {
        [0.0, 0.0, 1.0, 1.0]
    };
    Ok(LogoImage {
        width: w,
        height: h,
        rgba: out.stdout,
        aspect: nat_w as f32 / nat_h.max(1) as f32,
        visible_bounds,
    })
}

fn alpha_bounds_from_bbox(log: &str, w: u32, h: u32) -> Option<[f32; 4]> {
    // bbox reports a rectangle as crop=width:height:x:y on its first frame.
    let line = log
        .lines()
        .find(|line| line.starts_with("[Parsed_bbox_") && line.contains("crop="))?;
    let crop = line.split_once("crop=")?.1.split_whitespace().next()?;
    let mut values = crop.split(':').map(|part| part.parse::<u32>().ok());
    let (bw, bh, x, y) = (
        values.next()??,
        values.next()??,
        values.next()??,
        values.next()??,
    );
    if bw == 0 || bh == 0 || x.checked_add(bw)? > w || y.checked_add(bh)? > h {
        return None;
    }
    Some([
        x as f32 / w as f32,
        y as f32 / h as f32,
        bw as f32 / w as f32,
        bh as f32 / h as f32,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logo_backing_defaults_and_hex_fallback() {
        let mut cfg = LogoOverlayConfig::default();
        assert!(!cfg.backing_enabled);
        assert_eq!(cfg.backing_auto_fit, Some(true));
        assert_eq!(cfg.backing_opacity_pct, 100);
        assert_eq!(cfg.backing_opacity(), 1.0);
        assert_eq!(cfg.resolved_backing_rgb(), None);
        cfg.backing_enabled = true;
        assert_eq!(cfg.resolved_backing_rgb(), Some((30, 30, 34)));
        cfg.backing_color_hex = LOGO_BACKING_CRIMSON.to_string();
        assert_eq!(cfg.resolved_backing_rgb(), Some((185, 28, 28)));
        cfg.backing_color_hex = "not-a-color".to_string();
        assert_eq!(cfg.resolved_backing_rgb(), Some((30, 30, 34)));
        cfg.backing_opacity_pct = 40;
        assert!((cfg.backing_opacity() - 0.4).abs() < 1e-6);
    }

    #[test]
    fn logo_backing_fields_serde_default_for_old_projects() {
        let json = r#"{"enabled":true,"logo_path":"logo.png"}"#;
        let cfg: LogoOverlayConfig = serde_json::from_str(json).unwrap();
        assert!(!cfg.backing_enabled);
        assert_eq!(cfg.backing_color_hex, LOGO_BACKING_CHARCOAL);
        assert_eq!(cfg.backing_auto_fit, None);
        assert_eq!(cfg.backing_padding_pct, 0.0);
        assert_eq!(cfg.backing_width_pct, 100.0);
        assert_eq!(cfg.backing_height_pct, 100.0);
        assert_eq!(cfg.backing_offset_x_pct, 0.0);
        assert_eq!(cfg.backing_offset_y_pct, 0.0);
        assert_eq!(cfg.backing_opacity_pct, 100);
        assert_eq!(cfg.backing_radius_pct, 0.0);
        assert_eq!(cfg.logo_visible_bounds, [0.0, 0.0, 1.0, 1.0]);
    }

    #[test]
    fn logo_backing_fields_roundtrip_custom_values() {
        let cfg = LogoOverlayConfig {
            enabled: true,
            logo_path: "logo.png".to_string(),
            backing_enabled: true,
            backing_color_hex: LOGO_BACKING_CRIMSON.to_string(),
            backing_auto_fit: Some(false),
            backing_padding_pct: 12.5,
            backing_width_pct: 33.0,
            backing_height_pct: 21.0,
            backing_offset_x_pct: -4.5,
            backing_offset_y_pct: 6.0,
            backing_opacity_pct: 73,
            backing_radius_pct: 18.0,
            logo_visible_bounds: [0.1, 0.2, 0.5, 0.4],
            ..LogoOverlayConfig::default()
        };
        let json = serde_json::to_string(&cfg).unwrap();
        let back: LogoOverlayConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(back, cfg);
    }

    #[test]
    fn visible_bounds_trim_transparent_padding() {
        let (w, h) = (10u32, 8u32);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        // Opaque 4x2 rectangle at x=2..6, y=3..5
        for y in 3..5 {
            for x in 2..6 {
                let i = ((y * w + x) * 4) as usize;
                rgba[i] = 250;
                rgba[i + 3] = 255;
            }
        }
        let b = visible_bounds_from_rgba(w, h, &rgba);
        assert!((b[0] - 0.2).abs() < 1e-6, "{b:?}");
        assert!((b[1] - 0.375).abs() < 1e-6, "{b:?}");
        assert!((b[2] - 0.4).abs() < 1e-6, "{b:?}");
        assert!((b[3] - 0.25).abs() < 1e-6, "{b:?}");
        // Fully transparent image falls back to the full frame.
        let empty = vec![0u8; (w * h * 4) as usize];
        assert_eq!(visible_bounds_from_rgba(w, h, &empty), [0.0, 0.0, 1.0, 1.0]);
    }

    #[test]
    fn backing_rect_autofits_visible_logo_and_scales_with_resolution() {
        let mut cfg = LogoOverlayConfig::default();
        cfg.placement_mode = LogoPlacementMode::Pixels;
        cfg.size_mode = LogoSizeMode::ExactPixels;
        cfg.lock_aspect = false;
        cfg.x_px = 100;
        cfg.y_px = 50;
        cfg.width_px = 200;
        cfg.height_px = 100;
        cfg.backing_enabled = true;
        cfg.logo_visible_bounds = [0.25, 0.2, 0.5, 0.6];
        // Visible box: x=150..250, y=70..130 => 100x60 centered at (200,100)
        assert_eq!(
            cfg.resolve_backing_rect(1000, 500, 1.0),
            Some((150, 70, 100, 60))
        );

        cfg.backing_padding_pct = 10.0;
        // 10% padding grows each side by 10% of base => 120x72
        assert_eq!(
            cfg.resolve_backing_rect(1000, 500, 1.0),
            Some((140, 64, 120, 72))
        );

        cfg.backing_offset_x_pct = 5.0;
        cfg.backing_offset_y_pct = -4.0;
        assert_eq!(
            cfg.resolve_backing_rect(1000, 500, 1.0),
            Some((190, 44, 120, 72))
        );

        // Auto-fit tracks logo resizing and resolution percentage scaling.
        cfg.backing_padding_pct = 0.0;
        cfg.backing_offset_x_pct = 0.0;
        cfg.backing_offset_y_pct = 0.0;
        cfg.placement_mode = LogoPlacementMode::Percent;
        cfg.x_pct = 10.0;
        cfg.y_pct = 10.0;
        cfg.size_mode = LogoSizeMode::PercentWidth;
        cfg.scale_pct = 20;
        let (_, _, lw, lh) = cfg.resolve_rect(1920, 1080, 1.0);
        let (x0, y0, w0, h0) = cfg.resolve_backing_rect(1920, 1080, 1.0).unwrap();
        let (x1, y1, w1, h1) = cfg.resolve_backing_rect(3840, 2160, 1.0).unwrap();
        assert!((w1 as i32 - (w0 * 2) as i32).abs() <= 1);
        assert!((h1 as i32 - (h0 * 2) as i32).abs() <= 1);
        assert!((x1 - x0 * 2).abs() <= 1);
        assert!((y1 - y0 * 2).abs() <= 1);
        assert_eq!(
            (w0, h0),
            (
                (lw as f32 * 0.5).round() as u32,
                (lh as f32 * 0.6).round() as u32
            )
        );

        // Custom size allows the plate to extend beyond the logo boundaries.
        cfg.backing_auto_fit = Some(false);
        cfg.backing_width_pct = 400.0;
        cfg.backing_height_pct = 140.0;
        cfg.backing_radius_pct = 25.0;
        let (_, _, pw, ph) = cfg.resolve_backing_rect(1920, 1080, 1.0).unwrap();
        assert_eq!((pw, ph), (768, 323));
        assert!((cfg.backing_radius_px(pw, ph) - 80.75).abs() < 1e-3);
        cfg.backing_enabled = false;
        assert_eq!(cfg.resolve_backing_rect(1920, 1080, 1.0), None);
    }
    #[test]
    fn attached_plate_rotates_with_visible_bounds_and_can_be_pinned() {
        let mut logo = LogoOverlayConfig {
            backing_enabled: true,
            logo_visible_bounds: [0.0, 0.25, 0.5, 0.5],
            placement_mode: LogoPlacementMode::Pixels,
            size_mode: LogoSizeMode::ExactPixels,
            x_px: 100,
            y_px: 100,
            width_px: 100,
            rotation_deg: 90.0,
            ..LogoOverlayConfig::default()
        };
        let frame = (400, 300);
        let rect =
            |logo: &LogoOverlayConfig| logo.resolve_backing_rect(frame.0, frame.1, 1.0).unwrap();
        assert_eq!(rect(&logo), (125, 100, 50, 50));

        logo.set_backing_follow_logo(false, frame, 1.0);
        assert_eq!(rect(&logo), (125, 100, 50, 50));
        logo.x_px += 25;
        logo.width_px *= 2;
        logo.rotation_deg = 0.0;
        assert_eq!(rect(&logo), (125, 100, 50, 50));
        assert_eq!(logo.backing_rotation_radians(), std::f32::consts::FRAC_PI_2);
        logo.set_backing_follow_logo(true, frame, 1.0);
        assert_eq!(rect(&logo), (125, 100, 50, 50));
        logo.width_px *= 2;
        let (_, _, w, h) = rect(&logo);
        assert_eq!((w, h), (100, 75));
    }

    #[test]
    fn legacy_enabled_plate_keeps_full_logo_box() {
        let mut logo: LogoOverlayConfig =
            serde_json::from_str(r#"{"enabled":true,"backing_enabled":true}"#).unwrap();
        logo.logo_visible_bounds = [0.25, 0.25, 0.5, 0.5];
        assert_eq!(
            logo.resolve_backing_rect(1920, 1080, 1.0),
            Some(logo.resolve_rect(1920, 1080, 1.0))
        );
        logo.backing_auto_fit = Some(true);
        assert_eq!(logo.resolve_backing_rect(1920, 1080, 1.0).unwrap().2, 96);
        assert_eq!(LogoOverlayConfig::parse_backing_color("1é000"), None);
    }
}
