use crate::context_anchor as anchor;
mod bot;
mod info;
mod name;
mod own;
mod peer;
mod replenish;
mod view;

use ahash::AHashMap;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    BotSkill, BotSkillListUpdate,
    AmbassadorAlert, AssignRights, BanUserWithDuration, GetExtendedProfile, IgnoreUser, KickUser, MuteUser, OpenTrading, PassCarryItem,
    RemoveRights, RespectUser, SetRelationshipStatus, UnignoreUser, UnitKind, UnmuteUser, parse_guest_room_result,
};
use proto::wire::Reader;
use ui::window::Window;

use self::anchor::{AVATAR_OFFSET, Anchor, ObjectRect};
use self::info::{AvatarInfo, Peer, ROOM_CONTROLLER, RoomContext};
use self::peer::{Action, Flags};
use crate::engine::pick::Target;
use crate::host::{Client, ConfirmAction, Ctx, Event, Frame};
use crate::notification::HelpRequest;
use crate::windows::WindowPainter;

const MAX_HAND_ITEM: u32 = 999_999;
const SIGN_ICONS: [&str; 7] =
    ["sign_icon_heart", "sign_icon_skull", "sign_icon_13", "sign_icon_14", "sign_icon_15", "sign_icon_16", "sign_icon_17"];
const MODERATOR: i32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Kind {
    #[default]
    Own,
    User,
    Bot,
    RentableBot,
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
    hovered: Option<i32>,
}

impl ModuleDef<Client> for AvatarMenu {
    const MANIFEST: Manifest = Manifest::new("game_avatar_menu")
        .describe("Avatar context menus for the own user and other users")
        .deps(&["game_avatar"])
        .packets(&["GetGuestRoomResult", "BotSkillListUpdate", "BotForceOpenContextMenu"])
        .layer(90);
}

