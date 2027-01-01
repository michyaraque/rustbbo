mod blocked;
mod bot;
mod choosing;
mod friends;
mod info;
mod name;
mod own;
mod peer;
mod pet;
mod pet_menu;
mod replenish;
mod subject;
mod tag;
#[cfg(test)]
mod tests;
mod view;
mod views;
mod wired;
mod wired_buttons;

use ahash::AHashMap;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{BotSkill, BotSkillListUpdate, UnitKind, parse_guest_room_result, parse_units};
use proto::wire::Reader;
use ui::window::{Context, Window};

pub use self::own::MAX_SIGN;
use self::anchor::{AVATAR_OFFSET, Anchor};
use self::blocked::DisplayName;
use crate::content::localization::Params;
use crate::engine::pick::Target;
use crate::host::{Client, ConfirmAction, Ctx, Event, Frame, ToolbarIcon};
use crate::additions::{AdditionUse, MenuAdditions, MenuOwner};
pub use self::info::AvatarInfo;
pub use self::subject::{RoomSettings, peer_info};
use crate::widgets::context_menu::anchor;
use crate::widgets::context_menu::buttons;
use crate::widgets::context_menu::locate;
use crate::windows::{WindowPainter, text_width};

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
    Pet,
    OwnPet,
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
    wait: wired::Wait,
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
    const MANIFEST: Manifest = Manifest::new("game_avatar_menu")
        .views(views::VIEWS)
        .describe("Avatar context menus for the own user and other users")
        .deps(&["game_avatar"])
        .packets(&[
            "GetGuestRoomResult",
            "Users",
            "UserRemove",
            "BotSkillListUpdate",
            "BotForceOpenContextMenu",
            "PetInfo",
            "PetStatusUpdate",
            "PetLevelUpdate",
        ])
        .layer(90);
}

impl AvatarMenu {
    fn select(&mut self, ctx: &mut Ctx, index: i32) {
        self.wait = wired::Wait::default();
        self.hide_wired();
        if self.is_user_menu_of(index) {
            return self.dismiss();
        }
        if ctx.state.units.get(index).is_some_and(|u| u.info.kind != UnitKind::Pet) {
            self.open_or_wait(ctx, index);
        }
    }

    fn is_user_menu_of(&self, index: i32) -> bool {
        self.window.is_some() && self.unit == Some(index) && matches!(self.kind, Kind::Own | Kind::User)
    }

    fn open_or_wait(&mut self, ctx: &mut Ctx, index: i32) {
        if !ctx.state.wired_environment.has_click_user_wired {
            return self.open(ctx, index);
        }
        self.window = None;
        self.unit = None;
        self.name_tag = None;
        if let Some(response) = self.wait.start(index) {
            self.answer(ctx, &response);
        }
    }

