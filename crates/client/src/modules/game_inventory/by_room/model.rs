use std::cmp::Reverse;

use ahash::AHashMap;
use proto::messages::{FurniRoom, GuestRoom, PickUpAllResult};

const REQUEST_COOLDOWN: f64 = 20.0;
const PREVIEW_DELAY: f64 = 0.3;
const PREVIEW_COOLDOWN: f64 = 5.0;
const PICK_UP_TIMEOUT: f64 = 15.0;
const FROZEN: i32 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Ownership {
    #[default]
    All,
    Own,
    Other,
}

impl Ownership {
    pub const ALL: [Self; 3] = [Self::All, Self::Own, Self::Other];

    fn accepts(self, own: bool) -> bool {
        match self {
            Self::All => true,
            Self::Own => own,
            Self::Other => !own,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Failed,
    Loading,
    Empty,
    NoMatches,
    Listed,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Preview {
    pub description: String,
    pub owner_id: Option<i32>,
    door_mode: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Refresh {
    Scheduled,
    Requested,
    Retried,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tick {
    Request,
    Failed,
    PickUpFailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickUp {
    Send,
    Refused,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Pending {
    room_id: i32,
    until: f64,
}

#[derive(Debug, Default)]
pub struct RoomShelf {
    rooms: Option<Vec<FurniRoom>>,
    shown: Vec<usize>,
    selected: Option<i32>,
    search: String,
    ownership: Ownership,
    me: String,
    failed: bool,
    next_request: Option<f64>,
    refresh: Option<(Refresh, f64)>,
    previews: AHashMap<i32, Preview>,
    asked: AHashMap<i32, f64>,
    preview_due: Option<f64>,
    asking: bool,
    pending: Option<Pending>,
}

impl RoomShelf {
    pub fn request(&mut self, now: f64) -> bool {
        if self.next_request.is_some_and(|at| now < at) {
            return false;
        }
        self.ask(now);
        true
    }

    fn ask(&mut self, now: f64) {
        let next = now + REQUEST_COOLDOWN;
        self.next_request = Some(next);
        self.refresh = self.refresh.map(|(step, _)| match step {
            Refresh::Scheduled => (Refresh::Requested, next),
            Refresh::Requested | Refresh::Retried => (Refresh::Retried, next),
        });
        self.set_failed(false, now);
    }

    fn set_failed(&mut self, failed: bool, now: f64) {
        if self.failed != failed {
            self.failed = failed;
            self.list(now);
        }
    }

    pub fn receive(&mut self, mut rooms: Vec<FurniRoom>, me: &str, now: f64) {
        let next = now + REQUEST_COOLDOWN;
        self.next_request = Some(next);
        self.refresh = self.refresh.filter(|(step, _)| *step == Refresh::Scheduled).map(|(step, _)| (step, next));
        rooms.sort_by_key(|room| Reverse(room.furni_count));
        self.rooms = Some(rooms);
        self.me = me.to_lowercase();
        self.previews.clear();
        self.failed = false;
        self.list(now);
    }

    pub fn filter(&mut self, search: &str, ownership: Ownership, now: f64) -> bool {
        let search = search.trim().to_lowercase();
        if self.search == search && self.ownership == ownership {
            return false;
        }
        (self.search, self.ownership) = (search, ownership);
        self.list(now);
        true
    }

    pub fn list(&mut self, now: f64) {
        self.shown.clear();
        if let Some(rooms) = self.rooms.as_ref().filter(|_| !self.failed) {
            let matches = |room: &FurniRoom| {
                let owner = room.owner_name.to_lowercase();
                let owned = self.ownership == Ownership::All || (!self.me.is_empty() && self.ownership.accepts(owner == self.me));
                owned && (room.room_name.to_lowercase().contains(&self.search) || owner.contains(&self.search))
            };
            self.shown.extend(rooms.iter().enumerate().filter(|(_, room)| matches(room)).map(|(index, _)| index));
        }
        let kept = self.selected.filter(|id| self.shown_rooms().any(|room| room.room_id == *id));
        let selected = kept.or_else(|| self.shown_rooms().next().map(|room| room.room_id));
        self.preview_due = None;
        self.selected = None;
        if let Some(id) = selected {
            self.select(id, now);
        }
    }

    pub fn select(&mut self, room_id: i32, now: f64) {
        self.selected = Some(room_id);
        self.preview_due = (!self.previews.contains_key(&room_id)).then_some(now + PREVIEW_DELAY);
    }

    pub fn status(&self) -> Status {
        match self.rooms.as_ref() {
            _ if self.failed => Status::Failed,
            None => Status::Loading,
            Some(rooms) if rooms.is_empty() => Status::Empty,
            Some(_) if self.shown.is_empty() => Status::NoMatches,
            Some(_) => Status::Listed,
        }
    }

    pub fn len(&self) -> usize {
        self.shown.len()
    }

    pub fn row(&self, row: usize) -> Option<&FurniRoom> {
        self.rooms.as_ref()?.get(*self.shown.get(row)?)
    }

    fn shown_rooms(&self) -> impl Iterator<Item = &FurniRoom> {
        (0..self.shown.len()).filter_map(|row| self.row(row))
    }

    pub fn selected(&self) -> Option<&FurniRoom> {
        let id = self.selected?;
        self.rooms.as_ref()?.iter().find(|room| room.room_id == id)
    }

    pub fn is_selected(&self, room_id: i32) -> bool {
        self.selected == Some(room_id)
    }

    pub fn preview(&self) -> Option<&Preview> {
        self.previews.get(&self.selected?)
    }

    pub fn take_preview_request(&mut self, now: f64, in_view: bool) -> Option<i32> {
        self.preview_due.take_if(|at| now >= *at)?;
        let id = self.selected.filter(|_| in_view)?;
        if self.asked.get(&id).is_some_and(|at| now - at < PREVIEW_COOLDOWN) {
            return None;
        }
        self.asked.insert(id, now);
        Some(id)
    }

    pub fn learn(&mut self, room: &GuestRoom) -> bool {
        if self.asked.remove(&room.id).is_none() {
            return false;
        }
        let owner_id = Some(room.owner_id).filter(|id| room.show_owner && *id > 0);
        self.previews.insert(room.id, Preview { description: room.description.clone(), owner_id, door_mode: room.door.to_wire() });
        self.is_selected(room.id)
    }

    fn is_frozen(&self, room: &FurniRoom) -> bool {
        self.previews.get(&room.room_id).map_or(room.door_mode, |preview| preview.door_mode) == FROZEN
    }

    pub fn can_pick_up(&self) -> bool {
        self.pending.is_none()
    }

    pub fn ask_pick_up(&mut self) -> Option<(FurniRoom, PickUp)> {
        if self.asking || self.pending.is_some() {
            return None;
        }
        let room = self.selected()?.clone();
        if self.is_frozen(&room) {
            return Some((room, PickUp::Refused));
        }
        self.asking = true;
        Some((room, PickUp::Send))
    }

    pub fn dismiss_pick_up(&mut self) {
        self.asking = false;
    }

    pub fn confirm_pick_up(&mut self, room_id: i32, now: f64) -> PickUp {
        self.asking = false;
        let room = self.rooms.iter().flatten().find(|room| room.room_id == room_id);
        if room.is_none_or(|room| self.is_frozen(room)) {
            return PickUp::Refused;
        }
        self.pending = Some(Pending { room_id, until: now + PICK_UP_TIMEOUT });
        PickUp::Send
    }

    pub fn picked_up(&mut self, result: PickUpAllResult, now: f64) -> Option<bool> {
        self.pending.take_if(|pending| pending.room_id == result.room_id)?;
        if result.success {
            self.refresh = Some((Refresh::Scheduled, self.next_request.unwrap_or(now)));
        }
        Some(result.success)
    }

    fn is_unanswered(&self, now: f64) -> bool {
        self.rooms.is_none() && !self.failed && self.next_request.is_some_and(|at| now >= at)
    }

    pub fn tick(&mut self, now: f64) -> Option<Tick> {
        if self.pending.take_if(|pending| now >= pending.until).is_some() {
            return Some(Tick::PickUpFailed);
        }
        if self.is_unanswered(now) {
            self.set_failed(true, now);
            return Some(Tick::Failed);
        }
        let (step, _) = self.refresh.filter(|(_, at)| now >= *at)?;
        if let Some(next) = self.next_request.filter(|at| now < *at) {
            self.refresh = Some((step, next));
            return None;
        }
        if step == Refresh::Retried {
            self.refresh = None;
            self.set_failed(true, now);
            return Some(Tick::Failed);
        }
        self.ask(now);
        Some(Tick::Request)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room(room_id: i32, name: &str, owner: &str, furni_count: i32) -> FurniRoom {
        FurniRoom { room_id, room_name: name.into(), owner_name: owner.into(), door_mode: 0, furni_count }
    }

    fn shelf() -> RoomShelf {
        let mut shelf = RoomShelf::default();
        shelf.receive(vec![room(1, "Loft", "Alma", 4), room(2, "Attic", "Nico", 90), room(3, "Alma fan club", "Vera", 12)], "Alma", 0.0);
        shelf
    }

    fn ids(shelf: &RoomShelf) -> Vec<i32> {
        shelf.shown_rooms().map(|room| room.room_id).collect()
    }

    #[test]
    fn rooms_go_from_the_most_furnished_and_match_their_name_or_owner() {
        let mut shelf = shelf();
        assert_eq!(ids(&shelf), [2, 3, 1]);
        assert!(shelf.is_selected(2));
        assert!(shelf.filter(" ALMA ", Ownership::All, 0.0) && !shelf.filter("alma", Ownership::All, 0.0));
        assert_eq!(ids(&shelf), [3, 1]);
        assert!(shelf.is_selected(3));
        shelf.filter("", Ownership::Own, 0.0);
        assert_eq!(ids(&shelf), [1]);
        shelf.filter("", Ownership::Other, 0.0);
        assert_eq!(ids(&shelf), [2, 3]);
        shelf.filter("zzz", Ownership::All, 0.0);
        assert_eq!((shelf.status(), shelf.selected()), (Status::NoMatches, None));
    }

    #[test]
    fn the_list_is_asked_for_once_every_twenty_seconds() {
        let mut shelf = RoomShelf::default();
        assert_eq!(shelf.status(), Status::Loading);
        assert!(shelf.request(5.0) && !shelf.request(24.0) && shelf.request(25.0));
        shelf.receive(Vec::new(), "Alma", 26.0);
        assert_eq!(shelf.status(), Status::Empty);
        assert!(!shelf.request(45.0) && shelf.request(46.0));
    }

    #[test]
    fn a_hotel_that_never_answers_is_told_and_can_be_asked_again() {
        let mut shelf = RoomShelf::default();
        assert_eq!(shelf.tick(100.0), None);
        shelf.request(100.0);
        assert_eq!((shelf.tick(119.0), shelf.status()), (None, Status::Loading));
        assert_eq!((shelf.tick(120.0), shelf.status()), (Some(Tick::Failed), Status::Failed));
        assert_eq!(shelf.tick(121.0), None);
        assert!(shelf.request(122.0));
        assert_eq!(shelf.status(), Status::Loading);
        shelf.receive(vec![room(1, "Loft", "Alma", 4)], "Alma", 123.0);
        assert_eq!((shelf.tick(150.0), shelf.status()), (None, Status::Listed));
    }

    #[test]
    fn picking_up_refreshes_the_list_and_gives_up_after_one_retry() {
        let mut shelf = shelf();
        assert_eq!(shelf.confirm_pick_up(2, 1.0), PickUp::Send);
        assert!(!shelf.can_pick_up() && shelf.ask_pick_up().is_none());
        assert_eq!(shelf.picked_up(PickUpAllResult { room_id: 1, success: true }, 2.0), None);
        assert_eq!(shelf.picked_up(PickUpAllResult { room_id: 2, success: true }, 2.0), Some(true));
        assert_eq!(
            (shelf.tick(19.0), shelf.tick(20.0), shelf.tick(39.0), shelf.tick(40.0)),
            (None, Some(Tick::Request), None, Some(Tick::Request))
        );
        assert_eq!((shelf.tick(60.0), shelf.status()), (Some(Tick::Failed), Status::Failed));
        assert!(shelf.request(61.0));
        assert_eq!(shelf.status(), Status::Listed);
    }

    #[test]
    fn a_pick_up_without_answer_fails_after_a_while() {
        let mut shelf = shelf();
        shelf.confirm_pick_up(3, 1.0);
        assert_eq!((shelf.tick(15.9), shelf.tick(16.0)), (None, Some(Tick::PickUpFailed)));
        assert!(shelf.can_pick_up());
        assert_eq!(shelf.confirm_pick_up(99, 17.0), PickUp::Refused);
    }

    #[test]
    fn frozen_rooms_keep_their_furni() {
        let mut shelf = RoomShelf::default();
        shelf.receive(vec![FurniRoom { door_mode: FROZEN, ..room(1, "Loft", "Alma", 4) }], "Alma", 0.0);
        assert_eq!(shelf.ask_pick_up().map(|(_, answer)| answer), Some(PickUp::Refused));
    }

    #[test]
    fn the_preview_waits_for_the_selection_to_settle() {
        let mut shelf = shelf();
        assert_eq!(shelf.take_preview_request(0.2, true), None);
        shelf.select(1, 0.2);
        assert_eq!((shelf.take_preview_request(0.4, true), shelf.take_preview_request(0.5, true)), (None, Some(1)));
        shelf.select(1, 1.0);
        assert_eq!(shelf.take_preview_request(2.0, true), None);
        shelf.select(3, 2.0);
        assert_eq!(shelf.take_preview_request(3.0, false), None);
    }
}
