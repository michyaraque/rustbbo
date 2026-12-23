use plugins::api::{Friend, FriendRequest, FriendsHost};
use plugins::objects::Relationship;
use proto::messages::{SetRelationshipStatus, write_id_list};

use super::{Desk, short};
use crate::host::{Event, FriendListAction, MessengerAction};
use crate::modules::client_plugins::people::{friend, relationship_number};

const LONGEST_MESSAGE: usize = 120;

impl Desk<'_, '_> {
    fn is_friend(&self, id: i32) -> bool {
        self.ctx.state.friends.contains_key(&id)
    }

    fn friends(&self, is_wanted: impl Fn(&proto::messages::Friend) -> bool) -> Vec<Friend> {
        let mut found: Vec<Friend> = self.ctx.state.friends.values().filter(|known| is_wanted(known)).map(friend).collect();
        found.sort_by_cached_key(|known| known.name.to_lowercase());
        found
    }
}

impl FriendsHost for Desk<'_, '_> {
    fn all(&mut self) -> Vec<Friend> {
        self.friends(|_| true)
    }

    fn online(&mut self) -> Vec<Friend> {
        self.friends(|known| known.online)
    }

    fn named(&mut self, name: &str) -> Option<Friend> {
        self.ctx.state.friends.values().find(|known| known.name.eq_ignore_ascii_case(name)).map(friend)
    }

    fn with_id(&mut self, id: i32) -> Option<Friend> {
        self.ctx.state.friends.get(&id).map(friend)
    }

    fn follow(&mut self, id: i32) {
        if self.ctx.state.friends.get(&id).is_some_and(|known| known.online && known.following_allowed) {
            self.send_number("FollowFriend", id);
        }
    }

    fn set_relationship(&mut self, id: i32, relationship: Option<Relationship>) {
        if self.is_friend(id) {
            self.ctx.post(&SetRelationshipStatus { friend_id: id, status: relationship_number(relationship) });
        }
    }

    fn requests(&mut self) -> Vec<FriendRequest> {
        let waiting = self.ctx.state.social.friend_requests.iter();
        waiting.map(|asking| FriendRequest { id: asking.id, name: asking.name.clone() }).collect()
    }

    fn accept(&mut self, id: i32) {
        self.ctx.emit(Event::FriendList(FriendListAction::AcceptRequest(id)));
    }

    fn decline(&mut self, id: i32) {
        self.ctx.emit(Event::FriendList(FriendListAction::DeclineRequest(id)));
    }

    fn remove(&mut self, id: i32) {
        if self.is_friend(id) {
            self.ctx.send("RemoveFriend", |w| write_id_list(w, &[id]));
        }
    }

    fn open_chat(&mut self, id: i32) {
        self.ctx.emit(Event::Messenger(MessengerAction::Start(id)));
    }

    fn send(&mut self, id: i32, text: &str) {
        let text = short(text, LONGEST_MESSAGE);
        self.ctx.emit(Event::PrivateMessage { chat: id, text });
    }

    fn invite(&mut self, ids: &[i32], text: &str) {
        let ids: Vec<i32> = ids.iter().copied().filter(|&id| self.is_friend(id)).collect();
        if ids.is_empty() || text.is_empty() || self.ctx.state.room.is_none() {
            return;
        }
        self.ctx.send("SendRoomInvite", |w| {
            write_id_list(w, &ids);
            w.str(text);
        });
    }
}
