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

pub struct Faces<'a> {
    pub avatar: &'a AvatarContent,
    pub gamedata: &'a Gamedata,
    pub assets: &'a mut AssetStore,
}

impl Faces<'_> {
    pub fn icon(&mut self, composer: &mut Composer, figure: &[FigureEntry], icon: FaceIcon, out: &mut Vec<Quad>) {
        let (portrait, crop) = icon.portrait();
        self.compose(composer, figure, portrait, crop, icon.zoom(), out);
        for q in out.iter_mut() {
            *q = q.clip(icon.clip());
        }
    }

    pub fn canvas(&mut self, composer: &mut Composer, figure: &[FigureEntry], portrait: Portrait, zoom: f32, out: &mut Vec<Quad>) {
        self.compose(composer, figure, portrait, (0, 0), zoom, out);
    }

    fn compose(
        &mut self,
        composer: &mut Composer,
        figure: &[FigureEntry],
        portrait: Portrait,
        crop: (i32, i32),
        zoom: f32,
        out: &mut Vec<Quad>,
    ) {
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
        let (ox, oy) = standing_origin();
        for p in &parts {
            let Some(sheet) = self.assets.peek(map.name(p.library)).and_then(|l| l.sheet) else { continue };
            let Some(tex) = sheet.sub(p.frame.x, p.frame.y, p.frame.w, p.frame.h) else { continue };
            let (x, y) = (p.x - ox - crop.0, p.y - oy - crop.1);
            let quad = Quad::sprite(tex, (x as f32 * zoom).floor(), (y as f32 * zoom).floor(), p.mirrored)
                .scaled(tex.w as f32 * zoom, tex.h as f32 * zoom);
            out.push(quad.tint(p.tint.unwrap_or(0xFFFFFF), 255));
        }
    }
}
