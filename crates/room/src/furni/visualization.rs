use std::fmt::Write;

use assets::furni::{FurniModel, Ink, SizeData, Visualization};
use assets::library::{AssetFrame, Library};
use proto::messages::StuffValues;

use super::badge::{self, BadgeDisplay};
use super::beams::Beams;
use super::behaviour::{Behaviour, ModelData, Request};
use super::branding::{BRANDED_IMAGE_TAG, Branding};
use super::guild::GuildData;
use super::logic::{Logic, Received, Tick};
use super::mannequin::{AVATAR_TAG, Outfit};
use super::particles::{Particles, SparkCanvas};
use super::planets::Planets;
use super::shore::{SHORE_TAG, Shore, ShoreCut};
use super::{FurniState, Layer, SpriteTag, Z_MULTIPLIER, gift};
use crate::wired_effect::Look as WiredLook;
use crate::animation::{
    AnimationState, Change, Playback, UpdateClock, XorShiftDice, advance_frames, change_animation, has_animation, is_transition_from,
    is_transition_to, size_data, size_value, state_animation,
};

const LAYER_NAMES: &[u8; 26] = b"abcdefghijklmnopqrstuvwxyz";
const SHADOW_ALPHA: u8 = 48;
const DEFAULT_ANIMATION: i32 = 0;
const FRAME_INCREASE: i32 = 1;
const FIREWORKS_RIBBON_LAYER: usize = 2;
const INVISIBLE_TAG: &str = "invisible";
const BADGE_TAG: &str = "BADGE";
const THUMBNAIL_TAG: &str = "THUMBNAIL";
const START_STATE_UPDATES: u8 = 20;
const START_STATE: i32 = 1;

#[derive(Debug, Clone, Default)]
enum Special {
    #[default]
    None,
    Badge(BadgeDisplay),
    Planets(Planets),
    Beams(Beams),
    Shore(Box<Shore>),
}

impl Special {
    fn of(visualization: Visualization) -> Self {
        match visualization {
            Visualization::BadgeDisplay => Self::Badge(BadgeDisplay::default()),
            Visualization::PlanetSystem => Self::Planets(Planets::default()),
            Visualization::PartyBeamer => Self::Beams(Beams::default()),
            Visualization::WaterArea => Self::Shore(Box::default()),
            _ => Self::None,
        }
    }
}

pub(super) fn wears_guild(visualization: Visualization) -> bool {
    matches!(visualization, Visualization::GuildCustomized | Visualization::GuildIsometricBadge)
}

