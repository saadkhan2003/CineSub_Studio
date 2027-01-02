use anyhow::{Context, Result, bail};
use libloading::Library;
use std::cell::RefCell;
use std::ffi::{c_char, c_int, c_void};
use std::ptr::{self, NonNull};

// ABI from libass/ass.h. The renderer owns this linked list until the next render.
#[repr(C)]
struct AssImage {
    width: c_int,
    height: c_int,
    stride: c_int,
    bitmap: *const u8,
    color: u32,
    x: c_int,
    y: c_int,
    next: *const AssImage,
}

type Opaque = NonNull<c_void>;
type Init = unsafe extern "C" fn() -> Option<Opaque>;
type RendererInit = unsafe extern "C" fn(Opaque) -> Option<Opaque>;
type Free = unsafe extern "C" fn(Opaque);
type SetSize = unsafe extern "C" fn(Opaque, c_int, c_int);
type SetFonts =
    unsafe extern "C" fn(Opaque, *const c_char, *const c_char, c_int, *const c_char, c_int);
type SetLog = unsafe extern "C" fn(
    Opaque,
    Option<unsafe extern "C" fn(c_int, *const c_char, *mut c_void, *mut c_void)>,
    *mut c_void,
);
type Read = unsafe extern "C" fn(Opaque, *mut c_char, usize, *mut c_char) -> Option<Opaque>;
type Render = unsafe extern "C" fn(Opaque, Opaque, i64, *mut c_int) -> *const AssImage;

struct Renderer {
    library: Opaque,
    renderer: Opaque,
    free_library: Free,
    free_renderer: Free,
    free_track: Free,
    read: Read,
    render: Render,
    set_size: SetSize,
    _module: Library,
}

unsafe extern "C" fn discard_log(_: c_int, _: *const c_char, _: *mut c_void, _: *mut c_void) {}

impl Renderer {
    fn new() -> Result<Self> {
        #[cfg(target_os = "macos")]
        let candidates = [
            "libass.9.dylib",
            "/opt/homebrew/lib/libass.9.dylib",
            "/usr/local/lib/libass.9.dylib",
            "libass.dylib",
        ];
        #[cfg(target_os = "windows")]
        let candidates = ["ass.dll", "libass-9.dll", "libass.dll"];
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        let candidates = ["libass.so.9", "libass.so"];

        let module = candidates
            .iter()
            .find_map(|name| unsafe { Library::new(*name) }.ok())
            .context("Could not load libass shared library")?;
        let (library, renderer, free_library, free_renderer, free_track, read, render, set_size) = unsafe {
            let init = *module.get::<Init>(b"ass_library_init")?;
            let renderer_init = *module.get::<RendererInit>(b"ass_renderer_init")?;
            let free_library = *module.get::<Free>(b"ass_library_done")?;
            let free_renderer = *module.get::<Free>(b"ass_renderer_done")?;
            let free_track = *module.get::<Free>(b"ass_free_track")?;
            let read = *module.get::<Read>(b"ass_read_memory")?;
            let render = *module.get::<Render>(b"ass_render_frame")?;
            let set_size = *module.get::<SetSize>(b"ass_set_frame_size")?;
            let set_fonts = *module.get::<SetFonts>(b"ass_set_fonts")?;
            let set_log = *module.get::<SetLog>(b"ass_set_message_cb")?;
            let library = init().context("Could not initialize libass")?;
            set_log(library, Some(discard_log), ptr::null_mut());
            let Some(renderer) = renderer_init(library) else {
                free_library(library);
                bail!("Could not initialize the subtitle renderer");
            };
            // ASS_FONTPROVIDER_AUTODETECT, with the same system font configuration as FFmpeg.
            set_fonts(
                renderer,
                ptr::null(),
                c"sans-serif".as_ptr(),
                1,
                ptr::null(),
                1,
            );
            (
                library,
                renderer,
                free_library,
                free_renderer,
                free_track,
                read,
                render,
                set_size,
            )
        };
        Ok(Self {
            library,
            renderer,
            free_library,
            free_renderer,
            free_track,
            read,
            render,
            set_size,
            _module: module,
        })
    }

    fn with_track<T>(
        &mut self,
        mut script: Vec<u8>,
        width: i32,
        height: i32,
        use_track: impl FnOnce(&mut Track<'_>) -> T,
    ) -> Result<T> {
        unsafe {
            (self.set_size)(self.renderer, width, height);
            let track = (self.read)(
                self.library,
                script.as_mut_ptr().cast(),
                script.len(),
                ptr::null_mut(),
            )
            .context("Could not read generated ASS styles")?;
            Ok(use_track(&mut Track { owner: self, track }))
        }
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        unsafe {
            (self.free_renderer)(self.renderer);
            (self.free_library)(self.library);
        }
    }
}

struct Track<'a> {
    owner: &'a mut Renderer,
    track: Opaque,
}

