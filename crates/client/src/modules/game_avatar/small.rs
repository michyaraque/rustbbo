use avatar::compose::Posture;
use render::{ComposeKind, Quad};

use super::Unit;
use super::render::{AvatarPainter, PLACEHOLDER_ALPHA, SHADOW_SMALL, SHADOW_SMALL_NAME, SpriteBounds};
use crate::engine::compose::CompositeKey;
use crate::engine::pick::Target;
use crate::wired::effects::EffectTarget;

const HALF: i32 = 2;
const SHADOW_ALPHA: u8 = 50;

impl AvatarPainter<'_> {
    pub(super) fn paint_small(&mut self, unit: &Unit, posture: Posture, at: [f32; 2], depth: f64) -> Option<SpriteBounds> {
        if matches!(posture, Posture::Stand | Posture::Walk) {
            self.paint_small_shadow(unit, at, depth);
        }
        let look = &unit.look;
        let (canvas, shift) = (look.composed.canvas, look.composed.shift);
        let (left, top) = (canvas.x / HALF + shift.0, canvas.y / HALF + shift.1);
        let (width, height) = (canvas.width / HALF, canvas.height / HALF);
        self.image.clear();
        self.image.extend(look.parts.iter().map(|part| {
            Quad::sprite(part.tex, (part.x - canvas.x) as f32, (part.y - canvas.y) as f32, part.mirrored)
                .tint(part.tint, part.alpha)
                .garment(part.garment)
        }));
        if !self.image.is_empty() {
            let key = CompositeKey(EffectTarget::Unit(unit.info.index));
            let image = self.compositions.request(key, (width as u32, height as u32), ComposeKind::Half, self.image);
            let opacity = self.wired.alpha_multiplier * if look.is_veiled { PLACEHOLDER_ALPHA } else { 1.0 };
            let origin = [at[0] + left as f32, at[1] + top as f32];
            let alpha = unit.game.map_or(1.0, |game| game.alpha()) * opacity as f32;
            self.painter.push(depth + look.composed.depth - self.lift, Quad::sprite(image, origin[0], origin[1], false).opacity(alpha));
            for part in self.image.iter() {
                let half = |length: f32| length / HALF as f32;
                let area = part.translated(-half(part.origin[0]) + origin[0], -half(part.origin[1]) + origin[1]);
                let area = area.scaled(half(part.axis_x[0]), half(part.axis_y[1]));
                self.painter.hit(depth + look.composed.depth - self.lift, Target::Unit(unit.info.index), &area);
            }
        }
        self.draw_effects(unit, at, depth);
        Some(SpriteBounds { left, top, right: left + width, bottom: top + height })
    }

    fn paint_small_shadow(&mut self, unit: &Unit, at: [f32; 2], depth: f64) {
        let library = self.painting.assets.peek("hh_human_body");
        let Some((tex, _)) = library.and_then(|library| library.sprite(SHADOW_SMALL_NAME)) else { return };
        let (x, y, _) = SHADOW_SMALL;
        let shadow = Quad::sprite(tex, at[0] + x, at[1] + y, false).tint(0xFFFFFF, SHADOW_ALPHA);
        self.painter.push(depth + 1.0, shadow.opacity(self.wired.alpha_multiplier as f32));
        self.touch(unit, depth + 1.0, &shadow);
    }
}
