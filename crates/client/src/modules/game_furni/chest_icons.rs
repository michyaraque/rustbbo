use std::hash::{Hash, Hasher};

use ahash::{AHashMap, AHasher};
use assets::gamedata::{Gamedata, color_index};
use proto::messages::StuffData;
use render::{ComposeKind, GlowFilter, Quad, TexRect};
use room::furni::floating::{FloatingIcons, FloatingItem};

use crate::engine::assets::AssetStore;
use crate::engine::compose::{Compositions, ImageKey};
use crate::imaging::furni_image::{FurniImages, item_class_name};
use crate::scene::painter::Painter;

const VISUALS: &str = "visuals";
const ZOOM: i32 = 64;
const PADDING: i32 = 2;
const ICON_CENTER: [f32; 2] = [64.0, 64.0];
const OUTLINE: GlowFilter =
    GlowFilter { color: 0xFFFFFF, alpha: 1.0, blur_x: 2.0, blur_y: 2.0, strength: 10.0, quality: 1, inner: false, knockout: false };

struct Baked {
    quads: Vec<Quad>,
    size: (i32, i32),
}

#[derive(Default)]
pub struct ChestIcons {
    chests: AHashMap<i32, FloatingIcons>,
    baked: AHashMap<String, Baked>,
    images: FurniImages,
    seed: u64,
}

pub struct Spot {
    pub id: i32,
    pub at: [f32; 2],
    pub depth: f64,
    pub direction: i32,
    pub layers: usize,
    pub scale: i32,
    pub time_ms: f64,
}

fn random(seed: &mut u64) -> f64 {
    *seed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *seed;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}

pub fn visuals(data: &StuffData) -> Option<&str> {
    let visuals = data.values.get(VISUALS)?;
    Some(if data.state_number() % 2 == 1 { visuals } else { "" })
}

impl ChestIcons {
    pub fn retain(&mut self, present: impl Fn(i32) -> bool) {
        self.chests.retain(|&id, _| present(id));
        if self.chests.is_empty() {
            self.baked.clear();
        }
    }

    fn icon(&mut self, item: &FloatingItem, gamedata: &Gamedata, assets: &mut AssetStore, compositions: &mut Compositions) -> Option<(TexRect, (i32, i32))> {
        let class = item_class_name(&gamedata.furnidata, item.wall, item.type_id, &item.extra)?;
        if !self.baked.contains_key(&*class) {
            let mut quads = Vec::new();
            self.images.icon(assets, gamedata, &class, color_index(&class), ICON_CENTER, &mut quads);
            let size = self.images.preview_size().filter(|_| !quads.is_empty())?;
            let (left, top) = quads.iter().fold((f32::MAX, f32::MAX), |(x, y), q| (x.min(q.origin[0]).min(q.origin[0] + q.axis_x[0]), y.min(q.origin[1])));
            let shift = PADDING as f32;
            let quads = quads.into_iter().map(|q| q.translated(shift - left, shift - top)).collect();
            self.baked.insert(class.clone().into_owned(), Baked { quads, size });
        }
        let baked = self.baked.get(&*class)?;
        let mut h = AHasher::default();
        (VISUALS, &*class).hash(&mut h);
        let size = ((baked.size.0 + 2 * PADDING) as u32, (baked.size.1 + 2 * PADDING) as u32);
        let kind = ComposeKind::Filters([Some(OUTLINE), None]);
        Some((compositions.request_image(ImageKey(h.finish()), size, kind, &baked.quads), baked.size))
    }

    pub fn draw(
        &mut self,
        painter: &mut Painter,
        spot: &Spot,
        visuals: &str,
        gamedata: &Gamedata,
        assets: &mut AssetStore,
        compositions: &mut Compositions,
    ) {
        self.seed ^= spot.id as u64;
        let mut seed = self.seed ^ spot.time_ms.to_bits();
        let mut icons = self.chests.remove(&spot.id).unwrap_or_default();
        icons.show(visuals, || random(&mut seed));
        if spot.scale == ZOOM {
            for (index, item) in icons.items().enumerate() {
                let Some((tex, size)) = self.icon(item, gamedata, assets, compositions) else { continue };
                let place = icons.place(index, size, spot.direction, spot.layers, spot.time_ms);
                let (x, y) = ((place.x - PADDING) as f32, (place.y - PADDING) as f32);
                let quad = Quad::sprite(tex, spot.at[0] + x, spot.at[1] + y, place.flip).tint(0xFFFFFF, place.alpha);
                painter.push(spot.depth + place.relative_depth, quad);
            }
        }
        self.chests.insert(spot.id, icons);
    }
}
