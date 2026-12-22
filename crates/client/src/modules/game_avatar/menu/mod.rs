use crate::widgets::context_menu::anchor as anchor;
mod blocked;
mod bot;
mod friends;
mod info;
mod name;
mod own;
mod peer;
mod pet;
mod pet_menu;
mod replenish;
mod tag;
mod view;
mod views;
mod wired;

use ahash::AHashMap;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    BotSkill, BotSkillListUpdate,
    AmbassadorAlert, AssignRights, BanUserWithDuration, GetExtendedProfile, IgnoreUser, KickUser, MuteUser, OpenTrading, PassCarryItem,
    RemoveRights, RespectUser, SetRelationshipStatus, UnignoreUser, UnitKind, UnmuteUser, WiredClickUserResponse, parse_guest_room_result, parse_units,
};
use proto::wire::Reader;
use ui::window::{Context, Window};

use self::blocked::DisplayName;
use self::anchor::{AVATAR_OFFSET, Anchor};
use self::info::{AvatarInfo, Peer, ROOM_CONTROLLER, RoomContext};
use self::peer::{Action, Flags};
use crate::engine::pick::Target;
use crate::host::{Client, ConfirmAction, Ctx, Event, Frame};
use crate::session::notification::HelpRequest;
use crate::widgets::context_menu::{buttons, locate};
use crate::windows::WindowPainter;
use crate::wired::access::inspect_unit_link;

const MAX_HAND_ITEM: u32 = 999_999;
const SIGN_ICONS: [&str; 7] =
    ["sign_icon_heart", "sign_icon_skull", "sign_icon_13", "sign_icon_14", "sign_icon_15", "sign_icon_16", "sign_icon_17"];
const MODERATOR: i32 = 5;
const WIRED_INSPECT: &str = "wired_inspect";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Kind {
    #[default]
    Own,
    User,
    Bot,
    RentableBot,
    Pet,
    OwnPet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RoomSettings {
    room_id: i32,
    trade_mode: i32,
    guild_room: bool,
    moderation: proto::messages::RoomModeration,
}

#[derive(Default)]
pub struct AvatarMenu {
    window: Option<Window>,
    minimized: Option<Window>,
    gap: i32,
    respect_caption: String,
    unit: Option<i32>,
    kind: Kind,
    own_mode: own::Mode,
    peer_mode: peer::Mode,
    info: AvatarInfo,
    anchors: [Anchor; 2],
    mouse_over: bool,
    settings: Option<RoomSettings>,
    deferred: Option<i32>,
    bot_commands: AHashMap<i32, Vec<BotSkill>>,
    minimized_own_menu: bool,
    sign_icons: [Option<render::Quad>; SIGN_ICONS.len()],
    name_tag: Option<name::NameTag>,
    friend_names: friends::FriendNames,
    hovered: Option<i32>,
    pet: Option<pet_menu::PetMenu>,
    pet_armed: bool,
    wired: Option<wired::WiredAvatarMenu>,
}

impl ModuleDef<Client> for AvatarMenu {
    const MANIFEST: Manifest = Manifest::new("game_avatar_menu").views(views::VIEWS)
        .describe("Avatar context menus for the own user and other users")
        .deps(&["game_avatar"])
        .packets(&["GetGuestRoomResult", "Users", "UserRemove", "BotSkillListUpdate", "BotForceOpenContextMenu", "PetInfo", "PetStatusUpdate", "PetLevelUpdate"])
        .layer(90);
}

fn flag(ctx: &Ctx, key: &str) -> bool {
    ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(key)).is_some_and(|v| v.eq_ignore_ascii_case("true") || v == "1")
}

impl AvatarMenu {
    fn room_context(&self, ctx: &Ctx) -> RoomContext {
        let room = ctx.state.room.as_ref();
        let room_id = room.map_or(0, |r| r.room_id);
        let settings = self.settings.filter(|s| s.room_id == room_id);
        RoomContext {
            room_id,
            am_i_owner: room.is_some_and(|r| r.rights.owner),
            my_level: ctx.state.controller_level(),
            guild_room: settings.is_some_and(|s| s.guild_room),
            trade_mode: settings.map_or(info::NO_TRADING, |s| s.trade_mode),
            moderation: settings.map(|s| s.moderation),
        }
    }

