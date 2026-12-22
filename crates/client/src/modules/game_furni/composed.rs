use std::hash::{Hash, Hasher};

use ahash::{AHashMap, AHasher};
use render::{ComposeKind, Quad, TexRect};
use room::furni::{FurniVisualization, Shore, SparkCanvas, ThumbnailSlot};

use crate::content::UiContent;
use crate::engine::assets::AssetStore;
use crate::engine::compose::{Compositions, ImageKey};

const BADGE_ALBUM: &str = "${image.library.url}album1584/";
const RIGHT_WALL: i32 = 2;
const LEFT_WALLS: [i32; 2] = [0, 4];
const SLOPE: f32 = 0.5;
const STRETCH: f32 = 1.1;
const SPARK_SIZE: f32 = 2.0;
const WHITE: u32 = 0xFF_FF_FF;

#[derive(Hash)]
enum Purpose {
    Sparks,
    Shore,
    Thumbnail,
}

struct BadgeImage {
    code: Box<str>,
    key: String,
}

#[derive(Default)]
pub struct ComposedImages {
    badges: AHashMap<i32, BadgeImage>,
    quads: Vec<Quad>,
    revision: Option<u64>,
}

fn key(id: i32, purpose: Purpose) -> ImageKey {
    let mut hasher = AHasher::default();
    ("furni", id, purpose).hash(&mut hasher);
    ImageKey(hasher.finish())
}

pub struct Sheet {
    pub furni: TexRect,
    pub white: TexRect,
}

impl ComposedImages {
    pub fn badge(&mut self, assets: &mut AssetStore, content: &UiContent, id: i32, visual: &mut FurniVisualization) -> Option<TexRect> {
        let code = visual.badge()?;
        if self.badges.get(&id).is_none_or(|badge| *badge.code != *code) {
            self.badges.insert(id, BadgeImage { code: code.into(), key: format!("{BADGE_ALBUM}{code}.png") });
        }
        let name = &self.badges.get(&id)?.key;
        let image = assets.image(name, || content.url(name))?;
        visual.set_guild_badge_image(Some((u32::from(image.w), u32::from(image.h))));
        Some(image)
    }

    pub fn painted(&mut self, compositions: &mut Compositions, sheet: &Sheet, id: i32, visual: &FurniVisualization) -> Option<TexRect> {
        if let Some(canvas) = visual.canvas() {
            return Some(self.sparks(compositions, sheet, id, canvas));
        }
        visual.shore().map(|shore| self.shore(compositions, sheet, id, shore))
    }

    fn sparks(&mut self, compositions: &mut Compositions, sheet: &Sheet, id: i32, canvas: &SparkCanvas) -> TexRect {
        let key = key(id, Purpose::Sparks);
        if let Some(image) = compositions.shown(key, canvas.serial) {
            return image;
        }
        let (width, height) = canvas.size;
        self.quads.clear();
        self.quads
            .push(Quad::sprite(sheet.white, 0.0, 0.0, false).scaled(f32::from(width), f32::from(height)).tint(canvas.background, 255));
        let before = compositions.latest(key).filter(|before| canvas.kept > 0.0 && (before.w, before.h) == canvas.size);
        self.quads.extend(before.map(|before| Quad::sprite(before, 0.0, 0.0, false).opacity(canvas.kept)));
        self.quads.extend(canvas.sparks.iter().filter_map(|spark| {
            let (x, y) = (spark.x as f32, spark.y as f32);
            let quad = match spark.frame {
                Some(frame) => Quad::sprite(sheet.furni.sub(frame.x, frame.y, frame.w, frame.h)?, x, y, frame.flip_h),
                None => Quad::sprite(sheet.white, x, y, false).scaled(SPARK_SIZE, SPARK_SIZE),
            };
            Some(quad.tint(WHITE, spark.alpha))
        }));
        compositions.request_version(key, canvas.serial, (u32::from(width), u32::from(height)), ComposeKind::Image, &self.quads)
    }

