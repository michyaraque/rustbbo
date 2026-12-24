macro_rules! menu_env {
    ($s:ident, $ctx:expr) => {
        Env::new($ctx, $s.zone.clone())
    };
}

mod bubbles;
mod chests;
mod delivery;
mod env;
mod holder;
mod inspection;
mod link;
mod logs;
mod monitor;
mod navigation;
mod overview;
mod owners;
mod paged;
mod picker;
mod preferences;
mod preview;
mod search;
mod secondary;
mod secondary_draw;
mod settings;
mod transaction_details;
mod transactions;
mod view;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    MENU_ERROR_OBJECT_NOT_FOUND, MENU_ERROR_RATE_LIMITED, WiredObjectInspection, WiredRoomSettings, WiredRoomStats,
    WiredTransactionDetails, WiredTransactionLogList, WiredVariablesDiffs, parse_all_variable_holders, parse_wired_error_logs,
};
use proto::wire::Reader;

use self::env::notify;
use self::view::View;
use super::variables::SyncRequest;
use crate::engine::pick::Target;
use crate::host::{Alert, AlertKind, Client, ConfirmAction, Ctx, Event, Frame, LockedWindow, ToolbarIcon};

pub use self::env::{Env, disable, set_caption, set_visible};
pub use self::link::MenuLink;
pub use self::transactions::PAGE_SIZE as TRANSACTION_PAGE_SIZE;

const NAME: &str = "game_wired_menu";
const NOTIFICATION_ICON: &str = "icon_wired_notification_png";
const ERROR_ICON: &str = "icon_wired_error_png";

const KEY_F: i32 = 70;

pub struct WiredMenu {
    view: Option<View>,
    zone: jiff::tz::TimeZone,
    play_test: bool,
    style: crate::modules::game_wired::style::Preference,
    logs: logs::RoomLogs,
    owners: owners::VariableOwners,
    transactions: transactions::TransactionLogs,
    transaction_details: transaction_details::TransactionDetails,
    reading: crate::windows::reading::Reading,
    holder: Option<holder::HolderView>,
    holder_preview: preview::Previewer,
    pending_owners: Option<proto::messages::VariableOwnersPage>,
    pending_holder: Option<proto::messages::PermanentVariables>,
    menu: Option<(secondary::Win, crate::windows::dropdown::DropPopup)>,
    field: Option<secondary::Field>,
    editing: Option<secondary::Win>,
    drag: Option<(secondary::Win, i32, i32)>,
    bubbles: bubbles::Bubbles,
}

impl Default for WiredMenu {
    fn default() -> Self {
        Self {
            view: None,
            zone: jiff::tz::TimeZone::system(),
            play_test: false,
            style: Default::default(),
            logs: logs::RoomLogs::default(),
            owners: owners::VariableOwners::default(),
            transactions: transactions::TransactionLogs::default(),
            transaction_details: transaction_details::TransactionDetails::default(),
            reading: Default::default(),
            holder: None,
            holder_preview: preview::Previewer::default(),
            pending_owners: None,
            pending_holder: None,
            menu: None,
            field: None,
            editing: None,
            drag: None,
            bubbles: bubbles::Bubbles::default(),
        }
    }
}

impl ModuleDef<Client> for WiredMenu {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Wired creator tools window")
        .deps(&["game_wired"])
        .autoload(46)
        .layer(151)
        .packets(&[
            "WiredPermissions",
            "AccountPreferences",
            "YouAreController",
            "WiredMenuError",
            "WiredRoomStats",
            "WiredErrorLogs",
            "WiredRoomSettings",
            "WiredVariablesForObject",
            "WiredAllVariableHolders",
            "WiredAllVariablesHash",
            "WiredAllVariablesDiffs",
            "WiredTransactionLogList",
            "WiredTransactionLogDetails",
            "WiredRoomLogs",
            "WiredUserVariablesList",
            "WiredUserPermanentVariables",
            "WiredSetUserPermanentVariableResult",
        ]);
}

impl WiredMenu {
    fn enabled(env: &Env) -> bool {
        env.flag("wired.menu.enabled")
    }

