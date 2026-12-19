use render::{DrawList, Quad, TexRect};

pub type Area = (f32, f32, f32, f32);

pub fn rect(out: &mut DrawList, white: TexRect, (x, y, w, h): Area, color: u32, alpha: u8) {
    if w > 0.0 && h > 0.0 && alpha > 0 {
        out.push(Quad::sprite(white, x, y, false).scaled(w, h).tint(color, alpha));
    }
}

pub fn corner_insets(radius: u16) -> impl Iterator<Item = f32> {
    let r = f32::from(radius);
    (0..radius).map(move |row| {
        let dy = r - f32::from(row) - 0.5;
        (r - (r * r - dy * dy).max(0.0).sqrt()).round()
    })
}

pub fn rounded(out: &mut DrawList, white: TexRect, (x, y, w, h): Area, radius: u16, color: u32, alpha: u8) {
    let radius = radius.min((w.min(h) / 2.0).floor().max(0.0) as u16);
    let r = f32::from(radius);
    for (row, inset) in corner_insets(radius).enumerate() {
        let row = row as f32;
        rect(out, white, (x + inset, y + row, w - inset * 2.0, 1.0), color, alpha);
        rect(out, white, (x + inset, y + h - 1.0 - row, w - inset * 2.0, 1.0), color, alpha);
    }
    rect(out, white, (x, y + r, w, h - r * 2.0), color, alpha);
}

pub fn outline(out: &mut DrawList, white: TexRect, (x, y, w, h): Area, thickness: f32, color: u32, alpha: u8) {
    rect(out, white, (x, y, w, thickness), color, alpha);
    rect(out, white, (x, y + h - thickness, w, thickness), color, alpha);
    rect(out, white, (x, y + thickness, thickness, h - thickness * 2.0), color, alpha);
    rect(out, white, (x + w - thickness, y + thickness, thickness, h - thickness * 2.0), color, alpha);
}

pub fn bands(height: u32, top: u32, bottom: u32) -> Vec<(f32, f32, u32)> {
    let channel = |c: u32, shift: u32| ((c >> shift) & 255) as f64;
    let mut out: Vec<(f32, f32, u32)> = Vec::new();
    for row in 0..height {
        let t = if height <= 1 { 0.0 } else { row as f64 / (height - 1) as f64 };
        let mix = |shift: u32| (channel(top, shift) + (channel(bottom, shift) - channel(top, shift)) * t + 0.5).floor() as u32;
        let colour = (mix(16) << 16) | (mix(8) << 8) | mix(0);
        match out.last_mut() {
            Some(band) if band.2 == colour => band.1 += 1.0,
            _ => out.push((row as f32, 1.0, colour)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHITE: TexRect = TexRect { page: 0, x: 0, y: 0, w: 1, h: 1 };

    #[test]
    fn corners_narrow_towards_the_edge_in_whole_pixels() {
        let insets: Vec<f32> = corner_insets(8).collect();
        assert_eq!(insets.len(), 8);
        assert!(insets.windows(2).all(|p| p[0] >= p[1]));
        assert!(insets.iter().all(|i| i.fract() == 0.0));
        assert_eq!(insets.last().copied(), Some(0.0));
        assert!(insets[0] > 2.0);
    }

    #[test]
    fn a_rounded_shape_stays_inside_its_rectangle_and_fits_thin_bars() {
        let mut out = DrawList::default();
        rounded(&mut out, WHITE, (10.0, 20.0, 100.0, 6.0), 8, 0, 255);
        assert!(!out.quads.is_empty());
        assert!(out.quads.iter().all(|q| q.origin[0] >= 10.0 && q.origin[1] >= 20.0 && q.origin[1] + q.axis_y[1] <= 26.0));
        assert!(out.quads.iter().all(|q| q.origin[0] + q.axis_x[0] <= 110.0));
    }

    #[test]
    fn the_gradient_runs_from_top_to_bottom_colour_in_merged_bands() {
        let b = bands(720, 809599, 801381);
        assert_eq!((b[0].0, b[0].2), (0.0, 809599));
        assert_eq!(b.last().unwrap().2, 801381);
        assert_eq!(b.iter().map(|band| band.1).sum::<f32>(), 720.0);
        assert!(b.len() < 64);
    }
}