    fn shore(&mut self, compositions: &mut Compositions, sheet: &Sheet, id: i32, shore: &Shore) -> TexRect {
        let key = key(id, Purpose::Shore);
        if let Some(image) = compositions.shown(key, shore.serial) {
            return image;
        }
        let source = shore.source;
        self.quads.clear();
        self.quads.extend(shore.strips.iter().filter_map(|strip| {
            let part = sheet.furni.sub(source.x + strip.x, source.y + strip.y, strip.width, strip.height)?;
            Some(Quad::sprite(part, f32::from(strip.x), f32::from(strip.y), false))
        }));
        let size = (u32::from(source.w), u32::from(source.h));
        compositions.request_version(key, shore.serial, size, ComposeKind::Image, &self.quads)
    }

    pub fn thumbnail(&mut self, compositions: &mut Compositions, badge: TexRect, id: i32, slot: ThumbnailSlot) -> TexRect {
        let key = key(id, Purpose::Thumbnail);
        let mut hasher = AHasher::default();
        (badge, slot.direction, slot.width, slot.height).hash(&mut hasher);
        let version = hasher.finish();
        if let Some(image) = compositions.shown(key, version) {
            return image;
        }
        let quad = leaning(badge, slot);
        compositions.request_version(key, version, (u32::from(slot.width), u32::from(slot.height)), ComposeKind::Image, &[quad])
    }

    pub fn retain(&mut self, revision: u64, exists: impl Fn(i32) -> bool) {
        if self.revision.replace(revision) != Some(revision) {
            self.badges.retain(|&id, _| exists(id));
        }
    }
}

fn leaning(badge: TexRect, slot: ThumbnailSlot) -> Quad {
    let (width, height) = (f32::from(badge.w), f32::from(badge.h));
    let scale = f32::from(slot.width) / width.max(1.0);
    let (slope, stretch, top) = match slot.direction {
        RIGHT_WALL => (-SLOPE, STRETCH, SLOPE * scale * width),
        direction if LEFT_WALLS.contains(&direction) => (SLOPE, STRETCH, 0.0),
        _ => (0.0, 1.0, 0.0),
    };
    let mut quad = Quad::sprite(badge, 0.0, top, false);
    quad.axis_x = [scale * width, slope * scale * width];
    quad.axis_y = [0.0, stretch * scale * height];
    quad
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn badges_lean_with_the_side_they_hang_on() {
        let badge = TexRect { page: 0, x: 0, y: 0, w: 40, h: 40 };
        let slot = |direction| ThumbnailSlot { direction, width: 20, height: 32 };
        let right = leaning(badge, slot(2));
        assert_eq!((right.origin, right.axis_x), ([0.0, 10.0], [20.0, -10.0]));
        assert!((right.axis_y[1] - 22.0).abs() < 1e-4);
        assert_eq!(leaning(badge, slot(4)).axis_x, [20.0, 10.0]);
        assert_eq!(leaning(badge, slot(1)).axis_y, [0.0, 20.0]);
    }

    #[test]
    fn a_trail_draws_the_canvas_before_it() {
        let sheet = Sheet { furni: TexRect { page: 1, x: 0, y: 0, w: 64, h: 64 }, white: TexRect { page: 0, x: 0, y: 0, w: 1, h: 1 } };
        let mut images = ComposedImages::default();
        let canvas = SparkCanvas { size: (32, 16), background: 0xFF_00_00_00, kept: 0.5, sparks: Vec::new(), serial: 4 };
        let mut compositions = Compositions::default();
        let image = images.sparks(&mut compositions, &sheet, 1, &canvas);
        assert_eq!((image.w, image.h, images.quads.len()), (32, 16, 1), "nothing was painted before");
        assert_eq!(images.quads[0].color, [0, 0, 0, 255]);
    }
}