pub struct FurniVisualization {
    look: FurniState,
    object_revision: u64,
    seen_revision: Option<u64>,
    data_revision: u64,
    seen_data_revision: u64,
    data: ModelData,
    seen_data: Option<ModelData>,
    pending: Option<(i32, StuffValues)>,
    item_data: Option<Box<str>>,
    branding: Branding,
    branding_changed: bool,
    guild_badge_image: Option<(u32, u32)>,
    guild_badge_changed: bool,
    thumbnail: Option<(u16, u16)>,
    thumbnail_changed: bool,
    thumbnail_slot: Option<ThumbnailSlot>,
    outfit: Option<Outfit>,
    avatar_image: Option<(u16, u16)>,
    avatar_changed: bool,
    size_value: i32,
    logic: Option<Logic>,
    behaviour: Option<Behaviour>,
    dice: XorShiftDice,
    clock: UpdateClock,
    animation: AnimationState,
    state: i32,
    direction: i32,
    scale: i32,
    animation_scale: i32,
    animated_layer_count: usize,
    reset_animation: bool,
    slots: Vec<Option<Layer>>,
    layers: Vec<Layer>,
    name: String,
    wired_pending: WiredLook,
    wired: WiredLook,
    settle: Option<i32>,
    photo: bool,
    particles: Particles,
    lifted: Option<(usize, f64)>,
    shown_state: Option<i32>,
    start_updates: u8,
    offsets_by_scale: bool,
    special: Special,
    composed: bool,
    altitude: f64,
    updated_ms: f64,
    lift: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThumbnailSlot {
    pub direction: i32,
    pub width: u16,
    pub height: u16,
}

pub fn thumbnail_slot(kind: &str, library: &Library, scale: i32, direction_degrees: i32) -> Option<ThumbnailSlot> {
    let size = size_data(library.furni.as_ref()?, scale)?;
    let direction = size.direction(direction_degrees);
    let tagged = |&layer: &usize| size.layer(direction, layer).is_some_and(|l| l.tag.as_deref() == Some(THUMBNAIL_TAG));
    let layer = (0..size.layer_count().min(LAYER_NAMES.len())).find(tagged)?;
    let asset = library.asset(&format!("{kind}_{scale}_{}_{direction}_{DEFAULT_ANIMATION}", LAYER_NAMES[layer] as char))?;
    Some(ThumbnailSlot { direction: i32::from(direction), width: asset.w, height: asset.h })
}

pub fn view_direction(library: &Library, scale: i32, direction_degrees: i32) -> Option<i32> {
    size_data(library.furni.as_ref()?, scale).map(|size| i32::from(size.direction(direction_degrees)))
}

impl FurniVisualization {
    pub fn new(look: FurniState, seed: u64) -> Self {
        Self {
            look,
            object_revision: 0,
            seen_revision: None,
            data_revision: 0,
            seen_data_revision: 0,
            data: ModelData::default(),
            seen_data: None,
            pending: None,
            item_data: None,
            branding: Branding::default(),
            branding_changed: false,
            guild_badge_image: None,
            guild_badge_changed: false,
            thumbnail: None,
            thumbnail_changed: false,
            thumbnail_slot: None,
            outfit: None,
            avatar_image: None,
            avatar_changed: false,
            size_value: 0,
            logic: None,
            behaviour: None,
            dice: XorShiftDice::new(seed),
            clock: UpdateClock::default(),
            animation: AnimationState::default(),
            state: -1,
            direction: -1,
            scale: 0,
            animation_scale: 0,
            animated_layer_count: 0,
            reset_animation: false,
            slots: Vec::new(),
            layers: Vec::new(),
            name: String::new(),
            wired_pending: WiredLook::default(),
            wired: WiredLook::default(),
            settle: None,
            photo: false,
            particles: Particles::default(),
            lifted: None,
            shown_state: None,
            start_updates: 0,
            offsets_by_scale: false,
            special: Special::None,
            composed: false,
            altitude: 0.0,
            updated_ms: 0.0,
            lift: 0.0,
        }
    }

    pub fn reset(&mut self, look: FurniState, seed: u64) {
        let mut slots = std::mem::take(&mut self.slots);
        let mut layers = std::mem::take(&mut self.layers);
        let mut name = std::mem::take(&mut self.name);
        let mut animation = std::mem::take(&mut self.animation);
        animation.clear();
        slots.clear();
        layers.clear();
        name.clear();
        *self = Self { slots, layers, name, animation, ..Self::new(look, seed) };
    }

    pub fn look(&self) -> &FurniState {
        &self.look
    }

    pub fn layers(&self) -> &[Layer] {
        &self.layers
    }

    pub fn body_layers(&self) -> &[Layer] {
        match self.slots.last() {
            Some(Some(_)) => &self.layers[..self.layers.len() - 1],
            _ => &self.layers,
        }
    }

    pub fn set_direction(&mut self, degrees: i32) {
        if degrees != self.look.direction_degrees {
            self.look.direction_degrees = degrees;
            self.object_revision += 1;
        }
    }

    pub fn set_wrapping(&mut self, wrapping: Option<(i32, i32)>) {
        if wrapping != self.look.wrapping {
            self.look.wrapping = wrapping;
            self.object_revision += 1;
        }
    }

    pub fn gift_wrapping(&self) -> Option<(i32, i32)> {
        self.look.wrapping.filter(|_| matches!(self.behaviour, Some(Behaviour::GiftWrapped | Behaviour::GiftWrappedFireworks)))
    }

    pub fn receive(&mut self, state: i32, values: StuffValues) {
        self.pending = Some((state, values));
        self.object_revision += 1;
    }

    pub fn state(&self) -> i32 {
        self.pending.as_ref().map_or(self.look.state, |(state, _)| *state)
    }

    pub fn place_offsets_by_scale(&mut self) {
        self.offsets_by_scale = true;
        self.object_revision += 1;
    }

