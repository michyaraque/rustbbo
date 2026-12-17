use assets::gamedata::Gamedata;
use assets::library::AssetFrame;
use avatar::compose::{AssetSource, Composer, Placed, Portrait, Pose, Scale, standing_origin};
use avatar::figure::FigureEntry;
use render::{Clip, Quad};

use crate::content::AvatarContent;
use crate::engine::assets::AssetStore;

pub const ICON_SIZE: i32 = 50;
const CIRCLE_RADIUS: f32 = 20.0;

pub struct StoreSource<'a>(pub &'a AssetStore);

impl AssetSource for StoreSource<'_> {
    fn frame(&self, library: &str, asset: &str) -> Option<AssetFrame> {
        self.0.peek(library)?.library.asset(asset).copied()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaceIcon {
    MeMenu,
    FriendBar,
}

impl FaceIcon {
    fn portrait(self) -> (Portrait, (i32, i32)) {
        match self {
            FaceIcon::MeMenu => (Portrait { scale: Scale::Large, dir: 3, head_only: false }, (21, 30)),
            FaceIcon::FriendBar => (Portrait { scale: Scale::Large, dir: 2, head_only: true }, (21, 28)),
        }
    }

    fn clip(self) -> Clip {
        let half = ICON_SIZE as f32 / 2.0;
        match self {
            FaceIcon::MeMenu => Clip::Circle { cx: half, cy: half, r: CIRCLE_RADIUS },
            FaceIcon::FriendBar => Clip::Rect { x: 0.0, y: 0.0, w: ICON_SIZE as f32, h: ICON_SIZE as f32 },
        }
    }
}

const HEAD_DIRECTION: u8 = 2;

pub struct Faces<'a> {
    pub avatar: &'a AvatarContent,
    pub gamedata: &'a Gamedata,
    pub assets: &'a mut AssetStore,
}

