mod fetch;
mod text;

use std::path::{Path, PathBuf};

use fxtranslate::cache::Cache;
use fxtranslate::engine::Translation;
use fxtranslate::loader::load_translation;

use self::fetch::ModelFetch;
use crate::modules::game_chat::translate::engine::{Language, Pair};

const RESIDENT_MODELS: usize = 3;

pub fn cached(root: &Path, pair: Pair) -> bool {
    let cache = Cache::with_root(root.to_path_buf());
    let has = |from: Language, to: Language| cache.cached_model(from.tag(), to.tag()).is_some();
    has(pair.from, pair.to) || (has(pair.from, Language::English) && has(Language::English, pair.to))
}

pub struct Models {
    fetch: ModelFetch,
    cache: Cache,
    loaded: Vec<(Pair, Translation)>,
}

impl Models {
    pub fn new(root: PathBuf) -> Self {
        Self { fetch: ModelFetch::new(), cache: Cache::with_root(root), loaded: Vec::with_capacity(RESIDENT_MODELS) }
    }

    fn resident(&mut self, pair: Pair) -> Result<&Translation, String> {
        match self.loaded.iter().position(|(p, _)| *p == pair) {
            Some(at) => {
                let entry = self.loaded.remove(at);
                self.loaded.insert(0, entry);
            }
            None => {
                let translation = load_translation(&self.fetch, &self.cache, pair.from.tag(), pair.to.tag())?;
                self.loaded.truncate(RESIDENT_MODELS - 1);
                self.loaded.insert(0, (pair, translation));
            }
        }
        Ok(&self.loaded[0].1)
    }

    pub fn load(&mut self, pair: Pair) -> Result<(), String> {
        self.resident(pair).map(|_| ())
    }

    pub fn translate(&mut self, pair: Pair, source: &str) -> Result<String, String> {
        let translation = self.resident(pair)?;
        Ok(text::translate_with(source, |run| translation.translate_long(run)))
    }
}
