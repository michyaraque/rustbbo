use assets::gamedata::Variables;
use render::{DrawList, Quad, TexRect};

use super::prelude::TILE;
use crate::engine::assets::AssetStore;

const TOP: u32 = 809599;
const BOTTOM: u32 = 801381;
const FADE_SECONDS: f64 = 1.2;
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

impl Background {
    pub fn new(configuration: &Variables) -> Self {
        let picture = |side: &Side| Picture { url: configuration.get(side.uri), since: None };
        Self { height: 0, bands: Vec::new(), left: picture(&LEFT), right: picture(&RIGHT) }
    }

    pub fn draw(&mut self, out: &mut DrawList, assets: &mut AssetStore, white: TexRect, (w, h): (f32, f32), now: f64) {
        if self.height != h as u32 {
            self.height = h as u32;
            self.bands = crate::windows::shapes::bands(self.height, TOP, BOTTOM);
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
    }
}