    fn peer_info(&self, ctx: &Ctx, index: i32) -> Option<AvatarInfo> {
        let unit = ctx.state.units.get(index)?;
        let id = unit.info.web_id;
        let me = ctx.state.me.as_ref();
        let social = &ctx.state.social;
        let is_friend = ctx.state.friends.contains_key(&id);
        let own_role = me.and_then(|m| ctx.state.units.map.values().find(|u| u.info.web_id == m.id && u.info.kind == UnitKind::User));
        let own_role = own_role.filter(|own| own.info.web_id != id && !social.is_blocked(id)).map_or(0, |own| own.info.room_group_role);
        let peer = Peer {
            target_level: unit.flat_control,
            is_friend,
            is_ignored: social.is_ignored(id),
            is_blocked: social.is_blocked(id),
            can_be_asked_as_friend: social.can_ask_for_friend(id, is_friend),
            can_be_invited: info::may_invite(own_role, unit.info.room_group_role),
            respect_left: me.map_or(0, |m| m.respect_left),
            respect_replenishes_left: me.map_or(0, |m| m.respect_replenishes_left),
            system_shutdown: ctx.state.hotel.availability.shutting_down,
        };
        Some(AvatarInfo::peer(self.room_context(ctx), peer))
    }

    fn flags(&self, ctx: &Ctx) -> Flags {
        let me = ctx.state.me.as_ref();
        let own_carry = me
            .and_then(|m| ctx.state.units.map.values().find(|u| u.info.web_id == m.id && u.info.kind == UnitKind::User))
            .and_then(|u| u.carry)
            .is_some_and(|c| c.item < MAX_HAND_ITEM);
        Flags {
            report: flag(ctx, "infostand.report.show"),
            account_safety_locked: me.is_some_and(|m| m.account_safety_locked),
            citizenship: flag(ctx, "talent.track.citizenship.enabled"),
            pass_hand_item: flag(ctx, "handitem.give.enabled") && own_carry,
            relationships: flag(ctx, "relationship.status.enabled"),
            ambassador: me.is_some_and(|m| m.ambassador),
            wired_inspect: ctx.state.wired_inspect_button(),
        }
    }

    fn own_viewer(&self, ctx: &Ctx) -> own::Viewer {
        let me = ctx.state.me.as_ref();
        let unit = self.unit.and_then(|i| ctx.state.units.get(i));
        let room = ctx.state.room.as_ref();
        let posture = unit.and_then(|u| u.posture.as_deref()).unwrap_or("std");
        own::Viewer {
            club: me.is_some_and(|m| m.has_club()),
            vip: me.is_some_and(|m| m.has_vip()),
            effect_on: ctx.state.avatar_effects.has_effect_on(),
            effect: unit.map_or(0, |u| u.effect.id),
            posture_stand: posture == "std",
            swim_posture: posture == "swim",
            can_stand_up: unit.is_some_and(|u| u.can_stand_up),
            dancing: unit.is_some_and(|u| u.dance.is_some()),
            name_change: me.is_some_and(|m| m.name_change_allowed),
            controller: ctx.state.controller_level(),
            owner: room.is_some_and(|r| r.rights.owner),
            carry: unit.and_then(|u| u.carry).map_or(0, |c| c.item),
            wired_inspect: ctx.state.wired_inspect_button(),
            settings: own::Settings {
                expressions_menu: flag(ctx, "avatar.expressions_menu.enabled"),
                signs: flag(ctx, "avatar.signs.enabled"),
                sitting: flag(ctx, "avatar.sitting.enabled"),
                hand_item_drop: flag(ctx, "handitem.drop.enabled"),
                effects_widget_disabled: flag(ctx, "memenu.effects.widget.disabled"),
                expression_67: flag(ctx, "avatar.expression.67.enabled"),
            },
        }
    }

    fn select(&mut self, ctx: &mut Ctx, index: i32) {
        self.deferred = None;
        self.hide_wired();
        let waits = ctx.state.wired_environment.has_click_user_wired
            && ctx.state.units.get(index).is_some_and(|u| matches!(u.info.kind, UnitKind::User | UnitKind::RentableBot | UnitKind::Bot));
        if !waits {
            return self.open(ctx, index);
        }
        self.window = None;
        self.unit = None;
        self.deferred = Some(index);
    }

