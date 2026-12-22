use assets::image::Rgba;
use render::{DrawList, Quad, TexRect};

const TOP: [f64; 3] = [12.0, 90.0, 127.0];
const BOTTOM: [f64; 3] = [12.0, 58.0, 101.0];
const RATIOS: [f64; 2] = [127.0 / 255.0, 1.0];
const GRADIENT_HEIGHT: u32 = 50;
const OPAQUE: u8 = 255;

fn gradient(row: u32) -> [f64; 3] {
    let along = (f64::from(row) + 0.5) / f64::from(GRADIENT_HEIGHT);
    let t = ((along - RATIOS[0]) / (RATIOS[1] - RATIOS[0])).clamp(0.0, 1.0);
    std::array::from_fn(|channel| (TOP[channel] + (BOTTOM[channel] - TOP[channel]) * t).round())
}

fn packed(color: [f64; 3]) -> u32 {
    color.iter().fold(0, |rgb, channel| rgb << 8 | *channel as u32)
}

pub fn draw(out: &mut DrawList, white: TexRect, tile: Option<TexRect>, (width, height): (f32, f32)) {
    for row in 0..GRADIENT_HEIGHT {
        out.push(Quad::sprite(white, 0.0, row as f32, false).scaled(width, 1.0).tint(packed(gradient(row)), OPAQUE));
    }
    let top = GRADIENT_HEIGHT as f32;
    out.push(Quad::sprite(white, 0.0, top, false).scaled(width, (height - top).max(0.0)).tint(packed(BOTTOM), OPAQUE));
    if let Some(tile) = tile {
        let mut lines = Quad::sprite(tile, 0.0, 0.0, false).scaled(width, height);
        lines.repeat = [width / f32::from(tile.w), height / f32::from(tile.h)];
        out.push(lines);
    }
}

fn pixel(image: &Rgba, x: u32, y: u32) -> [f64; 4] {
    let at = ((y * image.width + x) * 4) as usize;
    std::array::from_fn(|channel| f64::from(image.pixels[at + channel]) / 255.0)
}

fn overlay(below: f64, above: f64) -> f64 {
    if below <= 0.5 { 2.0 * below * above } else { 1.0 - 2.0 * (1.0 - below) * (1.0 - above) }
}

pub fn overlaid(halo: &Rgba, tile: &Rgba, (left, top): (u32, u32)) -> Rgba {
    let mut pixels = Vec::with_capacity(halo.pixels.len());
    for y in 0..halo.height {
        for x in 0..halo.width {
            let light = pixel(halo, x, y);
            let alpha = light[3];
            if alpha == 0.0 {
                pixels.extend([0; 4]);
                continue;
            }
            let line = pixel(tile, (left + x) % tile.width, (top + y) % tile.height);
            let color = gradient(top + y);
            for channel in 0..3 {
                let below = color[channel] / 255.0 * (1.0 - line[3]) + line[channel];
                let blended = below * (1.0 - alpha) + overlay(below, light[channel] / alpha) * alpha;
                pixels.push((blended * 255.0).round() as u8);
            }
            pixels.push(OPAQUE);
        }
    }
    Rgba { width: halo.width, height: halo.height, pixels }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_gradient_ends_in_its_first_rows() {
        assert_eq!((packed(gradient(0)), packed(gradient(24))), (809_599, 809_599));
        assert_eq!((packed(gradient(50)), packed(gradient(400))), (801_381, 801_381));
    }

    #[test]
    fn an_overlay_keeps_what_is_under_clear_pixels() {
        let image = |pixels: Vec<u8>| Rgba { width: pixels.len() as u32 / 4, height: 1, pixels };
        let halo = image(vec![0, 0, 0, 0, 255, 255, 255, 255, 0, 0, 0, 255]);
        let clear = image(vec![0, 0, 0, 0]);
        let blended = overlaid(&halo, &clear, (0, 100)).pixels;
        assert_eq!(blended[..4], [0, 0, 0, 0]);
        assert_eq!(blended[4..8], [24, 116, 202, 255]);
        assert_eq!(blended[8..], [0, 0, 0, 255]);
    }
}
