use assets::library::AssetFrame;
use avatar::compose::{AssetSource, Carry, Composer, Gesture, Placed, Pose, Posture};
use proto::messages::UnitKind;
use render::{Quad, TexRect};

use super::Unit;
use crate::content::AvatarContent;
use crate::engine::assets::AssetStore;
use crate::engine::pick::Target;
use crate::view::Painter;
use assets::gamedata::Gamedata;

const FRAME_MS: f64 = 82.0;
const SHADOW: &str = "h_std_sd_1_0_0";
const SHADOW_Y: f32 = -7.0;
const SHADOW_Y_SITTING: f32 = 10.0;

struct StoreSource<'a>(&'a AssetStore);

impl AssetSource for StoreSource<'_> {
    fn frame(&self, library: &str, asset: &str) -> Option<AssetFrame> {
        self.0.peek(library)?.library.asset(asset).copied()
    }
}

pub struct AvatarPainter<'a> {
    pub content: &'a AvatarContent,
    pub gamedata: &'a Gamedata,
    pub assets: &'a mut AssetStore,
    pub painter: &'a mut Painter,
    pub white: TexRect,
}

pub fn gesture(unit: &Unit, time_ms: f64) -> Option<Gesture> {
    unit.gesture.filter(|(_, until)| until.is_none_or(|t| time_ms < t)).map(|(g, _)| g)
}

pub fn pose(unit: &Unit, time_ms: f64) -> Pose {
    let posture = match unit.posture.as_deref() {
        Some("sit") => Posture::Sit,
        Some("lay") => Posture::Lay,
        _ if unit.motion.is_moving() => Posture::Walk,
        _ => Posture::Stand,
    };
    Pose {
        posture,
        gesture: gesture(unit, time_ms),
        dance: unit.dance.filter(|_| !unit.motion.is_moving()),
        carry: unit.carry.map(|(item, until)| Carry { item, using: until.is_some_and(|t| time_ms < t) }),
        body: (unit.body / 45).rem_euclid(8) as u8,
        head: (unit.head / 45).rem_euclid(8) as u8,
        counter: (time_ms / FRAME_MS) as u32,
    }
}

impl AvatarPainter<'_> {
    pub fn paint(&mut self, composer: &mut Composer, parts: &mut Vec<Placed>, unit: &Unit, at: [f32; 2], depth: f64, time_ms: f64) {
        if matches!(unit.info.kind, UnitKind::Pet | UnitKind::Unknown(_)) || unit.figure.is_empty() {
            self.placeholder(at, depth);
            return;
        }
        let inputs = self.content.inputs();
        let (gamedata, map) = (self.gamedata, &self.content.map);
        let assets = &mut *self.assets;
        let pose = pose(unit, time_ms);
        composer.libraries(&inputs, &unit.figure, pose, |lib| {
            let (name, rev) = (map.name(lib), map.revision(lib));
            let _ = assets.library(name, || gamedata.figure_url(name, rev));
        });
        composer.compose(&inputs, &StoreSource(self.assets), &unit.figure, pose, parts);
        if parts.is_empty() {
            self.placeholder(at, depth);
        }
        let can_stand_up = unit.posture.as_deref() == Some("sit") && unit.can_stand_up;
        if (matches!(pose.posture, Posture::Stand | Posture::Walk) || can_stand_up)
            && let Some(lib) = self.assets.peek("hh_human_body")
            && let Some((tex, _)) = lib.sprite(SHADOW)
        {
            let y = if can_stand_up { SHADOW_Y_SITTING } else { SHADOW_Y };
            self.painter.push(depth + 1.0, Quad::sprite(tex, at[0] - 17.0, at[1] + y, false).tint(0xFFFFFF, 50));
        }
        let count = parts.len();
        for (i, p) in parts.iter().enumerate() {
            let Some(sheet) = self.assets.peek(map.name(p.library)).and_then(|l| l.sheet) else { continue };
            let Some(tex) = sheet.sub(p.frame.x, p.frame.y, p.frame.w, p.frame.h) else { continue };
            let quad = Quad::sprite(tex, at[0] + p.x as f32, at[1] + p.y as f32, p.mirrored).tint(p.tint.unwrap_or(0xFFFFFF), 255);
            let sort = depth - 0.01 + (count - i) as f64 * 1e-7;
            self.painter.hit(sort, Target::Unit(unit.info.index), &quad);
            self.painter.push(sort, quad);
        }
    }

    fn placeholder(&mut self, at: [f32; 2], depth: f64) {
        self.painter.push(depth - 0.01, Quad::sprite(self.white, at[0] - 11.0, at[1] - 70.0, false).scaled(22.0, 70.0).tint(0x8A8A8A, 255));
    }
}