    pub fn receive_item(&mut self, data: &str) {
        self.receive(data.trim().parse().unwrap_or(0), StuffValues::Legacy);
        self.item_data = Some(data.into());
    }

    pub fn settle_state(&mut self, state: i32) {
        self.settle = Some(state);
    }

    pub fn show_state(&mut self, index: i32) {
        if self.shown_state != Some(index) {
            self.shown_state = Some(index);
            self.object_revision += 1;
        }
    }

    pub fn set_viewer(&mut self, user_id: i32) {
        self.data.viewer = user_id;
    }

    pub fn branding(&self) -> Option<&Branding> {
        self.branding.url().map(|_| &self.branding)
    }

    pub fn branding_half(&self) -> bool {
        self.branding.wants_half(self.size_value)
    }

    pub fn set_branding_image(&mut self, dims: Option<(u32, u32)>) {
        if self.branding.set_image(dims) {
            self.branding_changed = true;
        }
    }

    pub fn guild(&self) -> Option<&GuildData> {
        self.data.guild.as_ref()
    }

    pub fn badge(&self) -> Option<&str> {
        match &self.special {
            Special::Badge(display) => display.code(),
            _ => None,
        }
    }

    pub fn canvas(&self) -> Option<&SparkCanvas> {
        self.particles.canvas()
    }

    pub fn shore(&self) -> Option<&Shore> {
        match &self.special {
            Special::Shore(shore) if self.composed && !shore.strips.is_empty() => Some(shore),
            _ => None,
        }
    }

    pub fn set_composed(&mut self, composed: bool) {
        self.composed = composed;
        self.particles.set_composed(composed);
    }

    pub fn set_lift(&mut self, lift: f64) {
        if self.lift != lift {
            self.lift = lift;
            self.object_revision += 1;
        }
    }

    pub fn set_altitude(&mut self, altitude: f64) {
        self.altitude = altitude;
    }

    pub fn size_value(&self) -> i32 {
        self.size_value
    }

    pub fn set_guild_badge_image(&mut self, dims: Option<(u32, u32)>) {
        if self.guild_badge_image != dims {
            self.guild_badge_image = dims;
            self.guild_badge_changed = true;
            if let (Special::Badge(display), Some(_)) = (&mut self.special, dims) {
                display.loaded();
            }
        }
    }

    pub fn thumbnail_slot(&self) -> Option<ThumbnailSlot> {
        self.thumbnail_slot
    }

    pub fn set_thumbnail(&mut self, size: Option<(u16, u16)>) {
        if self.thumbnail != size {
            self.thumbnail = size;
            self.thumbnail_changed = true;
        }
    }

    pub fn outfit(&self) -> Option<&Outfit> {
        self.outfit.as_ref()
    }

    pub fn direction(&self) -> i32 {
        self.direction
    }

    pub fn set_avatar_image(&mut self, size: Option<(u16, u16)>) {
        if self.avatar_image != size {
            self.avatar_image = size;
            self.avatar_changed = true;
        }
    }

    pub fn set_invisible_hidden(&mut self, hidden: bool) {
        self.data.invisible_hidden = hidden;
    }

    pub fn set_wired_look(&mut self, look: WiredLook) {
        self.wired_pending = look;
    }

    pub fn wired_look(&self) -> &WiredLook {
        &self.wired
    }

