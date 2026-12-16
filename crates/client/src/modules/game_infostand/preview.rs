use assets::gamedata::{Gamedata, base_class};
use render::{Blend, DrawList, Quad};
use room::furni::{FurniState, Layer, Visualizer};

use crate::engine::assets::AssetStore;
use crate::modules::game_furni::Furni;

const SIZE: u16 = 64;
const DIRECTION: i32 = 90;

#[derive(Default)]
pub struct Preview {
    visualizer: Visualizer,
    layers: Vec<Layer>,
}

impl Preview {
    pub fn draw(&mut self, assets: &mut AssetStore, gamedata: &Gamedata, furni: &Furni, center: [f32; 2], out: &mut DrawList) {
        let key = base_class(&furni.class);
        let Some(lib) = assets.library(key, || gamedata.furni_url(&furni.class)) else { return };
        let Some(sheet) = lib.sheet else { return };
        let state = FurniState::new(DIRECTION, furni.state.state, furni.state.color_id);
        self.layers.clear();
        self.visualizer.layers(key, &lib.library, SIZE, &state, &mut self.layers);
        self.layers.retain(|l| l.relative_depth < 0.7);
        let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for l in &self.layers {
            (x0, y0) = (x0.min(l.x), y0.min(l.y));
            (x1, y1) = (x1.max(l.x + l.frame.w as i32), y1.max(l.y + l.frame.h as i32));
        }
        if self.layers.is_empty() {
            return;
        }
        let origin = [(center[0] - ((x0 + x1) / 2) as f32).round(), (center[1] - ((y0 + y1) / 2) as f32).round()];
        self.layers.sort_by(|a, b| b.relative_depth.total_cmp(&a.relative_depth));
        for l in &self.layers {
            let Some(tex) = sheet.sub(l.frame.x, l.frame.y, l.frame.w, l.frame.h) else { continue };
            let additive = l.ink == assets::furni::Ink::Add;
            let quad = Quad::sprite(tex, origin[0] + l.x as f32, origin[1] + l.y as f32, l.frame.flip_h);
            out.push(if additive { quad.blend(Blend::Add).tint(0xFFFFFF, l.alpha) } else { quad.tint(l.color, l.alpha) });
        }
    }
}
