use crate::scene::chooser_highlight::ChooserHighlight;
use crate::engine::compose::Compositions;
use crate::wired::effects::{EffectTarget, GlowScratch, GlowTarget, sprite_filter};
use room::wired_effect::Look as WiredLook;
use std::fmt::Write;
use std::hash::{BuildHasher, Hasher};

use assets::gamedata::Gamedata;
use proto::messages::{PostureUpdate, RoomUnit, UnitStatus};
use room::pet::{POSTURE_DEFAULT, PetObject, PetVisualization};

use crate::engine::assets::AssetStore;
use crate::engine::pick::Target;
use crate::imaging::pet_image::KEY_PREFIX;
use crate::scene::painter::Painter;

use super::SpriteBounds;

pub(super) const MONSTERPLANT: i32 = 16;
const GESTURE: &str = "gst";

pub struct PetUnit {
    pub object: PetObject,
    visualization: PetVisualization,
    key: Option<Box<str>>,
}

fn seed(index: i32) -> u64 {
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_i32(index);
    h.finish()
}

impl PetUnit {
    pub fn new(info: &RoomUnit) -> Self {
        let riding = info.pet.as_ref().is_some_and(|p| p.riding);
        let mut object = PetObject::new(&info.figure, info.direction, riding);
        if object.figure.type_id == Some(MONSTERPLANT)
            && let Some(pet) = &info.pet
        {
            object.set_posture(&pet.posture);
        }
        Self { object, visualization: PetVisualization::new(seed(info.index)), key: None }
    }

    pub fn apply_status(&mut self, status: &UnitStatus, now_ms: f64) {
        self.object.set_direction(status.body, status.head);
        for (kind, parameter) in &status.actions {
            if kind == GESTURE {
                self.object.set_gesture(parameter, now_ms);
            }
        }
        match &status.posture_update {
            PostureUpdate::Set { posture, .. } => self.object.set_posture(posture),
            PostureUpdate::Default => self.object.set_posture(POSTURE_DEFAULT),
            PostureUpdate::Keep => {}
        }
    }
}

pub struct PetPainter<'a> {
    pub gamedata: &'a Gamedata,
    pub assets: &'a mut AssetStore,
    pub painter: &'a mut Painter,
    pub compositions: &'a mut Compositions,
    pub glow: &'a mut GlowScratch,
    pub scale: i32,
    pub key: &'a mut String,
    pub holder: bool,
    pub chooser: ChooserHighlight,
}

impl PetPainter<'_> {
    pub fn paint(
        &mut self,
        pet: &mut PetUnit,
        index: i32,
        at: [f32; 2],
        depth: f64,
        time_ms: f64,
        wired: WiredLook,
    ) -> Option<SpriteBounds> {
        if pet.key.is_none() {
            let name = pet.object.figure.type_id.and_then(|id| self.gamedata.pets.name(id))?;
            pet.key = Some(format!("{KEY_PREFIX}{name}").into());
        }
        let key = pet.key.as_deref()?;
        let name = &key[KEY_PREFIX.len()..];
        let loaded = self.assets.pet(key, name, self.gamedata)?;
        pet.visualization.set_wired_look(wired);
        pet.visualization.update(name, &loaded.library, &pet.object, self.scale, time_ms);
        let filter = sprite_filter(None, &pet.visualization.wired_look().highlight);
        let filter = if self.holder { Some(crate::scene::holder_highlight::after_existing(filter)) } else { filter };
        let filter = self.chooser.over_object(Target::Unit(index), filter);
        let base = loaded.sheet;
        let mut bounds = None;
        let body = pet.visualization.body_sprites().len();
        self.glow.clear();
        for (i, sprite) in pet.visualization.sprites().iter().enumerate() {
            let sheet = match sprite.palette {
                Some(palette) => {
                    self.key.clear();
                    let _ = write!(self.key, "{key}@{palette}");
                    self.assets.palette_sheet(self.key, key, palette)
                }
                None => base,
            };
            let Some(sheet) = sheet else { continue };
            let layers = std::slice::from_ref(&sprite.layer);
            self.painter.draw_layers(sheet, None, at, depth, layers, Some(Target::Unit(index)), filter.as_ref());
            if i < body {
                self.glow.add(Some(sheet), &sprite.layer);
            }
            let l = &sprite.layer;
            let own = SpriteBounds { left: l.x, top: l.y, right: l.x + l.frame.w as i32, bottom: l.y + l.frame.h as i32 };
            bounds = Some(bounds.map_or(own, |b: SpriteBounds| b.union(own)));
        }
        let out = GlowTarget { painter: self.painter, compositions: self.compositions, target: EffectTarget::Unit(index), at, depth };
        self.glow.finish(out, pet.visualization.wired_look());
        bounds
    }
}
