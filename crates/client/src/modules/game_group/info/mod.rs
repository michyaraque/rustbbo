mod badge;
mod confirm;
mod details;
mod images;
mod members;
mod overview;
mod profile;
mod profile_view;
mod room_info;
pub(crate) mod view;
mod views;

use crate::engine::extensions::{Extension, Extensions};
use ahash::AHashSet;
use avatar::compose::Composer;
use avatar::figure::parse_figure;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    CancelGroupInvitation, ExtendedProfile, GetExtendedProfile, GetGroupDetails, GroupDetails, GroupEditorData, GroupInvitationAction, GroupInvitationActionResult, GroupMemberUpdate, GroupMembers, RelationshipStatusInfo, parse_group_badges,
    parse_guest_room_result, parse_user_badges,
};
use proto::wire::Reader;
use render::Quad;
use ui::window::Window;

use self::confirm::{Answer, Confirm, Confirmed};
use self::images::BadgeImages;
use self::members::{AVATAR_PREFIX, PAGE_RATE_LIMIT, SEARCH_DELAY};
use self::profile::Profile;
use self::room_info::RoomGroupInfo;
use self::view::Texts;
use crate::host::{Alert, AlertKind, Client, Ctx, Event, Focus, Frame, tab_next};
use crate::imaging::portrait::Faces;
use crate::windows::{WindowPainter, drop_list};

const NAME: &str = "game_group_info";
const FILTER_FIELD: &str = "filter";
const PAGE_FIELD: &str = "page";
const MODERATOR: i32 = 5;
const JOIN_FAIL_CLUB: i32 = 4;
const LEVEL_ALL: i32 = 0;
const LEVEL_PENDING: i32 = 2;
const GUILD_BASE_SEARCH: &str = "groups";
const ROOM_INFO_ENABLED: &str = "groupRoomInfo.enabled";
const ROOM_INFO_ATTACH: &str = "groupRoomInfo.attach.enabled";
const DELETION_ENABLED: &str = "group.deletion.enabled";
const MEMBERS_ENABLED: &str = "groupMembers.enabled";
const BLOCKING_ENABLED: &str = "group.blocking.enabled";
const PLACEHOLDER_COLOR: &str = "0x9f9f9f";
const INPUT_COLOR: &str = "0x000000";
const WHEEL_STEP: i32 = 21;
const TRACKING_CATEGORY: &str = "Groups";
const MANAGER_TRACKING_CATEGORY: &str = "HabboGroups";
const GROUP_FURNITURE_PAGE: &str = "guild_custom_furni";
const GROUP_LINK: &str = "group/";
const FORUM_LINK: &str = "groupforum";
const LEADERBOARD_LINK: &str = "badge_leaderboard";
const LEADERBOARD_TOTAL_BADGES: i32 = 0;
const LEADERBOARD_DEFAULT_RARITY: i32 = -1;
const LEADERBOARD_DEFAULT_PAGE: i32 = 0;

fn badge_leaderboard_link(kind: i32, rarity: i32, page: i32) -> String {
    format!("{LEADERBOARD_LINK}/{kind}/{rarity}/{page}")
}

