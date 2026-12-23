use plugins::api::GroupsHost;
use plugins::events::EventKind;
use proto::messages::{DeselectFavouriteGroup, GetGroupDetails, SelectFavouriteGroup};

use super::Desk;
use crate::host::Event;
use crate::modules::client_plugins::translate::answers::MINE;

const ALL_MEMBERS: i32 = 0;
const FORUM_LINK: &str = "groupforum";

impl Desk<'_, '_> {
    fn search_members(&mut self, id: i32, page: u32, name: &str) {
        self.await_answer(EventKind::GroupMembers, id);
        self.ctx.send("GetGuildMembers", |w| {
            w.int(id).int(i32::try_from(page).unwrap_or_default()).str(name).int(ALL_MEMBERS);
        });
    }

    fn favourite_group(&self) -> Option<i32> {
        let me = crate::modules::client_plugins::people::me(self.ctx.state)?;
        me.group.map(|group| group.id)
    }
}

impl GroupsHost for Desk<'_, '_> {
    fn ask_mine(&mut self) {
        self.await_answer(EventKind::MyGroups, MINE);
        self.ctx.send("GetGuildMemberships", |_| {});
    }

    fn ask(&mut self, id: i32) {
        self.await_answer(EventKind::Group, id);
        self.ctx.post(&GetGroupDetails { group_id: id, open: false });
    }

    fn ask_members(&mut self, id: i32, page: u32) {
        self.search_members(id, page, "");
    }

    fn find_members(&mut self, id: i32, name: &str) {
        self.search_members(id, 0, name);
    }

    fn join(&mut self, id: i32) {
        self.send_number("JoinGroup", id);
    }

    fn leave(&mut self, id: i32) {
        let Some(me) = self.ctx.state.me.as_ref().map(|me| me.id) else { return };
        self.ctx.send("KickMember", |w| {
            w.int(id).int(me).bool(false);
        });
    }

    fn show_on_me(&mut self, id: Option<i32>) {
        match id {
            Some(id) => self.ctx.post(&SelectFavouriteGroup(id)),
            None => {
                if let Some(shown) = self.favourite_group() {
                    self.ctx.post(&DeselectFavouriteGroup(shown));
                }
            }
        }
    }

    fn open(&mut self, id: i32) {
        self.ctx.post(&GetGroupDetails { group_id: id, open: true });
    }

    fn open_forum(&mut self, id: i32) {
        self.ctx.emit(Event::ClientLink(format!("{FORUM_LINK}/{id}")));
    }
}
