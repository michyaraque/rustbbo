use plugins::api::{BanTime, UsersHost};
use plugins::events::EventKind;
use plugins::objects::User;
use proto::messages::{
    AssignRights, BanDuration, BanUserWithDuration, GetExtendedProfile, GetSelectedBadges, IgnoreUser, KickUser, MuteUser, OpenTrading,
    RemoveRights, RespectUser, UnignoreUser, UnitKind,
};

use super::Desk;
use super::things::everybody;
use crate::engine::pick::Target;
use crate::host::Event;
use crate::modules::client_plugins::people::{user_of, user_with_id};
use crate::modules::game_avatar::menu::{AvatarInfo, peer_info};
use crate::modules::game_avatar::own_unit;

impl Desk<'_, '_> {
    /// What the menu of a user of the room would let the player do. Nobody has a menu for themselves.
    pub(super) fn allowed(&self, id: i32) -> Option<AvatarInfo> {
        let state = &*self.ctx.state;
        let index = state.units.index_of_user(id).filter(|&index| own_unit(state) != Some(index))?;
        peer_info(state, index)
    }

    fn room_id(&self) -> i32 {
        self.ctx.state.room.as_ref().map_or(0, |room| room.room_id)
    }
}

impl UsersHost for Desk<'_, '_> {
    fn all(&mut self) -> Vec<User> {
        everybody(self.ctx.state, user_of)
    }

    fn named(&mut self, name: &str) -> Option<User> {
        let mut units = self.ctx.state.units.map.iter();
        let index =
            units.find(|(_, unit)| unit.info.kind == UnitKind::User && unit.info.name.eq_ignore_ascii_case(name)).map(|(&index, _)| index);
        index.and_then(|index| user_of(self.ctx.state, index))
    }

    fn with_id(&mut self, id: i32) -> Option<User> {
        user_with_id(self.ctx.state, id)
    }

    fn selected(&mut self) -> Option<User> {
        let Some(Target::Unit(index)) = self.ctx.state.selected else { return None };
        user_of(self.ctx.state, index)
    }

    fn ask_profile(&mut self, id: i32) {
        self.await_answer(EventKind::Profile, id);
        self.ctx.post(&GetExtendedProfile { user_id: id, open: false });
    }

    fn ask_badges(&mut self, id: i32) {
        self.ctx.post(&GetSelectedBadges(id));
    }

    fn open_profile(&mut self, id: i32) {
        self.ctx.post(&GetExtendedProfile { user_id: id, open: true });
    }

    fn respect(&mut self, id: i32) {
        if self.allowed(id).is_none() {
            return;
        }
        if let Some(me) = self.ctx.state.me.as_mut().filter(|me| me.respect_left > 0) {
            me.respect_left -= 1;
            self.ctx.post(&RespectUser(id));
        }
    }

    fn trade(&mut self, index: i32) {
        let id = self.ctx.state.units.get(index).filter(|unit| unit.info.kind == UnitKind::User).map(|unit| unit.info.web_id);
        if id.and_then(|id| self.allowed(id)).is_some_and(|allowed| allowed.can_trade) {
            self.ctx.post(&OpenTrading(index));
        }
    }

    fn ask_as_friend(&mut self, id: i32, name: &str) {
        let is_friend = self.ctx.state.friends.contains_key(&id);
        if self.ctx.state.social.can_ask_for_friend(id, is_friend) {
            self.ctx.emit(Event::AskForFriend { id, name: name.to_owned() });
        }
    }

    fn ignore(&mut self, id: i32) {
        self.ctx.post(&IgnoreUser(id));
    }

    fn stop_ignoring(&mut self, id: i32) {
        self.ctx.post(&UnignoreUser(id));
    }

    fn kick(&mut self, id: i32) {
        if self.allowed(id).is_some_and(|allowed| allowed.can_be_kicked) {
            self.ctx.post(&KickUser(id));
        }
    }

    fn mute(&mut self, id: i32, minutes: u32) {
        if self.allowed(id).is_some_and(|allowed| allowed.can_be_muted) {
            let (room_id, minutes) = (self.room_id(), i32::try_from(minutes).unwrap_or(i32::MAX));
            self.ctx.post(&MuteUser { user_id: id, room_id, minutes });
        }
    }

    fn ban(&mut self, id: i32, time: BanTime) {
        if self.allowed(id).is_some_and(|allowed| allowed.can_be_banned) {
            let duration = match time {
                BanTime::Day => BanDuration::Day,
                BanTime::Forever => BanDuration::Permanent,
                _ => BanDuration::Hour,
            };
            let room_id = self.room_id();
            self.ctx.post(&BanUserWithDuration { user_id: id, room_id, duration });
        }
    }

    fn give_rights(&mut self, id: i32) {
        if self.allowed(id).is_some_and(|allowed| allowed.show_give_rights()) {
            self.ctx.post(&AssignRights(id));
        }
    }

    fn take_rights(&mut self, id: i32) {
        if self.allowed(id).is_some_and(|allowed| allowed.show_remove_rights()) {
            self.ctx.post(&RemoveRights(vec![id]));
        }
    }
}
