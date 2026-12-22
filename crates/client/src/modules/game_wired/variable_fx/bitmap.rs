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

#[derive(Debug, Clone, Copy)]
struct Mix {
    mul: [f32; 4],
    blend: Blend,
    copies: bool,
}

impl Mix {
    fn new(transform: ColorTransform, blend: Blend) -> Self {
        Self { mul: transform.mul, blend, copies: blend == Blend::Normal && transform == ColorTransform::IDENTITY }
    }

    fn over(&self, dst: u32, pixel: u32) -> u32 {
        match pixel >> 24 {
            0 => dst,
            255 if self.copies => pixel,
            _ if self.copies && dst >> 24 == 0 => pixel,
            _ => self.blended(dst, pixel),
        }
    }

    fn blended(&self, dst: u32, pixel: u32) -> u32 {
        let part = |shift: u32, mul: f32| (channel(pixel, shift) * mul).clamp(0.0, 1.0);
        let [red, green, blue, alpha] = self.mul;
        composite(dst, [part(16, red), part(8, green), part(0, blue), part(24, alpha)], self.blend)
    }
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
        self.premultiplied(self.bounds())
    }

    pub fn premultiplied(&self, area: Rect) -> Rgba {
        let (left, right) = (area.x as usize, (area.x + area.w) as usize);
        let mut pixels = Vec::with_capacity((area.w * area.h * 4) as usize);
        for row in self.pixels.chunks_exact(self.width.max(1) as usize).skip(area.y as usize).take(area.h as usize) {
            for &p in &row[left..right] {
                let a = p >> 24;
                let pre = |shift: u32| (((p >> shift) & 255) * a + 127) / 255;
                pixels.extend_from_slice(&[pre(16) as u8, pre(8) as u8, pre(0) as u8, a as u8]);
            }
        }
        Rgba { width: area.w as u32, height: area.h as u32, pixels }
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
        let mix = Mix::new(transform, blend);
        for y in y0..y1 {
            let from = ((y - at.ty) * src.width) as usize;
            let source = &src.pixels[from..from + src.width as usize];
            let row = (y * self.width) as usize;
            let target = &mut self.pixels[row..row + self.width as usize];
            if at.scale_x == 1.0 && at.tx.fract() == 0.0 {
                let shift = at.tx as i32;
                let (first, last) = (x0.max(shift), x1.min(shift + src.width));
                if first < last {
                    let pairs = target[first as usize..last as usize].iter_mut().zip(&source[(first - shift) as usize..]);
                    pairs.for_each(|(dst, &pixel)| *dst = mix.over(*dst, pixel));
                }
                continue;
            }
            for x in x0..x1 {
                let sx = ((x as f32 + 0.5 - at.tx) / at.scale_x).floor() as i32;
                if sx >= 0 && sx < src.width {
                    let dst = &mut target[x as usize];
                    *dst = mix.over(*dst, source[sx as usize]);
                }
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
    fn copied_pixels_equal_the_blended_ones() {
        let mix = Mix::new(ColorTransform::IDENTITY, Blend::Normal);
        for alpha in 0..=255u32 {
            for value in 0..=255u32 {
                let pixel = alpha << 24 | value << 16 | (255 - value) << 8 | value ^ 0x55;
                for dst in [0, 0x00FF_FFFF, 0x4012_3456, 0xFF80_FF01] {
                    assert_eq!(mix.over(dst, pixel), mix.blended(dst, pixel), "{pixel:08x} over {dst:08x}");
                }
            }
        }
    }

    #[test]
    fn whole_pixel_placements_equal_the_sampled_ones() {
        let mut src = Bitmap::new(7, 3);
        src.pixels.iter_mut().zip(1u32..).for_each(|(p, i)| *p = i.wrapping_mul(0x9E37_79B9));
        for (x, y) in [(-9, 0), (-3, -1), (0, 0), (2, 1), (5, 2), (12, 0)] {
            let clip = Some(Rect::new(1, 0, 6, 3));
            let mut dst = solid(9, 4, 0x8040_2010);
            let mut expected = dst.clone();
            dst.draw(&src, Placement::at(x, y), ColorTransform::alpha(0.5), Blend::Normal, clip);
            for (py, px) in (0..3).flat_map(|py| (1..7).map(move |px| (py, px))) {
                let at = (py * 9 + px) as usize;
                let inside = (0..7).contains(&(px - x)) && (0..3).contains(&(py - y));
                if inside {
                    let mix = Mix::new(ColorTransform::alpha(0.5), Blend::Normal);
                    expected.pixels[at] = mix.blended(expected.pixels[at], src.get(px - x, py - y));
                }
            }
            assert_eq!(dst, expected, "placed at {x},{y}");
        }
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