    pub fn update(&mut self, kind: &str, library: &Library, scale: i32, time_ms: f64) -> bool {
        let Some(model) = library.furni.as_ref() else { return false };
        let logic = self.logic.get_or_insert_with(|| {
            self.special = Special::of(model.visualization);
            Logic::of(model)
        });
        if let Some((state, values)) = self.pending.take() {
            let received = Received { time_ms, updated_ms: self.updated_ms, altitude: self.altitude };
            if logic.receive(state, &values, &mut self.look.state, &mut self.data, received) == Tick::Data {
                self.data_revision += 1;
            }
            if let Special::Badge(display) = &mut self.special {
                display.receive(&model.logic_type, &values);
                if self.guild_badge_image.is_some() {
                    display.loaded();
                }
            }
            if matches!(logic, Logic::Branding) && self.branding.receive(&values) {
                self.branding_changed = true;
            }
            if model.visualization == Visualization::Mannequin
                && let Some(outfit) = Outfit::from_values(&values)
            {
                self.avatar_changed |= self.outfit.as_ref() != Some(&outfit);
                self.outfit = Some(outfit);
            }
            if wears_guild(model.visualization) {
                let guild = match &values {
                    StuffValues::Strings(_) => GuildData::from_values(&values),
                    _ => self.data.guild.clone().unwrap_or_default(),
                };
                self.data.guild = Some(guild);
            }
        }
        if wears_guild(model.visualization) && self.data.guild.is_none() {
            self.data.guild = Some(GuildData::default());
        }
        if let Some(state) = self.settle.take()
            && self.look.state != state
        {
            self.look.state = state;
            self.object_revision += 1;
        }
        if let Some(color) = self.item_data.take().and_then(|data| logic.item_color(&data)) {
            self.look.color_id = color;
            self.object_revision += 1;
        }
        let tick = logic.tick(&mut self.look.state, &mut self.data, time_ms);
        self.object_revision += u64::from(tick != Tick::Idle);
        self.data_revision += u64::from(tick == Tick::Data);
        self.updated_ms = time_ms;
        if !self.clock.due(time_ms) {
            return false;
        }
        if matches!(logic, Logic::Link) && self.start_updates < START_STATE_UPDATES {
            self.start_updates += 1;
            if self.start_updates == START_STATE_UPDATES && model.action.as_ref().is_some_and(|action| action.starts_shown) {
                self.show_state(START_STATE);
            }
        }
        let behaviour = *self.behaviour.get_or_insert_with(|| Behaviour::of(model.visualization));
        self.photo = matches!(model.visualization, Visualization::ExternalImage | Visualization::Youtube | Visualization::GuildIsometricBadge);
        let mut full = self.update_object(model, scale);
        if self.wired_pending != self.wired {
            full |= self.wired_pending.sprite_changed(&self.wired);
            self.wired = self.wired_pending;
        }
        if std::mem::take(&mut self.avatar_changed) {
            full = true;
        }
        if self.seen_data.as_ref() != Some(&self.data) || self.branding_changed || self.guild_badge_changed || self.thumbnail_changed {
            self.seen_data = Some(self.data.clone());
            self.branding_changed = false;
            self.guild_badge_changed = false;
            self.thumbnail_changed = false;
            full = true;
        }
        if behaviour.has_particles() {
            full |= self.particles.step(model, &mut self.dice);
        }
        let mut changed = 0;
        let mut animated = behaviour.is_animated();
        match &mut self.special {
            Special::Planets(_) if self.slots.is_empty() || model.planets.is_empty() => animated = false,
            Special::Planets(planets) => changed = planets.step(&model.planets, f64::from(scale)),
            Special::Beams(beams) => beams.step(scale, self.slots.len(), &mut self.dice),
            _ => {}
        }
        if animated {
            changed |= self.update_animation(model, scale);
        }
        if full && self.composed && matches!(self.special, Special::Shore(_)) {
            self.cut_shore(kind, library, model, scale);
        }
        if full || changed != 0 {
            self.update_sprites(kind, library, model, scale, full, changed);
            return true;
        }
        false
    }

    fn update_object(&mut self, model: &FurniModel, scale: i32) -> bool {
        if self.seen_revision == Some(self.object_revision) && scale == self.scale {
            return false;
        }
        let replay = self.seen_revision.is_some() && self.data_revision != self.seen_data_revision && self.look.state == self.state;
        self.seen_data_revision = self.data_revision;
        self.seen_revision = Some(self.object_revision);
        self.scale = scale;
        self.direction = size_data(model, scale).map_or(0, |s| s.direction(self.look.direction_degrees) as i32);
        self.size_value = size_value(model, scale);
        if self.look.state != self.state {
            self.set_animation(model, self.look.state);
            self.particles.start(model, self.look.state);
            self.state = self.look.state;
        } else if replay && self.behaviour.is_some_and(|b| b.resetting()) {
            self.set_animation(model, self.state);
        }
        if let Some(index) = self.shown_state {
            self.set_animation(model, state_animation(size_data(model, self.animation_scale), index));
        }
        if self.behaviour.is_some_and(|b| b.has_particles()) {
            self.particles.select(model, scale);
        }
        true
    }

