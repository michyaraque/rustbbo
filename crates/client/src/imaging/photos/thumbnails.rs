use std::rc::Rc;

use ahash::{AHashMap, AHashSet};
use assets::fetch::{Fetcher, Http};
use assets::image::{Rgba, average_color, decode_png_premultiplied};
use bytes::Bytes;
use render::TexRect;
use room::furni::ThumbnailSlot;

use super::data::{PhotoData, PhotoSource};
use super::extra_data::{Resolved, ThumbnailNames};
use crate::engine::assets::AssetStore;
use crate::imaging::canvas::Canvas;

const WORKERS: usize = 2;
const RIGHT_WALL: i32 = 2;
const LEFT_WALLS: [i32; 2] = [0, 4];
const SLOPE: f64 = 0.5;
const STRETCH: f64 = 1.1;
const OUTLINE: [(f64, f64); 4] = [(0.0, 0.0), (1.0, -1.0), (1.0, 1.0), (2.0, 0.0)];
const OUTLINE_SIZE: u32 = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Address {
    Missing,
    Waiting { id: String },
    Known { url: String },
}

struct Thumbnail {
    data: String,
    address: Address,
    canvas: Canvas,
    drawn: Option<(String, ThumbnailSlot)>,
    size: Option<(u16, u16)>,
    average: u32,
}

pub struct Thumbnails {
    name: &'static str,
    items: AHashMap<i32, Thumbnail>,
    names: ThumbnailNames,
    images: AHashMap<String, Option<Rc<Rgba>>>,
    fetcher: Option<Fetcher<Rgba>>,
    small: Option<SmallPicture>,
}

struct SmallPicture {
    item: i32,
    url: String,
    slot: ThumbnailSlot,
    canvas: Canvas,
}

pub struct Shown {
    pub tex: Option<TexRect>,
    pub size: Option<(u16, u16)>,
}

fn decode(bytes: Bytes) -> Result<Rgba, String> {
    decode_png_premultiplied(&bytes).map_err(|e| e.to_string())
}

pub fn project(image: &Rgba, slot: ThumbnailSlot) -> Rgba {
    let (width, height) = (u32::from(slot.width) + OUTLINE_SIZE, u32::from(slot.height) + OUTLINE_SIZE);
    let scale = f64::from(slot.width) / f64::from(image.width.max(1));
    let (slope, stretch, top) = match slot.direction {
        RIGHT_WALL => (-SLOPE * scale, scale * STRETCH, SLOPE * scale * f64::from(image.width)),
        d if LEFT_WALLS.contains(&d) => (SLOPE * scale, scale * STRETCH, 0.0),
        _ => (0.0, scale, 0.0),
    };
    let sample = |x: u32, y: u32, (dx, dy): (f64, f64)| {
        let column = (f64::from(x) + 0.5 - dx) / scale;
        let row = (f64::from(y) + 0.5 - top - dy - slope * column) / stretch;
        let inside = column >= 0.0 && row >= 0.0 && column < f64::from(image.width) && row < f64::from(image.height);
        inside.then(|| {
            let at = ((row as u32 * image.width + column as u32) * 4) as usize;
            [image.pixels[at], image.pixels[at + 1], image.pixels[at + 2], image.pixels[at + 3]]
        })
    };
    let over = |below: [u8; 4], above: [u8; 4]| {
        let rest = u32::from(u8::MAX - above[3]);
        std::array::from_fn(|i| above[i].saturating_add((u32::from(below[i]) * rest / u32::from(u8::MAX)) as u8))
    };
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let edges = OUTLINE.iter().filter_map(|&shift| sample(x, y, shift)).map(|[.., alpha]| [0, 0, 0, alpha]);
            let outline = edges.fold([0; 4], over);
            pixels.extend_from_slice(&sample(x, y, (1.0, 0.0)).map_or(outline, |px| over(outline, px)));
        }
    }
    Rgba { width, height, pixels }
}

impl Default for Thumbnails {
    fn default() -> Self {
        Self::named("photo")
    }
}

impl Thumbnails {
    pub fn named(name: &'static str) -> Self {
        Self {
            name,
            items: AHashMap::default(),
            names: ThumbnailNames::default(),
            images: AHashMap::default(),
            fetcher: None,
            small: None,
        }
    }

    pub fn update(&mut self, http: &Http, source: &PhotoSource, now_ms: f64, classes: impl Fn(i32) -> Option<Box<str>>) {
        if self.items.is_empty() {
            return;
        }
        self.names.tick(http, &source.extra_data, now_ms);
        for (id, resolved) in self.names.poll().collect::<Vec<_>>() {
            for (item, thumbnail) in &mut self.items {
                if !matches!(&thumbnail.address, Address::Waiting { id: waiting } if *waiting == id) {
                    continue;
                }
                let url = match &resolved {
                    Resolved::Named(name) => classes(*item).and_then(|class| source.thumbnail_url(name, &class)),
                    Resolved::Rejected => None,
                };
                thumbnail.address = url.map_or(Address::Missing, |url| Address::Known { url });
            }
        }
        self.receive();
    }

    pub fn receive(&mut self) {
        if let Some(fetcher) = self.fetcher.as_mut() {
            while let Some(done) = fetcher.poll() {
                let image = done.result.map_err(|e| log::debug!("photo thumbnail: {e}")).ok();
                self.images.insert(done.key, image.map(Rc::new));
            }
        }
    }