fn event_log(ctx: &mut Ctx, category: &str, kind: &str, action: &str) {
    ctx.send("EventLog", |w| {
        w.str(category).str(kind).str(action).str("").int(0);
    });
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Kick {
    group_id: i32,
    user_id: i32,
    block: bool,
}

#[derive(Default)]
struct Dialog {
    window: Option<Window>,
    placed: bool,
    drag: Option<(i32, i32)>,
}

impl Dialog {
    fn visible(&self) -> bool {
        self.window.as_ref().is_some_and(|w| w.visible)
    }

    fn close(&mut self) {
        if let Some(w) = self.window.as_mut() {
            w.visible = false;
        }
        self.drag = None;
    }

    fn press(&mut self, x: i32, y: i32) {
        if let Some(w) = self.window.as_ref().filter(|w| w.visible && w.drag_handle(x, y)) {
            self.drag = Some((x - w.origin.0, y - w.origin.1));
        }
    }

    fn hover(&mut self, x: i32, y: i32) {
        let Some(w) = self.window.as_mut().filter(|w| w.visible) else { return };
        if let Some((dx, dy)) = self.drag {
            w.origin = (x - dx, y - dy);
        }
        w.hover(x, y, false);
    }

    fn center(&mut self, screen: (i32, i32)) {
        if self.placed {
            return;
        }
        if let Some(w) = self.window.as_mut() {
            w.center(screen);
            self.placed = true;
        }
    }
}

#[derive(Default)]
struct MemberSearch {
    group_id: i32,
    data: Option<GroupMembers>,
    filter: String,
    selection: usize,
    pending_page: i32,
    last_request: Option<f64>,
    deadline: Option<f64>,
    renewing: bool,
    options: &'static [proto::messages::MemberSearch],
    cancelling: AHashSet<i32>,
    menu: Option<Window>,
    page_text: String,
}

impl MemberSearch {
    fn level(&self) -> i32 {
        self.options.get(self.selection).map_or(LEVEL_ALL, |option| option.to_wire())
    }

    fn renew_later(&mut self, now: f64) {
        if self.deadline.is_none() || self.renewing {
            self.renewing = true;
            self.deadline = Some(now + SEARCH_DELAY);
        }
    }
}

#[derive(Default)]
struct MemberFace {
    slot: String,
    figure: Vec<avatar::figure::FigureEntry>,
    quads: Vec<Quad>,
    size: (i32, i32),
    parts: usize,
}

#[derive(Default)]
pub struct Groups {
    images: BadgeImages,
    details: Dialog,
    shown: Option<GroupDetails>,
    room: RoomGroupInfo,
    members: Dialog,
    club: Dialog,
    search: MemberSearch,
    kick: Option<Kick>,
    confirms: Vec<Confirm>,
    composer: Composer,
    faces: Vec<MemberFace>,
    profile: Profile,
}

impl ModuleDef<Client> for Groups {
    const MANIFEST: Manifest =
        Manifest::new(NAME).views(views::VIEWS).describe("Group info, room group panel and members").deps(&["game_room"]).autoload(40).layer(112).packets(&[
            "GroupDetails",
            "GroupDeactivated",
            "GroupDetailsChanged",
            "GroupJoinFailed",
            "CloseConnection",
            "RoomEntryInfo",
            "RoomReady",
            "GroupBadges",
            "GuildMembers",
            "GuildMembershipUpdated",
            "GuildMembershipRejected",
            "GroupMembershipRequested",
            "GuildMemberMgmtFailed",
            "GuildMemberFurniCountInHQ",
            "GuildEditorData",
            "GetGuestRoomResult",
            "ExtendedProfile",
            "ExtendedProfileChanged",
            "RelationshipStatusInfo",
            "UserBadges",
            "GroupInvitationActionResult",
        ]);
}

fn texts(ctx: &Ctx) -> Option<Texts> {
    ctx.state.boot.as_ref().map(|b| Texts(b.gamedata.clone()))
}

impl Groups {
    fn on_group_badge(&mut self, ctx: &mut Ctx, group_id: i32, code: String) {
        if let Some(group) = self.shown.as_mut().filter(|g| g.group_id == group_id) {
            group.badge_code = code.clone();
            let asset = self.images.asset(ctx, &code);
            if let Some(logo) = self.details.window.as_mut().and_then(|w| w.node_mut("group_logo")) {
                view::badge_widget(logo, asset.as_deref());
            }
        }
        if let Some(group) = self.room.group.as_mut().filter(|g| g.group_id == group_id) {
            group.badge_code = code.clone();
            self.refresh_room(ctx);
        }
        if let Some(data) = self.search.data.as_mut().filter(|d| d.group_id == group_id) {
            data.badge_code = code.clone();
            let asset = self.images.asset(ctx, &code);
            if let Some(logo) = self.members.window.as_mut().and_then(|w| w.node_mut("group_logo")) {
                view::badge_widget(logo, asset.as_deref());
            }
        }
    }

    fn keep_badges(&mut self, ctx: &Ctx) {
        if self.profile.visible() {
            for code in self.profile.badge_codes() {
                self.images.asset(ctx, &code);
            }
        }
        let shown = self.shown.as_ref().filter(|_| self.details.visible()).map(|g| g.badge_code.clone());
        let room = self.room.group.as_ref().filter(|_| self.room.visible()).map(|g| g.badge_code.clone());
        let members = self.search.data.as_ref().filter(|_| self.members.visible()).map(|d| d.badge_code.clone());
        for code in [shown, room, members].into_iter().flatten() {
            self.images.asset(ctx, &code);
        }
    }

    fn on_details(&mut self, ctx: &mut Ctx, group: GroupDetails) {
        let Some(texts) = texts(ctx) else { return };
        self.profile.on_group_details(ctx, &group, &mut self.images);
        let Some(boot) = ctx.state.boot.clone() else { return };
        let showing = self.details.visible() && self.shown.as_ref().is_some_and(|g| g.group_id == group.group_id);
        if showing || group.open_details {
            let window = self.details.window.get_or_insert_with(|| overview::build(&boot.content.ui.groups));
            let badge = self.images.asset(ctx, &group.badge_code);
            let permissions = details::Permissions {
                deletion_enabled: texts.flag(DELETION_ENABLED),
                moderator: ctx.state.me.as_ref().is_some_and(|m| m.security_level >= MODERATOR),
            };
            let ui = &boot.content.ui;
            overview::fill(window, &group, &texts, badge.as_deref(), permissions.can_delete(&group));
            crate::windows::autosize(window, ui, &mut ctx.state.text);
            if group.open_details {
                window.visible = true;
            }
            self.shown = Some(group.clone());
        }
        if texts.flag(ROOM_INFO_ENABLED) && group.group_id == self.room.expected {
            self.room.expanded = true;
            self.room.group = Some(group);
            self.refresh_room(ctx);
        }
    }

    fn refresh_room(&mut self, ctx: &mut Ctx) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let code = self.room.group.as_ref().map(|g| g.badge_code.clone());
        let badge = code.and_then(|c| self.images.asset(ctx, &c));
        self.room.refresh(&boot.content.ui.groups, badge.as_deref());
    }

    fn close_details(&mut self) {
        self.details.close();
        self.shown = None;
    }

    fn details_action(&mut self, ctx: &mut Ctx, action: details::Action) {
        let Some(group) = self.shown.clone() else { return };
        if action == details::Action::Close {
            self.close_details();
            return;
        }
        self.group_action(ctx, group, action, false);
    }

    fn group_action(&mut self, ctx: &mut Ctx, group: GroupDetails, action: details::Action, in_profile: bool) {
        match action {
            details::Action::Close => {}
            details::Action::Members => self.open_members(ctx, group.group_id, LEVEL_ALL),
            details::Action::PendingMembers => self.open_members(ctx, group.group_id, LEVEL_PENDING),
            details::Action::BaseRoom => {
                ctx.send("GetGuestRoom", |w| {
                    w.int(group.room_id).int(0).int(1);
                });
                event_log(ctx, TRACKING_CATEGORY, &group.group_id.to_string(), "base");
            }
            details::Action::Manage => ctx.send("GetGuildEditInfo", |w| {
                w.int(group.group_id);
            }),
            details::Action::Delete => {
                let Some(texts) = texts(ctx) else { return };
                self.confirm(
                    ctx,
                    &texts.get("group.deleteconfirm.title"),
                    &texts.get("group.deleteconfirm.desc"),
                    Confirmed::Deactivate { group_id: group.group_id },
                );
            }
            details::Action::Join => {
                if in_profile {
                    if let Some(w) = self.profile.window_mut() {
                        w.enable("join_button", false);
                    }
                } else if let Some(w) = self.details.window.as_mut() {
                    overview::set_joining(w, true);
                }
                join(ctx, group.group_id);
                event_log(ctx, TRACKING_CATEGORY, &group.group_id.to_string(), "join");
            }
            details::Action::Leave => {
                let own = ctx.state.me.as_ref().map_or(0, |m| m.id);
                self.request_kick(ctx, Kick { group_id: group.group_id, user_id: own, block: false });
            }
            details::Action::InviteFriends => {
                ctx.emit(Event::InviteFriendsToGroup { group_id: group.group_id, group_name: group.name });
            }
            details::Action::OwnerProfile => ctx.send("GetExtendedProfileByName", |w| {
                w.str(&group.owner_name);
            }),
            details::Action::BuyFurni => ctx.emit(Event::OpenCatalogPage(GROUP_FURNITURE_PAGE.into())),
            details::Action::Forum => ctx.emit(Event::ClientLink(format!("{FORUM_LINK}/{}", group.group_id))),
        }
    }

    fn request_kick(&mut self, ctx: &mut Ctx, kick: Kick) {
        self.kick = Some(kick);
        ctx.send("GetMemberGuildItemCount", |w| {
            w.int(kick.group_id).int(kick.user_id);
        });
    }

    fn confirm(&mut self, ctx: &Ctx, title: &str, summary: &str, action: Confirmed) {
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        self.confirms.push(Confirm::new(&boot.content.ui.confirm.root, title, summary, action));
    }

    fn on_furni_count(&mut self, ctx: &mut Ctx, user_id: i32, furni: i32) {
        let (Some(kick), Some(texts)) = (self.kick, texts(ctx)) else { return };
        let own = ctx.state.me.as_ref().map_or(0, |m| m.id);
        let prefix = if kick.block { "group.block" } else { "group.kick" };
        let action = Confirmed::Kick { group_id: kick.group_id, user_id: kick.user_id, block: kick.block };
        let name = self.search.data.as_ref().and_then(|d| d.user(user_id)).map(|m| m.name.clone());
        let amount = furni.to_string();
        let (title, summary) = match (furni > 0, user_id == own, name) {
            (true, true, _) => (texts.get("group.leaveconfirm.title"), texts.with("group.leaveconfirm.desc", &[("amount", &amount)])),
            (false, true, _) => (texts.get("group.leaveconfirm.title"), texts.get("group.leaveconfirm_nofurni.desc")),
            (true, false, Some(name)) => (
                texts.get(&format!("{prefix}confirm.title")),
                texts.with(&format!("{prefix}confirm.desc"), &[("amount", &amount), ("user", &name)]),
            ),
            (false, false, Some(name)) => {
                (texts.get(&format!("{prefix}confirm.title")), texts.with(&format!("{prefix}confirm_nofurni.desc"), &[("user", &name)]))
            }
            (_, false, None) => return,
        };
        self.confirm(ctx, &title, &summary, action);
    }

    fn answer(&mut self, ctx: &mut Ctx, index: usize, answer: Answer) {
        let dialog = self.confirms.remove(index);
        if answer != Answer::Ok {
            if matches!(dialog.action, Confirmed::Kick { .. }) {
                self.kick = None;
            }
            return;
        }
        match dialog.action {
            Confirmed::Kick { group_id, user_id, block } => {
                self.kick = None;
                ctx.send("KickMember", |w| {
                    w.int(group_id).int(user_id).bool(block);
                });
            }
            Confirmed::Deactivate { group_id } => ctx.send("DeactivateGuild", |w| {
                w.int(group_id);
            }),
        }
    }

    fn open_members(&mut self, ctx: &mut Ctx, group_id: i32, level: i32) {
        if !texts(ctx).is_some_and(|t| t.flag(MEMBERS_ENABLED)) {
            return;
        }
        if self.members.visible() && self.search.group_id == group_id {
            self.close_members(ctx);
            return;
        }
        self.search.filter.clear();
        self.search.group_id = group_id;
        ctx.send("GetGuildMembers", |w| {
            w.int(group_id).int(0).str("").int(level);
        });
    }

    fn close_members(&mut self, ctx: &mut Ctx) {
        self.search.group_id = 0;
        self.search.menu = None;
        self.members.close();
        if ctx.state.focus.as_ref().is_some_and(|f| f.owner == NAME) {
            ctx.state.focus = None;
        }
    }

    fn on_members(&mut self, ctx: &mut Ctx, data: GroupMembers) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        members::set_loading(self.members.window.get_or_insert_with(|| members::build(&boot.content.ui.groups)), false);
        let renewed = std::mem::take(&mut self.search.renewing)
            && data.lists_invitations()
            && self.search.data.as_ref().is_some_and(|known| known.group_id == data.group_id && known.name_filter == data.name_filter);
        self.search.data = Some(data);
        self.refresh_members(ctx);
        if let Some(w) = self.members.window.as_mut() {
            w.visible = true;
        }
        self.populate_search(ctx);
        if renewed {
            self.search.renew_later(ctx.time());
        }
    }

    fn populate_search(&mut self, ctx: &mut Ctx) {
        let (Some(texts), Some(data), Some(window)) = (texts(ctx), self.search.data.as_ref(), self.members.window.as_mut()) else {
            return;
        };
        self.search.options = members::search_options(data.allowed_to_manage, texts.flag(BLOCKING_ENABLED));
        self.search.selection = members::populate_search_types(window, data, texts.flag(BLOCKING_ENABLED), &texts);
        if self.search.filter != data.name_filter {
            self.search.filter = data.name_filter.clone();
            if let Some(focus) = ctx.state.focus.as_mut().filter(|f| f.is(NAME, FILTER_FIELD)) {
                focus.text = data.name_filter.clone();
            }
        }
        self.search.deadline = None;
        window.show("searching_icon", false);
    }

    fn refresh_members(&mut self, ctx: &mut Ctx) {
        let (Some(texts), Some(boot)) = (texts(ctx), ctx.state.boot.clone()) else { return };
        let Some(data) = self.search.data.as_ref() else { return };
        let badge = self.images.asset(ctx, &data.badge_code);
        let context = members::Context {
            texts: &texts,
            own_id: ctx.state.me.as_ref().map_or(0, |m| m.id),
            blocking_enabled: texts.flag(BLOCKING_ENABLED),
            badge: badge.as_deref(),
            cancelling: &self.search.cancelling,
        };
        let Some(window) = self.members.window.as_mut() else { return };
        members::fill(window, &boot.content.ui.groups, data, &context);
        crate::windows::autosize(window, &boot.content.ui, &mut ctx.state.text);
        if data.page_index == self.search.pending_page {
            self.search.pending_page = -1;
        }
        self.search.page_text = (data.page_index + 1).to_string();
        self.faces.clear();
    }

    fn do_search(&mut self, ctx: &mut Ctx, page: i32) {
        let Some(group_id) = self.search.data.as_ref().map(|d| d.group_id) else { return };
        let now = ctx.time();
        if self.search.last_request.is_some_and(|last| last > now - PAGE_RATE_LIMIT) {
            return;
        }
        self.search.pending_page = page;
        self.search.last_request = Some(now);
        self.search.deadline = None;
        if let Some(w) = self.members.window.as_mut() {
            w.show("searching_icon", true);
            members::set_loading(w, true);
        }
        let (filter, level) = (self.search.filter.clone(), self.search.level());
        ctx.send("GetGuildMembers", |w| {
            w.int(group_id).int(page).str(&filter).int(level);
        });
    }

    fn navigate_to_input_page(&mut self, ctx: &mut Ctx) {
        let Some(data) = self.search.data.as_ref() else { return };
        let typed: i32 = self.search.page_text.parse().unwrap_or(0);
        let page = data.limit_page(typed - 1) + 1;
        self.search.page_text = page.to_string();
        self.do_search(ctx, page - 1);
    }

    fn member_action(&mut self, ctx: &mut Ctx, action: members::Action) {
        let Some(data) = self.search.data.clone() else { return };
        let member = |i: usize| data.entries.get(i).cloned();
        match action {
            members::Action::Close => self.close_members(ctx),
            members::Action::Previous => self.do_search(ctx, data.limit_page(data.page_index - 1)),
            members::Action::Next => self.do_search(ctx, data.limit_page(data.page_index + 1)),
            members::Action::Filter => ctx.state.focus = Some(Focus::new(NAME, FILTER_FIELD, self.search.filter.clone())),
            members::Action::PageInput => ctx.state.focus = Some(Focus::new(NAME, PAGE_FIELD, self.search.page_text.clone())),
            members::Action::TypeMenu => self.open_type_menu(ctx),
            members::Action::Profile(i) => {
                if let Some(m) = member(i) {
                    ctx.post(&GetExtendedProfile { user_id: m.user_id, open: true });
                }
            }
            members::Action::Remove(i) => {
                let Some(m) = member(i).filter(|m| !m.is_owner()) else { return };
                if m.is_member() {
                    self.request_kick(ctx, Kick { group_id: data.group_id, user_id: m.user_id, block: false });
                } else if m.is_invited() {
                    self.cancel_invitation(ctx, data.group_id, m.invitation_id);
                } else {
                    ctx.send("RejectMembershipRequest", |w| {
                        w.int(data.group_id).int(m.user_id);
                    });
                }
            }
            members::Action::Block(i) => {
                if let Some(m) = member(i).filter(|m| !m.is_owner() && m.is_member()) {
                    self.request_kick(ctx, Kick { group_id: data.group_id, user_id: m.user_id, block: true });
                }
            }
            members::Action::Link(i) => {
                let Some(m) = member(i).filter(|m| !m.is_owner()) else { return };
                let composer = if m.is_blocked() {
                    "UnblockGroupMember"
                } else if m.is_admin() {
                    "RemoveAdminRightsFromMember"
                } else if m.is_member() {
                    "AddAdminRightsToMember"
                } else {
                    "ApproveMembershipRequest"
                };
                ctx.send(composer, |w| {
                    w.int(data.group_id).int(m.user_id);
                });
            }
        }
    }

    fn show_cancelling(&mut self) {
        if let (Some(window), Some(data)) = (self.members.window.as_mut(), self.search.data.as_ref()) {
            members::show_cancelling(window, data, &self.search.cancelling);
        }
    }

    fn cancel_invitation(&mut self, ctx: &mut Ctx, group_id: i32, invitation_id: i32) {
        if self.search.cancelling.insert(invitation_id) {
            self.show_cancelling();
            ctx.post(&CancelGroupInvitation { group_id, invitation_id });
        }
    }

    fn on_invitation_result(&mut self, ctx: &mut Ctx, result: &GroupInvitationActionResult) {
        if result.action == GroupInvitationAction::RejectAll {
            return;
        }
        if self.search.cancelling.remove(&result.invitation_id) {
            self.show_cancelling();
        }
        if result.still_pending || result.action != GroupInvitationAction::Cancel || !self.members.visible() {
            return;
        }
        let Some(data) = self.search.data.as_mut().filter(|data| data.group_id == result.group_id && data.lists_invitations()) else { return };
        let removed = data.remove_invitation(result.invitation_id);
        let complete = data.page_index < data.total_pages() && (data.page_index + 1) * data.page_size > data.total_entries;
        if removed {
            self.refresh_members(ctx);
        }
        if !removed || !complete {
            self.search.renew_later(ctx.time());
        }
    }

    fn open_type_menu(&mut self, ctx: &mut Ctx) {
        let (Some(window), Some(boot)) = (self.members.window.as_ref(), ctx.state.boot.clone()) else { return };
        let (Some(menu), Some(rect)) = (window.root.find("type_drop_menu"), window.rect_of("type_drop_menu")) else { return };
        let desktop = ctx.state.ui.desktop;
        self.search.menu = Some(drop_list(&boot.content.ui, &mut ctx.state.text, menu, rect, Some(self.search.selection), desktop));
    }

    fn pick_type(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> bool {
        let Some(popup) = self.search.menu.take() else { return false };
        if let Some(index) = crate::windows::dropdown::picked(&popup, x, y) {
            self.search.selection = index;
            let caption = self
                .members
                .window
                .as_ref()
                .and_then(|w| w.root.find("type_drop_menu"))
                .and_then(|m| m.items.get(index).cloned())
                .unwrap_or_default();
            if let Some(w) = self.members.window.as_mut() {
                w.caption("_DROPLIST_TITLETEXT", caption);
            }
            self.do_search(ctx, 0);
        }
        popup.contains(x, y)
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if let Some(index) = self.confirms.iter().rposition(|c| c.window.accepts(&ctx.state.ui, x, y)) {
            if let Some(answer) = self.confirms[index].window.hit(x, y).and_then(|p| confirm::classify(&p)) {
                self.answer(ctx, index, answer);
            }
            return;
        }
        if self.pick_type(ctx, x, y) {
            return;
        }
        let page_focused = ctx.state.focus.as_ref().is_some_and(|f| f.is(NAME, PAGE_FIELD));
        if let Some(window) = self.members.window.as_ref().filter(|w| w.accepts(&ctx.state.ui, x, y)) {
            let action = window.hit(x, y).and_then(|p| members::classify(&p));
            if page_focused && !matches!(action, Some(members::Action::PageInput | members::Action::Close)) {
                ctx.state.focus = None;
                self.navigate_to_input_page(ctx);
            } else if ctx.state.focus.as_ref().is_some_and(|f| f.owner == NAME)
                && !matches!(action, Some(members::Action::Filter | members::Action::PageInput))
            {
                ctx.state.focus = None;
            }
            if let Some(action) = action {
                self.member_action(ctx, action);
            }
            return;
        }
        if page_focused {
            ctx.state.focus = None;
            self.navigate_to_input_page(ctx);
        }
        if let Some(window) = self.club.window.as_ref().filter(|w| w.accepts(&ctx.state.ui, x, y)) {
            let path = window.hit(x, y).unwrap_or_default();
            if path.iter().any(|p| matches!(p.as_str(), "header_button_close" | "cancel_link_region")) {
                self.club.close();
            } else if path.iter().any(|p| matches!(p.as_str(), "join_button" | "more_info_link_region")) {
                ctx.emit(crate::session::club::open_center());
                self.club.close();
            }
            return;
        }
        if let Some(window) = self.details.window.as_ref().filter(|w| w.accepts(&ctx.state.ui, x, y)) {
            if let Some(action) = window.hit(x, y).and_then(|p| details::classify(&p)) {
                self.details_action(ctx, action);
            }
            return;
        }
        if let Some(path) = self.profile.window().filter(|w| w.accepts(&ctx.state.ui, x, y)).map(|w| w.hit(x, y).unwrap_or_default()) {
            if let Some(action) = profile_view::classify(&path) {
                self.profile.act(ctx, action);
            } else if let (Some(action), Some(group)) = (details::classify(&path), self.profile.group().cloned()) {
                self.group_action(ctx, group, action, true);
            }
            return;
        }
        if let Some(window) = self.room.window.as_ref().filter(|w| w.accepts(&ctx.state.ui, x, y)) {
            let Some(action) = window.hit(x, y).and_then(|p| room_info::classify(&p)) else { return };
            let Some(group) = self.room.group.clone() else { return };
            match action {
                room_info::Action::Toggle => {
                    self.room.expanded = !self.room.expanded;
                    self.refresh_room(ctx);
                }
                room_info::Action::Info => ctx.send("GetGroupDetails", |w| {
                    w.int(group.group_id).bool(true);
                }),
                room_info::Action::Manage => ctx.send("GetGuildEditInfo", |w| {
                    w.int(group.group_id);
                }),
                room_info::Action::Join => {
                    if let Some(w) = self.room.window.as_mut() {
                        w.enable("join_button", false);
                    }
                    join(ctx, group.group_id);
                }
            }
        }
    }

    fn show_club_required(&mut self, ctx: &Ctx, manage: bool) {
        let (Some(boot), Some(texts)) = (ctx.state.boot.as_ref(), texts(ctx)) else { return };
        let window = self.club.window.get_or_insert_with(|| Window::new(boot.content.ui.groups.club_required.root.clone()));
        let key = if manage { "${group.hcrequired.info.manage}" } else { "${group.hcrequired.info.join}" };
        window.caption("info_txt", texts.localize(key));
        window.visible = true;
        window.arrange();
    }

    fn on_room_info(&mut self, ctx: &mut Ctx, group_id: i32) {
        if !texts(ctx).is_some_and(|t| t.flag(ROOM_INFO_ENABLED)) {
            return;
        }
        if group_id > 0 {
            self.room.expected = group_id;
            ctx.send("GetGroupDetails", |w| {
                w.int(group_id).bool(false);
            });
        } else {
            self.room.expected = 0;
            self.room.close();
        }
    }

    fn refresh_faces(&mut self, ctx: &mut Ctx) {
        let state = &mut *ctx.state;
        let (Some(boot), Some(data)) = (state.boot.as_ref(), self.search.data.as_ref()) else { return };
        if !self.members.visible() {
            return;
        }
        let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
        let template = boot.content.ui.groups.member_entry.root.find(members::AVATAR_SLOT).map(|n| n.rect);
        if self.faces.len() != data.entries.len() {
            self.faces = data
                .entries
                .iter()
                .enumerate()
                .map(|(i, m)| MemberFace { slot: format!("{AVATAR_PREFIX}{i}"), figure: parse_figure(&m.figure), ..MemberFace::default() })
                .collect();
        }
        for face in &mut self.faces {
            let size = faces.at_origin(&mut self.composer, &face.figure, members::HEAD, &mut face.quads);
            if size == (0, 0) || (size, face.quads.len()) == (face.size, face.parts) {
                continue;
            }
            (face.size, face.parts) = (size, face.quads.len());
            let image = faces.head_image(&mut self.composer, &face.figure, members::HEAD);
            if let (Some(slot), Some(window), Some(image)) = (template, self.members.window.as_mut(), image) {
                profile_view::place_head(window, &face.slot, slot, image);
            }
        }
    }

    fn sync_inputs(&mut self, ctx: &Ctx) {
        let Some(window) = self.members.window.as_mut() else { return };
        let Some(texts) = ctx.state.boot.as_ref().map(|b| Texts(b.gamedata.clone())) else { return };
        let focus = ctx.state.focus.as_ref();
        let filter_focused = focus.is_some_and(|f| f.is(NAME, FILTER_FIELD));
        let placeholder = !filter_focused && self.search.filter.is_empty();
        if let Some(input) = window.node_mut("filter_members_input") {
            input.caption = if placeholder { texts.get("group.members.searchinfo") } else { self.search.filter.clone() };
            input.vars.insert("text_color".into(), if placeholder { PLACEHOLDER_COLOR } else { INPUT_COLOR }.into());
            input.vars.insert("caret".into(), if filter_focused { "true" } else { "false" }.into());
        }
        let page_focused = focus.is_some_and(|f| f.is(NAME, PAGE_FIELD));
        if let Some(input) = window.node_mut("pagina_number_input") {
            input.caption = self.search.page_text.clone();
            input.vars.insert("caret".into(), if page_focused { "true" } else { "false" }.into());
        }
    }
}

