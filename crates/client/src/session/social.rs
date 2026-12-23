use ahash::{AHashMap, AHashSet};

use crate::imaging::group_badge::BadgeAsset;

/// Somebody who waits for an answer to be a friend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asking {
    pub id: i32,
    pub name: String,
}

#[derive(Debug, Default)]
pub struct Social {
    pub ignored: Vec<i32>,
    pub friend_list_ready: bool,
    pub friend_list_full: bool,
    pub friend_requests: Vec<Asking>,
    pub friend_requests_sent: AHashSet<i32>,
    pub group_badges: AHashMap<i32, String>,
    pub group_badge_assets: AHashMap<String, BadgeAsset>,
    pub blocked: AHashSet<i32>,
}

impl Social {
    pub fn is_ignored(&self, user_id: i32) -> bool {
        self.ignored.contains(&user_id)
    }

    pub fn is_blocked(&self, user_id: i32) -> bool {
        self.blocked.contains(&user_id)
    }

    pub fn can_ask_for_friend(&self, user_id: i32, is_friend: bool) -> bool {
        self.friend_list_ready && !is_friend && !self.friend_requests_sent.contains(&user_id) && !self.friend_list_full
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn friend_requests_follow_the_friend_list_rules() {
        let mut social = Social { friend_list_ready: true, ..Social::default() };
        assert!(social.can_ask_for_friend(4, false));
        assert!(!social.can_ask_for_friend(4, true));
        social.friend_requests_sent.insert(4);
        assert!(!social.can_ask_for_friend(4, false));
        social.friend_list_full = true;
        assert!(!social.can_ask_for_friend(5, false));
        assert!(!Social::default().can_ask_for_friend(5, false));
    }
}