    fn hide_wired(&mut self) {
        if let Some(w) = self.wired.as_mut() {
            w.hide();
        }
    }

    fn wired_index(&self) -> Option<i32> {
        self.wired.as_ref().and_then(|w| w.index)
    }

    fn has_visible_buttons(&self) -> bool {
        self.window.as_ref().and_then(|w| w.root.find("buttons")).is_some_and(|l| l.children.iter().any(|c| c.visible))
    }

    fn wired_click(&mut self, ctx: &mut Ctx, response: &WiredClickUserResponse) {
        let index = response.index;
        if ctx.state.selected != Some(Target::Unit(index)) {
            return;
        }
        if self.wired_index() == Some(index) {
            self.hide_wired();
            self.deferred = Some(index);
        }
        if self.deferred != Some(index) {
            return;
        }
        self.deferred = None;
        if response.menu.is_empty() {
            if response.open_menu {
                self.open(ctx, index);
            }
            return;
        }
        self.open(ctx, index);
        if self.kind != Kind::Bot && (self.unit != Some(index) || self.window.is_none()) {
            return;
        }
        self.name_tag = None;
        let normal = response.open_menu && self.kind != Kind::Bot && (self.kind != Kind::RentableBot || self.has_visible_buttons());
        let name = ctx.state.units.get(index).map(|u| u.info.name.clone()).unwrap_or_default();
        self.window = None;
        self.unit = None;
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return };
        let caption = normal.then(|| boot.gamedata.texts.get(wired::NORMAL_KEY).unwrap_or_default());
        let menu = self.wired.get_or_insert_with(|| wired::WiredAvatarMenu::new(&boot.content.ui));
        menu.show(&boot.content.ui, &mut state.text, index, &name, &response.menu, caption.as_deref());
    }

    fn click_wired(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> bool {
        let Some(w) = self.wired.as_ref().filter(|w| w.index.is_some() && w.menu.window.accepts(&ctx.state.ui, x, y)) else { return false };
        match w.clicked(x, y) {
            Some(wired::Choice::Selected(selected)) => {
                self.hide_wired();
                ctx.post(&selected);
            }
            Some(wired::Choice::Normal(index)) => {
                self.hide_wired();
                self.open(ctx, index);
            }
            None => {}
        }
        true
    }

    fn draw_wired(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(index) = self.wired_index() else { return };
        let state = &mut *ctx.state;
        let (Some(boot), Some(w)) = (state.boot.as_ref(), self.wired.as_mut()) else { return };
        let Some(rect) = locate::unit(state, index) else {
            w.hide();
            return;
        };
        w.place(rect);
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(&mut w.menu.window, &mut state.ui);
    }

    fn open(&mut self, ctx: &mut Ctx, index: i32) {
        let own = ctx.state.me.as_ref().map(|m| m.id);
        let Some(unit) = ctx.state.units.get(index) else { return };
        if unit.info.kind == UnitKind::Pet {
            return;
        }
        if ctx.state.is_playing_game() {
            return self.close(ctx);
        }
        let Some(unit) = ctx.state.units.get(index) else { return };
        self.kind = match unit.info.kind {
            _ if Some(unit.info.web_id) == own => Kind::Own,
            UnitKind::User => Kind::User,
            UnitKind::RentableBot => Kind::RentableBot,
            _ => Kind::Bot,
        };
        if self.kind == Kind::Own && ctx.state.is_decorating() {
            return self.close(ctx);
        }
        if self.kind == Kind::Bot {
            return self.show_bot_name(ctx, index);
        }
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let layout = if self.kind == Kind::Own { &boot.content.ui.own_avatar_menu } else { &boot.content.ui.avatar_menu };
        let (window, gap, respect_caption) = view::menu_window(&layout.root);
        self.window = Some(window);
        self.gap = gap;
        self.respect_caption = respect_caption;
        self.unit = Some(index);
        self.own_mode = own::Mode::Normal;
        self.peer_mode = peer::Mode::Actions;
        self.mouse_over = false;
        if self.kind == Kind::Own {
            self.own_mode = own::initial_mode(&self.own_viewer(ctx), self.minimized_own_menu);
        }
        if self.kind == Kind::User {
            self.info = self.peer_info(ctx, index).unwrap_or_default();
            if let Some(unit) = ctx.state.units.get(index) {
                self.friend_names.menu_opened(unit.info.web_id);
            }
        }
        self.configure(ctx);
    }

    fn configure(&mut self, ctx: &Ctx) {
        let flags = self.flags(ctx);
        let own_buttons = (self.kind == Kind::Own).then(|| own::buttons(self.own_mode, &self.own_viewer(ctx)));
        let pet_buttons = self.pet_buttons(ctx).filter(|_| matches!(self.kind, Kind::Pet | Kind::OwnPet));
        let Some(window) = self.window.as_mut() else { return };
        let unit = self.unit.and_then(|i| ctx.state.units.get(i));
        let name = unit.map_or(DisplayName::plain(""), |u| DisplayName::of(ctx.state, &u.info));
        name.write(window, "name");
        let shown = match self.kind {
            Kind::User => peer::buttons(self.peer_mode, &self.info, flags),
            Kind::Bot => Vec::new(),
            Kind::RentableBot => {
                let skills = unit.and_then(|u| u.info.rentable.as_ref()).map(|b| b.skills.as_slice()).unwrap_or_default();
                let viewer = bot::Viewer {
                    room_owner: ctx.state.room.as_ref().is_some_and(|r| r.rights.owner),
                    any_room_controller: ctx.state.me.as_ref().is_some_and(|m| m.security_level >= MODERATOR),
                    wired_inspect: ctx.state.wired_inspect_button(),
                };
                bot::buttons(skills, viewer)
            }
            Kind::Own | Kind::Pet | Kind::OwnPet => Vec::new(),
        };
        match (&own_buttons, &pet_buttons) {
            (Some(own), _) => view::apply_buttons(window, own),
            (None, Some(pet)) => {
                view::apply_buttons(window, &pet.buttons);
                for &(checkbox, selected) in &pet.checkboxes {
                    window.select(checkbox, selected);
                }
            }
            (None, None) => view::show_buttons(window, &shown, self.kind == Kind::User),
        }
        if self.kind == Kind::RentableBot
            && let Some(commands) = unit.and_then(|u| self.bot_commands.get(&u.info.web_id))
        {
            bot::add_skill_buttons(window, commands);
        }
        if self.kind == Kind::User {
            let relationship = unit.and_then(|u| ctx.state.friends.get(&u.info.web_id)).map_or(0, |f| f.relationship_status as i32);
            view::relationship_icon(window, relationship);
        }
        let respect = match self.kind {
            Kind::User => self.info.respect_left,
            Kind::Pet | Kind::OwnPet => self.pet.as_ref().map_or(0, |p| p.respect_left),
            _ => ctx.state.me.as_ref().map_or(0, |m| m.respect_left),
        };
        if let Some(label) = window.node_mut("respect").and_then(|n| n.find_mut("label")) {
            label.caption = self.respect_caption.replace("%count%", &respect.to_string());
        }
        window.arrange();
        view::fit(window, self.gap);
        view::paint_states(window);
    }

    fn act_own(&mut self, ctx: &mut Ctx, button: &str) {
        let Some(window) = self.window.as_ref() else { return };
        if crate::widgets::context_menu::buttons::is_disabled(window, button) {
            return;
        }
        let vip = ctx.state.me.as_ref().is_some_and(|m| m.has_vip());
        if view::shows_vip_icon(window, button) && !vip {
            ctx.emit(crate::session::club::open_center());
            return;
        }
        if button == WIRED_INSPECT {
            if let Some(index) = self.unit {
                ctx.emit(Event::ClientLink(inspect_unit_link(index)));
            }
            return self.close(ctx);
        }
        match own::act(ctx, button, flag(ctx, "avatar.expression.67.enabled")) {
            own::Outcome::Switch(mode) => {
                self.own_mode = mode;
                self.configure(ctx);
            }
            own::Outcome::MoreButtons => {
                self.minimized_own_menu = false;
                self.own_mode = own::Mode::Normal;
                self.configure(ctx);
            }
            own::Outcome::Done => self.close(ctx),
            own::Outcome::Kept => {}
        }
    }

    fn act_peer(&mut self, ctx: &mut Ctx, action: Action) {
        let Some(unit) = self.unit.and_then(|i| ctx.state.units.get(i)) else { return };
        let (id, index, name) = (unit.info.web_id, unit.info.index, unit.info.name.clone());
        let room_id = ctx.state.room.as_ref().map_or(0, |r| r.room_id);
        match action {
            Action::Switch(mode) => self.peer_mode = mode,
            Action::Whisper => crate::modules::game_chat::start_whisper(ctx, &name),
            Action::Friend => {
                self.info.can_be_asked_as_friend = false;
                ctx.emit(Event::AskForFriend { id, name });
            }
            Action::InviteToGroup => {
                self.info.can_be_asked_as_friend = false;
                ctx.emit(Event::ClientLink(format!("groups/invite-room/{id}")));
            }
            Action::Respect => {
                self.info.respect_left -= 1;
                if let Some(me) = ctx.state.me.as_mut().filter(|m| id >= 0 && m.respect_left > 0) {
                    me.respect_left -= 1;
                    ctx.post(&RespectUser(id));
                }
            }
            Action::OpenProfile => ctx.post(&GetExtendedProfile { user_id: id, open: true }),
            Action::Ignore => {
                self.info.is_ignored = true;
                ctx.post(&IgnoreUser(id));
            }
            Action::Unignore => {
                self.info.is_ignored = false;
                ctx.post(&UnignoreUser(id));
            }
            Action::Kick | Action::AmbassadorKick => ctx.post(&KickUser(id)),
            Action::Ban(duration) => ctx.post(&BanUserWithDuration { user_id: id, room_id, duration }),
            Action::Mute(minutes) | Action::AmbassadorMute(minutes) => ctx.post(&MuteUser { user_id: id, room_id, minutes }),
            Action::AmbassadorUnmute => ctx.post(&UnmuteUser { user_id: id, room_id }),
            Action::AmbassadorAlert => ctx.post(&AmbassadorAlert(id)),
            Action::GiveRights => {
                self.info.my_level = ROOM_CONTROLLER;
                ctx.post(&AssignRights(id));
            }
            Action::RemoveRights => {
                self.info.my_level = info::NOT_CONTROLLER;
                ctx.post(&RemoveRights(vec![id]));
            }
            Action::Trade => ctx.post(&OpenTrading(index)),
            Action::PassHandItem => ctx.post(&PassCarryItem(id)),
            Action::Relationship(status) => ctx.post(&SetRelationshipStatus { friend_id: id, status }),
            Action::ReplenishRespect => replenish::request(ctx),
            Action::Report => ctx.emit(Event::Help(HelpRequest::ReportUser { user_id: id })),
            Action::WiredInspect => ctx.emit(Event::ClientLink(inspect_unit_link(index))),
        }
        if action.closes(self.info.respect_left) {
            self.close(ctx);
        } else {
            self.configure(ctx);
        }
    }

    fn act_bot(&mut self, ctx: &mut Ctx, action: bot::Action) {
        let Some(id) = self.unit.and_then(|i| ctx.state.units.get(i)).map(|u| u.info.web_id) else { return };
        let command = |ctx: &mut Ctx, skill: i32, data: &str| {
            ctx.send("CommandBot", |w| {
                w.int(id).int(skill).str(data);
            })
        };
        match action {
            bot::Action::Pick => ctx.send("RemoveBotFromFlat", |w| {
                w.int(id);
            }),
            bot::Action::Command { skill, data } => command(ctx, skill, &data),
            bot::Action::Configure(skill) => {
                let menu = self.window.as_ref().map(Window::bounds).unwrap_or_default();
                ctx.emit(Event::ConfigureBotSkill { bot_id: id, skill, at: (menu.x + menu.w / 2, menu.y + menu.h) });
            }
            bot::Action::Tour => {
                ctx.emit(Event::ClientLink(bot::tour_link().into()));
                command(ctx, bot::NUX_TAKE_TOUR, "");
            }
            bot::Action::Link(link) => ctx.emit(Event::ClientLink(link)),
            bot::Action::WiredInspect => {
                if let Some(index) = self.unit {
                    ctx.emit(Event::ClientLink(inspect_unit_link(index)));
                }
            }
        }
        self.close(ctx);
    }

    fn force_open(&mut self, ctx: &mut Ctx, bot_id: i32) {
        let index = ctx.state.units.map.values().find(|u| u.info.kind == UnitKind::RentableBot && u.info.web_id == bot_id).map(|u| u.info.index);
        if let Some(index) = index {
            self.open(ctx, index);
        }
    }

    fn skills(&mut self, ctx: &mut Ctx, update: BotSkillListUpdate) {
        let bot_id = update.bot_id;
        self.bot_commands.insert(bot_id, update.skills);
        let open = self.kind == Kind::RentableBot && self.unit.and_then(|i| ctx.state.units.get(i)).is_some_and(|u| u.info.web_id == bot_id);
        if let (true, Some(index)) = (open, self.unit) {
            self.open(ctx, index);
        }
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if self.click_wired(ctx, x, y) {
            return;
        }
        if self.window.is_some() && self.click_minimize(ctx.state, x, y) {
            return;
        }
        let Some(path) = self.window.as_ref().filter(|w| w.accepts(&ctx.state.ui, x, y)).and_then(|w| w.hit(x, y)) else { return };
        if matches!(self.kind, Kind::User | Kind::Own) && path.iter().any(|p| p == "profile_link") {
            if let Some(id) = self.unit.and_then(|i| ctx.state.units.get(i)).map(|u| u.info.web_id) {
                ctx.post(&GetExtendedProfile { user_id: id, open: true });
            }
            self.close(ctx);
            return;
        }
        if matches!(self.kind, Kind::Pet | Kind::OwnPet) && path.iter().any(|p| p == "profile_link") {
            self.pet_profile(ctx);
            self.close(ctx);
            return;
        }
        let Some(button) = crate::widgets::context_menu::buttons::clicked_button(&path).map(str::to_string) else { return };
        match self.kind {
            Kind::Own => self.act_own(ctx, &button),
            Kind::User => {
                if let Some(action) = peer::action(&button) {
                    self.act_peer(ctx, action);
                }
            }
            Kind::RentableBot => {
                if let Some(action) = bot::action(&button) {
                    self.act_bot(ctx, action);
                }
            }
            Kind::Pet | Kind::OwnPet => {
                let disabled = self.window.as_ref().is_some_and(|w| crate::widgets::context_menu::buttons::is_disabled(w, &button));
                if let Some(action) = pet::action(&button).filter(|_| !disabled) {
                    self.act_pet(ctx, action);
                }
            }
            _ => {}
        }
    }

    fn click_minimize(&mut self, state: &mut crate::host::State, x: i32, y: i32) -> bool {
        let shown = if state.menus_minimized { &self.minimized } else { &self.window };
        let Some(path) = shown.as_ref().filter(|w| w.accepts(&state.ui, x, y)).and_then(|w| w.hit(x, y)) else { return state.menus_minimized };
        let toggled = path.iter().any(|name| name == buttons::MINIMIZE);
        let handled = toggled || state.menus_minimized;
        if toggled {
            state.menus_minimized = !state.menus_minimized;
            self.mouse_over = false;
        }
        handled
    }

    fn close(&mut self, ctx: &mut Ctx) {
        self.window = None;
        self.unit = None;
        self.own_mode = own::Mode::Normal;
        self.peer_mode = peer::Mode::Actions;
        if matches!(ctx.state.selected, Some(Target::Unit(_))) {
            ctx.state.selected = None;
        }
    }

    fn remember(&mut self, ctx: &Ctx, r: &mut Reader) {
        let Ok(result) = parse_guest_room_result(r) else { return };
        let current = ctx.state.room.as_ref().map(|v| v.room_id);
        if result.forward || !(result.enter_room || current == Some(result.room.id)) {
            return;
        }
        self.settings = Some(RoomSettings {
            room_id: result.room.id,
            trade_mode: result.room.trade_mode,
            guild_room: result.room.group.as_ref().is_some_and(|g| g.id != 0),
            moderation: result.moderation,
        });
    }
}