impl Faces<'_> {
    fn compose(&mut self, composer: &mut Composer, figure: &[FigureEntry], portrait: Portrait) -> Vec<Placed> {
        let inputs = self.avatar.inputs();
        let (map, gamedata) = (&self.avatar.map, self.gamedata);
        let assets = &mut *self.assets;
        composer.libraries(&inputs, figure, Pose::default(), |lib| {
            let (name, rev) = (map.name(lib), map.revision(lib));
            let _ = assets.library(name, || gamedata.figure_url(name, rev));
        });
        let mut parts: Vec<Placed> = Vec::new();
        composer.compose_portrait(&inputs, &StoreSource(self.assets), figure, portrait, &mut parts);
        parts
    }

    pub fn head(&mut self, composer: &mut Composer, figure: &[FigureEntry], out: &mut Vec<Quad>) -> (i32, i32) {
        out.clear();
        let portrait = Portrait { scale: Scale::Large, dir: HEAD_DIRECTION, head_only: true };
        let parts = self.compose(composer, figure, portrait);
        let map = &self.avatar.map;
        let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for p in &parts {
            (x0, y0) = (x0.min(p.x), y0.min(p.y));
            (x1, y1) = (x1.max(p.x + p.frame.w as i32), y1.max(p.y + p.frame.h as i32));
        }
        for p in &parts {
            let Some(sheet) = self.assets.peek(map.name(p.library)).and_then(|l| l.sheet) else { continue };
            let Some(tex) = sheet.sub(p.frame.x, p.frame.y, p.frame.w, p.frame.h) else { continue };
            out.push(Quad::sprite(tex, (p.x - x0) as f32, (p.y - y0) as f32, p.mirrored).tint(p.tint.unwrap_or(0xFFFFFF), 255));
        }
        if parts.is_empty() { (0, 0) } else { (x1 - x0, y1 - y0) }
    }

    pub fn cropped(&mut self, composer: &mut Composer, figure: &[FigureEntry], portrait: Portrait, center: [f32; 2], out: &mut Vec<Quad>) {
        out.clear();
        let inputs = self.avatar.inputs();
        let (map, gamedata) = (&self.avatar.map, self.gamedata);
        let assets = &mut *self.assets;
        composer.libraries(&inputs, figure, Pose::default(), |lib| {
            let (name, rev) = (map.name(lib), map.revision(lib));
            let _ = assets.library(name, || gamedata.figure_url(name, rev));
        });
        let mut parts: Vec<Placed> = Vec::new();
        composer.compose_portrait(&inputs, &StoreSource(self.assets), figure, portrait, &mut parts);
        let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for p in &parts {
            (x0, y0) = (x0.min(p.x), y0.min(p.y));
            (x1, y1) = (x1.max(p.x + p.frame.w as i32), y1.max(p.y + p.frame.h as i32));
        }
        if parts.is_empty() {
            return;
        }
        let left = (center[0] - (x1 - x0) as f32 / 2.0).floor() - x0 as f32;
        let top = (center[1] - (y1 - y0) as f32 / 2.0).floor() - y0 as f32;
        for p in &parts {
            let Some(sheet) = self.assets.peek(map.name(p.library)).and_then(|l| l.sheet) else { continue };
            let Some(tex) = sheet.sub(p.frame.x, p.frame.y, p.frame.w, p.frame.h) else { continue };
            out.push(Quad::sprite(tex, left + p.x as f32, top + p.y as f32, p.mirrored).tint(p.tint.unwrap_or(0xFFFFFF), 255));
        }
    }

    pub fn icon(&mut self, composer: &mut Composer, figure: &[FigureEntry], icon: FaceIcon, out: &mut Vec<Quad>) {
        out.clear();
        let inputs = self.avatar.inputs();
        let (map, gamedata) = (&self.avatar.map, self.gamedata);
        let assets = &mut *self.assets;
        composer.libraries(&inputs, figure, Pose::default(), |lib| {
            let (name, rev) = (map.name(lib), map.revision(lib));
            let _ = assets.library(name, || gamedata.figure_url(name, rev));
        });
        let (portrait, crop) = icon.portrait();
        let mut parts: Vec<Placed> = Vec::new();
        composer.compose_portrait(&inputs, &StoreSource(self.assets), figure, portrait, &mut parts);
        let (ox, oy) = standing_origin();
        for p in &parts {
            let Some(sheet) = self.assets.peek(map.name(p.library)).and_then(|l| l.sheet) else { continue };
            let Some(tex) = sheet.sub(p.frame.x, p.frame.y, p.frame.w, p.frame.h) else { continue };
            let (x, y) = (p.x - ox - crop.0, p.y - oy - crop.1);
            out.push(Quad::sprite(tex, x as f32, y as f32, p.mirrored).tint(p.tint.unwrap_or(0xFFFFFF), 255).clip(icon.clip()));
        }
    }

    pub fn cropped_head(&mut self, composer: &mut Composer, figure: &[FigureEntry], out: &mut Vec<Quad>) {
        out.clear();
        let inputs = self.avatar.inputs();
        let (map, gamedata) = (&self.avatar.map, self.gamedata);
        let assets = &mut *self.assets;
        composer.libraries(&inputs, figure, Pose::default(), |lib| {
            let (name, rev) = (map.name(lib), map.revision(lib));
            let _ = assets.library(name, || gamedata.figure_url(name, rev));
        });
        let (portrait, _) = FaceIcon::FriendBar.portrait();
        let mut parts: Vec<Placed> = Vec::new();
        composer.compose_portrait(&inputs, &StoreSource(self.assets), figure, portrait, &mut parts);
        let left = parts.iter().map(|p| p.x).min().unwrap_or(0);
        let top = parts.iter().map(|p| p.y).min().unwrap_or(0);
        for p in &parts {
            let Some(sheet) = self.assets.peek(map.name(p.library)).and_then(|l| l.sheet) else { continue };
            let Some(tex) = sheet.sub(p.frame.x, p.frame.y, p.frame.w, p.frame.h) else { continue };
            out.push(Quad::sprite(tex, (p.x - left) as f32, (p.y - top) as f32, p.mirrored).tint(p.tint.unwrap_or(0xFFFFFF), 255));
        }
    }
}
