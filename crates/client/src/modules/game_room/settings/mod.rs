mod confirm;
mod control;
mod form;
mod handlers;
mod info;
mod room;
mod save;
mod editor;
mod users;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    NavigatorSettings, PerkAllowances, RoomEntryInfo, RoomSettingsData, RoomSettingsSaveError, RoomUser, RoomUsers, parse_flat_categories,
    parse_guest_room_result,
};
use proto::wire::Reader;
use ui::window::Window;

use self::confirm::Confirm;
use self::info::{EMBED_SOURCE, InfoView};
use self::room::Navigation;
use self::save::Field;
use self::editor::{Editor, FILTER};
use crate::imaging::room_thumbnail::CAMERA_PERK;
use crate::windows::dropdown::DropPopup;
use crate::host::{Client, Ctx, Event, Focus, Frame};
use crate::windows::WindowPainter;

const NAME: &str = "game_room_settings";
const CARET: &str = "caret";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Focused {
    Field(Field),
    Filter,
}

impl Focused {
    fn input(self) -> &'static str {
        match self {
            Self::Field(f) => f.input(),
            Self::Filter => FILTER,
        }
    }
}

#[derive(Default)]
pub struct RoomSettings {
    nav: Navigation,
    info: Option<InfoView>,
    editor: Option<Editor>,
    flat_id: i32,
    group_id: i32,
    confirm: Option<Confirm>,
    popup: Option<DropPopup>,
    focused: Option<Focused>,
    drag: Option<(ui::window::WindowId, i32, i32)>,
    typed: Option<(Focused, String)>,
    thumbnails: bool,
    raid_protection: bool,
    embed_expanded: bool,
}

impl ModuleDef<Client> for RoomSettings {
    const MANIFEST: Manifest = Manifest::new(NAME).views(views::VIEWS)
        .describe("In-room room info and the room settings window")
        .autoload(39)
        .packets(&[
            "UserObject",
            "UserFlatCats",
            "NavigatorSettings",
            "RoomEntryInfo",
            "GetGuestRoomResult",
            "RoomInfoUpdated",
            "RoomRating",
            "Favourites",
            "FavouriteChanged",
            "MuteAllInRoom",
            "RoomSettingsData",
            "RoomSettingsSaveError",
            "RoomSettingsSaved",
            "FlatControllers",
            "FlatControllerAdded",
            "FlatControllerRemoved",
            "BannedUsersFromRoom",
            "UserUnbannedFromRoom",
            "PerkAllowances",
        ])
        .layer(121);
}

pub use self::save::visitor_options;

impl RoomSettings {
    fn windows_mut(&mut self) -> impl Iterator<Item = &mut Window> {
        let info = self.info.as_mut().map(|i| &mut i.window);
        let editor = self.editor.as_mut().map(|e| &mut e.form.window);
        let confirm = self.confirm.as_mut().map(|c| &mut c.window);
        let popup = self.popup.as_mut().map(|p| &mut p.window);
        info.into_iter().chain(editor).chain(confirm).chain(popup)
    }

    fn close_settings(&mut self) {
        self.flat_id = 0;
        self.group_id = 0;
        self.editor = None;
        self.confirm = None;
        self.popup = None;
        self.focused = None;
    }

    fn on_room_change(&mut self) {
        self.info = None;
        self.close_settings();
    }
}

fn show_caret(window: &mut Window, focus: Option<&Focus>) {
    let caret = if focus.is_some_and(|focus| focus.is(NAME, EMBED_SOURCE)) { "true" } else { "false" };
    if let Some(source) = window.node_mut(EMBED_SOURCE).filter(|source| source.var(CARET) != Some(caret)) {
        source.vars.insert(CARET.into(), caret.into());
    }
}

