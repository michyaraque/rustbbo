use assets::image::Rgba;
use render::Quad;

use crate::engine::assets::{AssetStore, Decoded};

pub struct Canvas {
    name: String,
    serial: u32,
    shown: Option<String>,
    pending: Option<String>,
}

impl Canvas {
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into(), serial: 0, shown: None, pending: None }
    }

    pub fn show(&mut self, assets: &mut AssetStore, image: Rgba) {
        if let Some(replaced) = self.pending.take() {
            assets.release(&replaced);
        }
        self.serial = self.serial.wrapping_add(1);
        let key = format!("canvas/{}/{}", self.name, self.serial);
        assets.adopt(&key, Decoded::Image(image));
        self.pending = Some(key);
    }

    pub fn is_lost(&self, assets: &AssetStore) -> bool {
        self.pending.is_none() && self.shown.as_deref().is_none_or(|key| !assets.contains(key))
    }

    pub fn quad(&mut self, assets: &mut AssetStore) -> Option<Quad> {
        if let Some(ready) = self.pending.take_if(|key| assets.peek_image(key).is_some())
            && let Some(old) = self.shown.replace(ready)
        {
            assets.release(&old);
        }
        let key = self.shown.as_deref()?;
        let Some(tex) = assets.peek_image(key) else {
            self.shown = None;
            return None;
        };
        Some(Quad::sprite(tex, 0.0, 0.0, false))
    }

    pub fn clear(&mut self, assets: &mut AssetStore) {
        for key in [self.shown.take(), self.pending.take()].into_iter().flatten() {
            assets.release(&key);
        }
    }
}