    fn set_animation(&mut self, model: &FurniModel, id: i32) {
        let Some(behaviour) = self.behaviour.as_mut() else { return };
        if !behaviour.is_animated() {
            return;
        }
        if let Request::Play(id) = behaviour.request(id, self.direction) {
            self.play(model, id);
        }
    }

    fn play(&mut self, model: &FurniModel, id: i32) {
        let resetting = self.behaviour.is_some_and(|b| b.resetting());
        let change = Change { transitions: self.state >= 0, resetting };
        change_animation(&mut self.animation, id, size_data(model, self.animation_scale), change, &mut self.dice);
    }

    fn update_animation(&mut self, model: &FurniModel, scale: i32) -> u64 {
        let animation = &self.animation;
        if let Some(next) = self.behaviour.as_mut().and_then(|b| b.next_queued(|layer| animation.last_played(layer))) {
            self.play(model, next);
        }
        if scale != self.animation_scale {
            self.animation_scale = scale;
            self.animated_layer_count = size_data(model, scale).map_or(0, SizeData::layer_count);
            self.animation.set_layer_count(self.animated_layer_count, &mut self.dice);
        }
        let increase = self.behaviour.as_mut().map_or(FRAME_INCREASE, |b| b.frame_increase(&self.data));
        let mut changed = 0;
        if !self.animation.over || self.reset_animation {
            let size = size_data(model, scale);
            let playback = Playback {
                id: self.frames_animation(size),
                direction: self.direction,
                layer_count: self.animated_layer_count,
                reset: self.reset_animation,
                increase,
            };
            changed = advance_frames(&mut self.animation, playback, size, &mut self.dice);
            let id = self.animation.animation_id();
            if self.animation.over && (is_transition_from(id) || is_transition_to(id)) {
                let after = self.animation.after_transition;
                self.set_animation(model, after);
                self.animation.over = false;
            }
        }
        self.reset_animation = false;
        changed
    }

    fn cut_shore(&mut self, kind: &str, library: &Library, model: &FurniModel, scale: i32) {
        let Some(size) = size_data(model, scale) else { return };
        let shore = (0..size.layer_count().min(LAYER_NAMES.len()))
            .rev()
            .find(|&layer| size.layer(self.direction as u16, layer).is_some_and(|l| l.tag.as_deref() == Some(SHORE_TAG)));
        let Some(layer) = shore else { return };
        let size_value = size_value(model, scale);
        let frame = self.animation.frame(layer).map_or(0, |frame| frame.id(&mut self.dice));
        let mut letter = [0; 4];
        self.asset_name(kind, size_value, (LAYER_NAMES[layer] as char).encode_utf8(&mut letter), frame);
        let area = (model.dimensions[0] as usize, model.dimensions[1] as usize);
        if let (Special::Shore(shore), Some(&source)) = (&mut self.special, library.asset(&self.name)) {
            shore.update(ShoreCut { state: self.look.state, area, size: size_value, source });
        }
    }

    fn frames_animation(&self, size: Option<&SizeData>) -> i32 {
        if self.behaviour.is_some_and(|b| b.fixed_animation()) {
            return DEFAULT_ANIMATION;
        }
        let id = self.animation.animation_id();
        if id != DEFAULT_ANIMATION && has_animation(size, id) { id } else { DEFAULT_ANIMATION }
    }

    fn frame_number(&mut self, behaviour: Behaviour, tag: &str, layer: usize) -> i32 {
        match behaviour {
            Behaviour::GiftWrapped => {
                let (packet, ribbon) = self.look.wrapping.unwrap_or((0, 0));
                return if layer <= 1 { packet } else { ribbon };
            }
            Behaviour::GiftWrappedFireworks if self.look.state <= DEFAULT_ANIMATION && layer <= FIREWORKS_RIBBON_LAYER => {
                let (packet, ribbon) = gift::fireworks_wrapping(self.look.wrapping.unwrap_or_default());
                return if layer < FIREWORKS_RIBBON_LAYER { packet } else { ribbon };
            }
            Behaviour::Static => return 0,
            _ => {}
        }
        if let Some(digit) = behaviour.digit(tag, self.animation.animation_id(), &self.data) {
            return digit;
        }
        match self.animation.frame(layer) {
            Some(f) => f.id(&mut self.dice),
            None => 0,
        }
    }

