use ahash::{AHashMap, AHashSet};
use assets::fetch::Http;
use proto::messages::GroupEditorData;

use super::layers::{LayerOptions, grid_part};
use super::parts::{self, Lookup, PartStore};
use crate::engine::assets::{AssetStore, Decoded};

const PART_PREFIX: &str = "group_editor_part:";
const STACK_PREFIX: &str = "group_editor_badge:";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PartPicture {
    pub base: bool,
    pub part: i32,
    pub color: i32,
    pub grid: (i32, i32),
}

impl PartPicture {
    pub fn of(options: &LayerOptions) -> Option<Self> {
        (options.part >= 0).then_some(Self { base: options.is_base(), part: options.part, color: options.color, grid: options.grid })
    }

    fn key(&self) -> String {
        let list = if self.base { 'b' } else { 's' };
        format!("{PART_PREFIX}{list}{}:{}:{}:{}", self.part, self.color, self.grid.0, self.grid.1)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Picture {
    Part(PartPicture),
    Stack(Vec<PartPicture>),
}

enum Made {
    Ready(assets::image::Rgba),
    Pending,
    Never,
}

#[derive(Default)]
pub struct Pictures {
    store: PartStore,
    wanted: AHashMap<String, Picture>,
    marked: AHashSet<String>,
    adopted: AHashSet<String>,
    epoch: Option<u64>,
    dirty: bool,
}

impl Pictures {
    pub fn begin(&mut self) {
        self.marked.clear();
    }

    pub fn part(&mut self, picture: PartPicture) -> String {
        let key = picture.key();
        self.want(key.clone(), Picture::Part(picture));
        key
    }

    pub fn stack(&mut self, pictures: Vec<PartPicture>) -> String {
        let key = format!("{STACK_PREFIX}{}", pictures.iter().map(PartPicture::key).collect::<Vec<_>>().join("|"));
        self.want(key.clone(), Picture::Stack(pictures));
        key
    }

    fn want(&mut self, key: String, picture: Picture) {
        self.marked.insert(key.clone());
        if !self.wanted.contains_key(&key) {
            self.wanted.insert(key, picture);
            self.dirty = true;
        }
    }

    pub fn end(&mut self, assets: &mut AssetStore) {
        let marked = &self.marked;
        let stale: Vec<String> = self.wanted.keys().filter(|k| !marked.contains(*k)).cloned().collect();
        for key in stale {
            self.wanted.remove(&key);
            if self.adopted.remove(&key) {
                assets.release(&key);
            }
        }
    }

    pub fn clear(&mut self, assets: &mut AssetStore) {
        self.begin();
        self.end(assets);
        self.store.trim();
    }

    fn make(&mut self, http: &Http, base_url: &str, data: &GroupEditorData, picture: &PartPicture) -> Made {
        let options =
            LayerOptions { layer: if picture.base { 0 } else { 1 }, part: picture.part, color: picture.color, grid: picture.grid };
        let Some(part) = grid_part(&options, data, picture.part) else { return Made::Never };
        let Some(tint) = usize::try_from(picture.color).ok().and_then(|i| data.badge_colors.get(i)).map(|c| c.color) else {
            return Made::Never;
        };
        let Some(image_url) = parts::part_url(base_url, &part.file_name) else { return Made::Never };
        let mask_url = parts::part_url(base_url, &part.mask_file_name);
        let mut state = |url: &str| match self.store.get(http, url) {
            Lookup::Ready => Some(true),
            Lookup::Pending => Some(false),
            Lookup::Failed => None,
        };
        let (Some(image_ready), Some(mask_ready)) = (state(&image_url), mask_url.as_deref().map_or(Some(true), &mut state)) else {
            return Made::Never;
        };
        if !(image_ready && mask_ready) {
            return Made::Pending;
        }
        let (Some(image), mask) = (self.store.peek(&image_url), mask_url.as_deref().and_then(|u| self.store.peek(u))) else {
            return Made::Never;
        };
        Made::Ready(parts::composite(image, mask, tint, picture.grid))
    }

    pub fn update(&mut self, assets: &mut AssetStore, base_url: &str, data: Option<&GroupEditorData>) -> bool {
        let arrived = self.store.poll();
        let epoch = assets.epoch();
        if !(self.dirty || arrived || self.epoch != Some(epoch)) {
            return false;
        }
        self.epoch = Some(epoch);
        self.dirty = false;
        let Some(data) = data else { return false };
        let http = assets.http.clone();
        let mut adopted = false;
        let wanted: Vec<(String, Picture)> =
            self.wanted.iter().filter(|(k, _)| !assets.contains(k) || assets.is_failed(k)).map(|(k, p)| (k.clone(), p.clone())).collect();
        for (key, picture) in wanted {
            let made = match &picture {
                Picture::Part(part) => self.make(&http, base_url, data, part),
                Picture::Stack(list) => {
                    let mut layers = Vec::new();
                    let mut pending = false;
                    for part in list {
                        match self.make(&http, base_url, data, part) {
                            Made::Ready(image) => layers.push(image),
                            Made::Pending => pending = true,
                            Made::Never => {}
                        }
                    }
                    if pending { Made::Pending } else { Made::Ready(parts::stack(&layers.iter().collect::<Vec<_>>())) }
                }
            };
            match made {
                Made::Ready(image) => {
                    assets.adopt(&key, Decoded::Image(image));
                    self.adopted.insert(key);
                    adopted = true;
                }
                Made::Pending => self.dirty = true,
                Made::Never => {}
            }
        }
        adopted
    }
}