fn join(ctx: &mut Ctx, group_id: i32) {
    ctx.send("JoinGroup", |w| {
        w.int(group_id);
    });
}

fn alert(ctx: &mut Ctx, title: &str, key: &str) {
    let Some(texts) = texts(ctx) else { return };
    ctx.emit(Event::Alert(Alert { kind: AlertKind::Alert, title: title.into(), summary: texts.get(key) }));
}

impl Module<Client> for Groups {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "GroupDetails" => {
                if let Ok(group) = GroupDetails::parse(r) {
                    self.on_details(ctx, group);
                }
            }
            "GroupDeactivated" => {
                let id = r.int().unwrap_or(0);
                if self.shown.as_ref().is_some_and(|g| g.group_id == id) {
                    self.close_details();
                }
                if self.room.group.as_ref().is_some_and(|g| g.group_id == id) || self.room.expected == id {
                    self.room.expected = 0;
                    self.room.close();
                }
            }
            "GroupDetailsChanged" => {
                let id = r.int().unwrap_or(0);
                let shown = self.details.visible() && self.shown.as_ref().is_some_and(|g| g.group_id == id);
                if shown || self.room.displays(id) {
                    ctx.send("GetGroupDetails", |w| {
                        w.int(id).bool(false);
                    });
                }
            }
            "GroupJoinFailed" => {
                let reason = r.int().unwrap_or(0);
                if let Some(w) = self.details.window.as_mut() {
                    overview::set_joining(w, false);
                }
                if reason == JOIN_FAIL_CLUB {
                    self.show_club_required(ctx, false);
                    return;
                }
                alert(ctx, "${group.joinfail.title}", &format!("group.joinfail.{reason}"));
            }
            "CloseConnection" | "RoomEntryInfo" => {
                self.close_details();
                self.room.close();
            }
            "RoomReady" => ctx.send("GetGroupBadges", |_| {}),
            "GroupBadges" => {
                for (id, code) in parse_group_badges(r).unwrap_or_default() {
                    ctx.state.social.group_badges.insert(id, code.clone());
                    self.on_group_badge(ctx, id, code);
                }
            }
            "GuildMembers" => {
                if let Ok(data) = GroupMembers::parse(r) {
                    self.on_members(ctx, data);
                }
            }
            "GuildMembershipUpdated" => {
                let Ok(update) = GroupMemberUpdate::parse(r) else { return };
                if let Some(data) = self.search.data.as_mut().filter(|d| d.group_id == update.group_id && !d.lists_invitations()) {
                    data.update(update.member);
                    if self.members.visible() {
                        self.refresh_members(ctx);
                    }
                }
            }
            "GuildMembershipRejected" | "GroupMembershipRequested" => {
                let id = r.int().unwrap_or(0);
                let page = self.search.data.as_ref().filter(|d| d.group_id == id && !d.lists_invitations()).map(|d| d.page_index);
                if let Some(page) = page.filter(|_| self.members.visible()) {
                    self.do_search(ctx, page);
                }
            }
            "GroupInvitationActionResult" => {
                if let Ok(result) = GroupInvitationActionResult::parse(r) {
                    self.on_invitation_result(ctx, &result);
                }
            }
            "GuildMemberMgmtFailed" => {
                let (id, reason) = (r.int().unwrap_or(0), r.int().unwrap_or(0));
                alert(ctx, "${group.membermgmt.fail.title}", &format!("group.membermgmt.fail.{reason}"));
                let page = self.search.data.as_ref().filter(|d| d.group_id == id).map(|d| d.page_index);
                if let Some(page) = page.filter(|_| self.members.visible()) {
                    self.do_search(ctx, page);
                }
            }
            "GuildMemberFurniCountInHQ" => {
                let (user, furni) = (r.int().unwrap_or(0), r.int().unwrap_or(0));
                self.on_furni_count(ctx, user, furni);
            }
            "GuildEditorData" => {
                if let Ok(data) = GroupEditorData::parse(r) {
                    self.images.set_editor_data(data);
                }
            }
            "GetGuestRoomResult" => {
                if let Ok(result) = parse_guest_room_result(r)
                    && result.enter_room
                {
                    self.on_room_info(ctx, result.room.group.as_ref().map_or(0, |g| g.id));
                }
            }
            "ExtendedProfile" => {
                if let Ok(data) = ExtendedProfile::parse(r) {
                    self.profile.on_profile(ctx, data, &mut self.images);
                }
            }
            "ExtendedProfileChanged" => {
                if let Ok(id) = r.int() {
                    self.profile.on_profile_changed(ctx, id);
                }
            }
            "RelationshipStatusInfo" => {
                if let Ok(info) = RelationshipStatusInfo::parse(r) {
                    self.profile.on_relationships(ctx, &info);
                }
            }
            "UserBadges" => {
                if let Ok(badges) = parse_user_badges(r) {
                    self.profile.on_badges(&badges);
                }
            }
            _ => {}
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::Authenticated { .. } => {
                self.search.renewing = false;
                self.search.cancelling.clear();
                if self.search.data.as_ref().is_some_and(GroupMembers::lists_invitations) {
                    self.search.deadline = None;
                    self.close_members(ctx);
                }
            }
            &Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            &Event::FocusNext { owner, field, backward } if owner == NAME && self.members.window.is_some() => {
                let Some(next) = tab_next(&[FILTER_FIELD, PAGE_FIELD], field, backward) else { return };
                let text = if next == FILTER_FIELD { &self.search.filter } else { &self.search.page_text };
                ctx.state.focus = Some(Focus::tabbed(NAME, next, text.clone()));
            }
            Event::ClientLink(link) => {
                if let Some(group_id) = link.strip_prefix(GROUP_LINK).and_then(|id| id.parse().ok()) {
                    ctx.post(&GetGroupDetails { group_id, open: true });
                }
            }
            Event::GroupBadgeImage { code } => {
                if let Some(asset) = self.images.asset(ctx, code) {
                    ctx.state.social.group_badge_assets.insert(code.clone(), asset);
                }
            }
            Event::Confirmed(action) => self.profile.on_confirmed(ctx, *action),
            &Event::GroupCreated { group_id } => self.room.expected = group_id,
            Event::RoomLeft => self.room.close(),
            &Event::OpenGroupMembers { group_id } => self.open_members(ctx, group_id, LEVEL_ALL),
            &Event::ShowGroupBadgeInfo { group_id } => {
                ctx.post(&proto::messages::GetGroupDetails { group_id, open: true });
                event_log(ctx, MANAGER_TRACKING_CATEGORY, &group_id.to_string(), "badge clicked");
            }
            Event::Selected(Some(crate::engine::pick::Target::Unit(index))) => {
                let user = ctx.state.units.get(*index).filter(|u| u.info.kind == proto::messages::UnitKind::User).map(|u| u.info.web_id);
                if let Some(user) = user {
                    self.profile.update_visible(ctx, user);
                }
            }
            &Event::Wheel { steps, x, y } => {
                if let Some(w) = self.profile.window_mut().filter(|w| w.visible) {
                    w.scroll_at(x as i32, y as i32, -steps * WHEEL_STEP);
                }
            }
            &Event::Press { x, y } => {
                self.profile.press(x as i32, y as i32);
                self.members.press(x as i32, y as i32);
                self.club.press(x as i32, y as i32);
                self.details.press(x as i32, y as i32);
            }
            Event::Release { .. } => {
                self.profile.release();
                self.members.drag = None;
                self.club.drag = None;
                self.details.drag = None;
            }
            &Event::Hover { x, y } => {
                let (x, y) = (x as i32, y as i32);
                self.profile.hover(ctx, x, y);
                self.details.hover(x, y);
                self.members.hover(x, y);
                self.club.hover(x, y);
                if let (Some(window), Some(data)) = (self.members.window.as_mut(), self.search.data.as_ref()) {
                    let path = window.hit(x, y);
                    members::hover(window, data, path.as_deref());
                }
                if let Some(w) = self.room.window.as_mut() {
                    w.hover(x, y, false);
                }
                if let Some(menu) = self.search.menu.as_mut() {
                    menu.hover(x, y, false);
                }
                for c in &mut self.confirms {
                    c.window.hover(x, y, false);
                }
            }
            Event::Submit { focus } if focus.is(NAME, PAGE_FIELD) => {
                ctx.state.focus = None;
                self.navigate_to_input_page(ctx);
            }
            Event::Submit { focus } if focus.is(NAME, FILTER_FIELD) => ctx.state.focus = None,
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        self.keep_badges(ctx);
        self.images.update(ctx);
        let now = ctx.time();
        let focused = ctx.state.focus.as_ref().filter(|f| f.owner == NAME).map(|f| (f.field, f.text.clone()));
        match focused {
            Some((FILTER_FIELD, text)) if text != self.search.filter => {
                self.search.filter = text;
                self.search.deadline = Some(now + SEARCH_DELAY);
                self.search.renewing = false;
                if let Some(w) = self.members.window.as_mut() {
                    w.show("searching_icon", true);
                }
            }
            Some((PAGE_FIELD, text)) => {
                let digits: String = text.chars().filter(char::is_ascii_digit).collect();
                if let Some(f) = ctx.state.focus.as_mut().filter(|_| digits != text) {
                    f.text = digits.clone();
                }
                self.search.page_text = digits;
            }
            _ => {}
        }
        if self.search.deadline.is_some_and(|d| now >= d) {
            self.search.deadline = None;
            let renewing = std::mem::take(&mut self.search.renewing);
            let page = self.search.data.as_ref().filter(|_| renewing).map_or(0, |data| data.limit_page(data.page_index));
            if self.members.visible() {
                self.do_search(ctx, page);
            }
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let screen = ctx.state.screen.size();
        let attach = Texts(boot.gamedata.clone()).flag(ROOM_INFO_ATTACH);
        if attach && self.room.visible() {
            ctx.state.extensions.attach_before(Extension::RoomGroupInfo, self.room.height(), |e| {
                matches!(e, Extension::QuestTracker(_) | Extension::RoomEvent)
            });
        } else {
            ctx.state.extensions.detach(Extension::RoomGroupInfo);
        }
        let top = ctx.state.extensions.top(Extension::RoomGroupInfo);
        if let Some(window) = self.room.window.as_mut() {
            window.origin = match top {
                Some(top) => (Extensions::left(ctx.state.screen.width), top),
                None => (0, 0),
            };
            window.anchored = true;
        }
        self.refresh_faces(ctx);
        self.sync_inputs(ctx);
        self.details.center(screen);
        self.members.center(screen);
        self.club.center(screen);
        let ui = &boot.content.ui;
        {
            let state = &mut *ctx.state;
            let mut painter = WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay);
            if let Some(w) = self.room.window.as_mut().filter(|_| !attach || top.is_some()) {
                painter.window(w, &mut state.ui);
            }
            if let Some(w) = self.details.window.as_mut() {
                painter.window(w, &mut state.ui);
            }
        }
        self.profile.draw(ctx, frame);
        let state = &mut *ctx.state;
        let slots: Vec<(&str, &[Quad])> = self.faces.iter().map(|f| (f.slot.as_str(), f.quads.as_slice())).collect();
        let mut painter = WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).with_bitmaps(&slots);
        if let Some(w) = self.members.window.as_mut() {
            painter.window(w, &mut state.ui);
        }
        if let Some(menu) = self.search.menu.as_mut() {
            painter.window(menu, &mut state.ui);
        }
        if let Some(w) = self.club.window.as_mut() {
            painter.window(w, &mut state.ui);
        }
        for dialog in &mut self.confirms {
            if !dialog.placed {
                crate::windows::autosize(&mut dialog.window, ui, painter.text);
                dialog.window.center(screen);
                dialog.placed = true;
            }
            painter.window(&mut dialog.window, &mut state.ui);
        }
    }
}
