use super::bitmap::{Bitmap, Blend, ColorTransform, Placement, Rect};

pub struct Composer<'a> {
    target: &'a mut Bitmap,
}

fn clamp_opacity(opacity: i32) -> i32 {
    opacity.clamp(0, 255)
}

pub fn alpha_transform(opacity: i32) -> ColorTransform {
    let o = clamp_opacity(opacity);
    if o >= 255 { ColorTransform::IDENTITY } else { ColorTransform::alpha(o as f32 / 255.0) }
}

pub fn tint_transform(argb: u32, opacity: i32) -> ColorTransform {
    let o = clamp_opacity(opacity) as f32;
    let c = |shift: u32| ((argb >> shift) & 255) as f32 / 255.0;
    ColorTransform { mul: [c(16), c(8), c(0), ((argb >> 24) & 255) as f32 * o / 65025.0] }
}

pub fn rgb_transform(rgb: u32) -> ColorTransform {
    let c = |shift: u32| ((rgb >> shift) & 255) as f32 / 255.0;
    ColorTransform { mul: [c(16), c(8), c(0), 1.0] }
}

fn with_opacity(base: Option<ColorTransform>, opacity: i32) -> ColorTransform {
    match base {
        None => alpha_transform(opacity),
        Some(t) => ColorTransform { mul: [t.mul[0], t.mul[1], t.mul[2], t.mul[3] * clamp_opacity(opacity) as f32 / 255.0] },
    }
}

impl<'a> Composer<'a> {
    pub fn new(target: &'a mut Bitmap) -> Self {
        Self { target }
    }

    fn target_bounds(&self, x: i32, y: i32, w: i32, h: i32, clip: Option<Rect>) -> Rect {
        let mut left = x.max(0);
        let mut top = y.max(0);
        let mut right = self.target.width.min(x + w.max(0));
        let mut bottom = self.target.height.min(y + h.max(0));
        if let Some(c) = clip {
            left = left.max(c.x);
            top = top.max(c.y);
            right = right.min(c.x + c.w.max(0));
            bottom = bottom.min(c.y + c.h.max(0));
        }
        Rect::new(left, top, right.max(left) - left, bottom.max(top) - top)
    }

