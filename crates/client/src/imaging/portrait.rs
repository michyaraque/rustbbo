use assets::gamedata::Gamedata;
use assets::library::AssetFrame;
use avatar::compose::{AssetSource, Composer, Placed, Portrait, Pose, Scale, standing_origin};
use avatar::figure::FigureEntry;
use avatar::kind::PartKind;
use render::{Clip, ComposeKind, Quad, TexRect};
use ui::skin::Rect;

use crate::engine::compose::{Compositions, ImageKey};

use crate::content::AvatarContent;
use crate::engine::assets::AssetStore;

pub const ICON_SIZE: i32 = 50;
const CIRCLE_RADIUS: f32 = 20.0;

const HEAD_SET: PartKind = PartKind::from_bytes(*b"hd\0\0");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HeadImage {
    pub size: (i32, i32),
    pub face: Rect,
}

fn bounds(parts: &[Placed]) -> Option<Rect> {
    let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for p in parts {
        (x0, y0) = (x0.min(p.x), y0.min(p.y));
        (x1, y1) = (x1.max(p.x + p.frame.w as i32), y1.max(p.y + p.frame.h as i32));
    }
    (!parts.is_empty()).then(|| Rect { x: x0, y: y0, w: x1 - x0, h: y1 - y0 })
}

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
    FriendList,
}

pub const LIST_FACE_SIZE: i32 = 20;

impl FaceIcon {
    fn portrait(self) -> (Portrait, (i32, i32)) {
        match self {
            FaceIcon::MeMenu => (Portrait { scale: Scale::Large, dir: 3, head_only: false }, (21, 30)),
            FaceIcon::FriendBar => (Portrait { scale: Scale::Large, dir: 2, head_only: true }, (21, 28)),
            FaceIcon::FriendList => {
                (Portrait { scale: Scale::Large, dir: 2, head_only: true }, (21, 28 - (LIST_FACE_SIZE * 2 - ICON_SIZE) / 2))
            }
        }
    }

    fn zoom(self) -> f32 {
        if self == FaceIcon::FriendList { 0.5 } else { 1.0 }
    }

    fn clip(self) -> Clip {
        let half = ICON_SIZE as f32 / 2.0;
        match self {
            FaceIcon::MeMenu => Clip::Circle { cx: half, cy: half, r: CIRCLE_RADIUS },
            FaceIcon::FriendBar => Clip::Rect { x: 0.0, y: 0.0, w: ICON_SIZE as f32, h: ICON_SIZE as f32 },
            FaceIcon::FriendList => Clip::Rect { x: 0.0, y: 0.0, w: LIST_FACE_SIZE as f32, h: LIST_FACE_SIZE as f32 },
        }
    }
}

const HEAD_DIRECTION: u8 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Crop {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

pub const FACE_ICON_SIZE: i32 = 50;
const FACE_CROP: [(i32, i32); 8] = [(-100, -100), (-100, -100), (21, 28), (21, 30), (-100, -100), (-100, -100), (-100, -100), (-100, -100)];

pub fn face_crop(dir: u8, zoom: f32) -> Crop {
    let (x, y) = FACE_CROP[dir as usize % 8];
    let size = (FACE_ICON_SIZE as f32 * zoom) as i32;
    Crop { x: (x as f32 * zoom) as i32, y: (y as f32 * zoom) as i32, width: size, height: size }
}

fn image_key(figure: &[FigureEntry], portrait: Portrait, crop: Option<Crop>, half: bool) -> ImageKey {
    use std::hash::{Hash, Hasher};
    let mut h = ahash::AHasher::default();
    for e in figure {
        (e.kind, e.set, &e.colors).hash(&mut h);
    }
    (portrait.scale == Scale::Large, portrait.dir, portrait.head_only, half).hash(&mut h);
    crop.map(|c| (c.x, c.y, c.width, c.height)).hash(&mut h);
    ImageKey(h.finish())
}

pub struct Faces<'a> {
    pub avatar: &'a AvatarContent,
    pub gamedata: &'a Gamedata,
    pub assets: &'a mut AssetStore,
}

