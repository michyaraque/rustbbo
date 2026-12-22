use std::fmt::Write;

use assets::library::AssetFrame;

use super::active::Active;
use super::{AssetSource, Composer, Inputs};
use crate::data::Scale;
use crate::figure::LibraryId;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EffectSprite {
    pub library: LibraryId,
    pub frame: AssetFrame,
    pub x: i32,
    pub y: i32,
    pub mirrored: bool,
    pub static_y: bool,
    pub depth: f64,
    pub additive: bool,
    pub is_halved: bool,
}

const SPRITE_DEPTH: f64 = 0.001;
const RESERVED_SPRITES: usize = 2;
const BODY_SPRITE: &str = "avatar";

impl Composer {
    pub(super) fn place_sprites(
        &mut self,
        inputs: &Inputs,
        source: &impl AssetSource,
        counter: u32,
        dir: u8,
        (scale, resting): (Scale, f64),
    ) {
        let size = scale.size();
        let shown = |a: &Active| a.animation.map_or(0, |r| inputs.effects.at(r).sprites.iter().filter(|s| &*s.id != BODY_SPRITE).count());
        let layers = RESERVED_SPRITES + self.actions.iter().map(shown).sum::<usize>();
        for i in 0..self.actions.len() {
            let active = self.actions[i];
            let Some(anim) = active.animation.map(|r| inputs.effects.at(r)) else { continue };
            let def = inputs.actions.def(active.action);
            let effect = &*def.state == "fx";
            let elapsed = counter as i64 - if effect { active.start as i64 } else { 0 };
            self.key.clear();
            if effect {
                let _ = write!(self.key, "{}", active.param);
            } else {
                let _ = write!(self.key, "{}.{}", def.state, active.param);
            }
            let libraries = inputs.effect_map.libraries(&self.key);
            for sprite in &anim.sprites {
                let layer = anim.sprite_layer(elapsed, &sprite.id, "");
                let [ox, oy, oz] = sprite.offset(dir);
                let (mut dx, mut dy) = (ox, oy);
                if let Some(l) = layer {
                    dx += l.dx;
                    dy += l.dy;
                }
                let scaled = |at: i32, moved: i32| if scale == Scale::Small { (2 * at + moved) / 2 } else { at + moved };
                if &*sprite.id == BODY_SPRITE {
                    let (x, y) = (self.canvas.x + self.avatar_shift.0, self.canvas.y + self.avatar_shift.1);
                    self.avatar_shift = (scaled(x, dx) - self.canvas.x, scaled(y, dy) - self.canvas.y);
                    continue;
                }
                let mut sdir = if sprite.directions { dir as i32 } else { 0 } + layer.map_or(0, |l| l.dd);
                if sdir < 0 {
                    sdir += 8;
                } else if sdir > 7 {
                    sdir -= 8;
                }
                let frame = layer.map_or(0, |l| l.frame);
                self.name.clear();
                let name = &mut self.name;
                let mut find = |scale: Scale| {
                    name.clear();
                    let _ = write!(name, "{}_{}_{}_{}", scale.prefix(), sprite.member, sdir, frame);
                    libraries.iter().find_map(|&lib| source.frame(inputs.map.name(lib), name).map(|f| (lib, f)))
                };
                let own = find(scale);
                let is_halved = own.is_none() && scale == Scale::Small;
                let Some((library, found)) = own.or_else(|| if is_halved { find(Scale::Large) } else { None }) else { continue };
                let divisor = if is_halved { 2 } else { 1 };
                let w = found.w as i32;
                let rx = if found.flip_h { w - found.reg_x as i32 } else { found.reg_x as i32 } / divisor;
                self.sprites.push(EffectSprite {
                    library,
                    frame: found,
                    x: scaled(-rx - size / 2, dx),
                    y: scaled(-(found.reg_y as i32) / divisor + if sprite.static_y { 0 } else { self.lift }, dy),
                    mirrored: found.flip_h,
                    static_y: sprite.static_y,
                    depth: resting - SPRITE_DEPTH * layers as f64 * f64::from(oz),
                    additive: sprite.ink == 33,
                    is_halved,
                });
            }
        }
    }
}
