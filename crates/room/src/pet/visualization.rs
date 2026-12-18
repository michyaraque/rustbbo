use std::fmt::Write;

use crate::wired_effect::Look as WiredLook;
use assets::furni::{FurniModel, Ink, SizeData};
use assets::library::{AssetFrame, Library};

use super::figure::{DEFAULT_COLOR, PetCustomPart};
use super::object::PetObject;
use crate::animation::{
    AnimationState, UpdateClock, XorShiftDice, is_transition_from, is_transition_to, set_sub_animation, size_data, size_value,
    update_frames,
};
use crate::furni::Layer;

const HEAD_TAG: &str = "head";
const HAIR_TAG: &str = "hair";
const SADDLE_TAG: &str = "saddle";
const LAYER_NAMES: &[u8; 26] = b"abcdefghijklmnopqrstuvwxyz";
const SHADOW_ALPHA: u8 = 48;
const Z_MULTIPLIER: f64 = std::f64::consts::FRAC_1_SQRT_2;
const POSTURE_INDEX: usize = 0;
const GESTURE_INDEX: usize = 1;
const NOT_DEFINED: i32 = -1;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PetSprite {
    pub layer: Layer,
    pub palette: Option<i32>,
}

pub struct PetVisualization {
    dice: XorShiftDice,
    clock: UpdateClock,
    states: [AnimationState; 2],
    animation_over: bool,
    validated_posture: String,
    validated_gesture: String,
    head_direction: i32,
    palette: Option<i32>,
    custom: Vec<PetCustomPart>,
    color: u32,
    head_only: bool,
    riding: bool,
    direction: i32,
    object_direction: Option<i32>,
    visualization_scale: i32,
    animation_scale: i32,
    animated_layer_count: usize,
    previous_animation_direction: i32,
    reset_animation: bool,
    model_revision: Option<u64>,
    sprites: Vec<PetSprite>,
    has_shadow: bool,
    name: String,
    wired_pending: WiredLook,
    wired: WiredLook,
}

impl PetVisualization {
    pub fn new(seed: u64) -> Self {
        Self {
            dice: XorShiftDice::new(seed),
            clock: UpdateClock::default(),
            states: [AnimationState::default(), AnimationState::default()],
            animation_over: false,
            validated_posture: String::new(),
            validated_gesture: String::new(),
            head_direction: 0,
            palette: Some(-1),
            custom: Vec::new(),
            color: DEFAULT_COLOR,
            head_only: false,
            riding: false,
            direction: 0,
            object_direction: None,
            visualization_scale: 0,
            animation_scale: 0,
            animated_layer_count: 0,
            previous_animation_direction: -1,
            reset_animation: false,
            model_revision: None,
            sprites: Vec::new(),
            has_shadow: false,
            name: String::with_capacity(48),
            wired_pending: WiredLook::default(),
            wired: WiredLook::default(),
        }
    }

    pub fn sprites(&self) -> &[PetSprite] {
        &self.sprites
    }

    pub fn body_sprites(&self) -> &[PetSprite] {
        &self.sprites[..self.sprites.len() - usize::from(self.has_shadow)]
    }

    pub fn set_wired_look(&mut self, look: WiredLook) {
        self.wired_pending = look;
    }

    pub fn wired_look(&self) -> &WiredLook {
        &self.wired
    }

    pub fn update(&mut self, kind: &str, library: &Library, object: &PetObject, scale: i32, time_ms: f64) -> bool {
        let Some(model) = library.furni.as_ref() else { return false };
        if !self.clock.due(time_ms) {
            return false;
        }
        let mut dirty = false;
        if self.object_direction != Some(object.direction) || scale != self.visualization_scale {
            let value = size_data(model, scale).map_or(0, |s| s.direction(object.direction) as i32);
            if value != self.direction {
                self.direction = value;
                self.reset_animation = true;
            }
            self.object_direction = Some(object.direction);
            self.visualization_scale = scale;
            dirty = true;
        }
        if self.wired_pending != self.wired {
            dirty |= self.wired_pending.sprite_changed(&self.wired);
            self.wired = self.wired_pending;
        }
        if self.model_revision != Some(object.revision()) {
            self.model_revision = Some(object.revision());
            self.update_model(model, object);
            dirty = true;
        }
        let changed = self.update_animation(model, object.direction, scale);
        if dirty || changed != 0 {
            self.update_sprites(kind, library, model, scale);
            return true;
        }
        false
    }