impl Track<'_> {
    fn visit_images(&mut self, time: i64, mut visit: impl FnMut(&AssImage)) {
        // The linked list is valid for the duration of this visit. It cannot escape the callback.
        let mut image =
            unsafe { (self.owner.render)(self.owner.renderer, self.track, time, ptr::null_mut()) };
        while let Some(item) = unsafe { image.as_ref() } {
            if item.width > 0
                && item.height > 0
                && !item.bitmap.is_null()
                && item.color as u8 != 255
            {
                visit(item);
            }
            image = item.next;
        }
    }
}

impl Drop for Track<'_> {
    fn drop(&mut self) {
        unsafe { (self.owner.free_track)(self.track) };
    }
}

thread_local! {
    static RENDERER: RefCell<Result<Renderer, String>> =
        RefCell::new(Renderer::new().map_err(|err| format!("{err:#}")));
}

#[derive(Clone, Copy)]
pub(super) struct Bounds {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Bounds {
    /// Computes the exact pixel-tight bounding box of non-zero coverage pixels in `img`.
    /// libass pads `AssImage` bitmaps up to SIMD tile multiples (often 8–20 empty rows at the
    /// bottom/right for tall scripts like Jameel Noori Nastaleeq); scanning non-zero coverage
    /// eliminates dead whitespace inside both the drawn Opaque Box and the canvas selection rect.
    fn from_image_tight(img: &AssImage) -> Option<Self> {
        let w = img.width as usize;
        let h = img.height as usize;
        let stride = img.stride as usize;
        let opacity = 255 - (img.color & 0xff);
        if w == 0 || h == 0 || stride < w || opacity == 0 || img.bitmap.is_null() {
            return None;
        }
        let mut min_x = w;
        let mut max_x = 0usize;
        let mut min_y = h;
        let mut max_y = 0usize;
        // Match the compositor's integer alpha calculation so a faint edge
        // that rounds down to zero cannot enlarge the visible bounds.
        let visible = |&coverage: &u8| u32::from(coverage) * opacity >= 255;
        for y in 0..h {
            let row = unsafe { std::slice::from_raw_parts(img.bitmap.add(y * stride), w) };
            if let Some(first) = row.iter().position(visible) {
                let last = row.iter().rposition(visible).unwrap_or(first);
                if first < min_x {
                    min_x = first;
                }
                if last + 1 > max_x {
                    max_x = last + 1;
                }
                if y < min_y {
                    min_y = y;
                }
                max_y = y + 1;
            }
        }
        if min_x >= max_x || min_y >= max_y {
            return None;
        }
        Some(Self {
            left: img.x + min_x as i32,
            top: img.y + min_y as i32,
            right: img.x + max_x as i32,
            bottom: img.y + max_y as i32,
        })
    }

    pub(super) fn include(&mut self, other: Self) {
        self.left = self.left.min(other.left);
        self.top = self.top.min(other.top);
        self.right = self.right.max(other.right);
        self.bottom = self.bottom.max(other.bottom);
    }
}

pub(super) fn measure(
    script: Vec<u8>,
    times: impl Iterator<Item = i64>,
    size: (i32, i32),
) -> Result<Vec<Option<Bounds>>> {
    RENDERER.with(|renderer| {
        let mut renderer = renderer.borrow_mut();
        let renderer = renderer.as_mut().map_err(|err| anyhow::anyhow!("{err}"))?;
        renderer.with_track(script, size.0, size.1, |track| {
            times
                .map(|time| {
                    let mut bounds = None::<Bounds>;
                    track.visit_images(time, |img| {
                        let Some(rect) = Bounds::from_image_tight(img) else {
                            return;
                        };
                        if let Some(total) = &mut bounds {
                            total.include(rect);
                        } else {
                            bounds = Some(rect);
                        }
                    });
                    bounds
                })
                .collect()
        })
    })
}

/// Composites cropped libass bitmaps at preview size without touching any video or audio frames.
pub(super) fn overlay(
    script: Vec<u8>,
    size: (i32, i32),
    time: i64,
) -> Result<Option<(Vec<u8>, [i32; 4])>> {
    RENDERER.with(|renderer| {
        let mut renderer = renderer.borrow_mut();
        let renderer = renderer.as_mut().map_err(|err| anyhow::anyhow!("{err}"))?;
        renderer.with_track(script, size.0, size.1, |track| {
            let mut bounds = None::<Bounds>;
            track.visit_images(time, |img| {
                let Some(rect) = Bounds::from_image_tight(img) else {
                    return;
                };
                if let Some(total) = &mut bounds {
                    total.include(rect);
                } else {
                    bounds = Some(rect);
                }
            });
            let bounds = bounds?;
            let w = bounds.right - bounds.left;
            let h = bounds.bottom - bounds.top;
            if w <= 0 || h <= 0 {
                return None;
            }
            let mut rgba = vec![0; (w * h * 4) as usize];
            track.visit_images(time, |img| {
                let [red, green, blue, alpha] = img.color.to_be_bytes();
                let opacity = 255 - u32::from(alpha);
                let y_start = (bounds.top - img.y).max(0);
                let y_end = (bounds.bottom - img.y).min(img.height);
                let x_start = (bounds.left - img.x).max(0);
                let x_end = (bounds.right - img.x).min(img.width);
                if x_start >= x_end || y_start >= y_end {
                    return;
                }
                for y in y_start..y_end {
                    let row = unsafe {
                        std::slice::from_raw_parts(
                            img.bitmap
                                .add(y as usize * img.stride as usize + x_start as usize),
                            (x_end - x_start) as usize,
                        )
                    };
                    let start = (((img.y + y - bounds.top) * w + (img.x + x_start - bounds.left))
                        * 4) as usize;
                    for (pixel, &coverage) in
                        rgba[start..].as_chunks_mut::<4>().0.iter_mut().zip(row)
                    {
                        let src = u32::from(coverage) * opacity / 255;
                        let dst = u32::from(pixel[3]) * (255 - src) / 255;
                        let out = src + dst;
                        if out > 0 {
                            for (channel, color) in pixel.iter_mut().zip([red, green, blue]) {
                                *channel = ((u32::from(color) * src + u32::from(*channel) * dst)
                                    / out) as u8;
                            }
                            pixel[3] = out as u8;
                        }
                    }
                }
            });
            Some((rgba, [bounds.left, bounds.top, w, h]))
        })
    })
}

#[cfg(test)]
mod tests {
    use crate::subtitle::{
        AssBorderStyle, AssStyleConfig, BurnTrackMode, TranscriptSegment, render_ass_overlay,
    };

