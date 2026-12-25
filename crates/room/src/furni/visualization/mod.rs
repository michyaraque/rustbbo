mod inputs;
mod playback;
mod special;
mod sprites;
mod thumbnail;
mod update;

use assets::furni::Visualization;
use proto::messages::StuffValues;
use special::Special;

use super::behaviour::{Behaviour, ModelData};
use super::branding::Branding;
use super::guild::GuildData;
use super::logic::Logic;
use super::mannequin::Outfit;
use super::particles::{Particles, SparkCanvas};
use super::shore::Shore;
use super::{FurniState, Layer};
use crate::animation::{AnimationState, UpdateClock, XorShiftDice};
use crate::wired_effect::Look as WiredLook;
pub use thumbnail::{ThumbnailSlot, thumbnail_slot, view_direction};

const LAYER_NAMES: &[u8; 26] = b"abcdefghijklmnopqrstuvwxyz";
const DEFAULT_ANIMATION: i32 = 0;
const THUMBNAIL_TAG: &str = "THUMBNAIL";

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
    pretended_state: Option<i32>,
    start_updates: u8,
    offsets_by_scale: bool,
    special: Special,
    composed: bool,
    altitude: f64,
    updated_ms: f64,
    lift: f64,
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
            pretended_state: None,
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

    pub fn gift_wrapping(&self) -> Option<(i32, i32)> {
        self.look.wrapping.filter(|_| matches!(self.behaviour, Some(Behaviour::GiftWrapped | Behaviour::GiftWrappedFireworks)))
    }

    pub fn state(&self) -> i32 {
        self.pending.as_ref().map_or(self.look.state, |(state, _)| *state)
    }

    pub fn branding(&self) -> Option<&Branding> {
        self.branding.url().map(|_| &self.branding)
    }

    pub fn branding_half(&self) -> bool {
        self.branding.wants_half(self.size_value)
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

    pub fn size_value(&self) -> i32 {
        self.size_value
    }

    pub fn thumbnail_slot(&self) -> Option<ThumbnailSlot> {
        self.thumbnail_slot
    }

    pub fn outfit(&self) -> Option<&Outfit> {
        self.outfit.as_ref()
    }

    pub fn direction(&self) -> i32 {
        self.direction
    }

    pub fn wired_look(&self) -> &WiredLook {
        &self.wired
    }
}