impl Faces<'_> {
    fn compose_parts(&mut self, composer: &mut Composer, figure: &[FigureEntry], portrait: Portrait) -> Vec<Placed> {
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
        self.at_origin(composer, figure, Portrait { scale: Scale::Large, dir: HEAD_DIRECTION, head_only: true }, out)
    }

    pub fn at_origin(&mut self, composer: &mut Composer, figure: &[FigureEntry], portrait: Portrait, out: &mut Vec<Quad>) -> (i32, i32) {
        out.clear();
        let parts = self.compose_parts(composer, figure, portrait);
        let map = &self.avatar.map;
        let Some(area) = bounds(&parts) else { return (0, 0) };
        for p in &parts {
            let Some(sheet) = self.assets.peek(map.name(p.library)).and_then(|l| l.sheet) else { continue };
            let Some(tex) = sheet.sub(p.frame.x, p.frame.y, p.frame.w, p.frame.h) else { continue };
            out.push(Quad::sprite(tex, (p.x - area.x) as f32, (p.y - area.y) as f32, p.mirrored).tint(p.tint.unwrap_or(0xFFFFFF), 255));
        }
        (area.w, area.h)
    }

    pub fn head_image(&mut self, composer: &mut Composer, figure: &[FigureEntry], portrait: Portrait) -> Option<HeadImage> {
        let area = bounds(&self.compose_parts(composer, figure, portrait))?;
        let bare: Vec<FigureEntry> = figure.iter().filter(|e| e.kind == HEAD_SET).cloned().collect();
        let face = bounds(&self.compose_parts(composer, &bare, portrait)).unwrap_or(area);
        Some(HeadImage { size: (area.w, area.h), face: Rect { x: face.x - area.x, y: face.y - area.y, ..face } })
    }

    pub fn pin(&mut self, composer: &mut Composer, figure: &[FigureEntry]) -> bool {
        let inputs = self.avatar.inputs();
        let map = &self.avatar.map;
        let assets = &mut *self.assets;
        let mut complete = true;
        composer.libraries(&inputs, figure, Pose::default(), |lib| {
            complete &= assets.pin(map.name(lib));
        });
        complete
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

    pub fn icon(&mut self, composer: &mut Composer, figure: &[FigureEntry], icon: FaceIcon, out: &mut Vec<Quad>) -> bool {
        let (portrait, crop) = icon.portrait();
        let complete = self.compose(composer, figure, portrait, crop, icon.zoom(), out);
        for q in out.iter_mut() {
            *q = q.clip(icon.clip());
        }
        complete
    }

    pub fn canvas(&mut self, composer: &mut Composer, figure: &[FigureEntry], portrait: Portrait, zoom: f32, out: &mut Vec<Quad>) {
        let _ = self.compose(composer, figure, portrait, (0, 0), zoom, out);
    }

    fn compose(
        &mut self,
        composer: &mut Composer,
        figure: &[FigureEntry],
        portrait: Portrait,
        crop: (i32, i32),
        zoom: f32,
        out: &mut Vec<Quad>,
    ) -> bool {
        out.clear();
        let inputs = self.avatar.inputs();
        let (map, gamedata) = (&self.avatar.map, self.gamedata);
        let assets = &mut *self.assets;
        let mut complete = true;
        composer.libraries(&inputs, figure, Pose::default(), |lib| {
            let (name, rev) = (map.name(lib), map.revision(lib));
            complete &= assets.library(name, || gamedata.figure_url(name, rev)).is_some();
        });
        let mut parts: Vec<Placed> = Vec::new();
        composer.compose_portrait(&inputs, &StoreSource(self.assets), figure, portrait, &mut parts);
        let (ox, oy) = standing_origin();
        for p in &parts {
            let Some(sheet) = self.assets.peek(map.name(p.library)).and_then(|l| l.sheet) else { continue };
            let Some(tex) = sheet.sub(p.frame.x, p.frame.y, p.frame.w, p.frame.h) else { continue };
            let (x, y) = (p.x - ox - crop.0, p.y - oy - crop.1);
            let quad = Quad::sprite(tex, (x as f32 * zoom).floor(), (y as f32 * zoom).floor(), p.mirrored)
                .scaled(tex.w as f32 * zoom, tex.h as f32 * zoom);
            out.push(quad.tint(p.tint.unwrap_or(0xFFFFFF), 255));
        }
        complete && !out.is_empty() && out.len() == parts.len()
    }

    pub fn avatar_image(
        &mut self,
        composer: &mut Composer,
        compositions: &mut Compositions,
        figure: &[FigureEntry],
        portrait: Portrait,
        half: bool,
        crop: Option<Crop>,
    ) -> Option<TexRect> {
        let parts = self.compose_parts(composer, figure, portrait);
        if parts.is_empty() {
            return None;
        }
        let canvas = composer.canvas();
        let factor = if half { 2 } else { 1 };
        let full = Crop { x: 0, y: 0, width: (canvas.width + factor / 2) / factor, height: (canvas.height + factor / 2) / factor };
        let area = crop.unwrap_or(full);
        let map = &self.avatar.map;
        let mut quads = Vec::with_capacity(parts.len());
        for p in &parts {
            let Some(sheet) = self.assets.peek(map.name(p.library)).and_then(|l| l.sheet) else { continue };
            let Some(tex) = sheet.sub(p.frame.x, p.frame.y, p.frame.w, p.frame.h) else { continue };
            let x = p.x - canvas.x - area.x * factor;
            let y = p.y - canvas.y - area.y * factor;
            quads.push(Quad::sprite(tex, x as f32, y as f32, p.mirrored).tint(p.tint.unwrap_or(0xFFFFFF), p.alpha));
        }
        let kind = if half { ComposeKind::Half } else { ComposeKind::Image };
        let size = (area.width.max(1) as u32, area.height.max(1) as u32);
        Some(compositions.request_image(image_key(figure, portrait, crop, half), size, kind, &quads))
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
