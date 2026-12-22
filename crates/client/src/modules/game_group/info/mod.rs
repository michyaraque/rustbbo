mod badge;
mod clicks;
mod confirm;
mod current_group;
mod details;
mod dialog;
mod group_actions;
mod images;
mod leaderboard_link;
mod member_actions;
mod member_search;
mod members;
mod overview;
mod profile;
mod profile_view;
mod room_info;
mod tracking;
pub(crate) mod view;
mod views;

use crate::engine::extensions::{Extension, Extensions};
use avatar::compose::Composer;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    ExtendedProfile, GetGroupDetails, GroupDetails, GroupEditorData, GroupInvitationActionResult, GroupMemberUpdate, GroupMembers,
    RelationshipStatusInfo, parse_group_badges, parse_guest_room_result, parse_user_badges,
};
use proto::wire::Reader;
use render::Quad;

use self::confirm::Confirm;
use self::dialog::Dialog;
use self::images::BadgeImages;
use self::leaderboard_link::badge_leaderboard_link;
use self::member_actions::Kick;
use self::member_search::{MemberFace, MemberSearch};
use self::profile::Profile;
use self::room_info::RoomGroupInfo;
use self::tracking::{MANAGER_TRACKING_CATEGORY, event_log};
use self::view::Texts;
use crate::imaging::group_badge::BadgeAsset;
use crate::host::{Alert, AlertKind, Client, Ctx, Event, Focus, Frame, tab_next};
use crate::windows::WindowPainter;

const NAME: &str = "game_group_info";
const FILTER_FIELD: &str = "filter";
const PAGE_FIELD: &str = "page";
const MODERATOR: i32 = 5;
const JOIN_FAIL_CLUB: i32 = 4;
const LEVEL_ALL: i32 = 0;
const GUILD_BASE_SEARCH: &str = "groups";
const ROOM_INFO_ATTACH: &str = "groupRoomInfo.attach.enabled";
const DELETION_ENABLED: &str = "group.deletion.enabled";
const WHEEL_STEP: i32 = 21;
const GROUP_LINK: &str = "group/";
const LEADERBOARD_TOTAL_BADGES: i32 = 0;
const LEADERBOARD_DEFAULT_RARITY: i32 = -1;
const LEADERBOARD_DEFAULT_PAGE: i32 = 0;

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
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Group info, room group panel and members")
        .deps(&["game_room"])
        .autoload(40)
        .layer(112)
        .packets(&[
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
                    ctx.state.social.group_badge_assets.insert(code.clone(), BadgeAsset::new(asset));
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
        self.follow_search(ctx);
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
