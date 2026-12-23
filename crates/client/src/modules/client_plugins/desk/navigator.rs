use plugins::api::NavigatorHost;
use plugins::events::EventKind;
use plugins::rooms::{LookIn, RoomList};

use super::Desk;
use crate::host::Event;
use crate::modules::client_plugins::records::about;
use crate::modules::client_plugins::records::navigator::{code, filter};

impl Desk<'_, '_> {
    fn search(&mut self, list: RoomList, filter: &str) {
        let code = code(list);
        self.await_answer(EventKind::FoundRooms, about(&(code, filter)));
        self.ctx.send("NewNavigatorSearch", |w| {
            w.str(code).str(filter);
        });
    }
}

impl NavigatorHost for Desk<'_, '_> {
    fn ask(&mut self, look_in: LookIn, words: &str) {
        self.search(RoomList::Everyone, &filter(look_in, words));
    }

    fn ask_list(&mut self, list: RoomList) {
        self.search(list, "");
    }

    fn open(&mut self, list: RoomList) {
        self.ctx.emit(Event::NavigatorSearch { code: code(list) });
    }

    fn open_search(&mut self, look_in: LookIn, words: &str) {
        self.ctx.emit(Event::NavigatorSearchFilter { code: code(RoomList::Everyone), filter: filter(look_in, words) });
    }

    fn favourites(&mut self) -> Vec<i32> {
        self.kept.records.borrow().favourites.clone()
    }

    fn add_favourite(&mut self, room: i32) {
        self.send_number("AddFavouriteRoom", room);
    }

    fn remove_favourite(&mut self, room: i32) {
        self.send_number("DeleteFavouriteRoom", room);
    }
}
