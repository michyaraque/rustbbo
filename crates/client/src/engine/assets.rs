use std::cell::Cell;

use ::assets::aliases::ObjectAliases;
use ::assets::fetch::{Decode, Fetcher, Http};
use ::assets::gamedata::{Gamedata, base_class};
use ::assets::image::{Rgba, decode_png, decode_png_premultiplied, decode_premultiplied, premultiply};
use ::assets::library::{AssetFrame, Library};
use ::assets::packing::{Packing, fit_sheet};
use ahash::AHashMap;
use bytes::Bytes;
use render::{Region, Renderer, TexRect};
use ui::skin::Skin;

use super::pick::HitMasks;

const IDLE_FRAMES: u64 = 1800;
const KEEP_ALIVE_FRAMES: u64 = IDLE_FRAMES / 2;

type PaletteSource = (Bytes, Option<Packing>);

pub enum Decoded {
    Library(Library, Option<Rgba>, Option<PaletteSource>),
    Image(Rgba),
    Skin(Skin),
}

fn decode_library(bytes: Bytes) -> Result<Decoded, String> {
    let mut library = Library::from_hab(bytes).map_err(|e| e.to_string())?;
    let png = library.sheet.take();
    let (pixels, packing) = match &png {
        Some(png) => {
            let (sheet, packing) = fit_sheet(&mut library, decode_png_premultiplied(png).map_err(|e| e.to_string())?, render::atlas::MAX_PAGE_SIZE);
            (Some(sheet), packing)
        }
        None => (None, None),
    };
    let palette_source = png.filter(|_| !library.palettes.is_empty()).map(|png| (png, packing));
    Ok(Decoded::Library(library, pixels, palette_source))
}

fn colorize(loaded: &Loaded, palette: i32) -> Option<Rgba> {
    let palette = loaded.library.palette(&palette.to_string())?;
    let (png, packing) = loaded.palette_source.as_ref()?;
    let mut rgba = decode_png(png).ok()?;
    palette.colorize(&mut rgba.pixels);
    premultiply(&mut rgba.pixels);
    Some(match packing {
        Some(packing) => packing.apply(&rgba),
        None => rgba,
    })
}

fn decode_image(bytes: Bytes) -> Result<Decoded, String> {
    Ok(Decoded::Image(decode_premultiplied(&bytes).map_err(|e| e.to_string())?))
}

fn decode_half_image(bytes: Bytes) -> Result<Decoded, String> {
    Ok(Decoded::Image(::assets::image::half_nearest(&decode_premultiplied(&bytes).map_err(|e| e.to_string())?)))
}

fn decode_skin(bytes: Bytes) -> Result<Decoded, String> {
    let text = std::str::from_utf8(&bytes).map_err(|e| e.to_string())?;
    Ok(Decoded::Skin(Skin::parse(text).map_err(|e| e.to_string())?))
}

pub struct Loaded {
    pub library: Library,
    pub sheet: Option<TexRect>,
    palette_source: Option<PaletteSource>,
}

pub struct FurniContent<'a> {
    pub kind: &'a str,
    pub loaded: &'a Loaded,
}

impl Loaded {
    pub fn sprite(&self, name: &str) -> Option<(TexRect, AssetFrame)> {
        let frame = *self.library.asset(name)?;
        Some((self.sheet?.sub(frame.x, frame.y, frame.w, frame.h)?, frame))
    }
}

enum Content {
    Library(Box<Loaded>),
    Image(TexRect),
    Skin(Box<Skin>),
}

enum Slot {
    Loading,
    Ready { content: Content, region: Option<Region>, last_used: Cell<u64> },
    Failed,
}

pub fn decode_parts(name: &str, json: &[u8], png: Bytes) -> Result<Decoded, String> {
    let mut library = Library::from_parts(name, json, Some(png)).map_err(|e| e.to_string())?;
    let pixels = match library.sheet.take() {
        Some(png) => Some(fit_sheet(&mut library, decode_png_premultiplied(&png).map_err(|e| e.to_string())?, render::atlas::MAX_PAGE_SIZE).0),
        None => None,
    };
    Ok(Decoded::Library(library, pixels, None))
}

