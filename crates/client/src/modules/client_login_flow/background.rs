use assets::gamedata::Variables;
use render::{DrawList, Quad, TexRect};

use super::prelude::{LOGO, TILE};
use crate::engine::assets::AssetStore;

const TOP: u32 = 809599;
const BOTTOM: u32 = 801381;
const FADE_SECONDS: f64 = 1.2;
const LOGO_AT: f32 = 40.0;
const OVERHANG: f32 = 50.0;
const RIGHT_MIN_X: f32 = 400.0;
const LEFT: Side = Side { uri: "landing.view.background_left.uri", key: "login_flow_background_left" };
const RIGHT: Side = Side { uri: "landing.view.background_right.uri", key: "login_flow_background_right" };

struct Side {
    uri: &'static str,
    key: &'static str,
}

#[derive(Default)]
struct Picture {
    url: Option<String>,
    since: Option<f64>,
}

impl Picture {
    fn texture(&mut self, assets: &mut AssetStore, key: &str, now: f64) -> Option<(TexRect, u8)> {
        let url = self.url.clone()?;
        let tex = assets.image(key, || Some(url))?;
        let since = *self.since.get_or_insert(now);
        let alpha = ((now - since) / FADE_SECONDS).clamp(0.0, 1.0);
        Some((tex, (alpha * 255.0).round() as u8))
    }
}

pub struct Background {
    height: u32,
    bands: Vec<(f32, f32, u32)>,
    left: Picture,
    right: Picture,
}

fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}

pub fn bands(height: u32) -> Vec<(f32, f32, u32)> {
    let channel = |c: u32, shift: u32| ((c >> shift) & 255) as f64;
    let mut out: Vec<(f32, f32, u32)> = Vec::new();
    for row in 0..height {
        let t = if height <= 1 { 0.0 } else { row as f64 / (height - 1) as f64 };
        let mix = |shift: u32| js_round(channel(TOP, shift) + (channel(BOTTOM, shift) - channel(TOP, shift)) * t) as u32;
        let colour = (mix(16) << 16) | (mix(8) << 8) | mix(0);
        match out.last_mut() {
            Some(band) if band.2 == colour => band.1 += 1.0,
            _ => out.push((row as f32, 1.0, colour)),
        }
    }
    out
}

impl Background {
    pub fn new(configuration: &Variables) -> Self {
        let picture = |side: &Side| Picture { url: configuration.get(side.uri), since: None };
        Self { height: 0, bands: Vec::new(), left: picture(&LEFT), right: picture(&RIGHT) }
    }

    pub fn draw(&mut self, out: &mut DrawList, assets: &mut AssetStore, white: TexRect, (w, h): (f32, f32), now: f64) {
        if self.height != h as u32 {
            self.height = h as u32;
            self.bands = bands(self.height);
        }
        for &(y, band, colour) in &self.bands {
            out.push(Quad::sprite(white, 0.0, y, false).scaled(w, band).tint(colour, 255));
        }
        if let Some(tile) = assets.peek_image(TILE.key) {
            let mut quad = Quad::sprite(tile, 0.0, 0.0, false).scaled(w, h);
            quad.repeat = [w / tile.w as f32, h / tile.h as f32];
            out.push(quad);
        }
        if let Some((tex, alpha)) = self.left.texture(assets, LEFT.key, now) {
            out.push(Quad::sprite(tex, -OVERHANG, h - tex.h as f32 + OVERHANG, false).tint(0xFFFFFF, alpha));
        }
        if let Some((tex, alpha)) = self.right.texture(assets, RIGHT.key, now) {
            let x = RIGHT_MIN_X.max(w - tex.w as f32 + OVERHANG);
            out.push(Quad::sprite(tex, x, h - tex.h as f32 + OVERHANG, false).tint(0xFFFFFF, alpha));
        }
        if let Some(logo) = assets.peek_image(LOGO.key) {
            out.push(Quad::sprite(logo, LOGO_AT, LOGO_AT, false));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_gradient_runs_from_top_to_bottom_colour_in_merged_bands() {
        let b = bands(720);
        assert_eq!((b[0].0, b[0].2), (0.0, TOP));
        assert_eq!(b.last().unwrap().2, BOTTOM);
        assert_eq!(b.iter().map(|band| band.1).sum::<f32>(), 720.0);
        assert!(b.len() < 64);
    }
}
