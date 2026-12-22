use std::hash::{Hash, Hasher};

use ahash::{AHashMap, AHasher};
use assets::gamedata::Gamedata;
use avatar::compose::{Composer, Pose};
use avatar::figure::{FigureEntry, SetGender, parse_figure};
use render::{ComposeKind, Quad, TexRect};
use room::furni::mannequin::Outfit;

use crate::content::AvatarContent;
use crate::engine::assets::AssetStore;
use crate::engine::compose::{Compositions, ImageKey};
use crate::imaging::figure_container::HEAD;
use crate::imaging::portrait::Faces;

pub const HEAD_SET: u32 = 99999;
pub const HEAD_COLOR: u32 = 99998;
pub const SIZE: (u16, u16) = (90, 130);

struct Doll {
    outfit: Outfit,
    direction: i32,
    settled: Option<u64>,
    key: ImageKey,
    quads: Vec<Quad>,
}

#[derive(Default)]
pub struct MannequinImages {
    composer: Composer,
    dolls: AHashMap<i32, Doll>,
}

pub struct Sources<'a> {
    pub avatar: &'a AvatarContent,
    pub gamedata: &'a Gamedata,
    pub assets: &'a mut AssetStore,
    pub compositions: &'a mut Compositions,
}

pub fn mannequin_head() -> FigureEntry {
    FigureEntry { kind: HEAD, set: HEAD_SET, colors: vec![HEAD_COLOR] }
}

fn key(outfit: &Outfit, direction: i32) -> ImageKey {
    let mut h = AHasher::default();
    ("mannequin", &outfit.figure, &outfit.gender, direction).hash(&mut h);
    ImageKey(h.finish())
}

impl Doll {
    fn new(outfit: &Outfit, direction: i32) -> Self {
        Self { outfit: outfit.clone(), direction, settled: None, key: key(outfit, direction), quads: Vec::new() }
    }

    fn compose(&mut self, composer: &mut Composer, sources: &mut Sources) {
        let mut figure = parse_figure(&self.outfit.figure);
        figure.retain(|entry| entry.kind != HEAD);
        figure.push(mannequin_head());
        sources.avatar.figure.complete(&mut figure, SetGender::parse(&self.outfit.gender));
        let direction = self.direction as u8;
        let mut faces = Faces { avatar: sources.avatar, gamedata: sources.gamedata, assets: sources.assets };
        if !faces.standing(composer, &figure, direction, &mut self.quads) {
            let mut waiting = false;
            let map = &sources.avatar.map;
            let assets = &*sources.assets;
            composer.libraries(&sources.avatar.inputs(), &figure, Pose::default(), |library| {
                let name = map.name(library);
                waiting |= assets.peek(name).is_none() && !assets.is_failed(name);
            });
            let mut faces = Faces { avatar: sources.avatar, gamedata: sources.gamedata, assets: sources.assets };
            faces.standing(composer, &[mannequin_head()], direction, &mut self.quads);
            if waiting {
                return;
            }
        }
        self.settled = Some(sources.assets.epoch());
    }
}

impl MannequinImages {
    pub fn image(&mut self, sources: &mut Sources, id: i32, outfit: &Outfit, direction: i32) -> TexRect {
        let doll = self.dolls.entry(id).or_insert_with(|| Doll::new(outfit, direction));
        if doll.direction != direction || doll.outfit != *outfit {
            *doll = Doll::new(outfit, direction);
        }
        if doll.settled != Some(sources.assets.epoch()) {
            doll.settled = None;
            doll.compose(&mut self.composer, sources);
        }
        let size = (u32::from(SIZE.0), u32::from(SIZE.1));
        sources.compositions.request_image(doll.key, size, ComposeKind::Image, &doll.quads)
    }

    pub fn parts(&self, id: i32) -> &[Quad] {
        self.dolls.get(&id).map_or(&[], |doll| &doll.quads)
    }

    pub fn retain(&mut self, present: impl Fn(i32) -> bool) {
        self.dolls.retain(|&id, _| present(id));
    }
}
