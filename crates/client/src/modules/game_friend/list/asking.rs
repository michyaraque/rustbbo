use proto::messages::{FriendRequestQuestComplete, RequestFriend, write_decline, write_id_list};

use super::FriendList;
use super::model::RequestState;
use super::notices::{alert, text};
use crate::content::localization::Params;
use crate::host::{Ctx, Event};

pub(super) const NO_RELATIONSHIP: i16 = 0;
pub(super) const QUERY_LIMIT: usize = 25;

impl FriendList {
    pub(super) fn limit(&self, ctx: &Ctx) -> i32 {
        let club = ctx.state.me.as_ref().is_some_and(|m| m.has_club() || m.has_vip());
        if club { self.requests.limit.max(self.requests.club_limit) } else { self.requests.limit }
    }

    pub(super) fn accept(&mut self, ctx: &mut Ctx, id: i32) {
        let limit = self.limit(ctx);
        let count = self.friends.count(false) as i32;
        let Some(request) = self.requests.get_mut(id) else { return };
        if count >= limit {
            self.limit_alert(ctx);
            return;
        }
        request.state = RequestState::Accepted;
        ctx.send("AcceptFriend", |w| write_id_list(w, &[id]));
        ctx.emit(Event::FriendRequestAnswered { id });
    }

    pub(super) fn decline(&mut self, ctx: &mut Ctx, id: i32) {
        let Some(request) = self.requests.get_mut(id) else { return };
        request.state = RequestState::Declined;
        ctx.send("DeclineFriend", |w| write_decline(w, &[id]));
        ctx.emit(Event::FriendRequestAnswered { id });
    }

    pub(super) fn accept_all(&mut self, ctx: &mut Ctx) {
        if (self.friends.count(false) + self.requests.list.len()) as i32 > self.limit(ctx) {
            self.limit_alert(ctx);
            return;
        }
        let ids: Vec<i32> = self.requests.pending().map(|r| r.id).collect();
        for id in &ids {
            if let Some(r) = self.requests.get_mut(*id) {
                r.state = RequestState::Accepted;
            }
            ctx.emit(Event::FriendRequestAnswered { id: *id });
        }
        ctx.send("AcceptFriend", |w| write_id_list(w, &ids));
    }

    fn limit_alert(&self, ctx: &mut Ctx) {
        let summary = text(ctx, "friendlist.listfull.text")
            .fill_param("mylimit", &self.limit(ctx).to_string())
            .fill_param("clublimit", &self.requests.club_limit.to_string());
        alert(ctx, "${friendlist.listfull.title}", summary);
    }

    pub(super) fn ask_for_a_friend(&mut self, ctx: &mut Ctx, id: i32, name: &str) -> bool {
        self.search.sent.contains(&id)
            || (self.friends.find(id).is_none() && (self.friends.count(false) as i32) < self.limit(ctx) && {
                ctx.post(&RequestFriend(name.to_string()));
                self.search.sent.insert(id);
                ctx.state.social.friend_requests_sent.insert(id);
                ctx.post(&FriendRequestQuestComplete);
                true
            })
    }

    pub(super) fn ask(&mut self, ctx: &mut Ctx, id: i32) {
        let Some(name) = self.search.get(id).map(|h| h.name.clone()) else { return };
        let asked = self.ask_for_a_friend(ctx, id, &name);
        if asked {
            let summary = text(ctx, "friendlist.friendrequestsent.text").fill_param("user_name", &name);
            alert(ctx, "${friendlist.friendrequestsent.title}", summary);
        } else {
            self.limit_alert(ctx);
        }
    }

    pub(super) fn search_avatar(&mut self, ctx: &mut Ctx) {
        let query = self.query.text.clone();
        if !query.is_empty() {
            ctx.send("Search", |w| {
                w.str(&query);
            });
        }
    }
}
