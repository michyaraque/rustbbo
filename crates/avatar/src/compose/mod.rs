mod active;
mod cycle;
mod drawing;
mod parts;
mod sprites;
#[cfg(test)]
mod tests;

use assets::library::AssetFrame;

use self::active::Active;
use self::drawing::Drawn;
use self::parts::Container;
use crate::actions::{ActionId, Actions};
use crate::animation::Animations;
pub use crate::data::Scale;
use crate::data::{BodyPart, Geometry};
use crate::effects::{AvatarTint, EffectMap, Effects};
use crate::figure::{FigureData, FigureEntry, FigureMap, LibraryId};
use crate::geometry::{AvatarGeometry, AvatarSet, DynamicItem};
use crate::kind::PartKind;
use crate::memory::Memories;
pub use crate::pose::{Carry, EffectPose, Expression, GameAction, Gesture, Pose, Posture};

pub use self::sprites::EffectSprite;
pub(crate) use self::cycle::{Cycle, timeless};

pub const SCALE: i32 = 64;

pub trait AssetSource {
    fn frame(&self, library: &str, asset: &str) -> Option<AssetFrame>;
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed {
    pub kind: PartKind,
    pub library: LibraryId,
    pub frame: AssetFrame,
    pub x: i32,
    pub y: i32,
    pub mirrored: bool,
    pub tint: Option<u32>,
    pub alpha: u8,
    pub picture: (i32, i32),
}

impl Placed {
    pub fn clipped(&self, canvas: CanvasRect) -> Option<Self> {
        let (w, h) = (i32::from(self.frame.w), i32::from(self.frame.h));
        let (left, top) = (self.x.max(canvas.x), self.y.max(canvas.y));
        let (right, bottom) = ((self.x + w).min(canvas.x + canvas.width), (self.y + h).min(canvas.y + canvas.height));
        if left >= right || top >= bottom {
            return None;
        }
        let skipped = if self.mirrored { self.x + w - right } else { left - self.x };
        let frame = AssetFrame {
            x: self.frame.x + skipped as u16,
            y: self.frame.y + (top - self.y) as u16,
            w: (right - left) as u16,
            h: (bottom - top) as u16,
            ..self.frame
        };
        Some(Self { frame, x: left, y: top, ..*self })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Portrait {
    pub scale: Scale,
    pub dir: u8,
    pub head_only: bool,
}

pub fn standing_origin() -> (i32, i32) {
    let (w, h) = (90, 130);
    (-SCALE / 2 - (w - SCALE) / 2, -h + SCALE / 4)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CanvasRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Composed {
    pub parts: Vec<Placed>,
    pub sprites: Vec<EffectSprite>,
    pub canvas: CanvasRect,
    pub shift: (i32, i32),
    pub depth: f64,
    pub tint: Option<AvatarTint>,
    pub lift: i32,
    pub period: usize,
}

impl Composed {
    pub fn bytes(&self) -> usize {
        size_of::<Self>() + self.parts.capacity() * size_of::<Placed>() + self.sprites.capacity() * size_of::<EffectSprite>()
    }
}

pub struct Inputs<'a> {
    pub data: &'a FigureData,
    pub map: &'a FigureMap,
    pub animations: &'a Animations,
    pub actions: &'a Actions,
    pub geometry: &'a AvatarGeometry,
    pub effects: &'a Effects,
    pub effect_map: &'a EffectMap,
}

const EFFECT_STATE: &str = "fx";

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EffectRise {
    pub head: f64,
    pub figure: f64,
}

#[derive(Clone, Copy)]
pub(crate) struct Request<'a> {
    pub figure: &'a [FigureEntry],
    pub pose: Pose,
    pub scale: Scale,
    pub set: AvatarSet,
}

#[derive(Default)]
pub struct Composer {
    is_halved: bool,
    name: String,
    key: String,
    actions: Vec<Active>,
    snapshot: Vec<Active>,
    assigned: [Option<u8>; 11],
    dynamic: Vec<DynamicItem>,
    appended: Vec<(PartKind, Option<u32>)>,
    hidden: Vec<PartKind>,
    items: Vec<PartKind>,
    active_parts: Vec<PartKind>,
    containers: Vec<Container>,
    figure_parts: Vec<Container>,
    libs: Vec<LibraryId>,
    figure_libs: Vec<LibraryId>,
    drawn: Vec<Drawn>,
    sprites: Vec<EffectSprite>,
    canvas: CanvasRect,
    avatar_shift: (i32, i32),
    depth: f64,
    tint: Option<AvatarTint>,
    geometry: Geometry,
    lift: i32,
    period: usize,
    pub(crate) memories: Memories,
}

impl Composer {
    pub fn canvas(&self) -> CanvasRect {
        self.canvas
    }

