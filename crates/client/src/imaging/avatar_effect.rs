use std::fmt::Write;

use assets::gamedata::Gamedata;
use avatar::compose::{Composer, EffectPose, Gesture, Placed, Pose};
use avatar::effects::{EffectAnimation, Effects};
use avatar::figure::FigureEntry;
use render::{Blend, Quad};

use super::image_box;
use super::portrait::StoreSource;
use crate::content::AvatarContent;
use crate::engine::assets::AssetStore;
use crate::scene::preview::avatar_offset;

const FRAME_MS: f64 = 82.0;
const SOUTH_EAST: u8 = 2;
const DEPTH_STEP: f64 = 0.001;
const RESERVED_SPRITES: f64 = 2.0;
const AVATAR_DEPTH: f64 = 0.01;

pub fn load_effect(
    effects: &mut Effects,
    key: &mut String,
    content: &AvatarContent,
    gamedata: &Gamedata,
    assets: &mut AssetStore,
    id: u32,
) {
    key.clear();
    let _ = write!(key, "fx.{id}");
    if effects.find(key).is_some() {
        return;
    }
    let name_key = &key[3..];
    let libraries = content.effect_map.libraries(name_key);
    let mut parsed = Vec::new();
    for &lib in libraries {
        let (name, rev) = (content.map.name(lib), content.map.revision(lib));
        if assets.is_failed(name) {
            continue;
        }
        let Some(loaded) = assets.library(name, || gamedata.figure_url(name, rev)) else { return };
        parsed.extend(loaded.library.animations.as_ref().and_then(EffectAnimation::from_animations));
    }
    if !parsed.iter().any(|a| *a.name == *key) {
        parsed.push(EffectAnimation::empty(key));
    }
    for animation in parsed {
        effects.register(animation);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Canvas {
    pub size: (i32, i32),
    pub offset: (i32, i32),
}

#[derive(Default)]
pub struct EffectPreview {
    effects: Option<Effects>,
    key: String,
    composer: Composer,
    parts: Vec<Placed>,
    order: Vec<(f64, Quad)>,
}

impl EffectPreview {
    #[expect(clippy::too_many_arguments, reason = "one image needs the content, its sources and its canvas")]
    pub fn paint(
        &mut self,
        content: &AvatarContent,
        gamedata: &Gamedata,
        assets: &mut AssetStore,
        figure: &[FigureEntry],
        effect: u32,
        time_ms: f64,
        canvas: Canvas,
        out: &mut Vec<Quad>,
    ) {
        out.clear();
        let effects = self.effects.get_or_insert_with(|| content.effects.clone());
        load_effect(effects, &mut self.key, content, gamedata, assets, effect);
        let pose = Pose {
            gesture: Some(Gesture::Smile),
            effect: Some(EffectPose { id: effect, start: 0 }),
            body: SOUTH_EAST,
            head: SOUTH_EAST,
            counter: (time_ms / FRAME_MS) as u32,
            ..Pose::default()
        };
        let inputs = content.inputs_with(effects);
        let map = &content.map;
        self.composer.libraries(&inputs, figure, pose, |lib| {
            let (name, rev) = (map.name(lib), map.revision(lib));
            let _ = assets.library(name, || gamedata.figure_url(name, rev));
        });
        self.composer.compose(&inputs, &StoreSource(assets), figure, pose, &mut self.parts);
        self.order.clear();
        let (shift_x, shift_y) = self.composer.avatar_shift();
        for part in &self.parts {
            let Some(sheet) = assets.peek(map.name(part.library)).and_then(|l| l.sheet) else { continue };
            let Some(tex) = sheet.sub(part.frame.x, part.frame.y, part.frame.w, part.frame.h) else { continue };
            let quad = Quad::sprite(tex, (part.x + shift_x) as f32, (part.y + shift_y) as f32, part.mirrored);
            self.order.push((-AVATAR_DEPTH, quad.tint(part.tint.unwrap_or(0xFF_FF_FF), part.alpha)));
        }
        if self.order.is_empty() {
            return;
        }
        let sprites = self.composer.sprites();
        let count = RESERVED_SPRITES + sprites.len() as f64;
        for sprite in sprites {
            let Some(sheet) = assets.peek(map.name(sprite.library)).and_then(|l| l.sheet) else { continue };
            let Some(tex) = sheet.sub(sprite.frame.x, sprite.frame.y, sprite.frame.w, sprite.frame.h) else { continue };
            let blend = if sprite.additive { Blend::Add } else { Blend::Normal };
            let quad = Quad::sprite(tex, sprite.x as f32, sprite.y as f32, sprite.mirrored).blend(blend);
            self.order.push((-AVATAR_DEPTH - DEPTH_STEP * count * f64::from(sprite.dz), quad));
        }
        self.order.sort_by(|a, b| b.0.total_cmp(&a.0));
        out.extend(self.order.drain(..).map(|(_, quad)| quad));
        let area = self.composer.canvas();
        let (left, top) = (area.x + shift_x, area.y + shift_y);
        let canvas_box = [left, top, left + area.width, top + area.height];
        let Some(drawn) = image_box::extent(out) else { return };
        let bounds = [
            canvas_box[0].min(drawn[0] as i32),
            canvas_box[1].min(drawn[1] as i32),
            canvas_box[2].max(drawn[2] as i32),
            canvas_box[3].max(drawn[3] as i32),
        ];
        let (width, height) = canvas.size;
        let (dx, dy) = avatar_offset(canvas.size, bounds);
        let origin = ((width >> 1) + dx + canvas.offset.0, (height >> 1) + dy + canvas.offset.1);
        for quad in out {
            *quad = quad.translated(origin.0 as f32, origin.1 as f32);
        }
    }
}
