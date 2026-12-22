use ahash::AHashMap;
use assets::gamedata::{Gamedata, color_index};
use proto::messages::ChestItemType;
use render::Quad;

use crate::engine::assets::AssetStore;
use crate::imaging::furni_image::{FurniImages, item_class};

const CENTRE: [f32; 2] = [20.0, 20.0];
const KEPT: usize = 64;

#[derive(Default)]
pub struct ItemIcons {
    images: FurniImages,
    ready: AHashMap<ChestItemType, Vec<Quad>>,
    epoch: u64,
}

impl ItemIcons {
    pub fn icon(&mut self, item: &ChestItemType, gamedata: &Gamedata, assets: &mut AssetStore) -> Vec<Quad> {
        if self.epoch != assets.epoch() || self.ready.len() > KEPT {
            self.epoch = assets.epoch();
            self.ready.clear();
        }
        if let Some(quads) = self.ready.get(item) {
            return quads.clone();
        }
        let mut quads = Vec::new();
        let class = item_class(&gamedata.furnidata, item.is_wall_item, item.type_id, &item.legacy_poster_id);
        if let Some(class) = class {
            self.images.icon_with(assets, gamedata, &class, color_index(&class), None, CENTRE, &mut quads);
        }
        if !quads.is_empty() {
            self.ready.insert(item.clone(), quads.clone());
        }
        quads
    }
}
