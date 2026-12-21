use ahash::AHashMap;
use assets::fetch::{Fetcher, Http};
use assets::image::{Rgba, decode_png};
use bytes::Bytes;

use super::effects::{Effect, EffectKind};

const WORKERS: usize = 4;
const FOLDER: &str = "Habbo-Stories/";

#[derive(Default)]
pub struct EffectImages {
    fetcher: Option<Fetcher<Rgba>>,
    images: AHashMap<String, Rgba>,
    missing: usize,
}

fn decode(bytes: Bytes) -> Result<Rgba, String> {
    decode_png(&bytes).map_err(|e| e.to_string())
}

impl EffectImages {
    pub fn preload(&mut self, http: &Http, library: &str, effects: impl Iterator<Item = &'static Effect>) {
        if self.fetcher.is_some() {
            return;
        }
        let mut fetcher = Fetcher::new(http.clone(), WORKERS);
        for effect in effects.filter(|e| matches!(e.kind, EffectKind::Composite(_))) {
            if fetcher.request(effect.name, &format!("{library}{FOLDER}{}.png", effect.name), decode) {
                self.missing += 1;
            }
        }
        self.fetcher = Some(fetcher);
    }

    pub fn poll(&mut self) {
        let Some(fetcher) = self.fetcher.as_mut() else { return };
        while let Some(done) = fetcher.poll() {
            self.missing -= 1;
            match done.result {
                Ok(image) => {
                    self.images.insert(done.key, image);
                }
                Err(e) => log::warn!("camera effect {}: {e}", done.key),
            }
        }
    }

    pub fn finished(&self) -> bool {
        self.fetcher.is_some() && self.missing == 0
    }

    pub fn get(&self, name: &str) -> Option<&Rgba> {
        self.images.get(name)
    }
}