    fn clearance(&self) -> i32 {
        if matches!(self.kind, Kind::Pet | Kind::OwnPet) { name::PET_OFFSET } else { AVATAR_OFFSET }
    }
    fn open(&mut self, ctx: &mut Ctx, index: i32) {
        let own = ctx.state.me.as_ref().map(|m| m.id);
        if ctx.state.units.get(index).is_none() {
            return;
        }
        if ctx.state.is_playing_game() {
            return self.close(ctx);
        }
        let Some(unit) = ctx.state.units.get(index) else { return };
        if unit.info.kind == UnitKind::Pet {
            return self.open_pet(ctx, index);
        }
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
            self.info = subject::peer_info(ctx.state, index).unwrap_or_default();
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
            (None, None) => view::show_buttons(window, &shown),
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
            label.caption = self.respect_caption.fill_param("count", &respect.to_string());
        }
        let is_first = match self.kind {
            Kind::Own => self.own_mode == own::Mode::Normal,
            Kind::User => self.peer_mode == peer::Mode::Actions,
            _ => true,
        };
        if let Some((index, list)) = self.unit.filter(|_| is_first).zip(window.node_mut(buttons::BUTTONS)) {
            ctx.state.additions.menu.write(MenuOwner::Unit(index), list);
        } else if let Some(list) = window.node_mut(buttons::BUTTONS) {
            MenuAdditions::remove(list);
        }
        window.arrange();
        view::fit(window, self.gap);
        view::paint_states(window);
    }

    fn force_open(&mut self, ctx: &mut Ctx, bot_id: i32) {
        let index =
            ctx.state.units.map.values().find(|u| u.info.kind == UnitKind::RentableBot && u.info.web_id == bot_id).map(|u| u.info.index);
        if let Some(index) = index {
            self.open(ctx, index);
        }
    }

    fn dismiss(&mut self) {
        self.window = None;
        self.unit = None;
        self.own_mode = own::Mode::Normal;
        self.peer_mode = peer::Mode::Actions;
    }

    fn close(&mut self, ctx: &mut Ctx) {
        self.dismiss();
        if matches!(ctx.state.selected, Some(Target::Unit(_))) {
            ctx.state.selected = None;
        }
    }

    fn remember(ctx: &mut Ctx, r: &mut Reader) {
        let Ok(result) = parse_guest_room_result(r) else { return };
        let current = ctx.state.room.as_ref().map(|v| v.room_id);
        if result.forward || !(result.enter_room || current == Some(result.room.id)) {
            return;
        }
        ctx.state.room_settings = Some(RoomSettings {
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
            "GetGuestRoomResult" => Self::remember(ctx, r),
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
        if ctx.state.spectator.is_watching() && !matches!(event, Event::RoomEntered { .. } | Event::RoomLeft) {
            return;
        }
        match *event {
            Event::Selected(Some(Target::Unit(index))) => {
                self.pet_armed = true;
                self.name_tag = None;
                self.select(ctx, index);
            }
            Event::Toolbar(ToolbarIcon::MeMenu) => self.me_icon_clicked(ctx),
            Event::Addition(AdditionUse::MenuChanged(MenuOwner::Unit(index))) if self.unit == Some(index) => self.configure(ctx),
            Event::WiredUserClickHandled(ref response) => self.wired_click(ctx, response),
            Event::Selected(_) | Event::RoomEntered { .. } | Event::RoomLeft => {
                self.wait = wired::Wait::default();
                self.hide_wired();
                self.name_tag = None;
                self.hovered = None;
                if !matches!(event, Event::Selected(_)) {
                    self.friend_names.clear();
                }
                self.close(ctx);
            }
            Event::Hover { x, y } => {
                self.hover_unit(ctx, x, y);
                if let Some(w) = self.wired.as_mut() {
                    w.hover(&ctx.state.ui, x as i32, y as i32);
                }
                let shown = if ctx.state.menus_minimized { &self.minimized } else { &self.window };
                if let Some(w) = shown {
                    self.mouse_over = w.contains(x as i32, y as i32);
                }
            }
            Event::PointerLeft => self.point_at(ctx, None),
            Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            Event::Confirmed(ConfirmAction::ReplenishRespect) => replenish::confirmed(ctx),
            Event::Confirmed(ConfirmAction::CompostPlant(pet_id)) => pet_menu::compost(ctx, pet_id),
            Event::PetUpdateRequested { .. } => self.pet_armed = false,
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _: f32) {
        self.follow_hovered(ctx);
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
        let clearance = self.clearance();
        let state = &mut *ctx.state;
        let (Some(window), Some(index), Some(boot)) = (self.window.as_mut(), self.unit, state.boot.as_ref()) else { return };
        let window = match state.menus_minimized {
            true => {
                self.minimized.get_or_insert_with(|| Window::new(boot.content.ui.minimized_menu.root.clone()).in_context(Context::Widgets))
            }
            false => {
                buttons::place_arrows(window, |label| text_width(&boot.content.ui, &mut state.text, label));
                window
            }
        };
        if state.units.get(index).is_none() {
            return;
        }
        if !self.mouse_over
            && let Some((rect, location)) = locate::unit(state, index)
        {
            let b = window.root.rect;
            let anchor = &mut self.anchors[usize::from(self.kind != Kind::Own)];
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
            .dressed_when_lit(view::paint_states)
            .window(window, &mut state.ui);
    }
}