    fn update_model(&mut self, model: &FurniModel, object: &PetObject) {
        self.validate_actions(model, &object.posture, &object.gesture);
        self.head_direction = object.head_direction.unwrap_or(object.direction);
        let figure = &object.figure;
        self.palette = figure.palette_id;
        self.custom.clone_from(&figure.custom_parts);
        self.riding = object.riding;
        if let Some(color) = figure.color {
            self.color = color;
        }
        self.head_only = figure.head_only;
    }

    fn validate_actions(&mut self, model: &FurniModel, posture: &str, gesture: &str) {
        let pet = size_data(model, self.visualization_scale).and_then(|s| s.pet.as_ref());
        if posture != self.validated_posture {
            self.validated_posture.clear();
            self.validated_posture.push_str(posture);
            let id = pet.map_or(NOT_DEFINED, |p| p.animation_for_posture(posture));
            self.set_animation_for_index(model, POSTURE_INDEX, id);
        }
        let gesture = if pet.is_some_and(|p| p.gesture_disabled(posture)) { "" } else { gesture };
        if gesture != self.validated_gesture {
            self.validated_gesture.clear();
            self.validated_gesture.push_str(gesture);
            let id = pet.map_or(NOT_DEFINED, |p| p.animation_for_gesture(gesture));
            self.set_animation_for_index(model, GESTURE_INDEX, id);
        }
    }

    fn set_animation_for_index(&mut self, model: &FurniModel, index: usize, id: i32) {
        let size = size_data(model, self.animation_scale);
        if set_sub_animation(&mut self.states[index], id, size, &mut self.dice) {
            self.animation_over = false;
        }
    }

    fn reset_all_frames(&mut self) {
        self.animation_over = false;
        for state in &mut self.states {
            state.set_layer_count(self.animated_layer_count, &mut self.dice);
        }
    }

    fn update_animation(&mut self, model: &FurniModel, object_direction: i32, scale: i32) -> u64 {
        if object_direction != self.previous_animation_direction {
            self.previous_animation_direction = object_direction;
            self.reset_all_frames();
        }
        if scale != self.animation_scale {
            self.animation_scale = scale;
            self.animated_layer_count = size_data(model, scale).map_or(0, SizeData::layer_count);
            self.reset_all_frames();
        }
        let changed = self.update_animations(model, scale);
        self.reset_animation = false;
        changed
    }

    fn update_animations(&mut self, model: &FurniModel, scale: i32) -> u64 {
        if self.animation_over {
            return 0;
        }
        let size = size_data(model, scale);
        let mut over = true;
        let mut changed = 0;
        for index in 0..self.states.len() {
            if self.states[index].over {
                continue;
            }
            let state = &mut self.states[index];
            changed |= update_frames(state, size, self.direction, self.animated_layer_count, self.reset_animation, &mut self.dice);
            if state.over {
                let id = state.animation_id();
                if is_transition_from(id) || is_transition_to(id) {
                    let after = state.after_transition;
                    self.set_animation_for_index(model, index, after);
                    over = false;
                }
            } else {
                over = false;
            }
        }
        self.animation_over = over;
        changed
    }

    fn tag(size: &SizeData, layer: usize) -> &str {
        size.layers.get(layer).and_then(|l| l.tag.as_deref()).unwrap_or("")
    }

    fn is_head(size: &SizeData, layer: usize) -> bool {
        matches!(Self::tag(size, layer), HEAD_TAG | HAIR_TAG)
    }

    fn is_non_head(size: &SizeData, layer: usize) -> bool {
        if layer >= size.layer_count() {
            return true;
        }
        let tag = Self::tag(size, layer);
        !tag.is_empty() && tag != HEAD_TAG && tag != HAIR_TAG
    }

