use ::assets::fetch::{Decode, FetchError};
use ::assets::image::{Rgba, decode_png_premultiplied};
use ::assets::packing::Packing;
use bytes::Bytes;
use render::Renderer;

use super::{AssetStore, Content, Decoded, Slot, colorize};

pub struct SheetSource {
    pub(super) png: Bytes,
    pub(super) packing: Option<Packing>,
}

impl SheetSource {
    fn pixels(&self) -> Option<Rgba> {
        let sheet = decode_png_premultiplied(&self.png).ok()?;
        Some(match &self.packing {
            Some(packing) => packing.apply(&sheet),
            None => sheet,
        })
    }
}

pub(super) enum Origin {
    Url { url: Box<str>, decode: Decode<Decoded> },
    Palette { library: Box<str>, palette: i32 },
    Sheet,
    Pixels(Rgba),
}

impl AssetStore {
    pub fn is_refilling(&self) -> bool {
        !self.blank.is_empty()
    }

    pub fn refill_all(&mut self, renderer: &mut Renderer) {
        self.blank.clear();
        let mut gone: Vec<Box<str>> = Vec::new();
        for (key, slot) in &self.slots {
            let Slot::Ready { content, region: Some(region), origin, .. } = slot else { continue };
            let drawn = match (origin, content) {
                (Origin::Url { url, decode }, _) => {
                    self.fetcher.request(key, url, *decode);
                    self.blank.insert(key.clone());
                    continue;
                }
                (Origin::Pixels(pixels), _) => {
                    renderer.refill(region, &pixels.pixels);
                    continue;
                }
                (Origin::Palette { library, palette }, _) => match self.slots.get(library) {
                    Some(Slot::Ready { content: Content::Library(loaded), .. }) => colorize(loaded, *palette),
                    _ => None,
                },
                (Origin::Sheet, Content::Library(loaded)) => loaded.source.as_ref().and_then(SheetSource::pixels),
                (Origin::Sheet, Content::Image { .. }) => None,
            };
            match drawn.filter(|image| fits(image, region)) {
                Some(image) => renderer.refill(region, &image.pixels),
                None => gone.push(key.clone()),
            }
        }
        for key in gone {
            self.drop_slot(&key, renderer);
        }
    }

    pub(super) fn refill(&mut self, key: &str, result: Result<Decoded, FetchError>, renderer: &mut Renderer) {
        let Some(Slot::Ready { region: Some(region), .. }) = self.slots.get(key) else { return };
        let refilled = match &result {
            Ok(Decoded::Image(image) | Decoded::Library(_, Some(image), _)) if fits(image, region) => {
                renderer.refill(region, &image.pixels);
                true
            }
            Ok(_) => false,
            Err(e) => {
                log::warn!("asset {key} did not come back: {e}");
                false
            }
        };
        if !refilled {
            self.drop_slot(key, renderer);
        }
    }

    pub(super) fn rehouse(&mut self) {
        for key in std::mem::take(&mut self.homeless) {
            match self.slots.remove(&key) {
                Some(Slot::Ready { region: None, origin: Origin::Pixels(pixels), .. }) => self.adopt(&key, Decoded::Image(pixels)),
                Some(Slot::Ready { region: None, origin: Origin::Sheet, content: Content::Library(loaded), .. }) => {
                    let pixels = loaded.source.as_ref().and_then(SheetSource::pixels);
                    self.adopt(&key, Decoded::Library(Box::new(loaded.library), pixels, loaded.source));
                }
                Some(settled @ (Slot::Loading(_) | Slot::Ready { region: Some(_), .. })) => {
                    self.slots.insert(key, settled);
                }
                _ => {}
            }
        }
    }

    pub fn forget_drawings(&mut self) {
        self.evictions += 1;
    }
}

fn fits(image: &Rgba, region: &render::Region) -> bool {
    (image.width, image.height) == (u32::from(region.rect.w), u32::from(region.rect.h))
}
