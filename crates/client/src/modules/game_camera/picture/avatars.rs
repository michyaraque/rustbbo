use assets::library::AssetFrame;
use avatar::compose::{EffectSprite, Placed};
use avatar::figure::{FigureMap, LibraryId};
use proto::messages::PictureSprite;

use super::{Area, Found};
use crate::host::State;
use crate::scene::capture::PaintedAvatar;

const AVATAR_DEPTH: f64 = -0.01;
const PART_DEPTH: f64 = -1e-4;
const EFFECT_DEPTH: f64 = -0.001;
const RESERVED_SPRITES: usize = 2;
const EFFECT_LIFT: f64 = 37e-12;
const FLOOR_MARGIN: i32 = 16;
const WATER_EFFECTS: [&str; 2] = ["h_std_fx29_", "h_std_fx185_"];
const WATER_SHIFT: i32 = -52;
const WHITE: u32 = 0xFF_FF_FF;
const ALPHA_MAX: f64 = 255.0;

struct Source<'a> {
    state: &'a State,
    map: &'a FigureMap,
}

impl Source<'_> {
    fn name(&self, library: LibraryId, frame: &AssetFrame) -> Option<String> {
        let loaded = self.state.assets.peek(self.map.name(library))?;
        loaded.library.image_name((frame.x, frame.y), (frame.w, frame.h)).map(str::to_string)
    }
}

fn size(frame: &AssetFrame) -> (i32, i32) {
    (i32::from(frame.w), i32::from(frame.h))
}

pub(super) fn found(avatar: &PaintedAvatar, state: &State, map: &FigureMap, area: &Area) -> Vec<Found> {
    let source = Source { state, map };
    let (left, floor) = area.local(avatar.at[0], avatar.at[1]);
    let bottom = floor + avatar.canvas.y + avatar.canvas.h - FLOOR_MARGIN;
    let depth = avatar.depth + AVATAR_DEPTH;
    let mut out = Vec::with_capacity(avatar.parts.len() + avatar.sprites.len() + 1);
    let alpha = (ALPHA_MAX * avatar.alpha) as u8;
    out.push(Found {
        sprite: PictureSprite {
            name: format!("avatar_{}", avatar.index),
            x: left + avatar.canvas.x,
            y: floor + avatar.canvas.y,
            z: depth,
            alpha: (alpha != u8::MAX && alpha != 0).then_some(alpha),
            color: Some(WHITE),
            ..Default::default()
        },
        size: (avatar.canvas.w, avatar.canvas.h),
    });
    let part = |(order, placed): (usize, &Placed)| {
        Some(Found {
            sprite: PictureSprite {
                name: source.name(placed.library, &placed.frame)?,
                x: left + placed.picture.0,
                y: bottom + placed.picture.1,
                z: depth + PART_DEPTH * order as f64,
                flip_h: (placed.mirrored != placed.frame.flip_h).then_some(true),
                color: placed.tint.filter(|&tint| tint != WHITE),
                ..Default::default()
            },
            size: size(&placed.frame),
        })
    };
    out.extend(avatar.parts.iter().enumerate().filter_map(part));
    let layers = (RESERVED_SPRITES + avatar.sprites.len()) as f64;
    let effect = |sprite: &EffectSprite| {
        let name = source.name(sprite.library, &sprite.frame)?;
        let water = if WATER_EFFECTS.iter().any(|prefix| name.starts_with(prefix)) { WATER_SHIFT } else { 0 };
        let height = if sprite.static_y { avatar.base_y } else { -avatar.lift };
        Some(Found {
            sprite: PictureSprite {
                name,
                x: left + sprite.x,
                y: bottom - avatar.shift.1 + sprite.y + height + water,
                z: depth + EFFECT_DEPTH * layers * f64::from(sprite.dz) + EFFECT_LIFT,
                blend_mode: sprite.additive.then_some("add"),
                ..Default::default()
            },
            size: size(&sprite.frame),
        })
    };
    out.extend(avatar.sprites.iter().filter_map(effect));
    out
}
