use crate::shadcn as ui;
use rune::{El, Pixels, Shape, SurfaceFit, canvas_with, el};
use vellum_core::edit::LogoOverlayConfig;

/// Pins an element to a video-pixel rectangle using fractions of the video frame so
/// previews stay pixel-accurate at every video resolution.
fn pin_video_rect(el: El, x: i32, y: i32, w: u32, h: u32, video_w: f32, video_h: f32) -> El {
    el.pin_frac(
        Some(x as f32 / video_w),
        Some(y as f32 / video_h),
        Some(1.0 - (x + w as i32) as f32 / video_w),
        Some(1.0 - (y + h as i32) as f32 / video_h),
    )
}

/// Independent opaque (or translucent) background plate rendered behind a logo and above
/// the video. Geometry and rounded corners match `resolve_backing_rect` / FFmpeg burn-in.
pub(crate) fn backing_plate_el(
    key: impl Into<String>,
    logo: &LogoOverlayConfig,
    video_w: u32,
    video_h: u32,
    logo_aspect: f32,
    fade_multiplier: f32,
) -> Option<El> {
    let (x, y, w, h) = logo.resolve_backing_rect(video_w, video_h, logo_aspect)?;
    let (r, g, b) = logo.backing_rgb_or_fallback();
    let opacity = (logo.backing_opacity() * fade_multiplier).clamp(0.0, 1.0);
    if opacity <= 0.001 {
        return None;
    }
    let vw = video_w.max(16) as f32;
    let vh = video_h.max(16) as f32;
    let radius_fraction = logo.backing_radius_px(w, h) / w.min(h).max(1) as f32;
    let color = ui::rgba(r, g, b, opacity);
    let plate = canvas_with(move |[width, height], _| {
        Shape::new().rounded_rect(
            [0.0, 0.0, width, height],
            width.min(height) * radius_fraction,
            color,
        )
    })
    .key(key.into());
    Some(pin_video_rect(plate, x, y, w, h, vw, vh).rotate(logo.backing_rotation_radians()))
}

/// Original transparent logo image at its resolved video rectangle, keeping its own
/// opacity and rotation independently of the backing plate.
pub(crate) fn logo_image_el(
    key: impl Into<String>,
    logo: &LogoOverlayConfig,
    video_w: u32,
    video_h: u32,
    logo_aspect: f32,
    pixels: &Pixels,
    fade_multiplier: f32,
) -> El {
    let (x, y, w, h) = logo.resolve_rect(video_w, video_h, logo_aspect);
    let vw = video_w.max(16) as f32;
    let vh = video_h.max(16) as f32;
    let opacity = (logo.base_opacity() * fade_multiplier).clamp(0.0, 1.0);
    pin_video_rect(el().key(key.into()), x, y, w, h, vw, vh)
        .layer_opacity(opacity)
        .rotate(logo.rotation_radians())
        .pixels_fit(pixels, SurfaceFit::Fill)
}
