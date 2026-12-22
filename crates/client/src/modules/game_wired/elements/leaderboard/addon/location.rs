use proto::messages::LeaderboardLocation;

use super::Addon;
use crate::modules::game_wired::form::Form;

impl Addon {
    pub(super) fn set_location_fields(&self, form: &mut Form, location: LeaderboardLocation) {
        for (id, value) in [
            (self.ids.tile_x, location.tile_x),
            (self.ids.tile_y, location.tile_y),
            (self.ids.offset_x, location.offset_x),
            (self.ids.altitude, location.altitude),
        ] {
            if let Some(n) = form.number_mut(id) {
                n.set_value(value);
            }
        }
    }

    pub(super) fn location_fields(&self, form: &Form) -> LeaderboardLocation {
        let v = |id| form.number(id).map_or(0, |n| n.value);
        LeaderboardLocation {
            tile_x: v(self.ids.tile_x),
            tile_y: v(self.ids.tile_y),
            offset_x: v(self.ids.offset_x),
            altitude: v(self.ids.altitude),
        }
    }

    pub fn set_location(&mut self, form: &mut Form, location: LeaderboardLocation) {
        if !self.location_active {
            return;
        }
        if let Some(config) = self.config.as_mut() {
            config.location = location;
        }
        self.set_location_fields(form, location);
        self.rebuild(form);
    }
}