    fn may_open(env: &Env) -> bool {
        (Self::enabled(env) && env.read) || env.ctx.state.unlocked_windows.contains(LockedWindow::WiredMenu)
    }
}

impl Module<Client> for WiredMenu {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        let now = ctx.time() * 1000.0;
        match name {
            "WiredPermissions" => {
                let (Ok(_), Ok(can_read)) = (r.bool(), r.bool()) else { return };
                self.permissions(ctx, can_read);
            }
            "AccountPreferences" => {
                if let Ok(p) = proto::messages::parse_account_preferences(r) {
                    self.play_test = p.wired.play_test;
                    self.set_ui_style(ctx, &p.wired.ui_style);
                }
            }
            "YouAreController" => {
                if ctx.state.room.is_some() && self.play_test {
                    let mut env = menu_env!(self, ctx);
                    let text = env.loc("wiredmenu.settings.preferences.notification.playtest");
                    notify(&mut env, text, NOTIFICATION_ICON, Some("wiredmenu/open/settings"));
                }
            }
            "WiredMenuError" => {
                let Ok(code) = r.short() else { return };
                let mut env = menu_env!(self, ctx);
                if code == MENU_ERROR_RATE_LIMITED {
                    notify(&mut env, format!("${{wiredmenu.error_message.{code}}}"), ERROR_ICON, None);
                }
                if code == MENU_ERROR_OBJECT_NOT_FOUND
                    && let Some(view) = self.view.as_mut()
                {
                    view.object_not_found(&mut env);
                }
            }
            "WiredRoomStats" => {
                let Ok(stats) = WiredRoomStats::parse(r) else { return };
                let mut env = menu_env!(self, ctx);
                if let Some(view) = self.view.as_mut() {
                    view.room_stats(&mut env, stats);
                }
            }
            "WiredErrorLogs" => {
                let Ok(errors) = parse_wired_error_logs(r) else { return };
                let mut env = menu_env!(self, ctx);
                if let Some(view) = self.view.as_mut() {
                    view.error_logs(&mut env, errors);
                }
            }
            "WiredRoomSettings" => {
                let Ok(settings) = WiredRoomSettings::parse(r) else { return };
                let mut env = menu_env!(self, ctx);
                if let Some(view) = self.view.as_mut() {
                    view.room_settings(&mut env, settings);
                }
            }
            "WiredVariablesForObject" => {
                let Ok(data) = WiredObjectInspection::parse(r) else { return };
                ctx.state.wired_values.inspected(&data);
                let mut env = menu_env!(self, ctx);
                let Some(view) = self.view.as_mut() else { return };
                view.inspection_data(&mut env, data);
                let more = view.take_variable_requests();
                drop(env);
                self.request_variables(ctx, more);
            }
            "WiredAllVariableHolders" => {
                let Ok(holders) = parse_all_variable_holders(r) else { return };
                let mut env = menu_env!(self, ctx);
                if let Some(view) = self.view.as_mut() {
                    view.holders(&mut env, holders);
                }
            }
            "WiredAllVariablesHash" => {
                let Ok(hash) = r.int() else { return };
                match ctx.state.wired_variables.on_hash(hash, now) {
                    Ok(listeners) => {
                        let list = ctx.state.wired_variables.sorted().to_vec();
                        self.deliver(ctx, &listeners, &list);
                    }
                    Err(request @ SyncRequest::Diffs(_)) => crate::modules::game_wired::variables::send(ctx, request),
                    Err(SyncRequest::Hash) => {}
                }
            }
            "WiredAllVariablesDiffs" => {
                let Ok(diffs) = WiredVariablesDiffs::parse(r) else { return };
                let listeners = ctx.state.wired_variables.on_diffs(diffs, now);
                if !listeners.is_empty() {
                    let list = ctx.state.wired_variables.sorted().to_vec();
                    self.deliver(ctx, &listeners, &list);
                }
            }
            "WiredRoomLogs" => {
                if let Ok(page) = proto::messages::WiredLogPage::parse(r) {
                    self.on_logs(ctx, page);
                }
            }
            "WiredUserVariablesList" => {
                if let Ok(page) = proto::messages::VariableOwnersPage::parse(r) {
                    self.on_owners(ctx, page);
                }
            }
            "WiredUserPermanentVariables" => {
                if let Ok(data) = proto::messages::PermanentVariables::parse(r) {
                    self.on_holder(ctx, data);
                }
            }
            "WiredSetUserPermanentVariableResult" => {
                if let Ok(success) = r.bool() {
                    self.on_holder_result(ctx, success);
                }
            }
            "WiredTransactionLogList" => {
                let Ok(list) = WiredTransactionLogList::parse(r) else { return };
                let mut env = menu_env!(self, ctx);
                if let Some(view) = self.view.as_mut() {
                    view.transaction_logs(&mut env, &list);
                }
                if list.amount == transactions::PAGE_SIZE
                    && let Some(boot) = env.ctx.state.boot.clone()
                {
                    let layouts = &boot.content.ui.wired_menu;
                    let screen = env.screen();
                    self.transactions.on_list(&mut env, &layouts.transaction_overview.root, &boot.content.ui.table.root, list, screen);
                }
            }
            "WiredTransactionLogDetails" => {
                let Ok(details) = WiredTransactionDetails::parse(r) else { return };
                let Some(boot) = ctx.state.boot.clone() else { return };
                let env = menu_env!(self, ctx);
                let screen = env.screen();
                let layout = &boot.content.ui.wired_menu.transaction_details.root;
                self.transaction_details.on_details(&env, layout, details, screen);
            }
            _ => {}
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::Toolbar(ToolbarIcon::WiredMenu) => self.toggle(ctx),
            Event::WiredMenu(link) => self.link(ctx, link),
            Event::ClientLink(link) => {
                if let Some(link) = MenuLink::parse(link) {
                    self.link(ctx, &link);
                }
            }
            Event::RoomLeft | Event::RoomSessionStarted { .. } => {
                if let Some(mut view) = self.view.take() {
                    let mut env = menu_env!(self, ctx);
                    view.hide(&mut env);
                }
                if let Some(v) = self.logs.view.as_mut() {
                    v.hide();
                }
                if let Some(v) = self.owners.view.as_mut() {
                    v.hide();
                }
                self.transactions.hide();
                self.transaction_details.hide();
                if let Some(h) = self.holder.as_mut() {
                    h.hide();
                }
                self.menu = None;
                ctx.state.wired_variables.clear();
            }
            Event::Selected(Some(target)) => {
                let mut env = menu_env!(self, ctx);
                if !Self::enabled(&env) {
                    return;
                }
                if let Some(view) = self.view.as_mut() {
                    match *target {
                        Target::Furni(id) => view.furni_selected(&mut env, id),
                        Target::WallItem(id) => view.furni_selected(&mut env, -id),
                        Target::Unit(index) => view.user_selected(&mut env, index),
                    }
                }
            }
            Event::Confirmed(action) => {
                let mut env = menu_env!(self, ctx);
                match action {
                    ConfirmAction::WiredRollback | ConfirmAction::WiredReload => env.send("WiredUpdateRoom", |w| {
                        w.bool(*action == ConfirmAction::WiredRollback);
                    }),
                    ConfirmAction::WiredDeleteAllHolders => {
                        if let Some(view) = self.view.as_mut() {
                            view.delete_all_confirmed(&mut env);
                        }
                    }
                    ConfirmAction::WiredLockAllChests => {
                        if let Some(view) = self.view.as_mut() {
                            view.lock_all_confirmed(&mut env);
                        }
                    }
                    _ => {}
                }
            }
            Event::Press { x, y } => {
                let (x, y) = (*x as i32, *y as i32);
                self.transaction_details.dismiss_bubble(x, y);
                if self.picker_press(ctx, x, y) {
                    return;
                }
                match self.window_at(&ctx.state.ui, x, y) {
                    Some(secondary::Win::Main) | None => {
                        let mut env = menu_env!(self, ctx);
                        if let Some(view) = self.view.as_mut() {
                            view.press(&mut env, x, y);
                        }
                    }
                    Some(win) => self.secondary_press(ctx, win, x, y),
                }
            }
            Event::Release { .. } => {
                self.drag = None;
                if let Some(view) = self.view.as_mut() {
                    view.release();
                }
            }
            Event::Hover { x, y } => {
                let (x, y) = (*x as i32, *y as i32);
                if let Some(view) = self.view.as_mut() {
                    view.hover(x, y);
                }
                self.secondary_hover(x, y);
                self.picker_hover(ctx, x, y);
            }
            Event::Wheel { steps, x, y } => {
                let (x, y) = (*x as i32, *y as i32);
                match self.window_at(&ctx.state.ui, x, y) {
                    Some(secondary::Win::Main) | None => {
                        if let Some(view) = self.view.as_mut() {
                            view.wheel(x, y, *steps);
                        }
                    }
                    Some(win) => self.secondary_wheel(win, x, y, *steps),
                }
            }
            Event::Click { x, y } => {
                let (x, y) = (*x as i32, *y as i32);
                if self.menu_click(ctx, x, y) || self.picker_click(ctx, x, y) {
                    return;
                }
                if let Some(win) = self.window_at(&ctx.state.ui, x, y).filter(|w| *w != secondary::Win::Main) {
                    self.secondary_click(ctx, win, x, y);
                    return;
                }
                let mut env = menu_env!(self, ctx);
                let Some(view) = self.view.as_mut() else { return };
                if let Some(text) = view.click(&mut env, x, y) {
                    let alert = Alert { kind: AlertKind::ConfirmThen(text.0), title: text.1.into(), summary: text.2.into() };
                    env.emit(Event::Alert(alert));
                }
                let more = view.take_variable_requests();
                let preferences = view.take_preferences();
                let logs = view.take_room_logs_request();
                let focus = view.focus.take();
                drop(env);
                match focus {
                    Some(view::Focusing::Value(text)) => self.focus(ctx, secondary::Field::Value, text),
                    Some(view::Focusing::Picker(text)) => self.focus(ctx, secondary::Field::Picker, text),
                    Some(view::Focusing::Search) => self.focus_search(ctx),
                    None => {}
                }
                if logs {
                    self.request_room_logs(ctx);
                }
                if let Some(p) = preferences {
                    self.apply_preferences(ctx, p);
                }
                self.request_variables(ctx, more);
            }
            Event::DoubleClick { x, y } => {
                let (x, y) = (*x as i32, *y as i32);
                match self.window_at(&ctx.state.ui, x, y) {
                    Some(secondary::Win::Main) | None => {
                        let Some(view) = self.view.as_mut() else { return };
                        if let Some(text) = view.double_click(x, y) {
                            self.editing = Some(secondary::Win::Main);
                            self.focus(ctx, secondary::Field::Cell, text);
                        }
                    }
                    Some(win) => self.secondary_double_click(ctx, win, x, y),
                }
            }
            Event::KeyDown { code: KEY_F } if ctx.state.modifiers.ctrl && !ctx.state.modifiers.alt => {
                if self.view.as_ref().is_some_and(View::is_inspecting) {
                    self.focus_search(ctx);
                }
            }
            Event::Submit { focus } => {
                if let Some(field) = secondary::focus_of(focus) {
                    let text = focus.text.clone();
                    self.submit(ctx, field, &text);
                }
            }
            Event::Cancel { focus } => {
                if let Some(field) = secondary::focus_of(focus) {
                    self.cancel(ctx, field);
                }
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        self.typed(ctx);
        self.secondary_update(ctx);
        self.sync_highlights(ctx);
        let mut env = menu_env!(self, ctx);
        let Some(view) = self.view.as_mut() else { return };
        view.update(&mut env);
        let more = view.take_variable_requests();
        drop(env);
        self.request_variables(ctx, more);
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let now = ctx.time() * 1000.0;
        self.bubbles.draw(&boot.content.ui, ctx.state, frame);
        if let Some(view) = self.view.as_mut() {
            view.draw(&boot.content.ui, ctx.state, frame, now);
        }
        self.secondary_draw(&boot.content.ui, &boot.gamedata, ctx.state, frame, now);
    }
}