fn touch<'a>(
    slots: &'a mut AHashMap<Box<str>, Slot>,
    fetcher: &mut Fetcher<Decoded>,
    frame: u64,
    key: &str,
    url: impl FnOnce() -> Option<String>,
    decode: Decode<Decoded>,
) -> Option<&'a Content> {
    if !slots.contains_key(key) {
        let url = url()?;
        fetcher.request(key, &url, decode);
        slots.insert(key.into(), Slot::Loading);
        return None;
    }
    match slots.get_mut(key)? {
        Slot::Ready { content, last_used, .. } => {
            last_used.set(frame);
            Some(content)
        }
        _ => None,
    }
}

pub struct AssetStore {
    pub masks: Option<HitMasks>,
    pub aliases: ObjectAliases,
    fetcher: Fetcher<Decoded>,
    adopted: Vec<(Box<str>, Decoded)>,
    released: Vec<Region>,
    slots: AHashMap<Box<str>, Slot>,
    frame: u64,
    evict_after: u64,
    idle: Vec<(u64, Box<str>)>,
    evictions: u64,
    pub gpu_budget: u64,
    pub http: Http,
}

impl AssetStore {
    pub fn new(http: Http, workers: usize, gpu_budget: u64) -> Self {
        Self {
            masks: None,
            aliases: ObjectAliases::default(),
            fetcher: Fetcher::new(http.clone(), workers),
            adopted: Vec::new(),
            released: Vec::new(),
            slots: AHashMap::new(),
            frame: 0,
            evict_after: 0,
            idle: Vec::new(),
            evictions: 0,
            gpu_budget,
            http,
        }
    }

    fn touch(&mut self, key: &str, url: impl FnOnce() -> Option<String>, decode: Decode<Decoded>) -> Option<&Content> {
        touch(&mut self.slots, &mut self.fetcher, self.frame, key, url, decode)
    }

    pub fn furni<'a>(&'a mut self, class: &'a str, gamedata: &Gamedata) -> Option<FurniContent<'a>> {
        let key = base_class(class);
        let aliases = &self.aliases;
        let content = touch(&mut self.slots, &mut self.fetcher, self.frame, key, || gamedata.furni_url(class, aliases), decode_library)?;
        match content {
            Content::Library(loaded) => Some(FurniContent { kind: aliases.alias(key), loaded }),
            _ => None,
        }
    }

    pub fn library(&mut self, key: &str, url: impl FnOnce() -> Option<String>) -> Option<&Loaded> {
        match self.touch(key, url, decode_library)? {
            Content::Library(lib) => Some(lib),
            _ => None,
        }
    }

    pub fn pet(&mut self, key: &str, name: &str, gamedata: &Gamedata) -> Option<&Loaded> {
        self.library(key, || gamedata.pet_url(name))
    }

    pub fn palette_sheet(&mut self, key: &str, library: &str, palette: i32) -> Option<TexRect> {
        if !self.slots.contains_key(key) {
            let colored = match self.slots.get(library) {
                Some(Slot::Ready { content: Content::Library(loaded), .. }) => colorize(loaded, palette),
                _ => return None,
            };
            match colored {
                Some(rgba) => self.adopt(key, Decoded::Image(rgba)),
                None => {
                    self.slots.insert(key.into(), Slot::Failed);
                }
            }
            return None;
        }
        match self.touch(key, || None, decode_image)? {
            Content::Image(rect) => Some(*rect),
            _ => None,
        }
    }

    pub fn image(&mut self, key: &str, url: impl FnOnce() -> Option<String>) -> Option<TexRect> {
        match self.touch(key, url, decode_image)? {
            Content::Image(rect) => Some(*rect),
            _ => None,
        }
    }

    pub fn peek_image(&self, key: &str) -> Option<TexRect> {
        match self.slots.get(key) {
            Some(Slot::Ready { content: Content::Image(rect), last_used, .. }) => {
                last_used.set(self.frame);
                Some(*rect)
            }
            _ => None,
        }
    }

    pub fn request_image(&mut self, key: &str, url: impl FnOnce() -> Option<String>) {
        let _ = self.touch(key, url, decode_image);
    }

    pub fn request_half_image(&mut self, key: &str, url: impl FnOnce() -> Option<String>) {
        let _ = self.touch(key, url, decode_half_image);
    }

    pub fn request_skin(&mut self, key: &str, url: impl FnOnce() -> Option<String>) {
        let _ = self.touch(key, url, decode_skin);
    }

    pub fn skin(&self, key: &str) -> Option<&Skin> {
        match self.slots.get(key) {
            Some(Slot::Ready { content: Content::Skin(skin), last_used, .. }) => {
                last_used.set(self.frame);
                Some(skin)
            }
            _ => None,
        }
    }

