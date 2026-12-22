use std::rc::Rc;

use proto::messages::FxExtra;
use render::TexRect;

use super::draw::Uploader;
use super::holder::Texture;
use super::ids::{Category, ColorType, RendererClass, RendererType, Width};
use super::model::{ConfigData, Context, StatusData};
use super::renderers::Renderer;
use crate::host::State;

const TEXTURE: &str = "boss_bar";
const NO_ID: i32 = -1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Health {
    pub points: i32,
    pub maximum: i32,
}

#[derive(Default)]
pub struct BossBar {
    config: Option<Rc<ConfigData>>,
    renderer: Option<Renderer>,
    shown: Option<Health>,
    texture: Texture,
    generation: u64,
    key: String,
}

fn config(maximum: i32) -> ConfigData {
    ConfigData {
        category: Some(Category::BossBar),
        renderer: Some(RendererType::BossHealthBar),
        width: Width::BigMahoosiveChonky,
        color: ColorType::Green,
        default_min: 0.0,
        default_max: f64::from(maximum),
        extra: FxExtra::new(),
        category_id: NO_ID,
        style_id: NO_ID,
        renderer_id: NO_ID,
        prebake: Default::default(),
    }
}

impl BossBar {
    pub fn show(&mut self, state: &State, health: Health, now_ms: f64) {
        if self.shown == Some(health) {
            return;
        }
        let Some(assets) = state.variable_fx_assets.clone() else { return };
        let config = self.config.get_or_insert_with(|| Rc::new(config(health.maximum))).clone();
        let status = StatusData {
            value: f64::from(health.points),
            override_range: Some((0.0, f64::from(health.maximum))),
            extra: FxExtra::new(),
            is_initialize: self.renderer.is_none(),
        };
        let context = Context::new(assets, config, status);
        match self.renderer.as_mut() {
            Some(renderer) => renderer.update_data(context, now_ms),
            None => match Renderer::of_class(RendererClass::BossHealthBar, &context, now_ms) {
                Ok(renderer) => self.renderer = Some(renderer),
                Err(error) => log::warn!("boss bar: {error}"),
            },
        }
        self.shown = Some(health);
    }

    pub fn image(&mut self, state: &mut State, now_ms: f64) -> Option<TexRect> {
        let renderer = self.renderer.as_mut()?;
        renderer.update(now_ms);
        let frame = renderer.frame();
        let mut uploader = Uploader { assets: &mut state.assets, key: &mut self.key, generation: &mut self.generation };
        let bitmap = frame.bitmap.as_ref().map(|bitmap| (bitmap, (0, frame.update_id)));
        uploader.upload(format_args!("{TEXTURE}"), &mut self.texture, bitmap);
        self.texture.current.as_ref().map(|(_, image)| *image)
    }

    pub fn clear(&mut self, state: &mut State) {
        let texture = std::mem::take(&mut self.texture);
        Uploader { assets: &mut state.assets, key: &mut self.key, generation: &mut self.generation }.release(texture);
        *self = Self { generation: self.generation, ..Self::default() };
    }
}
