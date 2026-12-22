use crate::engine::pick::Target;

use super::State;

const EVERYBODY_MAY_USE: i32 = 2;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WiredPermissions {
    pub can_modify: bool,
    pub can_read: bool,
}

impl State {
    pub fn is_play_testing(&self) -> bool {
        self.preferences.wired.play_test
    }

    pub fn controller_level(&self) -> i32 {
        if self.is_play_testing() { 0 } else { self.room.as_ref().map_or(0, |room| room.rights.granted_level) }
    }

    pub fn has_free_furni_movements(&self) -> bool {
        self.room.as_ref().is_some_and(|room| room.free_furni_movements)
    }

    pub fn may_modify_objects(&self) -> bool {
        !self.is_play_testing() || self.has_free_furni_movements()
    }

    pub fn may_change_state(&self, target: Target) -> bool {
        let policy = match target {
            Target::Furni(id) => self.furni.floor.get(&id).map(|furni| furni.object.usage_policy),
            Target::WallItem(id) => self.furni.wall.get(&id).map(|item| item.usage_policy),
            Target::Unit(_) => None,
        };
        self.may_modify_objects() || policy.unwrap_or(0) >= EVERYBODY_MAY_USE
    }

    fn room_owner_or_staff(&self) -> bool {
        let owner = self.room.as_ref().is_some_and(|r| r.rights.owner);
        let staff = self.me.as_ref().is_some_and(|m| m.is_employee());
        owner || staff
    }

    pub fn wired_read(&self) -> bool {
        self.room_owner_or_staff() || self.wired_permissions.can_read
    }

    pub fn wired_write(&self) -> bool {
        self.room_owner_or_staff() || self.wired_permissions.can_modify
    }
}
