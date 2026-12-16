use ahash::AHashMap;
use bytes::Bytes;
use rustbbo_assets::fetch::{Decode, Fetcher, Http};
use rustbbo_assets::image::{Rgba, decode_png_premultiplied};
use rustbbo_assets::library::{AssetFrame, Library};
use rustbbo_render::{Region, Renderer, TexRect};

const IDLE_FRAMES: u64 = 1800;

pub struct Decoded {
    library: Option<Library>,
    pixels: Option<Rgba>,
}

fn decode_library(bytes: Bytes) -> Result<Decoded, String> {
    let mut library = Library::from_hab(bytes).map_err(|e| e.to_string())?;
    let pixels = match library.sheet.take() {
        Some(png) => Some(decode_png_premultiplied(&png).map_err(|e| e.to_string())?),
        None => None,
    };
    Ok(Decoded { library: Some(library), pixels })
}

fn decode_image(bytes: Bytes) -> Result<Decoded, String> {
    Ok(Decoded { library: None, pixels: Some(decode_png_premultiplied(&bytes).map_err(|e| e.to_string())?) })
}

pub struct Loaded {
    pub library: Library,
    pub sheet: Option<TexRect>,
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
}

enum Slot {
    Loading,
    Ready { content: Content, region: Option<Region>, last_used: u64 },
    Failed,
}

pub struct AssetStore {
    fetcher: Fetcher<Decoded>,
    slots: AHashMap<Box<str>, Slot>,
    frame: u64,
    pub gpu_budget: u64,
    pub http: Http,
}

impl AssetStore {
    pub fn new(http: Http, workers: usize, gpu_budget: u64) -> Self {
        Self { fetcher: Fetcher::new(http.clone(), workers), slots: AHashMap::new(), frame: 0, gpu_budget, http }
    }

    fn touch(&mut self, key: &str, url: impl FnOnce() -> Option<String>, decode: Decode<Decoded>) -> Option<&Content> {
        if !self.slots.contains_key(key) {
            let url = url()?;
            self.fetcher.request(key, &url, decode);
            self.slots.insert(key.into(), Slot::Loading);
            return None;
        }
        let frame = self.frame;
        match self.slots.get_mut(key)? {
            Slot::Ready { content, last_used, .. } => {
                *last_used = frame;
                Some(content)
            }
            _ => None,
        }
    }

    pub fn library(&mut self, key: &str, url: impl FnOnce() -> Option<String>) -> Option<&Loaded> {
        match self.touch(key, url, decode_library)? {
            Content::Library(lib) => Some(lib),
            Content::Image(_) => None,
        }
    }

    pub fn image(&mut self, key: &str, url: impl FnOnce() -> Option<String>) -> Option<TexRect> {
        match self.touch(key, url, decode_image)? {
            Content::Image(rect) => Some(*rect),
            Content::Library(_) => None,
        }
    }

    pub fn peek(&self, key: &str) -> Option<&Loaded> {
        match self.slots.get(key) {
            Some(Slot::Ready { content: Content::Library(lib), .. }) => Some(lib),
            _ => None,
        }
    }

    pub fn is_failed(&self, key: &str) -> bool {
        matches!(self.slots.get(key), Some(Slot::Failed))
    }

    pub fn pump(&mut self, renderer: &mut Renderer) -> usize {
        self.frame += 1;
        let mut arrived = 0;
        while let Some(done) = self.fetcher.poll() {
            let slot = match done.result {
                Ok(decoded) => {
                    let region = decoded.pixels.as_ref().and_then(|p| renderer.upload(p.width, p.height, &p.pixels));
                    let rect = region.as_ref().map(|r| r.rect);
                    let content = match decoded.library {
                        Some(library) => Content::Library(Box::new(Loaded { library, sheet: rect })),
                        None => Content::Image(rect.unwrap_or_default()),
                    };
                    arrived += 1;
                    Slot::Ready { content, region, last_used: self.frame }
                }
                Err(e) => {
                    log::warn!("asset {}: {e}", done.key);
                    Slot::Failed
                }
            };
            self.slots.insert(done.key.into(), slot);
        }
        if renderer.atlas.used_bytes() > self.gpu_budget {
            self.evict(renderer);
        }
        arrived
    }

    fn evict(&mut self, renderer: &mut Renderer) {
        let mut idle: Vec<(u64, Box<str>)> = self
            .slots
            .iter()
            .filter_map(|(k, s)| match s {
                Slot::Ready { last_used, .. } if self.frame.saturating_sub(*last_used) > IDLE_FRAMES => Some((*last_used, k.clone())),
                _ => None,
            })
            .collect();
        idle.sort();
        for (_, key) in idle {
            if renderer.atlas.used_bytes() <= self.gpu_budget {
                break;
            }
            if let Some(Slot::Ready { region: Some(region), .. }) = self.slots.remove(&key) {
                renderer.free(region);
            }
        }
    }

    pub fn stats(&self) -> (usize, usize) {
        let ready = self.slots.values().filter(|s| matches!(s, Slot::Ready { .. })).count();
        (ready, self.slots.len())
    }
}
