use std::cell::Cell;

use ::assets::aliases::ObjectAliases;
use ::assets::emission::measure;
use ::assets::fetch::{Decode, FetchError, Fetcher, Http};
use ::assets::gamedata::{Gamedata, base_class};
use ::assets::image::{Rgba, average_color, decode_png, decode_png_premultiplied, decode_premultiplied, premultiply};
use ::assets::library::{AssetFrame, Library};
use ::assets::packing::fit_sheet;
use ahash::{AHashMap, AHashSet};
use platform::clock::{Duration, Instant};
use bytes::Bytes;
use render::{Region, Renderer, TexRect};

use self::origin::{Origin, SheetSource};
use super::pick::HitMasks;

mod origin;

const BODY_PARTS: &str = "hh_human";
const IDLE_FRAMES: u64 = 1800;
const KEEP_ALIVE_FRAMES: u64 = IDLE_FRAMES / 2;
const SETTLING_FRAMES: u64 = 300;

pub enum Decoded {
    Library(Box<Library>, Option<Rgba>, Option<SheetSource>),
    Image(Rgba),
}

fn decode_library(bytes: Bytes) -> Result<Decoded, String> {
    let mut library = Library::from_hab(bytes).map_err(|e| e.to_string())?;
    let png = library.sheet.take();
    let (pixels, packing) = match &png {
        Some(png) => {
            let (sheet, packing) = fit_sheet(&mut library, decode_png_premultiplied(png).map_err(|e| e.to_string())?, render::atlas::MAX_PICTURE_SIZE);
            (Some(sheet), packing)
        }
        None => (None, None),
    };
    if let Some(sheet) = pixels.as_ref().filter(|_| !library.name.starts_with(BODY_PARTS)) {
        library.emissions = measure(&library, sheet);
    }
    let source = png.filter(|_| !library.palettes.is_empty()).map(|png| SheetSource { png, packing });
    Ok(Decoded::Library(Box::new(library), pixels, source))
}

