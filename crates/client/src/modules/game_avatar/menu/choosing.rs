use proto::messages::{
    AmbassadorAlert, AssignRights, BanUserWithDuration, BotSkillListUpdate, GetExtendedProfile, IgnoreUser, KickUser, MuteUser,
    OpenTrading, PassCarryItem, RemoveRights, RespectUser, SetRelationshipStatus, UnignoreUser, UnmuteUser,
};
use ui::window::Window;

use super::bot;
use super::info::{self, ROOM_CONTROLLER};
use super::own;
use super::peer::{self, Action};
use super::pet;
use super::replenish;
use super::subject::flag;
use super::view;
use super::{AvatarMenu, Kind};
use crate::additions::{AdditionUse, MenuAdditions};
use crate::host::{Ctx, Event};
use crate::session::notification::HelpRequest;
use crate::widgets::context_menu::buttons;
use crate::wired::access::inspect_unit_link;

pub(super) const MAX_HAND_ITEM: u32 = 999_999;
const WIRED_INSPECT: &str = "wired_inspect";

impl AvatarMenu {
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

    pub(super) fn skills(&mut self, ctx: &mut Ctx, update: BotSkillListUpdate) {
        let bot_id = update.bot_id;
        self.bot_commands.insert(bot_id, update.skills);
        let open =
            self.kind == Kind::RentableBot && self.unit.and_then(|i| ctx.state.units.get(i)).is_some_and(|u| u.info.web_id == bot_id);
        if let (true, Some(index)) = (open, self.unit) {
            self.open(ctx, index);
        }
    }

    pub(super) fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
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
        if let Some(entry) = MenuAdditions::entry(&button) {
            ctx.emit(Event::Addition(AdditionUse::MenuEntry(entry)));
            return self.close(ctx);
        }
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
        let Some(path) = shown.as_ref().filter(|w| w.accepts(&state.ui, x, y)).and_then(|w| w.hit(x, y)) else {
            return state.menus_minimized;
        };
        let toggled = path.iter().any(|name| name == buttons::MINIMIZE);
        let handled = toggled || state.menus_minimized;
        if toggled {
            state.menus_minimized = !state.menus_minimized;
            self.mouse_over = false;
        }
        handled
    }
}
