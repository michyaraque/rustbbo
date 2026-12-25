use proto::messages::StuffValues;

use super::FurniVisualization;
use super::special::Special;
use crate::wired_effect::Look as WiredLook;

impl FurniVisualization {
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

    pub fn receive(&mut self, state: i32, values: StuffValues) {
        self.pending = Some((state, values));
        self.object_revision += 1;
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

    pub fn pretend_state(&mut self, state: Option<i32>) {
        if self.pretended_state != state {
            self.pretended_state = state;
            self.object_revision += 1;
        }
    }

    pub fn set_viewer(&mut self, user_id: i32) {
        self.data.viewer = user_id;
    }

    pub fn set_branding_image(&mut self, dims: Option<(u32, u32)>) {
        if self.branding.set_image(dims) {
            self.branding_changed = true;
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

    pub fn set_guild_badge_image(&mut self, dims: Option<(u32, u32)>) {
        if self.guild_badge_image != dims {
            self.guild_badge_image = dims;
            self.guild_badge_changed = true;
            if let (Special::Badge(display), Some(_)) = (&mut self.special, dims) {
                display.loaded();
            }
        }
    }

    pub fn set_thumbnail(&mut self, size: Option<(u16, u16)>) {
        if self.thumbnail != size {
            self.thumbnail = size;
            self.thumbnail_changed = true;
        }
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
}