    pub fn clear(&mut self) {
        let bounds = self.target.bounds();
        self.target.fill(bounds, 0);
    }

    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, argb: u32) {
        let b = self.target_bounds(x, y, w, h, None);
        if !b.is_empty() {
            self.target.fill(b, argb);
        }
    }

    pub fn draw_layer(&mut self, src: &Bitmap, x: i32, y: i32, blend: Blend, opacity: i32, clip: Option<Rect>) {
        let o = clamp_opacity(opacity);
        if o <= 0 || clip.is_some_and(|c| c.is_empty()) {
            return;
        }
        self.target.draw(src, Placement::at(x, y), alpha_transform(o), blend, clip);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_tinted_layer(&mut self, src: &Bitmap, x: i32, y: i32, argb: u32, blend: Blend, opacity: i32, clip: Option<Rect>) {
        self.target.draw(src, Placement::at(x, y), tint_transform(argb, opacity), blend, clip);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_masked_layer(
        &mut self,
        src: &Bitmap,
        mask: &Bitmap,
        x: i32,
        y: i32,
        mask_x: i32,
        mask_y: i32,
        blend: Blend,
        opacity: i32,
        clip: Option<Rect>,
    ) {
        let l = self.target_bounds(x, y, src.width, src.height, clip);
        let left = l.x.max(mask_x);
        let top = l.y.max(mask_y);
        let right = (l.x + l.w).min(mask_x + mask.width);
        let bottom = (l.y + l.h).min(mask_y + mask.height);
        let (w, h) = (right - left, bottom - top);
        if w <= 0 || h <= 0 {
            return;
        }
        let mut drawn = Bitmap::new(w, h);
        drawn.draw(src, Placement::at(x - left, y - top), ColorTransform::IDENTITY, Blend::Normal, Some(Rect::new(0, 0, w, h)));
        let mut alpha = Bitmap::new(w, h);
        alpha.alpha_from_red(mask, Rect::new(left - mask_x, top - mask_y, w, h));
        let mut masked = Bitmap::new(w, h);
        masked.copy_with_alpha(&drawn, &alpha);
        self.draw_layer(&masked, left, top, blend, opacity, None);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_three_slice(
        &mut self,
        src: &Bitmap,
        left: i32,
        right: i32,
        width: i32,
        x: i32,
        y: i32,
        blend: Blend,
        opacity: i32,
        clip: Option<Rect>,
        tint: Option<u32>,
    ) {
        let b = left.max(0);
        let r = right.max(0);
        let u = width.max(0);
        let p = (src.width - b - r).max(0);
        let m = (u - b - r).max(0);
        let t = match tint {
            Some(argb) => tint_transform(argb, opacity),
            None => alpha_transform(opacity),
        };
        self.draw_region(src, 0, 0, b.min(u), src.height, x, y, blend, clip, t);
        if p > 0 && m > 0 {
            self.draw_scaled(src, b, p, src.height, x + b, y, m, blend, clip, t);
        }
        let w = r.min((u - b - m).max(0));
        if w > 0 {
            self.draw_region(src, src.width - w, 0, w, src.height, x + u - w, y, blend, clip, t);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_repeated_three_slice(
        &mut self,
        src: &Bitmap,
        left: i32,
        right: i32,
        width: i32,
        x: i32,
        y: i32,
        blend: Blend,
        opacity: i32,
        clip: Option<Rect>,
    ) {
        let l = left.max(0);
        let b = right.max(0);
        let w = width.max(0);
        let u = (src.width - l - b).max(0);
        let p = (w - l - b).max(0);
        self.draw_source_region(src, 0, 0, l.min(w), src.height, x, y, blend, opacity, clip, None);
        if u > 0 && p > 0 {
            self.draw_tiled_chunk(src, Rect::new(l, 0, u, src.height), x + l, y, p, src.height, blend, opacity, clip);
        }
        let m = b.min((w - l - p).max(0));
        if m > 0 {
            self.draw_source_region(src, src.width - m, 0, m, src.height, x + w - m, y, blend, opacity, clip, None);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_tiled_chunk(
        &mut self,
        src: &Bitmap,
        chunk: Rect,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        blend: Blend,
        opacity: i32,
        clip: Option<Rect>,
    ) {
        let (cw, ch) = (chunk.w.max(0), chunk.h.max(0));
        let v = self.target_bounds(x, y, w.max(0), h.max(0), clip);
        if cw <= 0 || ch <= 0 || v.is_empty() {
            return;
        }
        let start_x = x + (v.x - x).div_euclid(cw) * cw;
        let start_y = y + (v.y - y).div_euclid(ch) * ch;
        let mut ty = start_y;
        while ty < v.y + v.h {
            let mut tx = start_x;
            while tx < v.x + v.w {
                self.draw_source_region(src, chunk.x, chunk.y, cw, ch, tx, ty, blend, opacity, Some(v), None);
                tx += cw;
            }
            ty += ch;
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_source_region(
        &mut self,
        src: &Bitmap,
        sx: i32,
        sy: i32,
        sw: i32,
        sh: i32,
        dx: i32,
        dy: i32,
        blend: Blend,
        opacity: i32,
        clip: Option<Rect>,
        base: Option<ColorTransform>,
    ) {
        self.draw_region(src, sx, sy, sw, sh, dx, dy, blend, clip, with_opacity(base, opacity));
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_region(
        &mut self,
        src: &Bitmap,
        sx: i32,
        sy: i32,
        sw: i32,
        sh: i32,
        dx: i32,
        dy: i32,
        blend: Blend,
        clip: Option<Rect>,
        t: ColorTransform,
    ) {
        let m = self.target_bounds(dx, dy, sw, sh, clip);
        if m.is_empty() || sw <= 0 || sh <= 0 {
            return;
        }
        self.target.draw(src, Placement::at(dx - sx, dy - sy), t, blend, Some(m));
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_scaled(
        &mut self,
        src: &Bitmap,
        sx: i32,
        sw: i32,
        h: i32,
        dx: i32,
        dy: i32,
        dw: i32,
        blend: Blend,
        clip: Option<Rect>,
        t: ColorTransform,
    ) {
        let scale = if sw <= 0 { 1.0 } else { dw as f32 / sw as f32 };
        let c = self.target_bounds(dx, dy, dw, h, clip);
        if c.is_empty() || sw <= 0 || h <= 0 || dw <= 0 {
            return;
        }
        self.target.draw(src, Placement { tx: dx as f32 - sx as f32 * scale, ty: dy, scale_x: scale }, t, blend, Some(c));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strip(values: &[u32]) -> Bitmap {
        Bitmap { width: values.len() as i32, height: 1, pixels: values.to_vec() }
    }

    #[test]
    fn three_slice_keeps_caps_and_stretches_the_middle() {
        let src = strip(&[0xFF00_0001, 0xFF00_0002, 0xFF00_0003]);
        let mut out = Bitmap::new(6, 1);
        Composer::new(&mut out).draw_three_slice(&src, 1, 1, 5, 1, 0, Blend::Normal, 255, None, None);
        assert_eq!(out.pixels, vec![0, 0xFF00_0001, 0xFF00_0002, 0xFF00_0002, 0xFF00_0002, 0xFF00_0003]);
    }

    #[test]
    fn tiled_chunks_repeat_inside_the_clip() {
        let src = strip(&[0xFF00_0001, 0xFF00_0002]);
        let mut out = Bitmap::new(6, 1);
        Composer::new(&mut out).draw_tiled_chunk(&src, Rect::new(0, 0, 2, 1), 0, 0, 6, 1, Blend::Normal, 255, Some(Rect::new(1, 0, 4, 1)));
        assert_eq!(out.pixels, vec![0, 0xFF00_0002, 0xFF00_0001, 0xFF00_0002, 0xFF00_0001, 0]);
    }

    #[test]
    fn tint_multiplies_rgb_and_scales_alpha() {
        let t = tint_transform(0x80FF_0000, 255);
        assert_eq!(t.mul[0], 1.0);
        assert_eq!(t.mul[1], 0.0);
        assert!((t.mul[3] - 128.0 / 255.0).abs() < 1e-6);
    }
}