    pub fn retain(&mut self, assets: &mut AssetStore, exists: impl Fn(i32) -> bool) {
        self.items.retain(|&id, thumbnail| {
            let keep = exists(id);
            if !keep {
                thumbnail.canvas.clear(assets);
            }
            keep
        });
        let used: AHashSet<&str> = self.items.values().filter_map(Thumbnail::url).collect();
        self.images.retain(|url, _| used.contains(url.as_str()));
    }

    pub fn url(&self, id: i32) -> Option<&str> {
        self.items.get(&id)?.url()
    }

    pub fn average(&self, id: i32) -> u32 {
        self.items.get(&id).map_or(0, |thumbnail| thumbnail.average)
    }

    fn address(&mut self, http: &Http, source: &PhotoSource, class: &str, data: &str) -> Address {
        let photo = source.image_base.as_ref().and_then(|_| PhotoData::parse(data));
        let Some(photo) = photo else { return Address::Missing };
        if let Some(id) = photo.external_id() {
            if source.batches {
                self.names.request(id);
            } else {
                self.names.request_single(http, &source.extra_data, id);
            }
            return Address::Waiting { id: id.to_string() };
        }
        let url = photo.image_name().and_then(|name| source.thumbnail_url(name, class));
        url.map_or(Address::Missing, |url| Address::Known { url })
    }

    pub fn small(&mut self, item: i32, slot: ThumbnailSlot, assets: &mut AssetStore) -> Option<TexRect> {
        let url = self.items.get(&item)?.url()?;
        let image = self.images.get(url)?.as_ref()?;
        let known = self.small.as_ref().is_some_and(|s| s.item == item && s.url == url && s.slot == slot && !s.canvas.is_lost(assets));
        if !known {
            if let Some(mut old) = self.small.take() {
                old.canvas.clear(assets);
            }
            let mut canvas = Canvas::new("photo_icon");
            canvas.show(assets, project(image, slot));
            self.small = Some(SmallPicture { item, url: url.to_string(), slot, canvas });
        }
        self.small.as_mut()?.canvas.quad(assets).map(|quad| quad.tex)
    }

    pub fn show(
        &mut self,
        id: i32,
        (class, data): (&str, &str),
        slot: Option<ThumbnailSlot>,
        source: &PhotoSource,
        assets: &mut AssetStore,
    ) -> Shown {
        if self.items.get(&id).is_none_or(|t| t.data != data) {
            let address = self.address(&assets.http, source, class, data);
            self.place(id, data, address);
        }
        self.picture(id, slot, assets)
    }

    pub fn show_at(
        &mut self,
        id: i32,
        data: &str,
        url: impl FnOnce() -> Option<String>,
        slot: Option<ThumbnailSlot>,
        assets: &mut AssetStore,
    ) -> Shown {
        if self.items.get(&id).is_none_or(|t| t.data != data) {
            self.place(id, data, url().map_or(Address::Missing, |url| Address::Known { url }));
        }
        self.picture(id, slot, assets)
    }

    fn place(&mut self, id: i32, data: &str, address: Address) {
        let canvas = self.items.remove(&id).map_or_else(|| Canvas::new(format!("{}{id}", self.name)), |old| old.canvas);
        self.items.insert(id, Thumbnail { data: data.to_string(), address, canvas, drawn: None, size: None, average: 0 });
    }

    fn picture(&mut self, id: i32, slot: Option<ThumbnailSlot>, assets: &mut AssetStore) -> Shown {
        let Some(thumbnail) = self.items.get_mut(&id) else { return Shown { tex: None, size: None } };
        let Address::Known { url } = &thumbnail.address else { return Shown { tex: None, size: None } };
        let image = match self.images.get(url) {
            Some(image) => image.clone(),
            None => {
                let fetcher = self.fetcher.get_or_insert_with(|| Fetcher::new(assets.http.clone(), WORKERS));
                fetcher.request(url, url, decode);
                None
            }
        };
        if let (Some(image), Some(slot)) = (image, slot) {
            let stale = thumbnail.drawn.as_ref().is_none_or(|(drawn, at)| drawn != url || *at != slot);
            if stale || thumbnail.canvas.is_lost(assets) {
                let picture = project(&image, slot);
                thumbnail.size = Some((picture.width as u16, picture.height as u16));
                thumbnail.average = average_color(&picture);
                thumbnail.canvas.show(assets, picture);
                thumbnail.drawn = Some((url.clone(), slot));
            }
        }
        let tex = thumbnail.canvas.quad(assets).map(|quad| quad.tex);
        Shown { tex, size: thumbnail.size.filter(|_| tex.is_some()) }
    }
}

impl Thumbnail {
    fn url(&self) -> Option<&str> {
        match &self.address {
            Address::Known { url } => Some(url),
            Address::Missing | Address::Waiting { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wall_thumbnails_lean_with_the_wall_and_keep_an_outline() {
        let image = Rgba { width: 8, height: 8, pixels: [200, 100, 50, 255].repeat(64) };
        let slot = |direction| ThumbnailSlot { direction, width: 8, height: 14 };
        let left = project(&image, slot(4));
        let right = project(&image, slot(2));
        assert_eq!((left.width, left.height), (10, 16));
        let top = |picture: &Rgba, x: u32| (0..picture.height).find(|y| picture.pixels[((y * picture.width + x) * 4 + 3) as usize] > 0);
        assert!(top(&left, 1) < top(&left, 7), "the top edge falls to the right");
        assert!(top(&right, 1) > top(&right, 7), "the top edge rises to the right");
        let first = top(&left, 4).unwrap();
        let at = ((first * left.width + 4) * 4) as usize;
        assert_eq!(left.pixels[at..at + 4], [0, 0, 0, 255]);
        assert!(left.pixels.chunks(4).any(|px| px == [200, 100, 50, 255]));
    }
}
