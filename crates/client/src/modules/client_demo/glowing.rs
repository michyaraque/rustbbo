use assets::gamedata::Furnidata;
use proto::messages::WiredHighlight;

use super::room::{DemoRoom, Furni};

pub const GLOW: &str = "demo.glow";

const CLASS: &str = "xmas_c24_blizzardfloor";
const LAYER: f64 = 0.01;
const KINDS: [WiredHighlight; 2] = [
    WiredHighlight { highlight_type: 0, strength: 100, color: 0xFFCC00, animation: 0, easing: 0 },
    WiredHighlight { highlight_type: 5, strength: 80, color: 0xFF3366, animation: 0, easing: 0 },
];

impl DemoRoom {
    pub fn with_glow(mut self, furnidata: &Furnidata, count: usize) -> Self {
        let Some(kind) = furnidata.find_floor(CLASS).filter(|_| count > 0) else { return self };
        let (width, height) = (self.map.width, self.map.height);
        let tiles: Vec<_> =
            (0..height * width).map(|at| ((at % width) as i32, (at / width) as i32)).filter(|&(x, y)| self.map.get(x, y) >= 0).collect();
        let first = self.furni.len();
        self.furni.extend((0..count).filter_map(|i| {
            let (x, y) = *tiles.get(i % tiles.len().max(1))?;
            Some(Furni::of(kind, x, y, (i / tiles.len()) as f64 * LAYER, 0, "1"))
        }));
        self.glowing = first..self.furni.len();
        self
    }

    pub(super) fn glows(&self) -> impl Iterator<Item = (i32, WiredHighlight)> + '_ {
        self.glowing.clone().map(|i| (1000 + i as i32, KINDS[i % KINDS.len()]))
    }
}