fn colorize(loaded: &Loaded, palette: i32) -> Option<Rgba> {
    let palette = loaded.library.palette(&palette.to_string())?;
    let SheetSource { png, packing } = loaded.source.as_ref()?;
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

pub struct Loaded {
    pub library: Library,
    pub sheet: Option<TexRect>,
    source: Option<SheetSource>,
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

#[derive(Clone, Copy)]
pub enum SpriteOrigin<'a> {
    Library { key: &'a str, name: &'a str },
    Image { key: &'a str, at: (u16, u16), average: u32 },
}

fn offset_in(sheet: TexRect, tex: TexRect) -> Option<(u16, u16)> {
    let at = (tex.x.checked_sub(sheet.x)?, tex.y.checked_sub(sheet.y)?);
    (sheet.page == tex.page && at.0 + tex.w <= sheet.w && at.1 + tex.h <= sheet.h).then_some(at)
}

enum Content {
    Library(Box<Loaded>),
    Image { rect: TexRect, average: u32 },
}

const UPLOAD_TIME: Duration = Duration::from_millis(6);
const MAX_AVERAGED_SIZE: u32 = 200;
const NO_AVERAGE: u32 = 0xFF_FF_FF;

fn is_small(image: &Rgba) -> bool {
    image.width <= MAX_AVERAGED_SIZE && image.height <= MAX_AVERAGED_SIZE
}

enum Slot {
    Loading(Option<Origin>),
    Ready { content: Content, region: Option<Region>, last_used: Cell<u64>, origin: Origin },
    Failed,
}

pub fn decode_parts(name: &str, json: &[u8], png: Bytes) -> Result<Decoded, String> {
    let mut library = Library::from_parts(name, json, Some(png)).map_err(|e| e.to_string())?;
    let (pixels, source) = match library.sheet.take() {
        Some(png) => {
            let (sheet, packing) = fit_sheet(&mut library, decode_png_premultiplied(&png).map_err(|e| e.to_string())?, render::atlas::MAX_PICTURE_SIZE);
            (Some(sheet), Some(SheetSource { png, packing }))
        }
        None => (None, None),
    };
    Ok(Decoded::Library(Box::new(library), pixels, source))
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
        slots.insert(key.into(), Slot::Loading(Some(Origin::Url { url: url.into(), decode })));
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
    blank: AHashSet<Box<str>>,
    kept: AHashSet<Box<str>>,
    frame: u64,
    evict_after: u64,
    moves: u64,
    moved_at: u64,
    idle: Vec<(u64, Box<str>)>,
    homeless: Vec<Box<str>>,
    evictions: u64,
    arrivals: u64,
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
            blank: AHashSet::new(),
            kept: AHashSet::new(),
            frame: 0,
            evict_after: 0,
            moves: 0,
            moved_at: 0,
            idle: Vec::new(),
            homeless: Vec::new(),
            evictions: 0,
            arrivals: 0,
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
                Some(rgba) => {
                    self.adopt(key, Decoded::Image(rgba));
                    self.slots.insert(key.into(), Slot::Loading(Some(Origin::Palette { library: library.into(), palette })));
                }
                None => {
                    self.slots.insert(key.into(), Slot::Failed);
                }
            }
            return None;
        }
        match self.touch(key, || None, decode_image)? {
            Content::Image { rect, .. } => Some(*rect),
            _ => None,
        }
    }

    pub fn image(&mut self, key: &str, url: impl FnOnce() -> Option<String>) -> Option<TexRect> {
        match self.touch(key, url, decode_image)? {
            Content::Image { rect, .. } => Some(*rect),
            _ => None,
        }
    }

    pub fn peek_image(&self, key: &str) -> Option<TexRect> {
        match self.slots.get(key) {
            Some(Slot::Ready { content: Content::Image { rect, .. }, last_used, .. }) => {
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


    pub fn peek(&self, key: &str) -> Option<&Loaded> {
        match self.slots.get(key) {
            Some(Slot::Ready { content: Content::Library(lib), last_used, .. }) => {
                last_used.set(self.frame);
                Some(lib)
            }
            _ => None,
        }
    }

    pub fn origin_of(&self, tex: TexRect) -> Option<SpriteOrigin<'_>> {
        self.slots.iter().find_map(|(key, slot)| match slot {
            Slot::Ready { content: Content::Library(loaded), .. } => {
                let at = offset_in(loaded.sheet?, tex)?;
                loaded.library.image_name(at, (tex.w, tex.h)).map(|name| SpriteOrigin::Library { key, name })
            }
            Slot::Ready { content: Content::Image { rect, average }, .. } => {
                offset_in(*rect, tex).map(|at| SpriteOrigin::Image { key, at, average: *average })
            }
            _ => None,
        })
    }

    pub fn pin(&self, key: &str) -> bool {
        match self.slots.get(key) {
            Some(Slot::Ready { last_used, .. }) => {
                last_used.set(self.frame);
                true
            }
            _ => false,
        }
    }

    pub fn contains(&self, key: &str) -> bool {
        self.slots.contains_key(key)
    }

    pub fn retry(&mut self, key: &str) {
        if self.is_failed(key) {
            self.slots.remove(key);
        }
    }

    pub fn is_failed(&self, key: &str) -> bool {
        matches!(self.slots.get(key), Some(Slot::Failed))
    }

    pub fn adopt(&mut self, key: &str, decoded: Decoded) {
        self.blank.remove(key);
        self.slots.insert(key.into(), Slot::Loading(None));
        self.adopted.push((key.into(), decoded));
    }

    pub fn keep(&mut self, key: &str, decoded: Decoded) {
        self.adopt(key, decoded);
        self.kept.insert(key.into());
    }

    pub fn release(&mut self, key: &str) {
        self.blank.remove(key);
        self.kept.remove(key);
        match self.slots.remove(key) {
            Some(Slot::Ready { region: Some(region), .. }) => self.released.push(region),
            Some(Slot::Loading(_)) => self.adopted.retain(|(k, _)| &**k != key),
            _ => {}
        }
    }

    pub fn pump(&mut self, renderer: &mut Renderer) -> usize {
        self.frame += 1;
        for region in self.released.drain(..) {
            renderer.free(region);
        }
        let mut arrived = 0;
        for (key, decoded) in std::mem::take(&mut self.adopted) {
            arrived += self.settle(key, Ok(decoded), renderer);
        }
        let started = Instant::now();
        while (started.elapsed() < UPLOAD_TIME || self.is_refilling())
            && let Some(done) = self.fetcher.poll()
        {
            arrived += self.settle(done.key.into(), done.result, renderer);
        }
        if self.is_crowded(renderer) && self.frame >= self.evict_after {
            self.evict(renderer);
        }
        arrived
    }

    fn is_crowded(&self, renderer: &Renderer) -> bool {
        !self.homeless.is_empty() || renderer.atlas.used_bytes() > self.gpu_budget
    }

    fn settle(&mut self, key: Box<str>, result: Result<Decoded, FetchError>, renderer: &mut Renderer) -> usize {
        if self.blank.remove(&key) {
            self.refill(&key, result, renderer);
            return 0;
        }
        let slot = match result {
            Ok(decoded) => {
                let known = match self.slots.get_mut(&key) {
                    Some(Slot::Loading(origin)) => origin.take(),
                    _ => None,
                };
                let upload = |p: &Rgba, renderer: &mut Renderer| renderer.upload(p.width, p.height, &p.pixels);
                let (content, region, origin) = match decoded {
                    Decoded::Library(library, pixels, source) => {
                        let region = pixels.as_ref().and_then(|p| upload(p, renderer));
                        if let (None, Some(p)) = (&region, &pixels) {
                            log::warn!("asset {key}: its sheet of {}x{} does not fit in the graphics memory", p.width, p.height);
                            self.homeless.push(key.clone());
                        }
                        if let (Some(r), Some(p)) = (&region, &pixels) {
                            self.masks.get_or_insert_with(|| HitMasks::new(renderer.atlas.page_size)).mark(r.rect, &p.pixels);
                        }
                        let sheet = region.as_ref().map(|r| r.rect);
                        (Content::Library(Box::new(Loaded { library: *library, sheet, source })), region, known.unwrap_or(Origin::Sheet))
                    }
                    Decoded::Image(pixels) => {
                        let region = upload(&pixels, renderer);
                        if region.is_none() {
                            self.homeless.push(key.clone());
                        }
                        let rect = region.as_ref().map(|r| r.rect).unwrap_or_default();
                        self.masks.get_or_insert_with(|| HitMasks::new(renderer.atlas.page_size)).mark(rect, &pixels.pixels);
                        let average = if is_small(&pixels) { average_color(&pixels) } else { NO_AVERAGE };
                        (Content::Image { rect, average }, region, known.unwrap_or(Origin::Pixels(pixels)))
                    }
                };
                Slot::Ready { content, region, last_used: Cell::new(self.frame), origin }
            }
            Err(e) => {
                log::warn!("asset {key}: {e}");
                Slot::Failed
            }
        };
        let arrived = usize::from(matches!(slot, Slot::Ready { .. }));
        self.arrivals += 1;
        self.slots.insert(key, slot);
        arrived
    }

    fn drop_slot(&mut self, key: &str, renderer: &mut Renderer) {
        self.blank.remove(key);
        if let Some(Slot::Ready { region: Some(region), .. }) = self.slots.remove(key) {
            renderer.free(region);
            self.evictions += 1;
        }
    }

    fn evict(&mut self, renderer: &mut Renderer) {
        let mut idle = std::mem::take(&mut self.idle);
        let busy_since = self.find_idle(&mut idle);
        let evictions = self.evictions;
        for (_, key) in idle.drain(..) {
            if !self.is_crowded(renderer) {
                break;
            }
            self.drop_slot(&key, renderer);
        }
        self.idle = idle;
        if self.evictions != evictions {
            self.rehouse();
        }
        if self.is_crowded(renderer) {
            self.evict_after = self.next_eviction(busy_since);
        }
    }

    pub fn enter_room(&mut self) {
        self.moves += 1;
        self.moved_at = self.frame;
        self.evict_after = self.evict_after.min(self.settled_at());
    }

    fn settled_at(&self) -> u64 {
        self.moved_at + SETTLING_FRAMES + 1
    }

    fn next_eviction(&self, busy_since: u64) -> u64 {
        let unused = busy_since.saturating_add(IDLE_FRAMES + 1);
        if self.frame < self.settled_at() { unused.min(self.settled_at()) } else { unused }
    }

    fn is_idle(&self, last_used: u64) -> bool {
        let is_left_behind = last_used < self.moved_at && self.frame >= self.settled_at();
        is_left_behind || self.frame.saturating_sub(last_used) > IDLE_FRAMES
    }

    fn find_idle(&self, idle: &mut Vec<(u64, Box<str>)>) -> u64 {
        idle.clear();
        let mut busy_since = u64::MAX;
        for (key, slot) in &self.slots {
            let Slot::Ready { last_used, .. } = slot else { continue };
            if self.kept.contains(key) {
                continue;
            }
            if self.is_idle(last_used.get()) {
                idle.push((last_used.get(), key.clone()));
            } else {
                busy_since = busy_since.min(last_used.get());
            }
        }
        idle.sort_unstable();
        busy_since
    }

    pub fn arrivals(&self) -> u64 {
        self.arrivals
    }

    pub fn epoch(&self) -> u64 {
        self.evictions.wrapping_add(self.frame / KEEP_ALIVE_FRAMES).wrapping_add(self.moves)
    }

    pub fn evictions(&self) -> u64 {
        self.evictions
    }

    pub fn stats(&self) -> (usize, usize) {
        let ready = self.slots.values().filter(|s| matches!(s, Slot::Ready { .. })).count();
        (ready, self.slots.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn textures_are_traced_back_to_their_sheet() {
        let sheet = TexRect { page: 1, x: 10, y: 20, w: 30, h: 30 };
        assert_eq!(offset_in(sheet, TexRect { page: 1, x: 12, y: 25, w: 5, h: 5 }), Some((2, 5)));
        assert_eq!(offset_in(sheet, TexRect { page: 1, x: 38, y: 25, w: 5, h: 5 }), None);
        assert_eq!(offset_in(sheet, TexRect { page: 0, x: 12, y: 25, w: 5, h: 5 }), None);
    }

    #[test]
    fn a_picture_without_room_waits_with_its_pixels_and_a_downloaded_one_is_asked_for_again() {
        let mut assets = AssetStore::new(Http::new(None), 0, 0);
        let homeless = |origin| Slot::Ready {
            content: Content::Image { rect: TexRect::default(), average: 0 },
            region: None,
            last_used: Cell::new(0),
            origin,
        };
        let pixels = Rgba { width: 1, height: 1, pixels: vec![255; 4] };
        assets.slots.insert("ours".into(), homeless(Origin::Pixels(pixels)));
        assets.slots.insert("of the hotel".into(), homeless(Origin::Url { url: "file:///a.png".into(), decode: decode_image }));
        assets.homeless = vec!["ours".into(), "of the hotel".into(), "gone".into()];
        assets.rehouse();
        assert!(assets.homeless.is_empty() && !assets.contains("of the hotel"));
        assert!(matches!(assets.slots.get("ours"), Some(Slot::Loading(None))));
        assert!(matches!(assets.adopted.as_slice(), [(key, Decoded::Image(image))] if &**key == "ours" && image.width == 1));
    }

    #[test]
    fn what_was_only_used_before_entering_a_room_is_idle_soon() {
        let mut assets = AssetStore::new(Http::new(None), 0, 0);
        assets.frame = 1000;
        let epoch = assets.epoch();
        assets.enter_room();
        assert_ne!(assets.epoch(), epoch, "what is still shown is asked for again");
        assets.frame += SETTLING_FRAMES;
        assert!(!assets.is_idle(999));
        assert_eq!(assets.next_eviction(999), assets.frame + 1);
        assets.frame += 1;
        assert!(assets.is_idle(999) && !assets.is_idle(1000));
        assert_eq!(assets.next_eviction(1000), 1001 + IDLE_FRAMES);
        assets.frame = 1001 + IDLE_FRAMES;
        assert!(assets.is_idle(1000));
    }

    #[test]
    fn what_is_kept_is_never_idle_until_it_is_released() {
        let mut assets = AssetStore::new(Http::new(None), 0, 0);
        let ready = |last_used: u64| Slot::Ready {
            content: Content::Image { rect: TexRect::default(), average: 0 },
            region: None,
            last_used: Cell::new(last_used),
            origin: Origin::Sheet,
        };
        assets.keep("ours", Decoded::Image(Rgba { width: 0, height: 0, pixels: Vec::new() }));
        assets.slots.insert("ours".into(), ready(0));
        assets.slots.insert("of the hotel".into(), ready(1));
        assets.frame = 2 * IDLE_FRAMES;
        let mut idle = Vec::new();
        assets.find_idle(&mut idle);
        assert_eq!(idle, [(1, "of the hotel".into())]);
        assets.release("ours");
        assert!(!assets.contains("ours") && assets.kept.is_empty());
    }
}