    fn layer_direction(&self, size: &SizeData, layer: usize) -> i32 {
        if Self::is_head(size, layer) { size.direction(self.head_direction) as i32 } else { self.direction }
    }

    fn frame_number(&mut self, layer: usize) -> i32 {
        for state in self.states.iter().rev() {
            if let Some(f) = state.frame(layer) {
                return f.id(&mut self.dice);
            }
        }
        0
    }

    fn animation_offset(&self, layer: usize) -> (i32, i32) {
        self.states.iter().rev().filter_map(|s| s.frame(layer)).fold((0, 0), |(x, y), f| (x + f.x, y + f.y))
    }

    fn asset(&mut self, library: &Library, layer: usize) -> Option<(AssetFrame, Option<i32>)> {
        let mut palette = self.palette;
        if let Some(part) = self.custom.iter().find(|p| p.layer_id >= 0 && p.layer_id as usize == layer) {
            if part.palette_id > -1 {
                palette = Some(part.palette_id);
            }
            if part.part_id > -1 {
                let _ = write!(self.name, "_{}", part.part_id);
            }
        }
        let asset = *library.asset(&self.name)?;
        let palette = palette.filter(|p| asset.uses_palette && library.palette(&p.to_string()).is_some());
        Some((asset, palette))
    }

    fn update_sprites(&mut self, kind: &str, library: &Library, model: &FurniModel, scale: i32) {
        self.sprites.clear();
        self.has_shadow = false;
        let Some(size) = size_data(model, scale) else { return };
        let size_value = size_value(model, scale);
        let shadow = size.layer_count();
        for (layer, &letter) in LAYER_NAMES.iter().enumerate().take(shadow) {
            if (self.head_only && Self::is_non_head(size, layer)) || (self.riding && Self::tag(size, layer) == SADDLE_TAG) {
                continue;
            }
            let letter = letter as char;
            let direction = self.layer_direction(size, layer);
            let frame = self.frame_number(layer);
            self.name.clear();
            let _ = if size_value == 1 {
                write!(self.name, "{kind}_icon_{letter}")
            } else {
                write!(self.name, "{kind}_{size_value}_{letter}_{direction}_{frame}")
            };
            let Some((asset, palette)) = self.asset(library, layer) else { continue };
            let Some(data) = size.layer(self.direction as u16, layer) else { continue };
            let z = size.layer(direction as u16, layer).map_or(0.0, |l| l.depth as f64);
            let (ax, ay) = asset.draw_offset();
            let (fx, fy) = self.animation_offset(layer);
            self.sprites.push(PetSprite {
                layer: Layer {
                    frame: asset,
                    x: ax + data.x as i32 + fx,
                    y: ay + data.y as i32 + fy,
                    relative_depth: (z - layer as f64 * 0.001) * Z_MULTIPLIER,
                    alpha: self.wired.layer_alpha(data.alpha),
                    color: self.color,
                    ink: data.ink,
                    ignore_mouse: data.ignore_mouse || self.wired.click_through,
                    external: false,
                    shadow: false,
                    tag: crate::furni::SpriteTag::Plain,
                },
                palette,
            });
        }
        if self.head_only {
            return;
        }
        self.name.clear();
        let _ = write!(self.name, "{kind}_{size_value}_sd_{}_0", self.direction);
        if let Some((asset, palette)) = self.asset(library, shadow) {
            let (ax, ay) = asset.draw_offset();
            self.sprites.push(PetSprite {
                layer: Layer {
                    frame: asset,
                    x: ax,
                    y: ay,
                    relative_depth: Z_MULTIPLIER,
                    alpha: self.wired.layer_alpha(SHADOW_ALPHA),
                    color: DEFAULT_COLOR,
                    ink: Ink::Normal,
                    ignore_mouse: true,
                    external: false,
                    shadow: true,
                    tag: crate::furni::SpriteTag::Plain,
                },
                palette,
            });
            self.has_shadow = true;
        }
    }
}
