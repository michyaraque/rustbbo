use assets::fetch::Fetcher;
use assets::image::{Rgba, decode_png};
use bytes::Bytes;

use crate::habbicons::library::{ANIMATION_PATH, COLLECTION_SHEET_FILE, Library, Load, METADATA_FILE, Metadata, SPRITESHEET_FILE};

const WORKERS: usize = 2;
const METADATA: &str = "metadata";
const SHEET: &str = "sheet";
const COLLECTIONS: &str = "collections";
const ANIMATION: &str = "animation:";

pub enum Fetched {
    Metadata(Box<Metadata>),
    Image(Rgba),
}

fn decode_metadata(bytes: Bytes) -> Result<Fetched, String> {
    Metadata::parse(&bytes).map(|m| Fetched::Metadata(Box::new(m)))
}

fn decode_image(bytes: Bytes) -> Result<Fetched, String> {
    decode_png(&bytes).map(Fetched::Image).map_err(|e| e.to_string())
}

fn image(result: Result<Fetched, String>) -> Result<Rgba, String> {
    match result? {
        Fetched::Image(image) => Ok(image),
        Fetched::Metadata(_) => Err("unexpected metadata".into()),
    }
}

#[derive(Default)]
pub struct Loader {
    fetcher: Option<Fetcher<Fetched>>,
}

impl Loader {
    pub fn pump(&mut self, http: &assets::fetch::Http, library: &mut Library) -> bool {
        let was_loaded = library.loaded();
        if library.metadata == Load::Requested
            && let Some(root) = library.root.clone()
        {
            let fetcher = self.fetcher.get_or_insert_with(|| Fetcher::new(http.clone(), WORKERS));
            fetcher.request(METADATA, &format!("{root}{METADATA_FILE}"), decode_metadata);
            fetcher.request(SHEET, &format!("{root}{SPRITESHEET_FILE}"), decode_image);
            fetcher.request(COLLECTIONS, &format!("{root}{COLLECTION_SHEET_FILE}"), decode_image);
            library.metadata = Load::Loading;
            library.sheet_state = Load::Loading;
            library.collection_state = Load::Loading;
        }
        if !library.wanted_animations.is_empty()
            && let Some(root) = library.root.clone()
        {
            let fetcher = self.fetcher.get_or_insert_with(|| Fetcher::new(http.clone(), WORKERS));
            for id in std::mem::take(&mut library.wanted_animations) {
                fetcher.request(&format!("{ANIMATION}{id}"), &format!("{root}{ANIMATION_PATH}{id}.png"), decode_image);
                library.animation_loading(id);
            }
        }
        let Some(fetcher) = self.fetcher.as_mut() else { return false };
        while let Some(done) = fetcher.poll() {
            let result = done.result.map_err(|e| e.to_string());
            match done.key.as_str() {
                METADATA => library.metadata_arrived(result.and_then(|f| match f {
                    Fetched::Metadata(m) => Ok(*m),
                    Fetched::Image(_) => Err("unexpected image".into()),
                })),
                SHEET => library.sheet_arrived(image(result)),
                COLLECTIONS => library.collection_sheet_arrived(image(result)),
                key => {
                    if let Some(id) = key.strip_prefix(ANIMATION).and_then(|id| id.parse().ok()) {
                        library.animation_arrived(id, image(result));
                    }
                }
            }
        }
        !was_loaded && library.loaded()
    }
}
