use assets::image::Rgba;

const CHANNEL_MAX: f64 = 255.0;
const ZOOM: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blend {
    Normal,
    Multiply,
    HardLight,
    Overlay,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorMatrix(pub [f64; 20]);

impl ColorMatrix {
    const IDENTITY: [f64; 20] =
        [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

    pub fn at_strength(self, strength: f64) -> Self {
        let mut mixed = self.0;
        for (value, identity) in mixed.iter_mut().zip(Self::IDENTITY) {
            *value = *value * strength + identity * (1.0 - strength);
        }
        Self(mixed)
    }

    fn channel(&self, row: usize, px: [f64; 3]) -> u8 {
        let m = &self.0[row * 5..row * 5 + 5];
        clamp(px[0] * m[0] + px[1] * m[1] + px[2] * m[2] + CHANNEL_MAX * m[3] + m[4])
    }

    pub fn apply(&self, image: &mut Rgba) {
        for px in image.pixels.as_chunks_mut::<4>().0 {
            let source = [f64::from(px[0]), f64::from(px[1]), f64::from(px[2])];
            *px = [self.channel(0, source), self.channel(1, source), self.channel(2, source), u8::MAX];
        }
    }
}

fn clamp(value: f64) -> u8 {
    (value + 0.5).floor().clamp(0.0, CHANNEL_MAX) as u8
}

impl Blend {
    fn mix(self, below: f64, above: f64) -> f64 {
        match self {
            Self::Normal => above,
            Self::Multiply => below * above,
            Self::HardLight if above <= 0.5 => 2.0 * below * above,
            Self::HardLight => 1.0 - 2.0 * (1.0 - below) * (1.0 - above),
            Self::Overlay => Self::HardLight.mix(above, below),
        }
    }
}

pub fn draw_over(image: &mut Rgba, layer: &Rgba, blend: Blend, strength: f64) {
    let width = image.width.min(layer.width) as usize * 4;
    let rows = image.pixels.chunks_exact_mut(image.width as usize * 4).zip(layer.pixels.chunks_exact(layer.width as usize * 4));
    for (below, above) in rows {
        for (px, over) in below[..width].as_chunks_mut::<4>().0.iter_mut().zip(above[..width].as_chunks::<4>().0) {
            let alpha = f64::from(over[3]) / CHANNEL_MAX * strength;
            if alpha <= 0.0 {
                continue;
            }
            for (channel, &source) in px[..3].iter_mut().zip(&over[..3]) {
                let base = f64::from(*channel) / CHANNEL_MAX;
                let mixed = blend.mix(base, f64::from(source) / CHANNEL_MAX);
                *channel = clamp((base * (1.0 - alpha) + mixed * alpha) * CHANNEL_MAX);
            }
        }
    }
}

pub fn zoomed(image: &Rgba) -> Rgba {
    let (width, height) = (image.width, image.height);
    let mut pixels = Vec::with_capacity(image.pixels.len());
    for y in 0..height {
        let row = (y + height / ZOOM) / ZOOM * width;
        for x in 0..width {
            let at = ((row + (x + width / ZOOM) / ZOOM) * 4) as usize;
            pixels.extend_from_slice(&image.pixels[at..at + 4]);
        }
    }
    Rgba { width, height, pixels }
}

pub fn scaled(image: &Rgba, width: u32, height: u32) -> Rgba {
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    let sample = |position: u32, target: u32, source: u32| {
        let at = (f64::from(position) + 0.5) * f64::from(source) / f64::from(target) - 0.5;
        let first = at.floor().max(0.0);
        let low = (first as u32).min(source.saturating_sub(1));
        (low, (low + 1).min(source.saturating_sub(1)), (at - first).clamp(0.0, 1.0))
    };
    let texel = |x: u32, y: u32| &image.pixels[((y * image.width + x) * 4) as usize..][..4];
    for y in 0..height {
        let (y0, y1, fy) = sample(y, height, image.height);
        for x in 0..width {
            let (x0, x1, fx) = sample(x, width, image.width);
            let corners = [texel(x0, y0), texel(x1, y0), texel(x0, y1), texel(x1, y1)];
            for channel in 0..4 {
                let [a, b, c, d] = corners.map(|corner| f64::from(corner[channel]));
                let (top, bottom) = (a + (b - a) * fx, c + (d - c) * fx);
                pixels.push(clamp(top + (bottom - top) * fy));
            }
        }
    }
    Rgba { width, height, pixels }
}

pub fn filled(width: u32, height: u32, rgb: u32) -> Rgba {
    let [_, r, g, b] = rgb.to_be_bytes();
    Rgba { width, height, pixels: [r, g, b, u8::MAX].repeat((width * height) as usize) }
}

pub fn framed(image: &Rgba, size: u32, border: u32) -> Rgba {
    let inner = scaled(image, size - 2 * border, size - 2 * border);
    let mut out = filled(size, size, 0);
    for (y, line) in inner.pixels.chunks_exact(inner.width as usize * 4).enumerate() {
        let at = (((y as u32 + border) * size + border) * 4) as usize;
        out.pixels[at..at + line.len()].copy_from_slice(line);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(rgb: [u8; 3]) -> Rgba {
        Rgba { width: 1, height: 1, pixels: vec![rgb[0], rgb[1], rgb[2], 255] }
    }

    #[test]
    fn matrices_fade_to_the_original_image() {
        let grey = ColorMatrix([
            0.333, 0.333, 0.333, 0.0, 0.0, 0.333, 0.333, 0.333, 0.0, 0.0, 0.333, 0.333, 0.333, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0,
        ]);
        let mut image = pixel([90, 30, 60]);
        grey.at_strength(0.0).apply(&mut image);
        assert_eq!(image.pixels, [90, 30, 60, 255]);
        grey.at_strength(1.0).apply(&mut image);
        assert_eq!(image.pixels, [60, 60, 60, 255]);
    }

    #[test]
    fn layers_blend_like_canvas_compositing() {
        let blended = |blend, strength| {
            let mut image = pixel([100, 200, 50]);
            draw_over(&mut image, &pixel([128, 64, 255]), blend, strength);
            [image.pixels[0], image.pixels[1], image.pixels[2]]
        };
        assert_eq!(blended(Blend::Normal, 1.0), [128, 64, 255]);
        assert_eq!(blended(Blend::Multiply, 1.0), [50, 50, 50]);
        assert_eq!(blended(Blend::HardLight, 1.0), [101, 100, 255]);
        assert_eq!(blended(Blend::Overlay, 1.0), [100, 173, 100]);
        assert_eq!(blended(Blend::Normal, 0.5), [114, 132, 153]);
    }

    #[test]
    fn zoom_doubles_the_centre_and_scaling_keeps_flat_colours() {
        let pixels = (0..16u8).flat_map(|i| [i, 0, 0, 255]).collect();
        let image = zoomed(&Rgba { width: 4, height: 4, pixels });
        let reds: Vec<u8> = image.pixels.iter().step_by(4).copied().collect();
        assert_eq!(reds, [5, 5, 6, 6, 5, 5, 6, 6, 9, 9, 10, 10, 9, 9, 10, 10]);
        let flat = framed(&filled(320, 320, 0x10_20_30), 58, 1);
        assert_eq!(flat.pixels[..4], [0, 0, 0, 255]);
        assert_eq!(flat.pixels[((58 + 1) * 4)..((58 + 1) * 4 + 4)], [0x10, 0x20, 0x30, 255]);
    }
}
