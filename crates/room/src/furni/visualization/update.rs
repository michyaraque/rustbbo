use assets::furni::{FurniModel, Visualization};
use assets::library::Library;
use proto::messages::StuffValues;

use super::special::Special;
use super::{FurniVisualization, LAYER_NAMES, wears_guild};
use crate::animation::{size_data, size_value, state_animation};
use crate::furni::behaviour::Behaviour;
use crate::furni::guild::GuildData;
use crate::furni::logic::{Logic, Received, Tick};
use crate::furni::mannequin::Outfit;
use crate::furni::shore::{SHORE_TAG, ShoreCut};

const START_STATE_UPDATES: u8 = 20;
const START_STATE: i32 = 1;

impl FurniVisualization {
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
        self.photo =
            matches!(model.visualization, Visualization::ExternalImage | Visualization::Youtube | Visualization::GuildIsometricBadge);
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
        let state = self.pretended_state.unwrap_or(self.look.state);
        let replay = self.seen_revision.is_some() && self.data_revision != self.seen_data_revision && state == self.state;
        self.seen_data_revision = self.data_revision;
        self.seen_revision = Some(self.object_revision);
        self.scale = scale;
        self.direction = size_data(model, scale).map_or(0, |s| s.direction(self.look.direction_degrees) as i32);
        self.size_value = size_value(model, scale);
        if state != self.state {
            self.set_animation(model, state);
            self.particles.start(model, state);
            self.state = state;
        } else if replay && self.behaviour.is_some_and(|b| b.resetting()) {
            self.set_animation(model, self.state);
        }
        if let Some(index) = self.shown_state.filter(|_| self.pretended_state.is_none()) {
            self.set_animation(model, state_animation(size_data(model, self.animation_scale), index));
        }
        if self.behaviour.is_some_and(|b| b.has_particles()) {
            self.particles.select(model, scale);
        }
        true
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
}
