use rune::{Color, El, Pixels, SurfaceFit, el};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// Complete Google Material Symbols / Linear-precision vector icon kit,
/// rendered at 4x HiDPI (64x64) with smooth signed-distance anti-aliasing
/// and cached per `(Icon, RGBA8)` for zero per-frame allocation cost.
#[allow(dead_code)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    // Navigation Drawer
    Dashboard,
    Studio,
    BatchQueue,
    AssaDesigner,
    LogoMosaic,
    ExportBurn,
    SyncTiming,
    EditQc,
    CompareMerge,
    AiTranslate,
    Glossaries,
    Downloads,
    Settings,
    // Chrome & Actions
    Bell,
    PanelLeftClose,
    PanelRight,
    Menu,
    Cpu,
    Film,
    FolderOpen,
    Subtitles,
    Save,
    LayoutGrid,
    // Media & Editing
    Play,
    Pause,
    Undo,
    Redo,
    Plus,
    Trash,
    Scissors,
    Loop,
    Magnet,
    Wand,
    Volume,
    VolumeMute,
    // Controls & Indicators
    Search,
    ChevronDown,
    ChevronUp,
    Check,
    Close,
    Sun,
    Moon,
    Keyboard,
    HelpCircle,
}

static ICON_CACHE: OnceLock<Mutex<HashMap<(Icon, u32), Pixels>>> = OnceLock::new();

#[inline]
fn linear_to_srgb_u8(c: f32) -> u8 {
    let c = c.clamp(0.0, 1.0);
    let s = if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round().clamp(0.0, 255.0) as u8
}

