use std::collections::VecDeque;

use ahash::AHashSet;
use proto::messages::GroupSummary;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invitation {
    pub invitation_id: i32,
    pub room_id: i32,
    pub group: GroupSummary,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Waiting<'a> {
    Shown(&'a Invitation),
    Suppressed,
}

#[derive(Debug, Default)]
pub struct Inbox {
    waiting: VecDeque<Invitation>,
    current: Option<Invitation>,
    muted_rooms: AHashSet<i32>,
    pub suppress_everything: bool,
    busy: AHashSet<i32>,
    removed: AHashSet<i32>,
    pub rejecting_all: bool,
}

impl Inbox {
    pub fn current(&self) -> Option<&Invitation> {
        self.current.as_ref()
    }

    pub fn is_busy(&self, invitation_id: i32) -> bool {
        self.rejecting_all || self.busy.contains(&invitation_id)
    }

    pub fn start(&mut self, invitation_id: i32) -> bool {
        !self.rejecting_all && self.busy.insert(invitation_id)
    }

    pub fn finish(&mut self, invitation_id: i32) {
        self.busy.remove(&invitation_id);
    }

    pub fn knows(&self, invitation_id: i32) -> bool {
        self.current.iter().chain(&self.waiting).any(|known| known.invitation_id == invitation_id)
    }

    fn is_suppressed(&self, room_id: i32) -> bool {
        self.suppress_everything || self.muted_rooms.contains(&room_id)
    }

    pub fn receive(&mut self, invitation_id: i32, room_id: i32, group: GroupSummary) -> bool {
        if room_id == 0 || self.is_suppressed(room_id) {
            return false;
        }
        self.waiting.push_back(Invitation { invitation_id, room_id, group });
        true
    }

    pub fn advance(&mut self) -> Option<Waiting<'_>> {
        if self.current.is_some() {
            return None;
        }
        let next = self.waiting.pop_front()?;
        if self.is_suppressed(next.room_id) {
            return Some(Waiting::Suppressed);
        }
        Some(Waiting::Shown(self.current.insert(next)))
    }

    pub fn put_off(&mut self) {
        self.current = None;
    }

    pub fn remove(&mut self, invitation_id: i32) -> Option<bool> {
        if !self.removed.insert(invitation_id) {
            return None;
        }
        self.waiting.retain(|waiting| waiting.invitation_id != invitation_id);
        Some(self.current.take_if(|current| current.invitation_id == invitation_id).is_some())
    }

    pub fn clear_waiting(&mut self) {
        self.waiting.clear();
        self.current = None;
    }

    pub fn suppress_room(&mut self, suppressed: bool) {
        let Some(room_id) = self.current.as_ref().map(|current| current.room_id) else { return };
        if suppressed {
            self.muted_rooms.insert(room_id);
        } else {
            self.muted_rooms.remove(&room_id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inbox(rooms: &[i32]) -> Inbox {
        let mut inbox = Inbox::default();
        for (at, &room) in rooms.iter().enumerate() {
            inbox.receive(at as i32 + 1, room, GroupSummary::default());
        }
        inbox
    }

    fn shown(inbox: &mut Inbox) -> Option<i32> {
        match inbox.advance() {
            Some(Waiting::Shown(invitation)) => Some(invitation.invitation_id),
            _ => None,
        }
    }

    #[test]
    fn invitations_are_shown_one_at_a_time() {
        let mut inbox = inbox(&[4, 5]);
        assert_eq!(shown(&mut inbox), Some(1));
        assert_eq!(shown(&mut inbox), None);
        assert!(inbox.knows(1) && inbox.knows(2) && !inbox.knows(3));
        inbox.put_off();
        assert_eq!(shown(&mut inbox), Some(2));
    }

    #[test]
    fn muted_rooms_and_invitations_from_nowhere_only_notify() {
        let mut inbox = inbox(&[4, 4, 5]);
        assert_eq!(shown(&mut inbox), Some(1));
        inbox.suppress_room(true);
        assert!(!inbox.receive(9, 4, GroupSummary::default()));
        assert!(!inbox.receive(9, 0, GroupSummary::default()));
        inbox.put_off();
        assert_eq!(inbox.advance(), Some(Waiting::Suppressed));
        assert_eq!(shown(&mut inbox), Some(3));
        inbox.suppress_everything = true;
        assert!(!inbox.receive(9, 7, GroupSummary::default()));
    }

    #[test]
    fn an_invitation_is_removed_once() {
        let mut inbox = inbox(&[4, 5]);
        assert_eq!(shown(&mut inbox), Some(1));
        assert_eq!((inbox.remove(2), inbox.remove(1), inbox.remove(1)), (Some(false), Some(true), None));
        assert!(inbox.current().is_none() && !inbox.knows(2));
    }

    #[test]
    fn an_answer_waits_for_its_result() {
        let mut inbox = Inbox::default();
        assert!(inbox.start(3) && !inbox.start(3));
        inbox.finish(3);
        inbox.rejecting_all = true;
        assert!(!inbox.start(3) && inbox.is_busy(3));
    }
}
