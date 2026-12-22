use assets::image::Rgba;
use render::Quad;

use crate::engine::assets::AssetStore;
use crate::imaging::canvas::Canvas;

const COLOR: [f64; 3] = [15.0, 16.0, 32.0];

fn ramp(width: i32, from: f64, to: f64) -> Rgba {
    let mut pixels = Vec::with_capacity(width as usize * 4);
    for x in 0..width {
        let t = if width <= 1 { 0.0 } else { f64::from(x) / f64::from(width - 1) };
        let alpha = ((from + (to - from) * t) * 255.0).round();
        pixels.extend(COLOR.map(|channel| (channel * alpha / 255.0).round() as u8));
        pixels.push(alpha as u8);
    }
    Rgba { width: width as u32, height: 1, pixels }
}

pub struct Shade {
    canvas: Canvas,
    alphas: (f64, f64),
    size: (i32, i32),
    drawn: Option<i32>,
    quad: Vec<Quad>,
}

impl Shade {
    pub fn new(name: &str, alphas: (f64, f64)) -> Self {
        Self { canvas: Canvas::new(name), alphas, size: (1, 1), drawn: None, quad: Vec::new() }
    }

    pub fn resize(&mut self, width: i32, height: i32) {
        self.size = (width.max(1), height);
    }

    pub fn draw(&mut self, assets: &mut AssetStore) {
        let (width, height) = self.size;
        if self.drawn != Some(width) || self.canvas.is_lost(assets) {
            self.canvas.show(assets, ramp(width, self.alphas.0, self.alphas.1));
            self.drawn = Some(width);
        }
        self.quad.clear();
        self.quad.extend(self.canvas.quad(assets).map(|quad| quad.scaled(width as f32, height as f32)));
    }

    pub fn quads(&self) -> &[Quad] {
        &self.quad
    }

    pub fn clear(&mut self, assets: &mut AssetStore) {
        self.canvas.clear(assets);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shade_fades_from_one_side_to_the_other() {
        let image = ramp(3, 0.6, 0.2);
        let alphas: Vec<u8> = image.pixels.iter().skip(3).step_by(4).copied().collect();
        assert_eq!(alphas, [153, 102, 51]);
        assert_eq!((image.width, image.height, ramp(1, 0.6, 0.2).pixels[3]), (3, 1, 153));
    }
}