fn color_to_rgba8(c: Color) -> (u8, u8, u8, u8) {
    (
        linear_to_srgb_u8(c.r),
        linear_to_srgb_u8(c.g),
        linear_to_srgb_u8(c.b),
        (c.a.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

/// Renders a crisp, uniform-stroke Google Material Symbols Rounded vector icon
/// at 2x HiDPI (32x32) into a cached `rune::Pixels` surface and returns a sized `El`.
pub fn icon_el(icon: Icon, size: f32, color: Color) -> El {
    let px = cached_icon_pixels(icon, color);
    el().w(size)
        .h(size)
        .center()
        .pixels_fit(&px, SurfaceFit::Fit)
}

fn cached_icon_pixels(icon: Icon, color: Color) -> Pixels {
    let (r, g, b, a) = color_to_rgba8(color);
    let key_col = ((r as u32) << 24) | ((g as u32) << 16) | ((b as u32) << 8) | (a as u32);
    let cache = ICON_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some(px) = guard.get(&(icon, key_col)) {
            return px.clone();
        }
    }
    let px = rasterize_icon(icon, r, g, b, a);
    if let Ok(mut guard) = cache.lock() {
        if guard.len() > 512 {
            guard.clear();
        }
        guard.insert((icon, key_col), px.clone());
    }
    px
}

// ─── 32x32 Anti-Aliased SDF Vector Rasterizer (24x24 Material Grid) ───────────

struct Canvas {
    size: usize,
    alpha: Vec<f32>,
}

impl Canvas {
    fn new(size: usize) -> Self {
        Self {
            size,
            alpha: vec![0.0; size * size],
        }
    }

    #[inline]
    fn scale(&self) -> f32 {
        self.size as f32 / 24.0
    }

    #[inline]
    fn stamp(&mut self, x: usize, y: usize, cov: f32) {
        if cov <= 0.0 {
            return;
        }
        let idx = y * self.size + x;
        if cov > self.alpha[idx] {
            self.alpha[idx] = cov.min(1.0);
        }
    }

    fn stroke_line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, w: f32) {
        let s = self.scale();
        let (ax, ay, bx, by) = (x0 * s, y0 * s, x1 * s, y1 * s);
        let hw = w * s * 0.5;
        let pad = hw + 1.5;
        let min_x = (ax.min(bx) - pad).floor().max(0.0) as usize;
        let max_x = (ax.max(bx) + pad).ceil().min((self.size - 1) as f32) as usize;
        let min_y = (ay.min(by) - pad).floor().max(0.0) as usize;
        let max_y = (ay.max(by) + pad).ceil().min((self.size - 1) as f32) as usize;

        let dx = bx - ax;
        let dy = by - ay;
        let len2 = dx * dx + dy * dy;

        for y in min_y..=max_y {
            let py = y as f32 + 0.5;
            for x in min_x..=max_x {
                let px = x as f32 + 0.5;
                let t = if len2 > 1e-6 {
                    (((px - ax) * dx + (py - ay) * dy) / len2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let cx = ax + t * dx;
                let cy = ay + t * dy;
                let d = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt() - hw;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                self.stamp(x, y, cov);
            }
        }
    }

    fn fill_triangle(&mut self, p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), round: f32) {
        let s = self.scale();
        let (ax, ay) = (p0.0 * s, p0.1 * s);
        let (bx, by) = (p1.0 * s, p1.1 * s);
        let (cx, cy) = (p2.0 * s, p2.1 * s);
        let r = round * s;

        fn edge_dist(px: f32, py: f32, x0: f32, y0: f32, x1: f32, y1: f32) -> (f32, f32) {
            let dx = x1 - x0;
            let dy = y1 - y0;
            let len2 = dx * dx + dy * dy;
            let t = if len2 > 1e-6 {
                (((px - x0) * dx + (py - y0) * dy) / len2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let qx = x0 + t * dx;
            let qy = y0 + t * dy;
            let dist = ((px - qx).powi(2) + (py - qy).powi(2)).sqrt();
            let cross = dx * (py - y0) - dy * (px - x0);
            (dist, cross)
        }

        let area = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
        let sign = if area >= 0.0 { 1.0 } else { -1.0 };

        for y in 0..self.size {
            let py = y as f32 + 0.5;
            for x in 0..self.size {
                let px = x as f32 + 0.5;
                let (d0, c0) = edge_dist(px, py, ax, ay, bx, by);
                let (d1, c1) = edge_dist(px, py, bx, by, cx, cy);
                let (d2, c2) = edge_dist(px, py, cx, cy, ax, ay);
                let inside = (c0 * sign >= 0.0) && (c1 * sign >= 0.0) && (c2 * sign >= 0.0);
                let min_d = d0.min(d1).min(d2);
                let sdf = if inside { -min_d } else { min_d } - r;
                let cov = (0.5 - sdf).clamp(0.0, 1.0);
                self.stamp(x, y, cov);
            }
        }
    }

    fn stroke_circle(&mut self, cx: f32, cy: f32, rad: f32, w: f32) {
        let s = self.scale();
        let (cx, cy, rad, hw) = (cx * s, cy * s, rad * s, w * s * 0.5);
        for y in 0..self.size {
            let py = y as f32 + 0.5;
            for x in 0..self.size {
                let px = x as f32 + 0.5;
                let d = (((px - cx).powi(2) + (py - cy).powi(2)).sqrt() - rad).abs() - hw;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                self.stamp(x, y, cov);
            }
        }
    }

    fn fill_circle(&mut self, cx: f32, cy: f32, rad: f32) {
        let s = self.scale();
        let (cx, cy, rad) = (cx * s, cy * s, rad * s);
        for y in 0..self.size {
            let py = y as f32 + 0.5;
            for x in 0..self.size {
                let px = x as f32 + 0.5;
                let d = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt() - rad;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                self.stamp(x, y, cov);
            }
        }
    }

    fn stroke_round_rect(&mut self, x0: f32, y0: f32, rw: f32, rh: f32, radius: f32, w: f32) {
        let s = self.scale();
        let cx = (x0 + rw * 0.5) * s;
        let cy = (y0 + rh * 0.5) * s;
        let bx = (rw * 0.5 - radius).max(0.0) * s;
        let by = (rh * 0.5 - radius).max(0.0) * s;
        let r = radius * s;
        let hw = w * s * 0.5;
        for y in 0..self.size {
            let py = (y as f32 + 0.5 - cy).abs();
            for x in 0..self.size {
                let px = (x as f32 + 0.5 - cx).abs();
                let qx = px - bx;
                let qy = py - by;
                let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
                let inside = qx.max(qy).min(0.0);
                let sdf = outside + inside - r;
                let d = sdf.abs() - hw;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                self.stamp(x, y, cov);
            }
        }
    }

    fn fill_round_rect(&mut self, x0: f32, y0: f32, rw: f32, rh: f32, radius: f32) {
        let s = self.scale();
        let cx = (x0 + rw * 0.5) * s;
        let cy = (y0 + rh * 0.5) * s;
        let bx = (rw * 0.5 - radius).max(0.0) * s;
        let by = (rh * 0.5 - radius).max(0.0) * s;
        let r = radius * s;
        for y in 0..self.size {
            let py = (y as f32 + 0.5 - cy).abs();
            for x in 0..self.size {
                let px = (x as f32 + 0.5 - cx).abs();
                let qx = px - bx;
                let qy = py - by;
                let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
                let inside = qx.max(qy).min(0.0);
                let sdf = outside + inside - r;
                let cov = (0.5 - sdf).clamp(0.0, 1.0);
                self.stamp(x, y, cov);
            }
        }
    }

    fn stroke_arc(&mut self, cx: f32, cy: f32, rad: f32, a0_deg: f32, a1_deg: f32, w: f32) {
        let steps = 36;
        let mut prev: Option<(f32, f32)> = None;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let ang = (a0_deg + (a1_deg - a0_deg) * t).to_radians();
            let pt = (cx + rad * ang.cos(), cy + rad * ang.sin());
            if let Some((px, py)) = prev {
                self.stroke_line(px, py, pt.0, pt.1, w);
            }
            prev = Some(pt);
        }
    }

    fn draw_sparkle(&mut self, cx: f32, cy: f32, rad: f32) {
        let s = self.scale();
        let (cx, cy, rad) = (cx * s, cy * s, rad * s);
        for y in 0..self.size {
            let dy = (y as f32 + 0.5 - cy).abs();
            for x in 0..self.size {
                let dx = (x as f32 + 0.5 - cx).abs();
                let nx = dx / rad;
                let ny = dy / rad;
                let val = nx.powf(0.56) + ny.powf(0.56);
                let d = (val - 1.0) * rad * 0.55;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                self.stamp(x, y, cov);
            }
        }
    }

    fn to_pixels(&self, r: u8, g: u8, b: u8, a: u8) -> Pixels {
        let mut buf = vec![0u8; self.size * self.size * 4];
        let af = a as f32 / 255.0;
        for (i, &cov) in self.alpha.iter().enumerate() {
            let out_a = (cov * af * 255.0).round().clamp(0.0, 255.0) as u8;
            if out_a > 0 {
                let off = i * 4;
                buf[off] = r;
                buf[off + 1] = g;
                buf[off + 2] = b;
                buf[off + 3] = out_a;
            }
        }
        Pixels::from_rgba(self.size as u32, self.size as u32, buf)
    }
}

fn rasterize_icon(icon: Icon, r: u8, g: u8, b: u8, a: u8) -> Pixels {
    let mut c = Canvas::new(64);
    let sw = 1.75; // Enterprise crisp optical stroke weight (Linear / SF Symbols precision)

    match icon {
        Icon::Dashboard => {
            c.stroke_round_rect(3.5, 3.5, 7.2, 7.2, 2.0, sw);
            c.stroke_round_rect(13.3, 3.5, 7.2, 7.2, 2.0, sw);
            c.stroke_round_rect(3.5, 13.3, 7.2, 7.2, 2.0, sw);
            c.stroke_round_rect(13.3, 13.3, 7.2, 7.2, 2.0, sw);
        }
        Icon::Studio => {
            c.stroke_round_rect(3.0, 4.0, 18.0, 16.0, 3.2, sw);
            c.fill_triangle((10.0, 8.6), (15.8, 12.0), (10.0, 15.4), 0.7);
        }
        Icon::BatchQueue => {
            c.stroke_line(12.0, 3.8, 20.5, 8.2, sw);
            c.stroke_line(20.5, 8.2, 12.0, 12.6, sw);
            c.stroke_line(12.0, 12.6, 3.5, 8.2, sw);
            c.stroke_line(3.5, 8.2, 12.0, 3.8, sw);
            c.stroke_line(3.5, 12.4, 12.0, 16.8, sw);
            c.stroke_line(12.0, 16.8, 20.5, 12.4, sw);
            c.stroke_line(3.5, 16.4, 12.0, 20.6, sw);
            c.stroke_line(12.0, 20.6, 20.5, 16.4, sw);
        }
        Icon::AssaDesigner => {
            c.stroke_round_rect(3.0, 4.5, 18.0, 15.0, 3.0, sw);
            c.stroke_line(6.8, 12.6, 11.2, 12.6, sw);
            c.stroke_line(14.0, 12.6, 17.2, 12.6, sw);
            c.stroke_line(6.8, 16.0, 17.2, 16.0, sw);
        }
        Icon::LogoMosaic => {
            c.stroke_round_rect(3.5, 3.5, 17.0, 17.0, 3.0, sw);
            c.fill_round_rect(6.8, 6.8, 4.4, 4.4, 1.0);
            c.fill_round_rect(12.8, 12.8, 4.4, 4.4, 1.0);
            c.stroke_round_rect(12.8, 6.8, 4.4, 4.4, 1.0, 1.5);
            c.stroke_round_rect(6.8, 12.8, 4.4, 4.4, 1.0, 1.5);
        }
        Icon::ExportBurn => {
            c.stroke_line(12.0, 14.5, 12.0, 3.8, sw);
            c.stroke_line(7.8, 8.0, 12.0, 3.8, sw);
            c.stroke_line(16.2, 8.0, 12.0, 3.8, sw);
            c.stroke_line(4.0, 14.5, 4.0, 18.5, sw);
            c.stroke_line(4.0, 18.5, 20.0, 18.5, sw);
            c.stroke_line(20.0, 18.5, 20.0, 14.5, sw);
        }
        Icon::SyncTiming => {
            c.stroke_circle(12.0, 12.0, 8.5, sw);
            c.stroke_line(12.0, 7.2, 12.0, 12.0, sw);
            c.stroke_line(12.0, 12.0, 15.6, 14.2, sw);
        }
        Icon::EditQc => {
            c.stroke_line(12.0, 3.2, 19.2, 6.0, sw);
            c.stroke_line(19.2, 6.0, 19.2, 12.0, sw);
            c.stroke_line(19.2, 12.0, 12.0, 20.6, sw);
            c.stroke_line(12.0, 20.6, 4.8, 12.0, sw);
            c.stroke_line(4.8, 12.0, 4.8, 6.0, sw);
            c.stroke_line(4.8, 6.0, 12.0, 3.2, sw);
            c.stroke_line(8.8, 11.8, 11.0, 14.2, sw);
            c.stroke_line(11.0, 14.2, 15.4, 9.4, sw);
        }
        Icon::CompareMerge => {
            c.stroke_line(4.2, 8.2, 19.5, 8.2, sw);
            c.stroke_line(15.6, 4.6, 19.5, 8.2, sw);
            c.stroke_line(15.6, 11.8, 19.5, 8.2, sw);
            c.stroke_line(19.8, 15.8, 4.5, 15.8, sw);
            c.stroke_line(8.4, 12.2, 4.5, 15.8, sw);
            c.stroke_line(8.4, 19.4, 4.5, 15.8, sw);
        }
        Icon::AiTranslate => {
            // Iconic Gemini / Google AI 4-point sparkle
            c.draw_sparkle(10.5, 12.2, 7.8);
            c.draw_sparkle(18.6, 5.8, 3.6);
        }
        Icon::Glossaries => {
            c.stroke_line(12.0, 6.0, 12.0, 19.6, sw);
            c.stroke_line(3.5, 5.2, 9.5, 5.2, sw);
            c.stroke_line(9.5, 5.2, 12.0, 6.8, sw);
            c.stroke_line(3.5, 5.2, 3.5, 18.2, sw);
            c.stroke_line(3.5, 18.2, 9.5, 18.2, sw);
            c.stroke_line(9.5, 18.2, 12.0, 19.6, sw);
            c.stroke_line(20.5, 5.2, 14.5, 5.2, sw);
            c.stroke_line(14.5, 5.2, 12.0, 6.8, sw);
            c.stroke_line(20.5, 5.2, 20.5, 18.2, sw);
            c.stroke_line(20.5, 18.2, 14.5, 18.2, sw);
            c.stroke_line(14.5, 18.2, 12.0, 19.6, sw);
        }
        Icon::Downloads => {
            c.stroke_line(12.0, 3.8, 12.0, 14.6, sw);
            c.stroke_line(7.8, 10.6, 12.0, 14.6, sw);
            c.stroke_line(16.2, 10.6, 12.0, 14.6, sw);
            c.stroke_line(4.0, 15.2, 4.0, 19.0, sw);
            c.stroke_line(4.0, 19.0, 20.0, 19.0, sw);
            c.stroke_line(20.0, 19.0, 20.0, 15.2, sw);
        }
        Icon::Settings => {
            c.stroke_circle(12.0, 12.0, 3.4, sw);
            c.stroke_circle(12.0, 12.0, 6.8, 1.6);
            for i in 0..8 {
                let ang = (i as f32 * 45.0).to_radians();
                c.stroke_line(
                    12.0 + 6.6 * ang.cos(),
                    12.0 + 6.6 * ang.sin(),
                    12.0 + 9.2 * ang.cos(),
                    12.0 + 9.2 * ang.sin(),
                    2.2,
                );
            }
        }
        Icon::Bell => {
            c.stroke_arc(12.0, 10.2, 5.2, 180.0, 360.0, sw);
            c.stroke_line(6.8, 10.2, 5.5, 16.2, sw);
            c.stroke_line(17.2, 10.2, 18.5, 16.2, sw);
            c.stroke_line(4.5, 16.2, 19.5, 16.2, sw);
            c.stroke_arc(12.0, 18.4, 2.1, 15.0, 165.0, sw);
            c.fill_circle(12.0, 4.2, 1.1);
        }
        Icon::PanelLeftClose => {
            c.stroke_round_rect(3.2, 4.0, 17.6, 16.0, 2.8, sw);
            c.stroke_line(9.2, 4.4, 9.2, 19.6, sw);
            c.stroke_line(15.6, 9.6, 13.0, 12.0, sw);
            c.stroke_line(13.0, 12.0, 15.6, 14.4, sw);
        }
        Icon::PanelRight => {
            c.stroke_round_rect(3.2, 4.0, 17.6, 16.0, 2.8, sw);
            c.stroke_line(14.8, 4.4, 14.8, 19.6, sw);
        }
        Icon::Menu => {
            c.stroke_line(4.0, 6.5, 20.0, 6.5, sw);
            c.stroke_line(4.0, 12.0, 20.0, 12.0, sw);
            c.stroke_line(4.0, 17.5, 20.0, 17.5, sw);
        }
        Icon::Cpu => {
            c.stroke_round_rect(6.2, 6.2, 11.6, 11.6, 2.2, sw);
            c.fill_round_rect(9.5, 9.5, 5.0, 5.0, 1.0);
            for offset in [9.2, 14.8] {
                c.stroke_line(offset, 3.0, offset, 5.8, 1.7);
                c.stroke_line(offset, 18.2, offset, 21.0, 1.7);
                c.stroke_line(3.0, offset, 5.8, offset, 1.7);
                c.stroke_line(18.2, offset, 21.0, offset, 1.7);
            }
        }
        Icon::Film => {
            c.stroke_round_rect(3.2, 4.5, 17.6, 15.0, 2.8, sw);
            c.stroke_line(7.4, 4.8, 7.4, 19.2, 1.6);
            c.stroke_line(16.6, 4.8, 16.6, 19.2, 1.6);
            c.stroke_line(3.5, 12.0, 20.5, 12.0, 1.5);
        }
        Icon::FolderOpen => {
            c.stroke_line(3.5, 6.0, 9.5, 6.0, sw);
            c.stroke_line(9.5, 6.0, 11.5, 8.2, sw);
            c.stroke_line(11.5, 8.2, 20.2, 8.2, sw);
            c.stroke_line(20.2, 8.2, 20.2, 18.5, sw);
            c.stroke_line(20.2, 18.5, 3.5, 18.5, sw);
            c.stroke_line(3.5, 18.5, 3.5, 6.0, sw);
        }
        Icon::Subtitles => {
            c.stroke_round_rect(3.0, 5.0, 18.0, 14.0, 2.8, sw);
            c.stroke_line(6.5, 11.5, 11.5, 11.5, sw);
            c.stroke_line(14.5, 11.5, 17.5, 11.5, sw);
            c.stroke_line(6.5, 15.0, 9.5, 15.0, sw);
            c.stroke_line(12.5, 15.0, 17.5, 15.0, sw);
        }
        Icon::Save => {
            c.stroke_round_rect(4.0, 4.0, 16.0, 16.0, 2.6, sw);
            c.stroke_round_rect(7.5, 4.2, 8.5, 5.4, 1.0, 1.6);
            c.stroke_round_rect(7.0, 13.0, 10.0, 6.8, 1.2, 1.6);
        }
        Icon::LayoutGrid => {
            c.stroke_round_rect(3.2, 4.0, 17.6, 16.0, 2.8, sw);
            c.stroke_line(12.0, 4.4, 12.0, 19.6, 1.6);
            c.stroke_line(3.6, 12.5, 20.4, 12.5, 1.6);
        }
        Icon::Play => {
            c.fill_triangle((7.2, 5.4), (19.0, 12.0), (7.2, 18.6), 1.1);
        }
        Icon::Pause => {
            c.fill_round_rect(6.2, 5.2, 4.2, 13.6, 1.5);
            c.fill_round_rect(13.6, 5.2, 4.2, 13.6, 1.5);
        }
        Icon::Undo => {
            c.stroke_line(9.0, 7.0, 4.5, 11.0, sw);
            c.stroke_line(4.5, 11.0, 9.0, 15.0, sw);
            c.stroke_line(5.2, 11.0, 15.0, 11.0, sw);
            c.stroke_arc(15.0, 14.5, 3.5, 270.0, 450.0, sw);
            c.stroke_line(11.0, 18.0, 15.0, 18.0, sw);
        }
        Icon::Redo => {
            c.stroke_line(15.0, 7.0, 19.5, 11.0, sw);
            c.stroke_line(19.5, 11.0, 15.0, 15.0, sw);
            c.stroke_line(18.8, 11.0, 9.0, 11.0, sw);
            c.stroke_arc(9.0, 14.5, 3.5, 90.0, 270.0, sw);
            c.stroke_line(9.0, 18.0, 13.0, 18.0, sw);
        }
        Icon::Plus => {
            c.stroke_line(12.0, 5.2, 12.0, 18.8, sw);
            c.stroke_line(5.2, 12.0, 18.8, 12.0, sw);
        }
        Icon::Trash => {
            c.stroke_line(4.5, 6.5, 19.5, 6.5, sw);
            c.stroke_line(9.0, 4.2, 15.0, 4.2, sw);
            c.stroke_round_rect(6.2, 6.5, 11.6, 13.5, 1.8, sw);
            c.stroke_line(10.0, 10.2, 10.0, 16.2, 1.6);
            c.stroke_line(14.0, 10.2, 14.0, 16.2, 1.6);
        }
        Icon::Scissors => {
            c.stroke_circle(6.8, 7.2, 2.6, 1.7);
            c.stroke_circle(6.8, 16.8, 2.6, 1.7);
            c.stroke_line(9.0, 8.6, 19.5, 17.5, sw);
            c.stroke_line(9.0, 15.4, 19.5, 6.5, sw);
        }
        Icon::Loop => {
            c.stroke_line(5.0, 8.0, 18.2, 8.0, sw);
            c.stroke_line(15.2, 5.0, 18.5, 8.0, sw);
            c.stroke_line(15.2, 11.0, 18.5, 8.0, sw);
            c.stroke_line(19.0, 16.0, 5.8, 16.0, sw);
            c.stroke_line(8.8, 13.0, 5.5, 16.0, sw);
            c.stroke_line(8.8, 19.0, 5.5, 16.0, sw);
        }
        Icon::Magnet => {
            c.stroke_arc(12.0, 13.5, 6.0, 0.0, 180.0, 2.2);
            c.stroke_line(6.0, 5.2, 6.0, 13.5, 2.2);
            c.stroke_line(18.0, 5.2, 18.0, 13.5, 2.2);
            c.stroke_line(4.5, 8.2, 7.5, 8.2, 1.8);
            c.stroke_line(16.5, 8.2, 19.5, 8.2, 1.8);
        }
        Icon::Wand => {
            c.stroke_line(4.5, 19.5, 14.5, 9.5, sw);
            c.draw_sparkle(16.5, 7.2, 4.8);
        }
        Icon::Volume => {
            c.fill_triangle((5.5, 12.0), (11.5, 6.5), (11.5, 17.5), 0.7);
            c.fill_round_rect(4.2, 9.2, 4.2, 5.6, 1.0);
            c.stroke_arc(12.2, 12.0, 4.2, -48.0, 48.0, 1.8);
            c.stroke_arc(12.2, 12.0, 7.2, -48.0, 48.0, 1.8);
        }
        Icon::VolumeMute => {
            c.fill_triangle((5.5, 12.0), (11.5, 6.5), (11.5, 17.5), 0.7);
            c.fill_round_rect(4.2, 9.2, 4.2, 5.6, 1.0);
            c.stroke_line(15.2, 9.2, 20.2, 14.8, sw);
            c.stroke_line(20.2, 9.2, 15.2, 14.8, sw);
        }
        Icon::Search => {
            c.stroke_circle(10.5, 10.5, 6.2, sw);
            c.stroke_line(15.2, 15.2, 19.8, 19.8, 2.1);
        }
        Icon::ChevronDown => {
            c.stroke_line(6.2, 9.2, 12.0, 15.2, sw);
            c.stroke_line(12.0, 15.2, 17.8, 9.2, sw);
        }
        Icon::ChevronUp => {
            c.stroke_line(6.2, 14.8, 12.0, 8.8, sw);
            c.stroke_line(12.0, 8.8, 17.8, 14.8, sw);
        }
        Icon::Check => {
            c.stroke_line(5.2, 12.4, 9.8, 17.0, 2.1);
            c.stroke_line(9.8, 17.0, 18.8, 7.2, 2.1);
        }
        Icon::Close => {
            c.stroke_line(6.4, 6.4, 17.6, 17.6, sw);
            c.stroke_line(17.6, 6.4, 6.4, 17.6, sw);
        }
        Icon::Sun => {
            c.stroke_circle(12.0, 12.0, 4.0, sw);
            for i in 0..8 {
                let ang = (i as f32 * 45.0).to_radians();
                c.stroke_line(
                    12.0 + 6.6 * ang.cos(),
                    12.0 + 6.6 * ang.sin(),
                    12.0 + 9.2 * ang.cos(),
                    12.0 + 9.2 * ang.sin(),
                    1.8,
                );
            }
        }
        Icon::Moon => {
            c.stroke_arc(12.6, 12.0, 7.2, 42.0, 318.0, sw);
            c.stroke_arc(15.6, 10.6, 5.4, 118.0, 252.0, sw);
        }
        Icon::Keyboard => {
            c.stroke_round_rect(3.0, 5.5, 18.0, 13.0, 2.6, sw);
            for x in [6.8, 10.2, 13.8, 17.2] {
                c.fill_circle(x, 9.6, 1.0);
            }
            c.stroke_line(7.5, 14.4, 16.5, 14.4, 1.8);
        }
        Icon::HelpCircle => {
            c.stroke_circle(12.0, 12.0, 8.5, sw);
            c.stroke_arc(12.0, 9.4, 2.2, 195.0, 385.0, 1.8);
            c.stroke_line(12.0, 11.8, 12.0, 13.6, 1.8);
            c.fill_circle(12.0, 16.4, 1.1);
        }
    }

    c.to_pixels(r, g, b, a)
}
