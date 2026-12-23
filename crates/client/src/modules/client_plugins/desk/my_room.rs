use plugins::api::{MyRoomHost, RoomSettings};
use plugins::events::EventKind;

use super::Desk;
use crate::modules::client_plugins::records::my_room::saved;
use crate::modules::game_furni::actions::controls_whole_room;

impl Desk<'_, '_> {
    /// The number of the room, when its settings are for the player to change.
    fn my_room(&self) -> Option<i32> {
        self.ctx.state.room.as_ref().map(|room| room.room_id).filter(|_| controls_whole_room(self.ctx.state))
    }

    fn ask_of_my_room(&mut self, name: &'static str, kind: EventKind) {
        let Some(room) = self.my_room() else { return };
        self.await_answer(kind, room);
        self.send_number(name, room);
    }
}

impl MyRoomHost for Desk<'_, '_> {
    fn ask_settings(&mut self) {
        self.ask_of_my_room("GetRoomSettings", EventKind::RoomSettings);
    }

    fn save(&mut self, settings: &RoomSettings) {
        let has_club = self.ctx.state.me.as_ref().is_some_and(|me| me.has_vip());
        let records = self.kept.records.borrow();
        let known = records.room_settings.as_ref().filter(|known| known.room_id == settings.room && self.my_room() == Some(settings.room));
        let Some(known) = known else {
            return log::warn!("the settings of a room are saved after `room_settings` brings them, in that room");
        };
        let save = saved(known, settings, has_club);
        self.ctx.send("SaveRoomSettings", |w| save.write(w));
    }

    fn ask_rights(&mut self) {
        self.ask_of_my_room("GetFlatControllers", EventKind::RoomRights);
    }

    fn take_all_rights(&mut self) {
        if let Some(room) = self.my_room() {
            self.send_number("RemoveAllRights", room);
        }
    }

    fn ask_bans(&mut self) {
        self.ask_of_my_room("GetBannedUsersFromRoom", EventKind::RoomBans);
    }

    fn unban(&mut self, id: i32) {
        if let Some(room) = self.my_room() {
            self.ctx.send("UnbanUserFromRoom", |w| {
                w.int(id).int(room);
            });
        }
    }
}
