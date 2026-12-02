//! Software pixel canvas with parallel emissive glow mask and procedural image helpers.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;

/// Constructs an `Rgba8UnormSrgb` 2D image from raw RGBA bytes.
pub(super) fn new_rgba_image(width: u32, height: u32, data: Vec<u8>) -> Image {
    Image::new(
        bevy::render::render_resource::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        bevy::render::render_resource::TextureDimension::D2,
        data,
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD,
    )
}

pub(super) fn hash_px(x: u32, y: u32, seed: u32) -> u32 {
    let mut v = x
        .wrapping_mul(374_761_393)
        .wrapping_add(y.wrapping_mul(668_265_263))
        .wrapping_add(seed.wrapping_mul(1_442_695_041));
    v = (v ^ (v >> 13)).wrapping_mul(1_274_126_177);
    v ^ (v >> 16)
}

/// Small RGBA pixel canvas with a parallel emissive mask, used for dark-fantasy sprites.
pub(super) struct Canvas {
    w: i32,
    h: i32,
    pub(super) px: Vec<[u8; 4]>,
    pub(super) glow: Vec<[u8; 4]>,
}

impl Canvas {
    pub(super) fn new(w: u32, h: u32) -> Self {
        let n = (w * h) as usize;
        Self {
            w: w as i32,
            h: h as i32,
            px: vec![[0, 0, 0, 0]; n],
            glow: vec![[0, 0, 0, 255]; n],
        }
    }

    fn idx(&self, x: i32, y: i32) -> Option<usize> {
        (x >= 0 && y >= 0 && x < self.w && y < self.h).then(|| (y * self.w + x) as usize)
    }

    pub(super) fn set(&mut self, x: i32, y: i32, c: [u8; 3]) {
        if let Some(i) = self.idx(x, y) {
            self.px[i] = [c[0], c[1], c[2], 255];
            self.glow[i] = [0, 0, 0, 255];
        }
    }

    /// Paints a self-illuminated pixel (visible in the dark).
    pub(super) fn glow(&mut self, x: i32, y: i32, c: [u8; 3]) {
        if let Some(i) = self.idx(x, y) {
            self.px[i] = [c[0], c[1], c[2], 255];
            self.glow[i] = [c[0], c[1], c[2], 255];
        }
    }

    pub(super) fn clear(&mut self, x: i32, y: i32) {
        if let Some(i) = self.idx(x, y) {
            self.px[i] = [0, 0, 0, 0];
            self.glow[i] = [0, 0, 0, 255];
        }
    }

    pub(super) fn opaque(&self, x: i32, y: i32) -> bool {
        self.idx(x, y).is_some_and(|i| self.px[i][3] > 0)
    }

