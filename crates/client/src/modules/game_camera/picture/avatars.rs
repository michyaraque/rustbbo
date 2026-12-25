use assets::library::{AssetFrame, Margin};
use avatar::compose::{EffectSprite, Placed};
use avatar::figure::{FigureMap, LibraryId};
use proto::messages::PictureSprite;

use super::{Area, Found};
use crate::host::State;
use crate::scene::capture::PaintedAvatar;

const PART_DEPTH: f64 = -1e-4;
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
    fn image(&self, library: LibraryId, frame: &AssetFrame) -> Option<(String, Margin)> {
        let loaded = self.state.assets.peek(self.map.name(library))?;
        let name = loaded.library.image_name((frame.x, frame.y), (frame.w, frame.h))?;
        Some((name.to_string(), loaded.library.margin(name)))
    }
}

fn size(frame: &AssetFrame) -> (i32, i32) {
    (i32::from(frame.w), i32::from(frame.h))
}

pub(super) fn found(avatar: &PaintedAvatar, state: &State, map: &FigureMap, area: &Area) -> Vec<Found> {
    let source = Source { state, map };
    let (left, floor) = area.local(avatar.at[0], avatar.at[1]);
    let bottom = floor + avatar.canvas.y + avatar.canvas.h - FLOOR_MARGIN;
    let depth = avatar.depth + avatar.image_depth;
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
        let (name, margin) = source.image(placed.library, &placed.frame)?;
        let margin = if placed.mirrored { margin.mirrored() } else { margin };
        let ((x, y), size) = margin.around((left + placed.picture.0, bottom + placed.picture.1), size(&placed.frame));
        Some(Found {
            sprite: PictureSprite {
                name,
                x,
                y,
                z: depth + PART_DEPTH * order as f64,
                flip_h: placed.mirrored.then_some(true),
                color: placed.tint.filter(|&tint| tint != WHITE),
                ..Default::default()
            },
            size,
        })
    };
    out.extend(avatar.parts.iter().enumerate().filter_map(part));
    let effect = |sprite: &EffectSprite| {
        let (name, margin) = source.image(sprite.library, &sprite.frame)?;
        let water = if WATER_EFFECTS.iter().any(|prefix| name.starts_with(prefix)) { WATER_SHIFT } else { 0 };
        let height = if sprite.static_y { avatar.base_y } else { -avatar.lift };
        let at = (left + sprite.x, bottom - avatar.shift.1 + sprite.y + height + water);
        let ((x, y), size) = margin.around(at, size(&sprite.frame));
        Some(Found {
            sprite: PictureSprite {
                name,
                x,
                y,
                z: avatar.depth + sprite.depth + EFFECT_LIFT,
                blend_mode: sprite.additive.then_some("add"),
                ..Default::default()
            },
            size,
        })
    };
    out.extend(avatar.sprites.iter().filter_map(effect));
    out
}
