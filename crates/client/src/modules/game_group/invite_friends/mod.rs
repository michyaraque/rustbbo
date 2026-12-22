mod ledger;
mod views;
mod window;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{GetExtendedProfile, GetGroupDetails, GroupDetails, GroupInviteResult, InviteFriendToGroup, InviteRoomUserToGroup};
use proto::wire::Reader;

use self::ledger::Ledger;
use self::window::{Click, InviteWindow};
use crate::host::{Client, Ctx, Event, Focus, Frame};
use crate::session::notification::{Notification, NotificationStyle};
use crate::windows::dialog::Caret;
use crate::windows::panel;

const NAME: &str = "game_group_invite_friends";
const SEARCH: &str = "search";
const FRIENDS_LINK: &str = "groups/invite-friends/";
const ROOM_LINK: &str = "groups/invite-room/";
const NOT_ALLOWED: &str = "${groups.result.3}";
const INVITED: &str = "${groups.invite_friends.success}";

#[derive(Default)]
pub struct InviteFriends {
    window: Option<InviteWindow>,
    ledger: Ledger,
    requested_group: Option<i32>,
    friends_changed: bool,
}

impl ModuleDef<Client> for InviteFriends {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Inviting friends and the users of the room to a group")
        .deps(&["game_group_info", "game_friend_list"])
        .autoload(43)
        .layer(113)
        .packets(&["GroupInviteFriendResult", "GroupDetails", "FriendListUpdate", "FriendListFragment"]);
}

fn notify(ctx: &mut Ctx, text: impl Into<String>) {
    ctx.emit(Event::Notify(Notification::new(text, NotificationStyle::Info)));
}

fn linked_id(link: &str, prefix: &str) -> Option<i32> {
    link.strip_prefix(prefix)?.split('/').next()?.parse().ok().filter(|id| *id > 0)
}

impl InviteFriends {
    fn open(&mut self, ctx: &mut Ctx, group_id: i32, group_name: &str) {
        self.ledger.forget_sent(group_id);
        if self.window.is_none() {
            self.window = InviteWindow::open(ctx);
        }
        ctx.state.focus.take_if(|focus| focus.owner == NAME);
        if let Some(window) = self.window.as_mut() {
            window.show(ctx, group_id, group_name, &self.ledger);
        }
    }

    fn close(&mut self, ctx: &mut Ctx) {
        ctx.state.focus.take_if(|focus| focus.owner == NAME);
        if let Some(window) = self.window.as_mut() {
            window.hide();
        }
    }

    fn on_details(&mut self, ctx: &mut Ctx, group: &GroupDetails) {
        if self.requested_group != Some(group.group_id) {
            return;
        }
        self.requested_group = None;
        if group.is_owner || group.is_admin {
            self.open(ctx, group.group_id, &group.name);
        } else {
            notify(ctx, NOT_ALLOWED);
        }
    }

    fn on_result(&mut self, ctx: &mut Ctx, result: GroupInviteResult) {
        let waited = self.ledger.answer(result.group_id, result.user_id, result.result_code);
        if let Some(window) = self.window.as_mut().filter(|window| waited && window.group_id == result.group_id) {
            window.show_states(ctx, &self.ledger);
        }
        match result.result_code {
            0 => notify(ctx, INVITED),
            code => notify(ctx, format!("${{groups.invite_friends.result.{code}}}")),
        }
    }

    fn follow(&mut self, ctx: &mut Ctx, link: &str) {
        if let Some(user_id) = linked_id(link, ROOM_LINK) {
            if self.ledger.invite_room_user(user_id) {
                ctx.post(&InviteRoomUserToGroup { user_id });
            }
        } else if link.starts_with(FRIENDS_LINK) {
            self.requested_group = linked_id(link, FRIENDS_LINK);
            if let Some(group_id) = self.requested_group {
                ctx.post(&GetGroupDetails { group_id, open: false });
            }
        }
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(window) = self.window.as_mut().filter(|window| window.is_shown()) else { return };
        let path = panel::clicked(&window.dialog.window, &ctx.state.ui, x, y);
        match path.and_then(|path| window::classify(&path)) {
            Some(Click::Close) => self.close(ctx),
            Some(Click::Search) => ctx.state.focus = Some(Focus::new(NAME, SEARCH, window.search())),
            Some(Click::Previous) => window.turn(ctx, -1, &self.ledger),
            Some(Click::Next) => window.turn(ctx, 1, &self.ledger),
            Some(Click::Profile(row)) => {
                if let Some(user_id) = window.friend_at(row) {
                    ctx.post(&GetExtendedProfile { user_id, open: true });
                }
            }
            Some(Click::Invite(row)) => {
                let (group_id, friend) = (window.group_id, window.friend_at(row));
                if let Some(user_id) = friend.filter(|&user_id| self.ledger.invite_friend(group_id, user_id)) {
                    window.show_states(ctx, &self.ledger);
                    ctx.post(&InviteFriendToGroup { group_id, user_id });
                }
            }
            None => {}
        }
    }
}

impl Module<Client> for InviteFriends {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "GroupInviteFriendResult" => {
                if let Ok(result) = GroupInviteResult::parse(r) {
                    self.on_result(ctx, result);
                }
            }
            "GroupDetails" => {
                if self.requested_group.is_some()
                    && let Ok(group) = GroupDetails::parse(r)
                {
                    self.on_details(ctx, &group);
                }
            }
            _ => self.friends_changed = true,
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::Authenticated { .. } => {
                self.close(ctx);
                (self.ledger, self.requested_group) = (Ledger::default(), None);
            }
            Event::ClientLink(link) => self.follow(ctx, link),
            Event::InviteFriendsToGroup { group_id, group_name } => self.open(ctx, *group_id, group_name),
            &Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            &Event::Wheel { steps, x, y } => {
                if let Some(window) = self.window.as_mut() {
                    panel::wheel(&mut window.dialog.window, steps, x as i32, y as i32);
                }
            }
            Event::Press { .. } | Event::Release { .. } | Event::Hover { .. } => {
                if let Some(window) = self.window.as_mut() {
                    window.dialog.handle(&ctx.state.ui, event);
                }
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let changed = std::mem::take(&mut self.friends_changed);
        let Some(window) = self.window.as_mut().filter(|window| window.is_shown()) else { return };
        if changed {
            window.renew(ctx, &self.ledger);
        }
        let focus = ctx.state.focus.as_ref().filter(|focus| focus.is(NAME, SEARCH));
        let caret = Caret::of(focus);
        if let Some(typed) = focus.map(|focus| &focus.text).filter(|typed| *typed != window.search()) {
            window.set_search(ctx, typed, &self.ledger);
        }
        window.show_search(caret);
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if let Some(window) = self.window.as_mut() {
            window.draw(ctx, frame);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_carry_a_positive_id() {
        assert_eq!(linked_id("groups/invite-room/12", ROOM_LINK), Some(12));
        assert_eq!(linked_id("groups/invite-friends/7", FRIENDS_LINK), Some(7));
        assert_eq!(linked_id("groups/invite-room/0", ROOM_LINK), None);
        assert_eq!(linked_id("groups/open", ROOM_LINK), None);
    }
}