impl Module<Client> for RoomSettings {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "UserObject" => ctx.send("GetUserFlatCats", |_| {}),
            "PerkAllowances" => self.thumbnails = PerkAllowances::parse(r).is_ok_and(|perks| perks.is_allowed(CAMERA_PERK)),
            "UserFlatCats" => self.nav.categories = parse_flat_categories(r).unwrap_or_default(),
            "NavigatorSettings" => {
                if let Ok(s) = NavigatorSettings::parse(r) {
                    self.nav.home_room = s.home_room;
                    self.reload_info(ctx);
                }
            }
            "RoomEntryInfo" => {
                if let Ok(entry) = RoomEntryInfo::parse(r) {
                    self.nav.entered = None;
                    self.nav.owner = entry.owner;
                    self.nav.entering = entry.room_id;
                    self.on_room_change();
                }
            }
            "GetGuestRoomResult" => {
                if let Ok(result) = parse_guest_room_result(r) {
                    let current = self.nav.entered.as_ref().is_some_and(|e| e.room.id == result.room.id);
                    if result.enter_room || current || result.room.id == self.nav.entering {
                        self.nav.entered = Some(result);
                        self.reload_info(ctx);
                    }
                }
            }
            "RoomInfoUpdated" => {
                if let Ok(flat) = r.int() {
                    ctx.send("GetGuestRoom", |w| {
                        w.int(flat).int(0).int(0);
                    });
                }
            }
            "RoomRating" => {
                if let (Ok(rating), Ok(can_rate)) = (r.int(), r.bool()) {
                    (self.nav.rating, self.nav.can_rate) = (rating, can_rate);
                }
            }
            "Favourites" => {
                self.nav.favourites_limit = r.int().unwrap_or(0);
                let count = r.int().unwrap_or(0).max(0);
                self.nav.favourites = (0..count).filter_map(|_| r.int().ok()).collect();
            }
            "FavouriteChanged" => {
                if let (Ok(flat), Ok(added)) = (r.int(), r.bool()) {
                    self.nav.favourites.retain(|f| *f != flat);
                    if added {
                        self.nav.favourites.push(flat);
                    }
                    self.reload_info(ctx);
                }
            }
            "MuteAllInRoom" => {
                if let (Ok(muted), Some(entered)) = (r.bool(), self.nav.entered.as_mut()) {
                    entered.all_muted = muted;
                    self.reload_info(ctx);
                }
            }
            "RoomSettingsData" => {
                if let Ok(data) = RoomSettingsData::parse(r) {
                    self.on_settings(ctx, data);
                }
            }
            "RoomSettingsSaveError" => {
                if let Ok(error) = RoomSettingsSaveError::parse(r) {
                    self.on_save_error(ctx, error);
                }
            }
            "FlatControllers" => {
                if let Ok(list) = RoomUsers::parse(r) {
                    self.on_controllers(ctx, list.room_id, |l| l.add_controllers(list.users));
                }
            }
            "FlatControllerAdded" => {
                if let (Ok(flat), Ok(user)) = (r.int(), RoomUser::parse(r)) {
                    self.on_controllers(ctx, flat, |l| l.set_controller(user, true));
                }
            }
            "FlatControllerRemoved" => {
                if let (Ok(flat), Ok(id)) = (r.int(), r.int()) {
                    let user = RoomUser { id, name: String::new() };
                    self.on_controllers(ctx, flat, |l| l.set_controller(user, false));
                }
            }
            "BannedUsersFromRoom" => {
                if let Ok(list) = RoomUsers::parse(r) {
                    self.on_banned(ctx, list.room_id, |l| l.set_banned(list.users));
                }
            }
            "UserUnbannedFromRoom" => {
                if let (Ok(flat), Ok(id)) = (r.int(), r.int()) {
                    self.on_banned(ctx, flat, |l| l.unban(id));
                }
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        self.track_focus(ctx);
        if self.info.is_none() {
            ctx.state.focus.take_if(|focus| focus.is(NAME, EMBED_SOURCE));
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::ToggleRoomInfo => self.toggle_info(ctx),
            Event::RaidProtectionAvailable(available) => self.set_raid_protection(ctx, available),
            Event::EditRoomSettings { flat_id, group_id } => self.start_edit(ctx, flat_id, group_id),
            Event::RoomSessionStarted { .. } => self.on_room_change(),
            Event::RoomLeft => {
                self.nav.leave();
                self.on_room_change();
            }
            Event::Press { x, y } => self.press(ctx, x as i32, y as i32),
            Event::Release { .. } => self.drag = None,
            Event::Hover { x, y } => self.hover(x as i32, y as i32),
            Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            Event::Wheel { steps, x, y } => {
                if let Some(editor) = self.editor.as_mut() {
                    editor.form.window.scroll_at(x as i32, y as i32, -steps * control::WHEEL_STEP);
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        self.show_typing(ctx);
        if let Some(info) = self.info.as_mut() {
            info.badge.load(ctx, &mut info.window.root);
            show_caret(&mut info.window, ctx.state.focus.as_ref());
        }
        let state = &mut *ctx.state;
        let mut painter = WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay);
        for window in self.windows_mut() {
            painter.window(window, &mut state.ui);
        }
    }
}
