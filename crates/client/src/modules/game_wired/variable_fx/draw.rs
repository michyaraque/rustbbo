use std::fmt::{self, Write};

use render::Quad;
use room::furni::Layer;

use super::holder::{Holder, Texture};
use super::strips::StripCache;
use crate::engine::assets::{AssetStore, Decoded};
use crate::scene::stacked_additions::StackBounds;
use crate::scene::painter::Painter;

const FURNI_STACK_GAP: i32 = 4;
const LARGE_STACK_BOTTOM_Y: i32 = -86;
const SMALL_STACK_BOTTOM_Y: i32 = -45;
const SMALL_SCALE_LIMIT: i32 = 48;
const RELATIVE_DEPTH: f64 = -0.2;
const ENTRY_DEPTH: f64 = 1e-6;
const KEY_PREFIX: &str = "variable_fx";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Anchor {
    pub x: i32,
    pub y: i32,
}

fn js_round(v: f64) -> i32 {
    (v + 0.5).floor() as i32
}

pub fn furni_anchor(layers: &[Layer]) -> Option<Anchor> {
    let mut bounds: Option<(i32, i32, i32)> = None;
    for l in layers.iter().filter(|l| l.alpha > 0 && l.frame.w > 0 && l.frame.h > 0) {
        let (left, right, top) = (l.x, l.x + l.frame.w as i32, l.y);
        bounds = Some(match bounds {
            None => (left, right, top),
            Some((a, b, c)) => (a.min(left), b.max(right), c.min(top)),
        });
    }
    let (left, right, top) = bounds?;
    Some(Anchor { x: js_round((left + right) as f64 / 2.0), y: top - FURNI_STACK_GAP })
}

pub fn avatar_anchor(scale: i32, posture: Option<&str>) -> Anchor {
    let small = scale < SMALL_SCALE_LIMIT;
    let unit = if small { 32 } else { 64 };
    let mut y = if small { SMALL_STACK_BOTTOM_Y } else { LARGE_STACK_BOTTOM_Y };
    match posture {
        Some("sit") => y += unit / 2,
        Some("lay") => y += unit,
        _ => {}
    }
    Anchor { x: 0, y }
}

pub struct Uploader<'a> {
    pub assets: &'a mut AssetStore,
    pub key: &'a mut String,
    pub generation: &'a mut u64,
}

impl Uploader<'_> {
    pub fn upload(&mut self, owner: fmt::Arguments, texture: &mut Texture, frame: Option<(&super::bitmap::Bitmap, (u32, u32))>) {
        if let Some((bitmap, version)) = frame
            && texture.version != Some(version)
            && bitmap.width > 0
            && bitmap.height > 0
        {
            if let Some(stale) = texture.pending.take() {
                self.assets.release(&stale);
            }
            *self.generation += 1;
            self.key.clear();
            let _ = write!(self.key, "{KEY_PREFIX}:{owner}:{}", self.generation);
            self.assets.adopt(self.key, Decoded::Image(bitmap.to_premultiplied()));
            texture.pending = Some(self.key.clone());
            texture.version = Some(version);
        }
        if let Some(pending) = texture.pending.as_ref()
            && let Some(tex) = self.assets.peek_image(pending)
        {
            if let Some((old, _)) = texture.current.take() {
                self.assets.release(&old);
            }
            texture.current = Some((pending.clone(), tex));
            texture.pending = None;
        }
    }

    pub fn release(&mut self, texture: Texture) {
        for key in texture.current.map(|(k, _)| k).into_iter().chain(texture.pending) {
            self.assets.release(&key);
        }
    }
}

pub fn paint(
    holder: &mut Holder,
    at: [f32; 2],
    anchor: Anchor,
    depth: f64,
    strips: &mut StripCache,
    assets: &mut AssetStore,
    painter: &mut Painter,
) -> Option<StackBounds> {
    let Holder { stack, textures, .. } = holder;
    textures.retain(|id, texture| {
        let alive = stack.visible_entries().any(|e| e.addition.id == *id);
        if !alive {
            strips.release(std::mem::take(texture));
        }
        alive
    });
    let sort = depth + RELATIVE_DEPTH;
    let mut bounds: Option<StackBounds> = None;
    for (i, entry) in holder.stack.visible_entries().enumerate() {
        let texture = holder.textures.entry(entry.addition.id).or_default();
        if let Some((bitmap, version)) = entry.addition.frame() {
            strips.show(assets, texture, bitmap, version);
        }
        let Some((width, height)) = texture.size() else { continue };
        let s = entry.sprite;
        let (dx, dy) = (anchor.x - width / 2, anchor.y + entry.y() - height);
        let own = StackBounds::sprite(dx, dy, width, height);
        bounds = Some(bounds.map_or(own, |b| b.union(own)));
        for (x, tex) in strips.pieces(texture) {
            let quad = Quad::sprite(tex, at[0] + (dx + x) as f32, at[1] + dy as f32, false).tint(0xFFFFFF, s.alpha.clamp(0, 255) as u8);
            painter.push(sort - i as f64 * ENTRY_DEPTH, quad);
        }
    }
    bounds
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn avatar_stack_bottom_follows_scale_and_posture() {
        assert_eq!(avatar_anchor(64, None).y, -86);
        assert_eq!(avatar_anchor(64, Some("sit")).y, -54);
        assert_eq!(avatar_anchor(32, Some("lay")).y, -13);
    }
}
