use avatar::compose::{CanvasRect, Carry, Composer, Gesture, Placed, Pose, Posture, Scale};
use avatar::figure::FigureEntry;
use proto::messages::UnitKind;
use render::Quad;

use super::Unit;
use crate::content::AvatarContent;
use crate::engine::assets::AssetStore;
use crate::engine::pick::Target;
use crate::portrait::StoreSource;
use crate::view::Painter;
use assets::gamedata::Gamedata;

const FRAME_MS: f64 = 82.0;
const SHADOW: &str = "std_sd_1_0_0";
const SHADOW_LARGE: (f32, f32, f32) = (-17.0, -7.0, 10.0);
const SHADOW_SMALL: (f32, f32, f32) = (-8.0, -3.0, 6.0);
pub const PLACEHOLDER_FIGURE: &str = "hd-99999-99999";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpriteBounds {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl SpriteBounds {
    pub fn union(self, other: SpriteBounds) -> SpriteBounds {
        SpriteBounds {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }

    pub fn height(self) -> i32 {
        self.bottom - self.top
    }

    pub fn avatar(canvas: CanvasRect, parts: &[Placed]) -> Option<SpriteBounds> {
        let top = parts.iter().map(|p| p.y - canvas.y).min()?;
        let crop = top.clamp(0, (canvas.height - 1).max(0));
        Some(SpriteBounds { left: canvas.x, top: canvas.y + crop, right: canvas.x + canvas.width, bottom: canvas.y + canvas.height })
    }
}

pub struct AvatarPainter<'a> {
    pub content: &'a AvatarContent,
    pub gamedata: &'a Gamedata,
    pub assets: &'a mut AssetStore,
    pub painter: &'a mut Painter,
    pub scale: Scale,
    pub placeholder: &'a [FigureEntry],
    pub click_through: bool,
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
    pub fn paint(
        &mut self,
        composer: &mut Composer,
        parts: &mut Vec<Placed>,
        unit: &Unit,
        at: [f32; 2],
        depth: f64,
        time_ms: f64,
    ) -> Option<SpriteBounds> {
        if matches!(unit.info.kind, UnitKind::Pet | UnitKind::Unknown(_)) {
            return None;
        }
        let pose = pose(unit, time_ms);
        self.compose(composer, &unit.figure, pose, parts);
        if parts.is_empty() {
            let placeholder = self.placeholder;
            self.compose(composer, placeholder, pose, parts);
        }
        let can_stand_up = unit.posture.as_deref() == Some("sit") && unit.can_stand_up;
        let (sx, sy, sy_sitting) = if self.scale == Scale::Small { SHADOW_SMALL } else { SHADOW_LARGE };
        let shadow = format!("{}_{SHADOW}", self.scale.prefix());
        let mut shadow_bounds = None;
        if (matches!(pose.posture, Posture::Stand | Posture::Walk) || can_stand_up)
            && let Some(lib) = self.assets.peek("hh_human_body")
            && let Some((tex, _)) = lib.sprite(&shadow)
        {
            let y = if can_stand_up { sy_sitting } else { sy };
            self.painter.push(depth + 1.0, Quad::sprite(tex, at[0] + sx, at[1] + y, false).tint(0xFFFFFF, 50));
            let (left, top) = (sx as i32, y as i32);
            shadow_bounds = Some(SpriteBounds { left, top, right: left + tex.w as i32, bottom: top + tex.h as i32 });
        }
        let bounds = SpriteBounds::avatar(composer.canvas(), parts);
        let map = &self.content.map;
        let count = parts.len();
        for (i, p) in parts.iter().enumerate() {
            let Some(sheet) = self.assets.peek(map.name(p.library)).and_then(|l| l.sheet) else { continue };
            let Some(tex) = sheet.sub(p.frame.x, p.frame.y, p.frame.w, p.frame.h) else { continue };
            let quad = Quad::sprite(tex, at[0] + p.x as f32, at[1] + p.y as f32, p.mirrored).tint(p.tint.unwrap_or(0xFFFFFF), 255);
            let sort = depth - 0.01 + (count - i) as f64 * 1e-7;
            if !self.click_through {
                self.painter.hit(sort, Target::Unit(unit.info.index), &quad);
            }
            self.painter.push(sort, quad);
        }
        match (bounds, shadow_bounds) {
            (Some(a), Some(b)) => Some(a.union(b)),
            (a, b) => a.or(b),
        }
    }

    fn compose(&mut self, composer: &mut Composer, figure: &[FigureEntry], pose: Pose, parts: &mut Vec<Placed>) {
        let inputs = self.content.inputs();
        let (gamedata, map) = (self.gamedata, &self.content.map);
        let assets = &mut *self.assets;
        composer.libraries(&inputs, figure, pose, |lib| {
            let (name, rev) = (map.name(lib), map.revision(lib));
            let _ = assets.library(name, || gamedata.figure_url(name, rev));
        });
        composer.compose_scaled(&inputs, &StoreSource(self.assets), figure, pose, self.scale, parts);
    }
}