    fn update_sprites(&mut self, kind: &str, library: &Library, model: &FurniModel, scale: i32, full: bool, changed: u64) {
        let Some(size) = size_data(model, scale) else {
            self.slots.clear();
            self.layers.clear();
            return;
        };
        let size_value = size_value(model, scale);
        let count = size.layer_count().min(LAYER_NAMES.len());
        if self.slots.len() != count + 1 {
            self.slots.clear();
            self.slots.resize(count + 1, None);
        }
        self.lifted = (0..count).find_map(|layer| Some((layer, self.particles.sprite_offset(model, layer)?)));
        for layer in 0..count {
            if full || (layer < 64 && changed & (1 << layer) != 0) {
                self.slots[layer] = self.sprite(kind, library, size, scale, size_value, layer);
            }
        }
        if full {
            let drop = (self.lift * f64::from(scale) / 2.0).ceil() as i32;
            self.slots[count] = self.shadow(kind, library, size_value, count).map(|shadow| Layer { y: shadow.y + drop, ..shadow });
        }
        self.layers.clear();
        let (sprites, shadow) = self.slots.split_at(count);
        self.layers.extend(sprites.iter().enumerate().filter(|&(layer, _)| !self.particles.hides(model, layer)).filter_map(|(_, sprite)| *sprite));
        self.particles.draw(model, library, sprites, &mut self.layers);
        self.layers.extend(shadow.iter().flatten());
    }

    fn asset_name(&mut self, kind: &str, size_value: i32, letter: &str, frame: i32) {
        self.name.clear();
        let _ = if size_value == 1 {
            write!(self.name, "{kind}_icon_{letter}")
        } else {
            write!(self.name, "{kind}_{size_value}_{letter}_{}_{frame}", self.direction)
        };
    }

    fn branded_asset(&self, tag: &str, size_value: i32) -> Option<AssetFrame> {
        if tag != BRANDED_IMAGE_TAG || !self.branding.ready() {
            return None;
        }
        let (w, h) = self.branding.image_size(size_value)?;
        Some(AssetFrame { x: 0, y: 0, w: w as u16, h: h as u16, reg_x: 0, reg_y: 0, flip_h: false, flip_v: false, uses_palette: false })
    }

    fn offsets(&self, behaviour: Behaviour, data: &assets::furni::Layer, layer: usize, scale: i32, size_value: i32) -> (f64, f64, f64) {
        let (fx, fy) = if behaviour.is_animated() { self.animation.frame(layer).map_or((0, 0), |f| (f.x, f.y)) } else { (0, 0) };
        let (mut x, mut y) = ((data.x as i32 + fx) as f64, (data.y as i32 + fy) as f64);
        let mut z = data.depth as f64;
        if let Behaviour::Branding { background } = behaviour {
            let [ox, oy, oz] = self.branding.offset();
            if background {
                if let Some((dx, dy)) = self.branding.directional_offset(if self.offsets_by_scale { scale } else { size_value }, self.direction) {
                    (x, y) = (dx, dy);
                }
                x += Branding::scaled(ox, scale);
                y += Branding::scaled(oy, scale);
            } else {
                x += ox as f64;
                y += oy as f64;
            }
            z -= oz as f64;
        }
        match &self.special {
            Special::Planets(planets) => {
                if let Some(at) = planets.offset(layer) {
                    (x, y, z) = at.into();
                }
            }
            Special::Beams(beams) => {
                if let Some(at) = beams.offset(layer) {
                    (x, y) = at;
                }
            }
            _ => {}
        }
        if let Some((_, lift)) = self.lifted.filter(|(lifted, _)| *lifted == layer) {
            y = lift;
        }
        (x, y, z)
    }