    pub fn peek(&self, key: &str) -> Option<&Loaded> {
        match self.slots.get(key) {
            Some(Slot::Ready { content: Content::Library(lib), last_used, .. }) => {
                last_used.set(self.frame);
                Some(lib)
            }
            _ => None,
        }
    }

    pub fn contains(&self, key: &str) -> bool {
        self.slots.contains_key(key)
    }

    pub fn is_failed(&self, key: &str) -> bool {
        matches!(self.slots.get(key), Some(Slot::Failed))
    }

    pub fn adopt(&mut self, key: &str, decoded: Decoded) {
        self.slots.insert(key.into(), Slot::Loading);
        self.adopted.push((key.into(), decoded));
    }

    pub fn release(&mut self, key: &str) {
        match self.slots.remove(key) {
            Some(Slot::Ready { region: Some(region), .. }) => self.released.push(region),
            Some(Slot::Loading) => self.adopted.retain(|(k, _)| &**k != key),
            _ => {}
        }
    }

    pub fn pump(&mut self, renderer: &mut Renderer) -> usize {
        self.frame += 1;
        for region in self.released.drain(..) {
            renderer.free(region);
        }
        let mut arrived = 0;
        let adopted = std::mem::take(&mut self.adopted).into_iter().map(|(key, d)| (key.to_string(), Ok(d)));
        let fetched = std::iter::from_fn(|| self.fetcher.poll()).map(|done| (done.key, done.result.map_err(|e| e.to_string())));
        let results: Vec<(String, Result<Decoded, String>)> = adopted.chain(fetched).collect();
        for (key, result) in results {
            let slot = match result {
                Ok(decoded) => {
                    let upload = |p: &Rgba, renderer: &mut Renderer| renderer.upload(p.width, p.height, &p.pixels);
                    let (content, region) = match decoded {
                        Decoded::Library(library, pixels, palette_source) => {
                            let region = pixels.as_ref().and_then(|p| upload(p, renderer));
                            if let (Some(r), Some(p)) = (&region, &pixels) {
                                self.masks.get_or_insert_with(|| HitMasks::new(renderer.atlas.page_size)).mark(r.rect, &p.pixels);
                            }
                            let sheet = region.as_ref().map(|r| r.rect);
                            (Content::Library(Box::new(Loaded { library, sheet, palette_source })), region)
                        }
                        Decoded::Image(pixels) => {
                            let region = upload(&pixels, renderer);
                            (Content::Image(region.as_ref().map(|r| r.rect).unwrap_or_default()), region)
                        }
                        Decoded::Skin(skin) => (Content::Skin(Box::new(skin)), None),
                    };
                    arrived += 1;
                    Slot::Ready { content, region, last_used: Cell::new(self.frame) }
                }
                Err(e) => {
                    log::warn!("asset {key}: {e}");
                    Slot::Failed
                }
            };
            self.slots.insert(key.into(), slot);
        }
        if renderer.atlas.used_bytes() > self.gpu_budget && self.frame >= self.evict_after {
            self.evict(renderer);
        }
        arrived
    }

    fn evict(&mut self, renderer: &mut Renderer) {
        let mut idle = std::mem::take(&mut self.idle);
        idle.clear();
        let mut busy_since = u64::MAX;
        for (k, s) in &self.slots {
            let Slot::Ready { last_used, .. } = s else { continue };
            if self.frame.saturating_sub(last_used.get()) > IDLE_FRAMES {
                idle.push((last_used.get(), k.clone()));
            } else {
                busy_since = busy_since.min(last_used.get());
            }
        }
        idle.sort_unstable();
        for (_, key) in idle.drain(..) {
            if renderer.atlas.used_bytes() <= self.gpu_budget {
                break;
            }
            if let Some(Slot::Ready { region: Some(region), .. }) = self.slots.remove(&key) {
                renderer.free(region);
                self.evictions += 1;
            }
        }
        self.idle = idle;
        if renderer.atlas.used_bytes() > self.gpu_budget {
            self.evict_after = busy_since.saturating_add(IDLE_FRAMES + 1);
        }
    }

    pub fn epoch(&self) -> u64 {
        self.evictions.wrapping_add(self.frame / KEEP_ALIVE_FRAMES)
    }

    pub fn stats(&self) -> (usize, usize) {
        let ready = self.slots.values().filter(|s| matches!(s, Slot::Ready { .. })).count();
        (ready, self.slots.len())
    }
}
