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
        // libass.so.9 is the versioned Linux ABI, also used by system FFmpeg.
        let module = unsafe { Library::new("libass.so.9") }.context("Could not load libass")?;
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
    fn from_image(img: &AssImage) -> Self {
        Self {
            left: img.x,
            top: img.y,
            right: img.x + img.width,
            bottom: img.y + img.height,
        }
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
                        let rect = Bounds::from_image(img);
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
                let rect = Bounds::from_image(img);
                if let Some(total) = &mut bounds {
                    total.include(rect);
                } else {
                    bounds = Some(rect);
                }
            });
            let bounds = bounds?;
            let w = bounds.right - bounds.left;
            let h = bounds.bottom - bounds.top;
            let mut rgba = vec![0; (w * h * 4) as usize];
            track.visit_images(time, |img| {
                let [red, green, blue, alpha] = img.color.to_be_bytes();
                let opacity = 255 - u32::from(alpha);
                for y in 0..img.height {
                    let row = unsafe {
                        std::slice::from_raw_parts(
                            img.bitmap.add(y as usize * img.stride as usize),
                            img.width as usize,
                        )
                    };
                    let start = (((img.y + y - bounds.top) * w + img.x - bounds.left) * 4) as usize;
                    for (pixel, &coverage) in rgba[start..].chunks_exact_mut(4).zip(row) {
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