fn locate(state: &crate::host::State, view: &crate::modules::game_room::RoomView, index: i32) -> Option<(ObjectRect, (f64, f64))> {
    let unit = state.units.get(index)?;
    let (sx, sy, _) = view.screen(unit.motion.position())?;
    let bounds = unit.bounds?;
    let center = state.screen.center();
    let zoom = state.screen.room_scale as f64;
    let location = (center[0] as f64 + sx * zoom, center[1] as f64 + sy * zoom);
    Some((ObjectRect { top: location.1 + bounds.top as f64 * zoom, height: bounds.height() as f64 * zoom }, location))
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
            my_level: room.map_or(0, |r| r.rights.controller),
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
        let peer = Peer {
            target_level: unit.flat_control,
            is_friend,
            is_ignored: social.is_ignored(id),
            is_blocked: false,
            can_be_asked_as_friend: social.can_ask_for_friend(id, is_friend),
            respect_left: me.map_or(0, |m| m.respect_left),
            respect_replenishes_left: me.map_or(0, |m| m.respect_replenishes_left),
            system_shutdown: false,
        };
        Some(AvatarInfo::peer(self.room_context(ctx), peer))
    }

    fn flags(&self, ctx: &Ctx) -> Flags {
        let me = ctx.state.me.as_ref();
        let own_carry = me
            .and_then(|m| ctx.state.units.map.values().find(|u| u.info.web_id == m.id && u.info.kind == UnitKind::User))
            .and_then(|u| u.carry)
            .is_some_and(|(item, _)| item > 0 && item < MAX_HAND_ITEM);
        Flags {
            report: flag(ctx, "infostand.report.show"),
            account_safety_locked: me.is_some_and(|m| m.account_safety_locked),
            citizenship: flag(ctx, "talent.track.citizenship.enabled"),
            pass_hand_item: flag(ctx, "handitem.give.enabled") && own_carry,
            relationships: flag(ctx, "relationship.status.enabled"),
            ambassador: me.is_some_and(|m| m.ambassador),
            wired_inspect: false,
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
            effect_on: false,
            effect: unit.map_or(0, |u| u.effect.id),
            posture_stand: posture == "std",
            swim_posture: posture == "swim",
            can_stand_up: unit.is_some_and(|u| u.can_stand_up),
            dancing: unit.is_some_and(|u| u.dance.is_some()),
            name_change: me.is_some_and(|m| m.name_change_allowed),
            controller: room.map_or(0, |r| r.rights.controller),
            owner: room.is_some_and(|r| r.rights.owner),
            carry: unit.and_then(|u| u.carry).map_or(0, |(item, _)| item),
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
        let waits = ctx.state.wired_environment.has_click_user_wired
            && ctx.state.units.get(index).is_some_and(|u| matches!(u.info.kind, UnitKind::User | UnitKind::RentableBot));
        if !waits {
            return self.open(ctx, index);
        }
        self.window = None;
        self.unit = None;
        self.deferred = Some(index);
    }

    fn open(&mut self, ctx: &mut Ctx, index: i32) {
        let own = ctx.state.me.as_ref().map(|m| m.id);
        let Some(unit) = ctx.state.units.get(index) else { return };
        self.kind = match unit.info.kind {
            _ if Some(unit.info.web_id) == own => Kind::Own,
            UnitKind::User => Kind::User,
            UnitKind::RentableBot => Kind::RentableBot,
            _ => Kind::Bot,
        };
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
        }
        self.configure(ctx);
    }

    fn configure(&mut self, ctx: &Ctx) {
        let flags = self.flags(ctx);
        let own_buttons = (self.kind == Kind::Own).then(|| own::buttons(self.own_mode, &self.own_viewer(ctx)));
        let Some(window) = self.window.as_mut() else { return };
        let unit = self.unit.and_then(|i| ctx.state.units.get(i));
        let name = unit.map(|u| u.info.name.clone()).unwrap_or_default();
        window.caption("name", name);
        let shown = match self.kind {
            Kind::User => peer::buttons(self.peer_mode, &self.info, flags),
            Kind::Bot => Vec::new(),
            Kind::RentableBot => {
                let skills = unit.and_then(|u| u.info.rentable.as_ref()).map(|b| b.skills.as_slice()).unwrap_or_default();
                let viewer = bot::Viewer {
                    room_owner: ctx.state.room.as_ref().is_some_and(|r| r.rights.owner),
                    any_room_controller: ctx.state.me.as_ref().is_some_and(|m| m.security_level >= MODERATOR),
                };
                bot::buttons(skills, viewer)
            }
            Kind::Own => Vec::new(),
        };
        match &own_buttons {
            Some(own) => view::apply_buttons(window, own),
            None => view::show_buttons(window, &shown, self.kind == Kind::User),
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
        let respect = if self.kind == Kind::User { self.info.respect_left } else { ctx.state.me.as_ref().map_or(0, |m| m.respect_left) };
        if let Some(label) = window.node_mut("respect").and_then(|n| n.find_mut("label")) {
            label.caption = self.respect_caption.replace("%count%", &respect.to_string());
        }
        window.arrange();
        view::fit(window, self.gap);
        view::paint_states(window);
    }

    fn act_own(&mut self, ctx: &mut Ctx, button: &str) {
        let Some(window) = self.window.as_ref() else { return };
        if view::is_disabled(window, button) {
            return;
        }
        let vip = ctx.state.me.as_ref().is_some_and(|m| m.has_vip());
        if view::shows_vip_icon(window, button) && !vip {
            ctx.emit(Event::ClientLink(own::CLUB_CENTER_LINK.into()));
            return;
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
            Action::WiredInspect => {}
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
            bot::Action::Configure(skill) => ctx.send("GetBotCommandConfigurationData", |w| {
                w.int(id).int(skill);
            }),
            bot::Action::Tour => {
                ctx.emit(Event::ClientLink(bot::tour_link().into()));
                command(ctx, bot::NUX_TAKE_TOUR, "");
            }
            bot::Action::Link(link) => ctx.emit(Event::ClientLink(link)),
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
        let Some(path) = self.window.as_ref().and_then(|w| w.hit(x, y)) else { return };
        if matches!(self.kind, Kind::User | Kind::Own) && path.iter().any(|p| p == "profile_link") {
            if let Some(id) = self.unit.and_then(|i| ctx.state.units.get(i)).map(|u| u.info.web_id) {
                ctx.post(&GetExtendedProfile { user_id: id, open: true });
            }
            self.close(ctx);
            return;
        }
        let Some(button) = view::clicked_button(&path) else { return };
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
            _ => {}
        }
    }

    fn hover_unit(&mut self, ctx: &mut Ctx, x: f32, y: f32) {
        let picked = match ctx.state.over_ui(x, y) {
            true => None,
            false => match crate::modules::game_room::picked_at(ctx.state, x, y) {
                Some(Target::Unit(index)) => Some(index),
                _ => None,
            },
        };
        if picked == self.hovered {
            return;
        }
        if self.window.is_none() && self.name_tag.as_ref().is_some_and(|t| Some(t.index) == self.hovered) {
            self.name_tag = None;
        }
        self.hovered = picked;
        if let Some(index) = picked.filter(|_| self.window.is_none()) {
            self.show_name(ctx, index);
        }
    }

    fn show_name(&mut self, ctx: &mut Ctx, index: i32) {
        if self.name_tag.as_ref().is_some_and(|t| t.index == index) {
            return;
        }
        self.name_tag = None;
        let now = ctx.time() * 1000.0;
        let state = &mut *ctx.state;
        let (Some(unit), Some(boot)) = (state.units.get(index), state.boot.as_ref()) else { return };
        let own = unit.info.kind == UnitKind::User && state.me.as_ref().is_some_and(|m| m.id == unit.info.web_id);
        let relationship = match unit.info.kind {
            UnitKind::User => state.friends.get(&unit.info.web_id).map_or(0, |f| i32::from(f.relationship_status)),
            _ => 0,
        };
        let shown = name::Shown { index, name: &unit.info.name, kind: unit.info.kind, own, relationship };
        let mut tag = name::NameTag::new(&boot.content.ui.avatar_info.root, shown, now);
        let before = name::name_width(&tag.window);
        crate::windows::autosize(&mut tag.window, &boot.content.ui, &mut state.text);
        name::fit(&mut tag.window, before);
        tag.window.arrange();
        self.name_tag = Some(tag);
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

impl AvatarMenu {
    fn draw_name(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let now = ctx.time() * 1000.0;
        let state = &mut *ctx.state;
        let (Some(view), Some(boot)) = (state.room.as_ref(), state.boot.as_ref()) else {
            self.name_tag = None;
            return;
        };
        let Some(tag) = self.name_tag.as_mut() else { return };
        let blend = tag.blend(now);
        let Some((rect, location)) = locate(state, view, tag.index).filter(|_| blend > 0.0 && self.window.is_none()) else {
            self.name_tag = None;
            return;
        };
        let b = tag.window.root.rect;
        let (x, y) = tag.anchor.place(rect, location, (b.w, b.h), tag.clearance);
        tag.window.origin = (x - b.x, y - b.y);
        let start = frame.overlay.quads.len();
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).passive(&tag.window, &mut state.ui);
        for q in &mut frame.overlay.quads[start..] {
            q.opacity *= blend as f32;
        }
    }
}

impl Module<Client> for AvatarMenu {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "GetGuestRoomResult" => self.remember(ctx, r),
            "BotSkillListUpdate" => {
                if let Ok(update) = BotSkillListUpdate::parse(r) {
                    self.skills(ctx, update);
                }
            }
            "BotForceOpenContextMenu" => {
                if let Ok(bot_id) = r.int() {
                    self.force_open(ctx, bot_id);
                }
            }
            _ => {}
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::Selected(Some(Target::Unit(index))) => {
                self.name_tag = None;
                self.select(ctx, index);
            }
            Event::WiredUserClickHandled { index, open_menu: true } if self.deferred == Some(index) => {
                self.deferred = None;
                self.open(ctx, index);
            }
            Event::Selected(_) | Event::RoomEntered { .. } => {
                self.deferred = None;
                self.name_tag = None;
                self.hovered = None;
                self.close(ctx);
            }
            Event::Hover { x, y } => {
                self.hover_unit(ctx, x, y);
                if let Some(w) = self.window.as_mut() {
                    self.mouse_over = w.contains(x as i32, y as i32);
                    w.hover(x as i32, y as i32, false);
                    view::paint_states(w);
                }
            }
            Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            Event::Confirmed(ConfirmAction::ReplenishRespect) => replenish::confirmed(ctx),
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.draw_name(ctx, frame);
        if self.unit.is_some_and(|i| ctx.state.units.get(i).is_none()) {
            self.close(ctx);
            return;
        }
        let state = &mut *ctx.state;
        let (Some(window), Some(index), Some(view), Some(boot)) =
            (self.window.as_mut(), self.unit, state.room.as_ref(), state.boot.as_ref())
        else {
            return;
        };
        if state.units.get(index).is_none() {
            return;
        }
        if !self.mouse_over
            && let Some((rect, location)) = locate(state, view, index)
        {
            let b = window.root.rect;
            let anchor = &mut self.anchors[usize::from(self.kind != Kind::Own)];
            let (x, y) = anchor.place(rect, location, (b.w, b.h), AVATAR_OFFSET);
            window.origin = (x - b.x, y - b.y);
        }
        let signs = self.kind == Kind::Own && self.own_mode == own::Mode::Signs;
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