    pub fn sprites(&self) -> &[EffectSprite] {
        &self.sprites
    }

    pub fn avatar_shift(&self) -> (i32, i32) {
        self.avatar_shift
    }

    pub fn effect_rise(&mut self, inputs: &Inputs, pose: Pose) -> EffectRise {
        self.dynamic.clear();
        self.appended.clear();
        self.request_actions(inputs, pose);
        self.sort_actions(inputs);
        let is_effect = |action: ActionId| &*inputs.actions.def(action).state == EFFECT_STATE;
        let Some(effect) = self.actions.iter().copied().find(|a| is_effect(a.action)) else { return EffectRise::default() };
        let Some(animation) = effect.animation.map(|r| inputs.effects.at(r)) else { return EffectRise::default() };
        let mut head = None;
        for i in 0..self.actions.len() {
            if !inputs.actions.def(self.actions[i].action).apd.is_empty() && self.active_body_parts(inputs, i)[BodyPart::Head.index()] {
                head = Some(self.actions[i]);
            }
        }
        EffectRise {
            head: head.filter(|a| is_effect(a.action)).map_or(0.0, |a| animation.head_rise(a.overriding.as_str())),
            figure: animation.avatar_rise(pose.body),
        }
    }

    pub fn tint(&self) -> Option<AvatarTint> {
        self.tint
    }

    pub fn depth(&self) -> f64 {
        self.depth
    }

    pub fn period(&self) -> usize {
        self.period
    }

    pub fn posture_offset(&self) -> i32 {
        self.lift
    }

    pub fn libraries(&mut self, inputs: &Inputs, figure: &[FigureEntry], pose: Pose, mut need: impl FnMut(LibraryId)) {
        self.collect_figure_libs(inputs, figure, pose);
        for &lib in &self.figure_libs {
            need(lib);
        }
    }

    pub fn compose(&mut self, inputs: &Inputs, source: &impl AssetSource, figure: &[FigureEntry], pose: Pose, out: &mut Vec<Placed>) {
        self.compose_scaled(inputs, source, figure, pose, Scale::Large, out);
    }

    pub fn compose_into(
        &mut self,
        inputs: &Inputs,
        source: &impl AssetSource,
        figure: &[FigureEntry],
        pose: Pose,
        scale: Scale,
        out: &mut Composed,
    ) {
        self.compose_request(inputs, source, Request { figure, pose, scale, set: AvatarSet::Full }, out);
    }

    pub fn compose_halved_into(
        &mut self,
        inputs: &Inputs,
        source: &impl AssetSource,
        figure: &[FigureEntry],
        pose: Pose,
        out: &mut Composed,
    ) {
        self.is_halved = true;
        self.compose_into(inputs, source, figure, pose, Scale::Large, out);
        self.is_halved = false;
    }

    pub(crate) fn compose_request(&mut self, inputs: &Inputs, source: &impl AssetSource, request: Request, out: &mut Composed) {
        self.compose_parts(inputs, source, request, &mut out.parts);
        out.sprites.clear();
        out.sprites.extend_from_slice(&self.sprites);
        out.canvas = self.canvas;
        out.shift = self.avatar_shift;
        out.depth = self.depth;
        out.tint = self.tint;
        out.lift = self.lift;
        out.period = self.period;
    }

    pub fn compose_scaled(
        &mut self,
        inputs: &Inputs,
        source: &impl AssetSource,
        figure: &[FigureEntry],
        pose: Pose,
        scale: Scale,
        out: &mut Vec<Placed>,
    ) {
        self.compose_parts(inputs, source, Request { figure, pose, scale, set: AvatarSet::Full }, out);
    }

    pub fn compose_portrait(
        &mut self,
        inputs: &Inputs,
        source: &impl AssetSource,
        figure: &[FigureEntry],
        portrait: Portrait,
        out: &mut Vec<Placed>,
    ) {
        let Portrait { scale, dir, head_only } = portrait;
        let pose = Pose { body: dir, head: dir, ..Pose::default() };
        let set = if head_only { AvatarSet::Head } else { AvatarSet::Full };
        self.compose_parts(inputs, source, Request { figure, pose, scale, set }, out);
    }
}