    fn sprite(&mut self, kind: &str, library: &Library, size: &SizeData, scale: i32, size_value: i32, layer: usize) -> Option<Layer> {
        let behaviour = self.behaviour?;
        let data = size.layer(self.direction as u16, layer)?;
        let tag = data.tag.as_deref().unwrap_or("");
        let frame = self.frame_number(behaviour, tag, layer);
        let branded = self.branded_asset(tag, size_value);
        let displayed = match &self.special {
            Special::Badge(display) if tag == BADGE_TAG && !display.is_loaded() => return None,
            Special::Badge(display) if tag == BADGE_TAG => Some(display.shows(self.look.state)),
            _ => None,
        };
        let badge = tag == BADGE_TAG && (self.data.guild.is_some() || displayed == Some(true));
        let avatar = self.avatar_image.filter(|_| tag == AVATAR_TAG && self.outfit.is_some());
        let image = |w: u16, h: u16| AssetFrame { x: 0, y: 0, w, h, reg_x: 0, reg_y: 0, flip_h: false, flip_v: false, uses_palette: false };
        let asset = if let Some(asset) = branded {
            asset
        } else if badge {
            let (w, h) = self.guild_badge_image.unwrap_or((0, 0));
            image(w as u16, h as u16)
        } else if let Some((w, h)) = avatar {
            image(w, h)
        } else {
            let letter = LAYER_NAMES[layer] as char;
            let mut buf = [0u8; 4];
            self.asset_name(kind, size_value, letter.encode_utf8(&mut buf), frame);
            *library.asset(&self.name)?
        };
        let (ax, ay) = asset.draw_offset();
        let mut asset = asset;
        let mut pictured = false;
        if self.photo && tag == THUMBNAIL_TAG {
            self.thumbnail_slot = Some(ThumbnailSlot { direction: self.direction, width: asset.w, height: asset.h });
            if let Some((w, h)) = self.thumbnail {
                pictured = true;
                asset = AssetFrame { x: 0, y: 0, w, h, flip_h: false, flip_v: false, uses_palette: false, ..asset };
            }
        }
        let (mut ox, mut oy, z) = self.offsets(behaviour, data, layer, scale, size_value);
        if let Some((w, h)) = avatar {
            (ox, oy) = (-f64::from(w / 2), -f64::from(h));
        }
        if let (Some(_), Some(size)) = (displayed, self.guild_badge_image) {
            let (dx, dy) = badge::centred(kind, scale, self.direction, size);
            (ox, oy) = (ox + dx, oy + dy);
        }
        let base = if behaviour.hides(tag, self.look.state, &self.data) { 0 } else { data.alpha };
        let mut alpha = self.wired.layer_alpha(base);
        let shore = tag == SHORE_TAG && size_value != 1 && self.composed && matches!(self.special, Special::Shore(_));
        if shore {
            self.shore()?;
            asset = AssetFrame { x: 0, y: 0, flip_h: false, flip_v: false, ..asset };
        }
        let mut ignore_mouse =
            shore ||
            data.ignore_mouse || matches!(behaviour, Behaviour::Branding { background: true }) || self.wired.click_through;
        if self.data.invisible_hidden && tag == INVISIBLE_TAG {
            alpha = 0;
            ignore_mouse = true;
        }
        Some(Layer {
            frame: asset,
            x: (ax as f64 + ox + 0.5).floor() as i32,
            y: (ay as f64 + oy + 0.5).floor() as i32,
            relative_depth: (z - layer as f64 * 0.001) * Z_MULTIPLIER,
            alpha,
            color: behaviour.color(tag, &self.data).unwrap_or_else(|| size.color(self.look.color_id, layer)),
            ink: data.ink,
            ignore_mouse,
            external: branded.is_some() || badge || pictured || avatar.is_some() || shore,
            shadow: false,
            tag: SpriteTag::of(tag),
        })
    }

    fn shadow(&mut self, kind: &str, library: &Library, size_value: i32, index: usize) -> Option<Layer> {
        let behaviour = self.behaviour?;
        let frame = self.frame_number(behaviour, "", index);
        self.asset_name(kind, size_value, "sd", frame);
        let asset = *library.asset(&self.name)?;
        let (ax, ay) = asset.draw_offset();
        Some(Layer {
            frame: asset,
            x: ax,
            y: ay,
            relative_depth: Z_MULTIPLIER,
            alpha: self.wired.layer_alpha(SHADOW_ALPHA),
            color: 0xFFFFFF,
            ink: Ink::Normal,
            ignore_mouse: true,
            external: false,
            shadow: true,
            tag: SpriteTag::Plain,
        })
    }
}
