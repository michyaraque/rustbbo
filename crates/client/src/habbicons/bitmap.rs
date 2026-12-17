use assets::image::Rgba;

pub const OUTLINE_THICKNESS: u32 = 2;
pub const COLLECTION_OUTLINE_SIZE: u32 = 2;
pub const SHADOW_PADDING: u32 = 5;
const SHADOW_OFFSET: (u32, u32) = (6, 7);
const SHADOW_ALPHA: f64 = 0.55;
const SHADOW_BLUR: usize = 6;
const SHADOW_QUALITY: usize = 2;
const DIM_MULTIPLIER: f64 = 0.35;
const DIM_ALPHA: f64 = 0.65;
const DIM_OFFSETS: [f64; 3] = [90.0, 85.0, 80.0];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Frame {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

fn blank(width: u32, height: u32) -> Rgba {
    Rgba { width, height, pixels: vec![0; (width * height * 4) as usize] }
}

fn within(sheet: &Rgba, x: i32, y: i32, w: i32, h: i32) -> bool {
    x >= 0 && y >= 0 && w > 0 && h > 0 && x + w <= sheet.width as i32 && y + h <= sheet.height as i32
}

pub fn extract(sheet: &Rgba, frame: Frame) -> Option<Rgba> {
    let flipped_y = sheet.height as i32 - frame.y - frame.h;
    let y = if within(sheet, frame.x, flipped_y, frame.w, frame.h) {
        flipped_y
    } else if within(sheet, frame.x, frame.y, frame.w, frame.h) {
        frame.y
    } else {
        return None;
    };
    let (w, h) = (frame.w as u32, frame.h as u32);
    let mut out = blank(w, h);
    let row = (w * 4) as usize;
    for r in 0..h as usize {
        let from = ((y as usize + r) * sheet.width as usize + frame.x as usize) * 4;
        out.pixels[r * row..(r + 1) * row].copy_from_slice(&sheet.pixels[from..from + row]);
    }
    Some(out)
}

pub fn mirrored(src: &Rgba) -> Rgba {
    let mut out = blank(src.width, src.height);
    let w = src.width as usize;
    for y in 0..src.height as usize {
        for x in 0..w {
            let (from, to) = ((y * w + x) * 4, (y * w + (w - 1 - x)) * 4);
            out.pixels[to..to + 4].copy_from_slice(&src.pixels[from..from + 4]);
        }
    }
    out
}

pub fn half(src: &Rgba) -> Rgba {
    let (sw, sh) = (src.width as usize, src.height as usize);
    let (dw, dh) = (((sw as f64) * 0.5).round() as usize, ((sh as f64) * 0.5).round() as usize);
    let mut out = blank(dw as u32, dh as u32);
    if sw == 0 || sh == 0 || dw == 0 || dh == 0 {
        return out;
    }
    let premultiplied: Vec<[f64; 4]> = src
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| {
            let a = p[3] as f64 / 255.0;
            [p[0] as f64 * a, p[1] as f64 * a, p[2] as f64 * a, p[3] as f64]
        })
        .collect();
    let (scale_x, scale_y) = (sw as f64 / dw as f64, sh as f64 / dh as f64);
    for y in 0..dh {
        let fy = ((y as f64 + 0.5) * scale_y - 0.5).max(0.0);
        let (y0, ty) = (fy.floor() as usize, fy.fract());
        let y1 = (y0 + 1).min(sh - 1);
        let y0 = y0.min(sh - 1);
        for x in 0..dw {
            let fx = ((x as f64 + 0.5) * scale_x - 0.5).max(0.0);
            let (x0, tx) = (fx.floor() as usize, fx.fract());
            let x1 = (x0 + 1).min(sw - 1);
            let x0 = x0.min(sw - 1);
            let mut acc = [0.0; 4];
            for (px, py, weight) in [(x0, y0, (1.0 - tx) * (1.0 - ty)), (x1, y0, tx * (1.0 - ty)), (x0, y1, (1.0 - tx) * ty), (x1, y1, tx * ty)] {
                let p = premultiplied[py * sw + px];
                for c in 0..4 {
                    acc[c] += p[c] * weight;
                }
            }
            let at = (y * dw + x) * 4;
            let alpha = acc[3].round().clamp(0.0, 255.0);
            out.pixels[at + 3] = alpha as u8;
            if alpha > 0.0 {
                for c in 0..3 {
                    out.pixels[at + c] = (acc[c] * 255.0 / acc[3]).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
    out
}

fn dilated_alpha(src: &Rgba, thickness: u32) -> Vec<f64> {
    let t = thickness as i32;
    let (w, h) = (src.width as i32 + 2 * t, src.height as i32 + 2 * t);
    let mut alpha = vec![0.0f64; (w * h) as usize];
    for dy in -t..=t {
        for dx in -t..=t {
            if dx == 0 && dy == 0 {
                continue;
            }
            for sy in 0..src.height as i32 {
                for sx in 0..src.width as i32 {
                    let a = src.pixels[((sy * src.width as i32 + sx) * 4 + 3) as usize] as f64 / 255.0;
                    if a <= 0.0 {
                        continue;
                    }
                    let at = ((sy + t + dy) * w + sx + t + dx) as usize;
                    alpha[at] = a + alpha[at] * (1.0 - a);
                }
            }
        }
    }
    alpha
}

fn silhouette(width: u32, height: u32, alpha: &[f64], rgb: [u8; 3]) -> Rgba {
    let mut out = blank(width, height);
    for (i, a) in alpha.iter().enumerate() {
        let a = (a * 255.0).round().clamp(0.0, 255.0) as u8;
        if a > 0 {
            out.pixels[i * 4..i * 4 + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], a]);
        }
    }
    out
}

pub fn outline(src: &Rgba) -> Rgba {
    let t = OUTLINE_THICKNESS;
    silhouette(src.width + 2 * t, src.height + 2 * t, &dilated_alpha(src, t), [255; 3])
}

pub fn outlined(src: &Rgba) -> Rgba {
    let t = COLLECTION_OUTLINE_SIZE;
    let mut out = silhouette(src.width + 2 * t, src.height + 2 * t, &dilated_alpha(src, t), [255; 3]);
    let w = out.width as usize;
    for y in 0..src.height as usize {
        for x in 0..src.width as usize {
            let from = (y * src.width as usize + x) * 4;
            let to = ((y + t as usize) * w + x + t as usize) * 4;
            let s = &src.pixels[from..from + 4];
            let d = &mut out.pixels[to..to + 4];
            over(d, s);
        }
    }
    out
}

fn over(dst: &mut [u8], src: &[u8]) {
    let sa = src[3] as f64 / 255.0;
    if sa <= 0.0 {
        return;
    }
    let da = dst[3] as f64 / 255.0;
    let oa = sa + da * (1.0 - sa);
    for c in 0..3 {
        dst[c] = ((src[c] as f64 * sa + dst[c] as f64 * da * (1.0 - sa)) / oa).round().clamp(0.0, 255.0) as u8;
    }
    dst[3] = (oa * 255.0).round().clamp(0.0, 255.0) as u8;
}

fn box_blur_pass(input: &[u8], output: &mut [u8], length: usize, lines: usize, along: usize, across: usize, size: usize) {
    let d = (size as f64 - 1.0) / 2.0;
    let c = d.ceil() as i64;
    let f = ((d - c as f64 + 1.0) * 255.0).floor() / 255.0;
    for line in 0..lines {
        for channel in 0..4 {
            let base = line * across + channel;
            let sample = |m: i64| input[base + m.clamp(0, length as i64 - 1) as usize * along] as f64;
            let mut p = 0.0;
            for m in 1 - c..c {
                p += sample(m);
            }
            for m in 0..length as i64 {
                let v = sample(m + c);
                let w = p + f * (sample(m - c) + v);
                output[base + m as usize * along] = (w / size as f64 + 1e-5).floor().clamp(0.0, 255.0) as u8;
                p += v - sample(m - c + 1);
            }
        }
    }
}

pub fn shadow(outline: &Rgba) -> Rgba {
    let p = SHADOW_PADDING;
    let (w, h) = (outline.width + 2 * p, outline.height + 2 * p);
    let mut a = vec![0u8; (w * h * 4) as usize];
    for y in 0..outline.height {
        for x in 0..outline.width {
            let (tx, ty) = (x + SHADOW_OFFSET.0, y + SHADOW_OFFSET.1);
            if tx >= w || ty >= h {
                continue;
            }
            let alpha = outline.pixels[((y * outline.width + x) * 4 + 3) as usize] as f64;
            a[((ty * w + tx) * 4 + 3) as usize] = (alpha * SHADOW_ALPHA).round().clamp(0.0, 255.0) as u8;
        }
    }
    let (wu, hu) = (w as usize, h as usize);
    let mut b = vec![0u8; a.len()];
    for _ in 0..SHADOW_QUALITY {
        box_blur_pass(&a, &mut b, wu, hu, 4, wu * 4, SHADOW_BLUR);
        std::mem::swap(&mut a, &mut b);
        box_blur_pass(&a, &mut b, hu, wu, wu * 4, 4, SHADOW_BLUR);
        std::mem::swap(&mut a, &mut b);
    }
    for px in a.as_chunks_mut::<4>().0 {
        px[0] = 0;
        px[1] = 0;
        px[2] = 0;
    }
    Rgba { width: w, height: h, pixels: a }
}

pub fn dimmed(src: &Rgba) -> Rgba {
    let mut out = Rgba { width: src.width, height: src.height, pixels: src.pixels.clone() };
    for px in out.pixels.as_chunks_mut::<4>().0 {
        for c in 0..3 {
            px[c] = (px[c] as f64 * DIM_MULTIPLIER + DIM_OFFSETS[c]).round().clamp(0.0, 255.0) as u8;
        }
        px[3] = (px[3] as f64 * DIM_ALPHA).round().clamp(0.0, 255.0) as u8;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dot(w: u32, h: u32, at: (u32, u32)) -> Rgba {
        let mut img = blank(w, h);
        let i = ((at.1 * w + at.0) * 4) as usize;
        img.pixels[i..i + 4].copy_from_slice(&[10, 20, 30, 255]);
        img
    }

    #[test]
    fn frames_read_bottom_origin_rows_first() {
        let mut sheet = blank(2, 4);
        sheet.pixels[(3 * 2) * 4] = 7;
        let frame = extract(&sheet, Frame { x: 0, y: 0, w: 1, h: 1 }).unwrap();
        assert_eq!(frame.pixels[0], 7);
        assert!(extract(&sheet, Frame { x: 1, y: 0, w: 2, h: 1 }).is_none());
    }

    #[test]
    fn halving_an_even_bitmap_averages_two_by_two_blocks() {
        let mut img = blank(2, 2);
        img.pixels[..4].copy_from_slice(&[200, 0, 0, 255]);
        let small = half(&img);
        assert_eq!((small.width, small.height), (1, 1));
        assert_eq!(small.pixels, vec![200, 0, 0, 64]);
    }

    #[test]
    fn outline_rings_the_shape_without_its_centre_offset() {
        let ring = outline(&dot(1, 1, (0, 0)));
        assert_eq!((ring.width, ring.height), (5, 5));
        assert_eq!(&ring.pixels[..4], &[255, 255, 255, 255]);
        let centre = ((2 * 5 + 2) * 4) as usize;
        assert_eq!(ring.pixels[centre + 3], 0);
        let collection = outlined(&dot(1, 1, (0, 0)));
        assert_eq!(&collection.pixels[centre..centre + 4], &[10, 20, 30, 255]);
    }

    #[test]
    fn shadow_is_black_padded_and_spread() {
        let shade = shadow(&outline(&dot(1, 1, (0, 0))));
        assert_eq!((shade.width, shade.height), (15, 15));
        assert!(shade.pixels.chunks(4).all(|p| p[..3] == [0, 0, 0]));
        let peak = shade.pixels.chunks(4).map(|p| p[3]).max().unwrap();
        assert!(peak > 0 && peak < 141);
    }

    #[test]
    fn dimming_follows_the_not_owned_transform() {
        let dim = dimmed(&dot(1, 1, (0, 0)));
        assert_eq!(dim.pixels, vec![94, 92, 91, 166]);
        let flip = mirrored(&dot(2, 1, (0, 0)));
        assert_eq!(flip.pixels[7], 255);
    }
}
