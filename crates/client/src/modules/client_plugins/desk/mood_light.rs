use plugins::api::{Mood, MoodLightHost};
use plugins::events::EventKind;
use proto::messages::{RoomDimmerChangeState, RoomDimmerGetPresets, RoomDimmerSavePreset};

use super::Desk;
use crate::modules::client_plugins::records::my_room::preset;
use crate::modules::game_furni::actions::controls_room;
use crate::modules::game_room::color::{Dimmer, dimmer};

const PLACES: u32 = 3;

impl Desk<'_, '_> {
    /// The dimmer of the room, when the player may use it.
    fn own_dimmer(&self) -> Option<Dimmer> {
        dimmer(self.ctx.state).filter(|_| controls_room(self.ctx.state))
    }
}

impl MoodLightHost for Desk<'_, '_> {
    fn is_on(&mut self) -> Option<bool> {
        dimmer(self.ctx.state).map(|dimmer| dimmer.is_on)
    }

    fn switch(&mut self) {
        if let Some(dimmer) = self.own_dimmer() {
            self.ctx.post(&RoomDimmerChangeState(dimmer.id));
        }
    }

    fn ask(&mut self) {
        if let Some(dimmer) = self.own_dimmer() {
            self.await_answer(EventKind::Moods, dimmer.id);
            self.ctx.post(&RoomDimmerGetPresets(dimmer.id));
        }
    }

    fn apply(&mut self, mood: Mood) {
        let dimmer = self.own_dimmer().filter(|dimmer| dimmer.is_on);
        if let (Some(dimmer), Some(preset)) = (dimmer, preset(mood, PLACES)) {
            self.ctx.post(&RoomDimmerSavePreset { preset, apply: true, item_id: dimmer.id });
        }
    }
}
