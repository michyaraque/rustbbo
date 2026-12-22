use std::rc::Rc;

use render::Quad;
use ui::bitmap::{BitmapFit, Pivot};
use ui::skin::Rect;

use super::super::variable_fx::assets::FxAssets;
use super::super::variable_fx::draw::Uploader;
use super::super::variable_fx::holder::Texture;
use super::super::variable_fx::model::{ConfigData, Context, Frame};
use super::super::variable_fx::renderers::Renderer;
use super::{FxPreview, HEIGHT, Scene, WIDTH, ZOOM};
use crate::engine::assets::AssetStore;

const TEXTURE: &str = "preview";
const AREA: Rect = Rect { x: 0, y: 0, w: WIDTH, h: HEIGHT };

#[derive(Default)]
pub struct Player {
    config: Option<Rc<ConfigData>>,
    renderer: Option<Renderer>,
    refreshes: u32,
    updates: u32,
    zoom: i32,
    texture: Texture,
    generation: u64,
    key: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tick {
    Steady,
    Rezoomed,
}

fn fitting_zoom(frame: &Frame) -> i32 {
    if frame.bitmap.is_some() && frame.width() * ZOOM <= WIDTH && frame.height() * ZOOM <= HEIGHT { ZOOM } else { 1 }
}

impl Player {
    fn sync(&mut self, scene: &Scene, assets: &Rc<FxAssets>, now: f64) {
        let context = |config: &Rc<ConfigData>| Context::new(assets.clone(), config.clone(), scene.status.clone());
        if self.refreshes != scene.refreshes {
            let config = Rc::new(ConfigData::from_message(&scene.config));
            self.renderer = match Renderer::create(&context(&config), now) {
                Ok(mut renderer) => {
                    renderer.update(now);
                    self.zoom = fitting_zoom(renderer.frame());
                    Some(renderer)
                }
                Err(e) => {
                    log::warn!("variable fx preview: {e}");
                    None
                }
            };
            self.config = Some(config);
            self.refreshes = scene.refreshes;
            self.updates = scene.updates;
        } else if self.updates != scene.updates {
            if let (Some(renderer), Some(config)) = (self.renderer.as_mut(), self.config.as_ref()) {
                renderer.update_data(context(config), now);
            }
            self.updates = scene.updates;
        }
    }

    pub fn tick(&mut self, preview: &mut FxPreview, assets: &Rc<FxAssets>, store: &mut AssetStore, now: f64) -> Tick {
        let Some(scene) = preview.scene.as_ref() else { return Tick::Steady };
        self.sync(scene, assets, now);
        let Some(renderer) = self.renderer.as_mut() else { return Tick::Steady };
        renderer.update(now);
        let frame = renderer.frame();
        let mut uploader = Uploader { assets: store, key: &mut self.key, generation: &mut self.generation };
        uploader.upload(
            format_args!("{TEXTURE}"),
            &mut self.texture,
            frame.bitmap.as_ref().map(|b| (b, (self.refreshes, frame.update_id))),
        );
        if preview.zoom == self.zoom {
            return Tick::Steady;
        }
        preview.zoom = self.zoom;
        Tick::Rezoomed
    }

    pub fn quads(&self) -> Vec<Quad> {
        let Some((_, tex)) = self.texture.current.as_ref().filter(|_| self.renderer.is_some()) else { return Vec::new() };
        let zoom = self.zoom as f32;
        let fit = BitmapFit { pivot: Pivot::Center, stretch: [false; 2], zoom: [zoom; 2], ..BitmapFit::default() };
        let Some(at) = fit.place((u32::from(tex.w), u32::from(tex.h)), AREA) else { return Vec::new() };
        let (left, top) = ((-at.x).max(0.0) as u16, (-at.y).max(0.0) as u16);
        let shown = tex.sub(left, top, tex.w.min(WIDTH as u16), tex.h.min(HEIGHT as u16));
        let size = |full: f32, limit: i32| full.min(limit as f32);
        shown
            .map(|t| Quad::sprite(t, at.x.max(0.0), at.y.max(0.0), false).scaled(size(at.w, WIDTH), size(at.h, HEIGHT)))
            .into_iter()
            .collect()
    }

    pub fn clear(&mut self, store: &mut AssetStore) {
        let texture = std::mem::take(&mut self.texture);
        Uploader { assets: store, key: &mut self.key, generation: &mut self.generation }.release(texture);
        *self = Self { generation: self.generation, ..Self::default() };
    }
}
