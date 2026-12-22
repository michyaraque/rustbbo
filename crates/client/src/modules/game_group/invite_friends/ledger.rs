use ahash::{AHashMap, AHashSet};

const INVITED: i32 = 0;
const ALREADY_INVITED: i32 = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InviteState {
    #[default]
    Open,
    Sending,
    Sent,
}

#[derive(Debug, Default)]
pub struct Ledger {
    friends: AHashMap<(i32, i32), InviteState>,
    room_users: AHashSet<i32>,
}

impl Ledger {
    pub fn state(&self, group_id: i32, user_id: i32) -> InviteState {
        self.friends.get(&(group_id, user_id)).copied().unwrap_or_default()
    }

    pub fn invite_friend(&mut self, group_id: i32, user_id: i32) -> bool {
        let open = self.state(group_id, user_id) == InviteState::Open;
        if open {
            self.friends.insert((group_id, user_id), InviteState::Sending);
        }
        open
    }

    pub fn invite_room_user(&mut self, user_id: i32) -> bool {
        user_id > 0 && self.room_users.insert(user_id)
    }

    pub fn answer(&mut self, group_id: i32, user_id: i32, code: i32) -> bool {
        self.room_users.remove(&user_id);
        let waited = self.state(group_id, user_id) == InviteState::Sending;
        if waited {
            if matches!(code, INVITED | ALREADY_INVITED) {
                self.friends.insert((group_id, user_id), InviteState::Sent);
            } else {
                self.friends.remove(&(group_id, user_id));
            }
        }
        waited
    }

    pub fn forget_sent(&mut self, group_id: i32) {
        self.friends.retain(|(group, _), state| *group != group_id || *state != InviteState::Sent);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_friend_is_invited_once_until_the_invitation_fails() {
        let mut ledger = Ledger::default();
        assert!(ledger.invite_friend(1, 7) && !ledger.invite_friend(1, 7) && ledger.invite_friend(2, 7));
        assert!(ledger.answer(1, 7, 4));
        assert_eq!(ledger.state(1, 7), InviteState::Open);
        assert!(ledger.invite_friend(1, 7) && ledger.answer(1, 7, ALREADY_INVITED));
        assert_eq!((ledger.state(1, 7), ledger.state(2, 7)), (InviteState::Sent, InviteState::Sending));
        assert!(!ledger.answer(1, 7, 0));
        ledger.forget_sent(1);
        assert_eq!((ledger.state(1, 7), ledger.state(2, 7)), (InviteState::Open, InviteState::Sending));
    }

    #[test]
    fn room_users_wait_for_their_answer() {
        let mut ledger = Ledger::default();
        assert!(ledger.invite_room_user(7) && !ledger.invite_room_user(7) && !ledger.invite_room_user(0));
        assert!(!ledger.answer(3, 7, 0));
        assert!(ledger.invite_room_user(7));
    }
}