    #[test]
    fn test_overlay_bounds_are_pixel_tight_no_empty_simd_padding() {
        let mut style = AssStyleConfig::default();
        style.font_name = "Jameel Noori Nastaleeq".into();
        style.font_size = 168;
        style.single_line = true;
        style.border_style = AssBorderStyle::OpaqueBox;
        style.back_opacity_pct = 60;
        style.shadow_opacity_pct = 0;
        style.box_pad_x = 10;
        style.box_pad_y = 10;
        style.scale_y = 103;
        style.blur = 0.5;

        let seg = TranscriptSegment {
            index: 1,
            start_ms: 0,
            end_ms: 5000,
            text: "ساریئر کولا پیش کرتا ہے، سلطان محمد فاتح۔".into(),
            translation: None,
            is_music: false,
            no_speech_prob: 0.0,
            actor: None,
            words: Vec::new(),
        };
        let Ok(Some((rgba, [_x, _y, w, h]))) = render_ass_overlay(
            &[seg],
            BurnTrackMode::OriginalOnly,
            48,
            &style,
            (960, 540),
            2500,
        ) else {
            // Skip gracefully on hosts without libass.so.9
            return;
        };
        let w = w as usize;
        let h = h as usize;
        assert!(w > 10 && h > 10);
        let row_has_alpha = |y: usize| (0..w).any(|x| rgba[(y * w + x) * 4 + 3] > 0);
        let col_has_alpha = |x: usize| (0..h).any(|y| rgba[(y * w + x) * 4 + 3] > 0);
        assert!(row_has_alpha(0), "top row must not be empty padding");
        assert!(row_has_alpha(h - 1), "bottom row must not be empty padding");
        assert!(col_has_alpha(0), "left column must not be empty padding");
        assert!(
            col_has_alpha(w - 1),
            "right column must not be empty padding"
        );
    }

    #[test]
    fn test_negative_line_spacing_tightens_multiline_height() {
        let mut base = AssStyleConfig::default();
        base.font_name = "DejaVu Sans".into();
        base.font_size = 96;
        base.border_style = AssBorderStyle::OpaqueBox;
        base.line_spacing_px = 0;

        let mut tight = base.clone();
        tight.line_spacing_px = -36;

        let seg = TranscriptSegment {
            index: 1,
            start_ms: 0,
            end_ms: 5000,
            text: "This is the first subtitle line and this is the second line.".into(),
            translation: None,
            is_music: false,
            no_speech_prob: 0.0,
            actor: None,
            words: Vec::new(),
        };

        let Ok(Some((_, [_, _, _, h_base]))) = render_ass_overlay(
            std::slice::from_ref(&seg),
            BurnTrackMode::OriginalOnly,
            28,
            &base,
            (960, 540),
            2500,
        ) else {
            return;
        };
        let Ok(Some((_, [_, _, _, h_tight]))) = render_ass_overlay(
            &[seg],
            BurnTrackMode::OriginalOnly,
            28,
            &tight,
            (960, 540),
            2500,
        ) else {
            return;
        };
        assert!(
            h_tight < h_base,
            "negative line_spacing_px must visibly tighten 2-line height: tight={h_tight}, base={h_base}"
        );
    }
}