    pub(super) fn rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: [u8; 3]) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                self.set(x, y, c);
            }
        }
    }

    pub(super) fn glow_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: [u8; 3]) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                self.glow(x, y, c);
            }
        }
    }

    pub(super) fn dither_rect(
        &mut self,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        c1: [u8; 3],
        c2: [u8; 3],
    ) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                let c = if (x + y).rem_euclid(2) == 0 { c1 } else { c2 };
                self.set(x, y, c);
            }
        }
    }

    pub(super) fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, c: [u8; 3]) {
        self.ellipse_with(cx, cy, rx, ry, |cv, x, y| cv.set(x, y, c));
    }

    pub(super) fn glow_ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, c: [u8; 3]) {
        self.ellipse_with(cx, cy, rx, ry, |cv, x, y| cv.glow(x, y, c));
    }

    pub(super) fn clear_ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32) {
        self.ellipse_with(cx, cy, rx, ry, |cv, x, y| cv.clear(x, y));
    }

    fn ellipse_with(
        &mut self,
        cx: f32,
        cy: f32,
        rx: f32,
        ry: f32,
        mut f: impl FnMut(&mut Self, i32, i32),
    ) {
        let (x0, x1) = ((cx - rx).floor() as i32, (cx + rx).ceil() as i32);
        let (y0, y1) = ((cy - ry).floor() as i32, (cy + ry).ceil() as i32);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let dx = (x as f32 + 0.5 - cx) / rx.max(0.1);
                let dy = (y as f32 + 0.5 - cy) / ry.max(0.1);
                if dx * dx + dy * dy <= 1.0 {
                    f(self, x, y);
                }
            }
        }
    }

    /// Even-odd scanline fill of a closed polygon.
    pub(super) fn poly(&mut self, pts: &[(f32, f32)], c: [u8; 3]) {
        if pts.len() < 3 {
            return;
        }
        let y_min = pts.iter().map(|p| p.1).fold(f32::MAX, f32::min).floor() as i32;
        let y_max = pts.iter().map(|p| p.1).fold(f32::MIN, f32::max).ceil() as i32;
        for y in y_min..=y_max {
            let sy = y as f32 + 0.5;
            let mut xs = Vec::new();
            for i in 0..pts.len() {
                let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
                if (a.1 <= sy && b.1 > sy) || (b.1 <= sy && a.1 > sy) {
                    xs.push(a.0 + (sy - a.1) / (b.1 - a.1) * (b.0 - a.0));
                }
            }
            xs.sort_by(f32::total_cmp);
            for pair in xs.chunks(2) {
                if let [l, r] = pair {
                    for x in (l - 0.5).round() as i32..(r - 0.5).round() as i32 + 1 {
                        if (x as f32 + 0.5) >= *l && (x as f32 + 0.5) <= *r {
                            self.set(x, y, c);
                        }
                    }
                }
            }
        }
    }

    /// Thick line from `a` to `b`, tapering from `w0` to `w1` pixels.
    pub(super) fn line(&mut self, a: (f32, f32), b: (f32, f32), w0: f32, w1: f32, c: [u8; 3]) {
        self.line_with(a, b, w0, w1, |cv, x, y| cv.set(x, y, c));
    }

    pub(super) fn glow_line(&mut self, a: (f32, f32), b: (f32, f32), w: f32, c: [u8; 3]) {
        self.line_with(a, b, w, w, |cv, x, y| cv.glow(x, y, c));
    }

    fn line_with(
        &mut self,
        a: (f32, f32),
        b: (f32, f32),
        w0: f32,
        w1: f32,
        mut f: impl FnMut(&mut Self, i32, i32),
    ) {
        let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        let steps = (len * 3.0).ceil().max(1.0) as i32;
        for s in 0..=steps {
            let t = s as f32 / steps as f32;
            let (x, y) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
            let r = (w0 + (w1 - w0) * t) * 0.5;
            if r <= 0.5 {
                f(self, x.floor() as i32, y.floor() as i32);
            } else {
                for py in (y - r).floor() as i32..=(y + r).floor() as i32 {
                    for px in (x - r).floor() as i32..=(x + r).floor() as i32 {
                        let dx = px as f32 + 0.5 - x;
                        let dy = py as f32 + 0.5 - y;
                        if dx * dx + dy * dy <= r * r {
                            f(self, px, py);
                        }
                    }
                }
            }
        }
    }

    /// Darkens/lightens non-glowing pixels by hashed grime and a vertical light gradient.
    pub(super) fn weather(&mut self, seed: u32, grime: f32, top_dark: f32) {
        for y in 0..self.h {
            for x in 0..self.w {
                let i = (y * self.w + x) as usize;
                if self.px[i][3] == 0
                    || self.glow[i][0] > 0
                    || self.glow[i][1] > 0
                    || self.glow[i][2] > 0
                {
                    continue;
                }
                let n = (hash_px(x as u32, y as u32, seed) % 1000) as f32 / 1000.0;
                let grad = 1.0 - top_dark * (1.0 - y as f32 / self.h as f32);
                let k = grad * (1.0 - grime * 0.5 + grime * n);
                for ch in self.px[i].iter_mut().take(3) {
                    *ch = (*ch as f32 * k).clamp(0.0, 255.0) as u8;
                }
            }
        }
    }

    /// Adds a near-black 1 px outline around the silhouette for a crisp, menacing read.
    pub(super) fn outline(&mut self, c: [u8; 3]) {
        let mut edge = Vec::new();
        for y in 0..self.h {
            for x in 0..self.w {
                if !self.opaque(x, y)
                    && [(1, 0), (-1, 0), (0, 1), (0, -1)]
                        .iter()
                        .any(|(dx, dy)| self.opaque(x + dx, y + dy))
                {
                    edge.push((x, y));
                }
            }
        }
        for (x, y) in edge {
            self.set(x, y, c);
        }
    }

    pub(super) fn into_images(self) -> (Image, Image) {
        let (w, h) = (self.w as u32, self.h as u32);
        let px = self.px.into_iter().flatten().collect();
        let glow = self.glow.into_iter().flatten().collect();
        (new_rgba_image(w, h, px), new_rgba_image(w, h, glow))
    }

    pub(super) fn into_albedo_image(self) -> Image {
        let (w, h) = (self.w as u32, self.h as u32);
        let px = self.px.into_iter().flatten().collect();
        new_rgba_image(w, h, px)
    }
}
