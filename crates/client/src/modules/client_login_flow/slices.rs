use render::{DrawList, Quad, TexRect};

pub struct NineSplit {
    pub widths: [u16; 3],
    pub heights: [u16; 3],
}

impl NineSplit {
    pub fn draw(&self, out: &mut DrawList, tex: TexRect, x: f32, y: f32, w: f32, h: f32) {
        let [w0, _, w2] = self.widths.map(f32::from);
        let [h0, _, h2] = self.heights.map(f32::from);
        draw(out, tex, self.widths, self.heights, [w0, w - w0 - w2, w2], [h0, h - h0 - h2, h2], x, y);
    }
}

pub struct Scale9 {
    pub left: u16,
    pub top: u16,
    pub width: u16,
    pub height: u16,
}

fn shrink(near: f32, far: f32, size: f32) -> (f32, f32) {
    if near + far <= size {
        return (near, far);
    }
    let near = (near * (size / (near + far).max(1.0)) + 0.5).floor();
    (near, (size - near).max(0.0))
}

impl Scale9 {
    pub fn draw(&self, out: &mut DrawList, tex: TexRect, x: f32, y: f32, w: f32, h: f32) {
        let (w, h) = ((w + 0.5).floor().max(1.0), (h + 0.5).floor().max(1.0));
        let left = self.left.min(tex.w);
        let top = self.top.min(tex.h);
        let right = tex.w.saturating_sub(self.left + self.width);
        let bottom = tex.h.saturating_sub(self.top + self.height);
        let cols = [left, tex.w.saturating_sub(left + right), right];
        let rows = [top, tex.h.saturating_sub(top + bottom), bottom];
        let (l, r) = shrink(left as f32, right as f32, w);
        let (t, b) = shrink(top as f32, bottom as f32, h);
        draw(out, tex, cols, rows, [l, (w - l - r).max(0.0), r], [t, (h - t - b).max(0.0), b], x, y);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw(out: &mut DrawList, tex: TexRect, cols: [u16; 3], rows: [u16; 3], dw: [f32; 3], dh: [f32; 3], x: f32, y: f32) {
    let (mut sx, mut dx) = (0u16, x);
    for i in 0..3 {
        let (mut sy, mut dy) = (0u16, y);
        for j in 0..3 {
            if cols[i] > 0
                && rows[j] > 0
                && dw[i] >= 1.0
                && dh[j] >= 1.0
                && let Some(part) = tex.sub(sx, sy, cols[i], rows[j])
            {
                out.push(Quad::sprite(part, dx, dy, false).scaled(dw[i], dh[j]));
            }
            sy += rows[j];
            dy += dh[j].max(0.0);
        }
        sx += cols[i];
        dx += dw[i].max(0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tex(w: u16, h: u16) -> TexRect {
        TexRect { page: 0, x: 0, y: 0, w, h }
    }

    #[test]
    fn nine_split_keeps_corners_and_stretches_the_middle() {
        let mut out = DrawList::default();
        NineSplit { widths: [10, 310, 10], heights: [5, 21, 5] }.draw(&mut out, tex(330, 31), 0.0, 0.0, 640.0, 31.0);
        assert_eq!(out.quads.len(), 9);
        let centre = out.quads[4];
        assert_eq!((centre.origin, centre.axis_x[0], centre.axis_y[1]), ([10.0, 5.0], 620.0, 21.0));
        assert_eq!((centre.tex.x, centre.tex.y, centre.tex.w, centre.tex.h), (10, 5, 310, 21));
    }

    #[test]
    fn scale9_uses_the_grid_rectangle_and_shrinks_tight_borders() {
        let mut out = DrawList::default();
        Scale9 { left: 8, top: 10, width: 6, height: 4 }.draw(&mut out, tex(24, 24), 0.0, 0.0, 100.0, 40.0);
        let right = out.quads[6];
        assert_eq!((right.origin, right.tex.x, right.tex.w), ([90.0, 0.0], 14, 10));
        assert_eq!(shrink(10.0, 10.0, 10.0), (5.0, 5.0));
    }
}
