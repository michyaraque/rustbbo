use assets::image::Rgba;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blend {
    Normal,
    Multiply,
    Add,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    pub fn is_empty(&self) -> bool {
        self.w <= 0 || self.h <= 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorTransform {
    pub mul: [f32; 4],
}

impl ColorTransform {
    pub const IDENTITY: Self = Self { mul: [1.0; 4] };

    pub fn alpha(alpha: f32) -> Self {
        Self { mul: [1.0, 1.0, 1.0, alpha] }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Bitmap {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u32>,
}

#[derive(Debug, Clone, Copy)]
pub struct Placement {
    pub tx: f32,
    pub ty: i32,
    pub scale_x: f32,
}

impl Placement {
    pub fn at(x: i32, y: i32) -> Self {
        Self { tx: x as f32, ty: y, scale_x: 1.0 }
    }
}

fn channel(v: u32, shift: u32) -> f32 {
    ((v >> shift) & 255) as f32 / 255.0
}

fn byte(v: f32) -> u32 {
    (v * 255.0).round().clamp(0.0, 255.0) as u32
}

fn composite(dst: u32, src: [f32; 4], blend: Blend) -> u32 {
    let sa = src[3];
    if sa <= 0.0 {
        return dst;
    }
    let da = channel(dst, 24);
    let d = [channel(dst, 16), channel(dst, 8), channel(dst, 0)];
    let mut out = [0.0f32; 3];
    let alpha = match blend {
        Blend::Normal | Blend::Multiply => sa + da * (1.0 - sa),
        Blend::Add => (sa + da).min(1.0),
    };
    for i in 0..3 {
        let (s, dd) = (src[i] * sa, d[i] * da);
        out[i] = match blend {
            Blend::Normal => s + dd * (1.0 - sa),
            Blend::Multiply => s * (1.0 - da) + dd * (1.0 - sa) + s * dd,
            Blend::Add => (s + dd).min(1.0),
        };
    }
    if alpha <= 0.0 {
        return 0;
    }
    (byte(alpha) << 24) | (byte(out[0] / alpha) << 16) | (byte(out[1] / alpha) << 8) | byte(out[2] / alpha)
}

impl Bitmap {
    pub fn new(width: i32, height: i32) -> Self {
        let (width, height) = (width.max(0), height.max(0));
        Self { width, height, pixels: vec![0; (width * height) as usize] }
    }

    pub fn from_rgba(image: &Rgba) -> Self {
        let pixels = image.pixels.as_chunks::<4>().0.iter().map(|p| u32::from_be_bytes([p[3], p[0], p[1], p[2]])).collect();
        Self { width: image.width as i32, height: image.height as i32, pixels }
    }

    pub fn to_premultiplied(&self) -> Rgba {
        let mut pixels = Vec::with_capacity(self.pixels.len() * 4);
        for &p in &self.pixels {
            let a = p >> 24;
            let pre = |shift: u32| (((p >> shift) & 255) * a + 127) / 255;
            pixels.extend_from_slice(&[pre(16) as u8, pre(8) as u8, pre(0) as u8, a as u8]);
        }
        Rgba { width: self.width as u32, height: self.height as u32, pixels }
    }

    pub fn bounds(&self) -> Rect {
        Rect::new(0, 0, self.width, self.height)
    }

    pub fn get(&self, x: i32, y: i32) -> u32 {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return 0;
        }
        self.pixels[(y * self.width + x) as usize]
    }

    pub fn fill(&mut self, rect: Rect, argb: u32) {
        let (x0, y0) = (rect.x.max(0), rect.y.max(0));
        let (x1, y1) = ((rect.x + rect.w).min(self.width), (rect.y + rect.h).min(self.height));
        for y in y0..y1 {
            let row = (y * self.width) as usize;
            self.pixels[row + x0 as usize..row + x1.max(x0) as usize].fill(argb);
        }
    }

    pub fn draw(&mut self, src: &Bitmap, at: Placement, transform: ColorTransform, blend: Blend, clip: Option<Rect>) {
        if src.width <= 0 || src.height <= 0 || at.scale_x <= 0.0 {
            return;
        }
        let left = at.tx.max(0.0).floor() as i32;
        let right = (at.tx + src.width as f32 * at.scale_x).ceil().min(self.width as f32) as i32;
        let (mut x0, mut x1) = (left, right);
        let (mut y0, mut y1) = (at.ty.max(0), (at.ty + src.height).min(self.height));
        if let Some(c) = clip {
            x0 = x0.max(c.x);
            y0 = y0.max(c.y);
            x1 = x1.min(c.x + c.w.max(0));
            y1 = y1.min(c.y + c.h.max(0));
        }
        let m = transform.mul;
        for y in y0..y1 {
            let sy = y - at.ty;
            for x in x0..x1 {
                let sx = ((x as f32 + 0.5 - at.tx) / at.scale_x).floor() as i32;
                if sx < 0 || sx >= src.width {
                    continue;
                }
                let p = src.pixels[(sy * src.width + sx) as usize];
                let color = [
                    (channel(p, 16) * m[0]).clamp(0.0, 1.0),
                    (channel(p, 8) * m[1]).clamp(0.0, 1.0),
                    (channel(p, 0) * m[2]).clamp(0.0, 1.0),
                    (channel(p, 24) * m[3]).clamp(0.0, 1.0),
                ];
                let at = (y * self.width + x) as usize;
                self.pixels[at] = composite(self.pixels[at], color, blend);
            }
        }
    }

    pub fn alpha_from_red(&mut self, mask: &Bitmap, source: Rect) {
        let w = source.w.min(mask.width - source.x).min(self.width);
        let h = source.h.min(mask.height - source.y).min(self.height);
        for y in 0..h.max(0) {
            for x in 0..w.max(0) {
                let red = (mask.get(source.x + x, source.y + y) >> 16) & 255;
                let at = (y * self.width + x) as usize;
                self.pixels[at] = (self.pixels[at] & 0x00FF_FFFF) | (red << 24);
            }
        }
    }

    pub fn copy_with_alpha(&mut self, src: &Bitmap, alpha: &Bitmap) {
        let w = self.width.min(src.width).min(alpha.width);
        let h = self.height.min(src.height).min(alpha.height);
        for y in 0..h {
            for x in 0..w {
                let at = (y * self.width + x) as usize;
                self.pixels[at] = (src.get(x, y) & 0x00FF_FFFF) | (alpha.get(x, y) & 0xFF00_0000);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(w: i32, h: i32, argb: u32) -> Bitmap {
        let mut b = Bitmap::new(w, h);
        b.fill(b.bounds(), argb);
        b
    }

    #[test]
    fn normal_draw_covers_and_blends_half_alpha() {
        let mut dst = solid(2, 1, 0xFF00_00FF);
        dst.draw(&solid(1, 1, 0xFFFF_0000), Placement::at(0, 0), ColorTransform::IDENTITY, Blend::Normal, None);
        dst.draw(&solid(1, 1, 0xFFFF_0000), Placement::at(1, 0), ColorTransform::alpha(0.5), Blend::Normal, None);
        assert_eq!(dst.pixels, vec![0xFFFF_0000, 0xFF80_0080]);
    }

    #[test]
    fn multiply_and_add_follow_canvas_compositing() {
        let mut dst = solid(2, 1, 0xFF80_8080);
        dst.draw(&solid(1, 1, 0xFF80_FF00), Placement::at(0, 0), ColorTransform::IDENTITY, Blend::Multiply, None);
        dst.draw(&solid(1, 1, 0xFFA0_1000), Placement::at(1, 0), ColorTransform::IDENTITY, Blend::Add, None);
        assert_eq!(dst.pixels, vec![0xFF40_8000, 0xFFFF_9080]);
    }

    #[test]
    fn horizontal_scale_samples_nearest_and_clip_limits() {
        let mut src = Bitmap::new(2, 1);
        src.pixels = vec![0xFF11_1111, 0xFF22_2222];
        let mut dst = Bitmap::new(4, 1);
        dst.draw(&src, Placement { tx: 0.0, ty: 0, scale_x: 2.0 }, ColorTransform::IDENTITY, Blend::Normal, Some(Rect::new(1, 0, 2, 1)));
        assert_eq!(dst.pixels, vec![0, 0xFF11_1111, 0xFF22_2222, 0]);
    }

    #[test]
    fn mask_alpha_replaces_the_source_alpha() {
        let mut mask = Bitmap::new(1, 1);
        mask.pixels = vec![0xFF40_0000];
        let mut alpha = Bitmap::new(1, 1);
        alpha.alpha_from_red(&mask, Rect::new(0, 0, 1, 1));
        let mut out = Bitmap::new(1, 1);
        out.copy_with_alpha(&solid(1, 1, 0xFF12_3456), &alpha);
        assert_eq!(out.pixels, vec![0x4012_3456]);
    }
}
