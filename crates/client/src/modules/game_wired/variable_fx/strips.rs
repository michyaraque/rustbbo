use std::fmt::Write;
use std::hash::{BuildHasher, Hasher};

use ahash::{AHashMap, RandomState};
use render::TexRect;

use super::bitmap::{Bitmap, Rect};
use crate::engine::assets::{AssetStore, Decoded};

const KEY_PREFIX: &str = "variable_fx:strips";
const STRIP_WIDTH: i32 = 8;
const KEPT_BYTES: usize = 2 * 1024 * 1024;

pub type Version = (u32, u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct ImageId(u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct StripHash(u64);

#[derive(Debug, Clone, Copy)]
struct Strip {
    image: ImageId,
    from: i32,
}

#[derive(Debug)]
struct Image {
    rect: Option<TexRect>,
    strips: Vec<StripHash>,
    holders: u32,
    last_held: u64,
    bytes: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Piece {
    image: ImageId,
    from: i32,
    at: i32,
    width: i32,
}

#[derive(Debug, Default)]
struct Layout {
    size: (i32, i32),
    pieces: Vec<Piece>,
}

#[derive(Debug, Default)]
pub struct StripTexture {
    shown: Layout,
    next: Layout,
    version: Option<(Version, u32)>,
}

impl StripTexture {
    pub fn size(&self) -> Option<(i32, i32)> {
        (!self.shown.pieces.is_empty()).then_some(self.shown.size)
    }
}

#[derive(Default)]
pub struct StripCache {
    images: AHashMap<ImageId, Image>,
    strips: AHashMap<StripHash, Strip>,
    hasher: RandomState,
    hashes: Vec<StripHash>,
    bytes: usize,
    clock: u64,
    created: u64,
    epoch: u64,
    losses: u32,
    key: String,
}

fn write_key(key: &mut String, image: ImageId) {
    key.clear();
    let _ = write!(key, "{KEY_PREFIX}:{}", image.0);
}

impl StripCache {
    pub fn show(&mut self, assets: &mut AssetStore, texture: &mut StripTexture, bitmap: &Bitmap, version: Version) {
        if self.epoch != assets.epoch() {
            self.epoch = assets.epoch();
            self.keep(assets);
        }
        let version = Some((version, self.losses));
        if texture.version != version && !bitmap.bounds().is_empty() {
            self.let_go(&mut texture.next);
            self.lay(assets, bitmap, &mut texture.next);
            texture.version = version;
        }
        if !texture.next.pieces.is_empty() && self.is_ready(assets, &texture.next) {
            std::mem::swap(&mut texture.shown, &mut texture.next);
            self.let_go(&mut texture.next);
        }
    }

    pub fn pieces<'a>(&'a self, texture: &'a StripTexture) -> impl Iterator<Item = (i32, TexRect)> + 'a {
        let height = texture.shown.size.1 as u16;
        texture.shown.pieces.iter().filter_map(move |piece| {
            let sheet = self.images.get(&piece.image)?.rect?;
            Some((piece.at, sheet.sub(piece.from as u16, 0, piece.width as u16, height)?))
        })
    }

    pub fn release(&mut self, mut texture: StripTexture) {
        self.let_go(&mut texture.shown);
        self.let_go(&mut texture.next);
    }

    pub fn clear(&mut self, assets: &mut AssetStore) {
        for (image, _) in self.images.drain() {
            write_key(&mut self.key, image);
            assets.release(&self.key);
        }
        self.strips.clear();
        self.bytes = 0;
    }

    fn is_ready(&mut self, assets: &AssetStore, layout: &Layout) -> bool {
        layout.pieces.iter().all(|piece| {
            let Some(image) = self.images.get_mut(&piece.image) else { return false };
            if image.rect.is_none() {
                write_key(&mut self.key, piece.image);
                image.rect = assets.peek_image(&self.key);
            }
            image.rect.is_some()
        })
    }

    fn keep(&mut self, assets: &AssetStore) {
        self.images.retain(|&id, image| {
            write_key(&mut self.key, id);
            image.rect = assets.peek_image(&self.key);
            if image.rect.is_none() {
                self.losses = self.losses.wrapping_add(u32::from(image.holders > 0));
                self.bytes -= image.bytes;
                for hash in &image.strips {
                    self.strips.remove(hash);
                }
            }
            image.rect.is_some()
        });
    }

    fn lay(&mut self, assets: &mut AssetStore, bitmap: &Bitmap, layout: &mut Layout) {
        self.trim(assets, size_of_val(bitmap.pixels.as_slice()));
        self.hash(bitmap);
        let is_missing = |hash: &StripHash| !self.strips.contains_key(hash);
        if let Some(first) = self.hashes.iter().position(is_missing) {
            let last = self.hashes.iter().rposition(is_missing).unwrap_or(first);
            self.adopt(assets, bitmap, first, last);
        }
        layout.size = (bitmap.width, bitmap.height);
        for (at, hash) in (0..).step_by(STRIP_WIDTH as usize).zip(&self.hashes) {
            let Some(&Strip { image, from }) = self.strips.get(hash) else { continue };
            let width = STRIP_WIDTH.min(bitmap.width - at);
            layout.pieces.push(Piece { image, from, at, width });
            if let Some(image) = self.images.get_mut(&image) {
                image.holders += 1;
            }
        }
    }

    fn hash(&mut self, bitmap: &Bitmap) {
        self.hashes.clear();
        for x in (0..bitmap.width as usize).step_by(STRIP_WIDTH as usize) {
            let mut hasher = self.hasher.build_hasher();
            for row in bitmap.pixels.chunks_exact(bitmap.width as usize) {
                let strip = &row[x..row.len().min(x + STRIP_WIDTH as usize)];
                hasher.write_usize(strip.len());
                strip.iter().for_each(|&pixel| hasher.write_u32(pixel));
            }
            self.hashes.push(StripHash(hasher.finish()));
        }
    }

    fn adopt(&mut self, assets: &mut AssetStore, bitmap: &Bitmap, first: usize, last: usize) {
        self.created += 1;
        let image = ImageId(self.created);
        let left = first as i32 * STRIP_WIDTH;
        let right = bitmap.width.min((last as i32 + 1) * STRIP_WIDTH);
        let pixels = bitmap.premultiplied(Rect::new(left, 0, right - left, bitmap.height));
        let bytes = pixels.pixels.len();
        let mut strips = Vec::with_capacity(last - first + 1);
        for (from, &hash) in (0..).step_by(STRIP_WIDTH as usize).zip(&self.hashes[first..=last]) {
            self.strips.entry(hash).or_insert_with(|| {
                strips.push(hash);
                Strip { image, from }
            });
        }
        write_key(&mut self.key, image);
        assets.adopt(&self.key, Decoded::Image(pixels));
        self.images.insert(image, Image { rect: None, strips, holders: 0, last_held: self.clock, bytes });
        self.bytes += bytes;
    }

    fn let_go(&mut self, layout: &mut Layout) {
        self.clock += 1;
        for piece in layout.pieces.drain(..) {
            if let Some(image) = self.images.get_mut(&piece.image) {
                image.holders = image.holders.saturating_sub(1);
                image.last_held = self.clock;
            }
        }
    }

    fn trim(&mut self, assets: &mut AssetStore, incoming: usize) {
        while self.bytes + incoming > KEPT_BYTES {
            let idle = self.images.iter().filter(|(_, image)| image.holders == 0).min_by_key(|(_, image)| image.last_held);
            let Some(image) = idle.map(|(&id, _)| id) else { return };
            self.forget(assets, image);
        }
    }

    fn forget(&mut self, assets: &mut AssetStore, id: ImageId) {
        let Some(image) = self.images.remove(&id) else { return };
        self.bytes -= image.bytes;
        for hash in &image.strips {
            self.strips.remove(hash);
        }
        write_key(&mut self.key, id);
        assets.release(&self.key);
    }
}

#[cfg(test)]
mod tests {
    use render::{DrawList, Quad};

    use super::*;

    fn bar(filled: i32) -> Bitmap {
        let mut bitmap = Bitmap::new(30, 4);
        bitmap.pixels.iter_mut().zip(0u32..).for_each(|(p, i)| *p = 0xFF00_0000 | (i % 30));
        bitmap.fill(Rect::new(0, 0, filled, 4), 0x80FF_0000);
        bitmap
    }

    fn assets() -> AssetStore {
        AssetStore::new(assets::fetch::Http::new(None), 0, u64::MAX)
    }

    fn images(layout: &Layout) -> Vec<(u64, i32)> {
        layout.pieces.iter().map(|piece| (piece.image.0, piece.from)).collect()
    }

    #[test]
    fn only_the_strips_that_changed_are_uploaded() {
        let (mut cache, mut assets) = (StripCache::default(), assets());
        let mut layout = Layout::default();
        cache.lay(&mut assets, &bar(0), &mut layout);
        assert_eq!(images(&layout), [(1, 0), (1, 8), (1, 16), (1, 24)]);
        assert_eq!(layout.pieces.last(), Some(&Piece { image: ImageId(1), from: 24, at: 24, width: 6 }));
        cache.let_go(&mut layout);
        cache.lay(&mut assets, &bar(10), &mut layout);
        assert_eq!(cache.images[&ImageId(2)].bytes, 16 * 4 * 4);
        assert_eq!(images(&layout), [(2, 0), (2, 8), (1, 16), (1, 24)]);
        cache.let_go(&mut layout);
        cache.lay(&mut assets, &bar(0), &mut layout);
        assert_eq!((cache.created, cache.images[&ImageId(1)].holders, cache.images[&ImageId(2)].holders), (2, 4, 0));
    }

    #[test]
    fn strips_draw_the_same_pixels_as_the_whole_image() {
        let Some(mut renderer) = render::headless() else { return };
        let (mut cache, mut assets) = (StripCache::default(), assets());
        let mut texture = StripTexture::default();
        for version in 0..12u32 {
            let mut bitmap = bar(version as i32 * 3);
            let noise = |i: u32| i.wrapping_mul(0x9E37_79B9) ^ i.wrapping_mul(0x85EB_CA6B).rotate_left(13);
            bitmap.pixels.iter_mut().zip(0..).skip(60).take(30).for_each(|(p, i)| *p = noise(i));
            cache.show(&mut assets, &mut texture, &bitmap, (0, version));
            assets.pump(&mut renderer);
            cache.show(&mut assets, &mut texture, &bitmap, (0, version));
            assert_eq!(texture.size(), Some((30, 4)));
            let whole = renderer.upload(30, 4, &bitmap.to_premultiplied().pixels).expect("atlas room");
            for alpha in [255, 128, 37] {
                let background = Quad::sprite(renderer.white(), 0.0, 0.0, false).scaled(36.0, 8.0).tint(0x4A_90_C7, 255);
                let (mut expected, mut drawn) = (DrawList::default(), DrawList::default());
                expected.push(background);
                expected.push(Quad::sprite(whole.rect, 3.0, 2.0, false).tint(0xFF_FF_FF, alpha));
                drawn.push(background);
                for (x, piece) in cache.pieces(&texture) {
                    drawn.push(Quad::sprite(piece, 3.0 + x as f32, 2.0, false).tint(0xFF_FF_FF, alpha));
                }
                let expected = renderer.render_to_rgba((36, 8), 1, &expected);
                assert_eq!(renderer.render_to_rgba((36, 8), 1, &drawn), expected, "version {version} at alpha {alpha}");
            }
            renderer.free(whole);
        }
        assert!(cache.images.len() > 1);
    }

    #[test]
    fn idle_images_leave_when_the_cache_is_full_and_held_ones_stay() {
        let (mut cache, mut assets) = (StripCache::default(), assets());
        let (mut held, mut idle) = (Layout::default(), Layout::default());
        cache.lay(&mut assets, &bar(0), &mut held);
        cache.lay(&mut assets, &bar(20), &mut idle);
        cache.let_go(&mut idle);
        cache.trim(&mut assets, KEPT_BYTES);
        assert_eq!(cache.images.keys().collect::<Vec<_>>(), [&ImageId(1)]);
        assert_eq!((cache.strips.len(), cache.bytes), (4, 30 * 4 * 4));
        cache.clear(&mut assets);
        assert!(cache.images.is_empty() && cache.strips.is_empty() && cache.bytes == 0);
    }
}
