use ahash::AHashMap;
use bytes::Bytes;
use oc_assets::fetch::{Fetcher, Http};
use oc_assets::image::{Rgba, decode_png_premultiplied};
use oc_assets::library::{AssetFrame, Library};
use oc_render::{Region, Renderer, TexRect};

const IDLE_FRAMES: u64 = 1800;

pub struct Decoded {
    library: Library,
    pixels: Option<Rgba>,
}

fn decode(bytes: Bytes) -> Result<Decoded, String> {
    let mut library = Library::from_hab(bytes).map_err(|e| e.to_string())?;
    let pixels = match library.sheet.take() {
        Some(png) => Some(decode_png_premultiplied(&png).map_err(|e| e.to_string())?),
        None => None,
    };
    Ok(Decoded { library, pixels })
}

pub struct Loaded {
    pub library: Library,
    pub sheet: Option<TexRect>,
    region: Option<Region>,
    last_used: u64,
}

impl Loaded {
    pub fn sprite(&self, name: &str) -> Option<(TexRect, AssetFrame)> {
        let frame = *self.library.asset(name)?;
        Some((self.sheet?.sub(frame.x, frame.y, frame.w, frame.h)?, frame))
    }
}

enum Slot {
    Loading,
    Ready(Box<Loaded>),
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
        Self { fetcher: Fetcher::new(http.clone(), workers, decode), slots: AHashMap::new(), frame: 0, gpu_budget, http }
    }

    pub fn library(&mut self, key: &str, url: impl FnOnce() -> Option<String>) -> Option<&Loaded> {
        let frame = self.frame;
        if !self.slots.contains_key(key) {
            let url = url()?;
            self.fetcher.request(key, &url);
            self.slots.insert(key.into(), Slot::Loading);
            return None;
        }
        match self.slots.get_mut(key) {
            Some(Slot::Ready(lib)) => {
                lib.last_used = frame;
                Some(lib)
            }
            _ => None,
        }
    }

    pub fn peek(&self, key: &str) -> Option<&Loaded> {
        match self.slots.get(key) {
            Some(Slot::Ready(lib)) => Some(lib),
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
                    arrived += 1;
                    Slot::Ready(Box::new(Loaded { sheet: region.as_ref().map(|r| r.rect), region, library: decoded.library, last_used: self.frame }))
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
                Slot::Ready(l) if self.frame.saturating_sub(l.last_used) > IDLE_FRAMES => Some((l.last_used, k.clone())),
                _ => None,
            })
            .collect();
        idle.sort();
        for (_, key) in idle {
            if renderer.atlas.used_bytes() <= self.gpu_budget {
                break;
            }
            if let Some(Slot::Ready(lib)) = self.slots.remove(&key)
                && let Some(region) = lib.region
            {
                renderer.free(region);
            }
        }
    }

    pub fn stats(&self) -> (usize, usize) {
        let ready = self.slots.values().filter(|s| matches!(s, Slot::Ready(_))).count();
        (ready, self.slots.len())
    }
}