impl Module<Client> for AvatarMenu {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "GetGuestRoomResult" => self.remember(ctx, r),
            "Users" if ctx.state.spectator.is_watching() => {}
            "Users" => {
                if let Ok(units) = parse_units(r) {
                    let now = ctx.time() * 1000.0;
                    self.friend_names.arrived(ctx.state, &units, now);
                }
            }
            "UserRemove" => {
                if let Some(index) = r.str().ok().and_then(|s| s.trim().parse().ok()) {
                    self.friend_names.left(index);
                }
            }
            "BotSkillListUpdate" => {
                if let Ok(update) = BotSkillListUpdate::parse(r) {
                    self.skills(ctx, update);
                }
            }
            "PetInfo" | "PetStatusUpdate" | "PetLevelUpdate" => self.pet_packet(ctx, name, r),
            "BotForceOpenContextMenu" => {
                if let Ok(bot_id) = r.int() {
                    self.force_open(ctx, bot_id);
                }
            }
            _ => {}
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if ctx.state.spectator.is_watching() && !matches!(event, Event::RoomEntered { .. }) {
            return;
        }
        match *event {
            Event::Selected(Some(Target::Unit(index))) => {
                self.pet_armed = true;
                self.name_tag = None;
                self.select(ctx, index);
            }
            Event::WiredUserClickHandled(ref response) => self.wired_click(ctx, response),
            Event::Selected(_) | Event::RoomEntered { .. } => {
                self.deferred = None;
                self.hide_wired();
                self.name_tag = None;
                self.hovered = None;
                if matches!(event, Event::RoomEntered { .. }) {
                    self.friend_names.clear();
                }
                self.close(ctx);
            }
            Event::Hover { x, y } => {
                self.hover_unit(ctx, x, y);
                if let Some(w) = self.wired.as_mut() {
                    w.hover(&ctx.state.ui, x as i32, y as i32);
                }
                let shown = if ctx.state.menus_minimized { &mut self.minimized } else { &mut self.window };
                if let Some(w) = shown.as_mut() {
                    self.mouse_over = w.contains(x as i32, y as i32);
                    w.hover(x as i32, y as i32, false);
                    view::paint_states(w);
                }
            }
            Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            Event::Confirmed(ConfirmAction::ReplenishRespect) => replenish::confirmed(ctx),
            Event::Confirmed(ConfirmAction::CompostPlant(pet_id)) => pet_menu::compost(ctx, pet_id),
            Event::PetUpdateRequested { .. } => self.pet_armed = false,
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let now = ctx.time() * 1000.0;
        self.friend_names.draw(ctx.state, frame, now);
        self.draw_name(ctx, frame);
        self.draw_wired(ctx, frame);
        if self.unit.is_some_and(|i| ctx.state.units.get(i).is_none()) {
            self.close(ctx);
            return;
        }
        let state = &mut *ctx.state;
        let (Some(window), Some(index), Some(boot)) = (self.window.as_mut(), self.unit, state.boot.as_ref()) else { return };
        let window = match state.menus_minimized {
            true => self.minimized.get_or_insert_with(|| Window::new(boot.content.ui.minimized_menu.root.clone()).in_context(Context::Widgets)),
            false => window,
        };
        if state.units.get(index).is_none() {
            return;
        }
        if !self.mouse_over
            && let Some((rect, location)) = locate::unit(state, index)
        {
            let b = window.root.rect;
            let anchor = &mut self.anchors[usize::from(self.kind != Kind::Own)];
            let clearance = if matches!(self.kind, Kind::Pet | Kind::OwnPet) { name::PET_OFFSET } else { AVATAR_OFFSET };
            let (x, y) = anchor.place(rect, location, (b.w, b.h), clearance);
            window.origin = (x - b.x, y - b.y);
        }
        let signs = !state.menus_minimized && self.kind == Kind::Own && self.own_mode == own::Mode::Signs;
        if signs {
            for (quad, name) in self.sign_icons.iter_mut().zip(SIGN_ICONS) {
                let ui = &boot.content.ui;
                let (Some(tex), Some(node)) = (state.assets.image(name, || ui.url(name)), window.root.find(name)) else { continue };
                let (x, y) = ((node.rect.w - tex.w as i32) / 2, (node.rect.h - tex.h as i32) / 2);
                *quad = Some(render::Quad::sprite(tex, x as f32, y as f32, false));
            }
        }
        let icons: [(&str, &[render::Quad]); SIGN_ICONS.len()] = std::array::from_fn(|i| (SIGN_ICONS[i], self.sign_icons[i].as_slice()));
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(if signs { &icons[..] } else { &[] })
            .window(window, &mut state.ui);
    }
}
