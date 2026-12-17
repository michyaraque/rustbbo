mod chests;
mod inspection;
mod link;
mod monitor;
mod overview;
mod picker;
mod settings;
mod table;
mod variables;
mod view;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    MENU_ERROR_OBJECT_NOT_FOUND, MENU_ERROR_RATE_LIMITED, WiredObjectInspection, WiredPreferences, WiredRoomSettings, WiredRoomStats,
    WiredTransactionLogList, WiredVariablesDiffs, parse_all_variable_holders, parse_wired_error_logs,
};
use proto::wire::{Reader, Writer};
use ui::layout::Node;

pub use self::link::MenuLink;
use self::link::TabId;
use self::variables::{Answer, Listener, SyncRequest, Synchronizer};
use self::view::View;
use crate::engine::pick::Target;
use crate::host::{Alert, AlertKind, Client, ConfirmAction, Ctx, Event, Frame, ToolbarIcon};
use crate::notification::{Notification, NotificationIcon, NotificationStyle};

const NAME: &str = "game_wired_menu";
const CELL_FIELD: &str = "cell";
const NOTIFICATION_ICON: &str = "icon_wired_notification_png";
const ERROR_ICON: &str = "icon_wired_error_png";

pub struct Env<'a, 'b> {
    ctx: &'a mut Ctx<'b>,
    pub now: f64,
    pub epoch_ms: i64,
    pub zone: jiff::tz::TimeZone,
    pub read: bool,
    pub write: bool,
    pub owner_or_staff: bool,
    pub preferences: WiredPreferences,
}

impl<'a, 'b> Env<'a, 'b> {
    fn new(ctx: &'a mut Ctx<'b>, zone: jiff::tz::TimeZone) -> Self {
        let now = ctx.time() * 1000.0;
        let epoch_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
        let owner_or_staff = owner_or_staff(ctx);
        let (read, write) = (ctx.state.wired_read(), ctx.state.wired_write());
        let preferences = ctx.state.preferences.wired.clone();
        Self { ctx, now, epoch_ms, zone, read, write, owner_or_staff, preferences }
    }

    pub fn send(&mut self, name: &'static str, body: impl FnOnce(&mut Writer)) {
        self.ctx.send(name, body);
    }

    fn text(&self, key: &str) -> Option<String> {
        self.ctx.state.boot.as_ref().and_then(|b| b.gamedata.texts.get(key))
    }

    pub fn loc(&self, key: &str) -> String {
        self.text(key).unwrap_or_default()
    }

    pub fn loc_or(&self, key: &str, default: &str) -> String {
        self.text(key).unwrap_or_else(|| default.to_string())
    }

    pub fn loc_with(&self, key: &str, params: &[(&str, &str)]) -> String {
        self.loc_with_default(key, "", params)
    }

    pub fn loc_with_default(&self, key: &str, default: &str, params: &[(&str, &str)]) -> String {
        params.iter().fold(self.loc_or(key, default), |text, (name, value)| crate::localization::fill(&text, name, value))
    }

    pub fn variable(&self, key: &str) -> Option<String> {
        self.ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(key))
    }

    pub fn flag(&self, key: &str) -> bool {
        self.variable(key).is_some_and(|v| matches!(v.to_ascii_lowercase().as_str(), "1" | "true"))
    }

    fn emit(&mut self, event: Event) {
        self.ctx.emit(event);
    }
}

fn owner_or_staff(ctx: &Ctx) -> bool {
    let owner = ctx.state.room.as_ref().is_some_and(|r| r.rights.owner);
    owner || ctx.state.me.as_ref().is_some_and(|m| m.is_employee())
}

pub fn set_caption(node: &mut Node, name: &str, text: impl Into<String>) {
    if let Some(n) = node.find_mut(name) {
        n.set_caption(&text.into());
    }
}

pub fn set_visible(node: &mut Node, name: &str, visible: bool) {
    if let Some(n) = node.find_mut(name) {
        n.visible = visible;
    }
}

pub fn disable(node: &mut Node, name: &str, disabled: bool) {
    if let Some(n) = node.find_mut(name) {
        crate::windows::disable_section(n, disabled);
    }
}

fn notify(env: &mut Env, text: String, icon: &str, link: Option<&str>) {
    let mut n = Notification::new(text, NotificationStyle::Info).icon(NotificationIcon::Asset(icon.into()));
    if let Some(link) = link {
        n = n.link(link);
    }
    env.emit(Event::Notify(n));
}

pub struct WiredMenu {
    view: Option<View>,
    sync: Synchronizer,
    zone: jiff::tz::TimeZone,
    play_test: bool,
}

impl Default for WiredMenu {
    fn default() -> Self {
        Self { view: None, sync: Synchronizer::default(), zone: jiff::tz::TimeZone::system(), play_test: false }
    }
}

impl ModuleDef<Client> for WiredMenu {
    const MANIFEST: Manifest =
        Manifest::new(NAME).describe("Wired creator tools window").deps(&["game_wired"]).autoload(46).layer(151).packets(&[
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
        ]);
}

impl WiredMenu {
    fn env<'a, 'b>(&self, ctx: &'a mut Ctx<'b>) -> Env<'a, 'b> {
        Env::new(ctx, self.zone.clone())
    }

    fn enabled(env: &Env) -> bool {
        env.flag("wired.menu.enabled")
    }

    fn show(&mut self, ctx: &mut Ctx) {
        let mut env = self.env(ctx);
        if !Self::enabled(&env) || !env.read {
            return;
        }
        if self.view.is_none() {
            let Some(boot) = env.ctx.state.boot.clone() else { return };
            let layouts = &boot.content.ui.wired_menu;
            self.view = View::new(&layouts.view.root, &layouts.table.root, &mut env);
        }
        let Some(view) = self.view.as_mut() else { return };
        view.show(&mut env);
        let listeners = view.take_variable_requests();
        drop(env);
        self.request_variables(ctx, listeners);
    }

    fn toggle(&mut self, ctx: &mut Ctx) {
        match self.view.as_ref().is_some_and(View::is_showing) {
            true => self.hide(ctx),
            false => self.show(ctx),
        }
    }

    fn hide(&mut self, ctx: &mut Ctx) {
        let mut env = self.env(ctx);
        if let Some(v) = self.view.as_mut() {
            v.hide(&mut env);
        }
    }

    fn link(&mut self, ctx: &mut Ctx, link: &MenuLink) {
        {
            let env = self.env(ctx);
            if !Self::enabled(&env) || !env.read {
                let alert = Alert {
                    kind: AlertKind::Alert,
                    title: "${wiredmenu.invalid_room.title}".into(),
                    summary: "${wiredmenu.invalid_room.desc}".into(),
                };
                ctx.emit(Event::Alert(alert));
                return;
            }
        }
        match link {
            MenuLink::Toggle => self.toggle(ctx),
            MenuLink::Open { tab, route } => {
                self.show(ctx);
                let Some(tab) = tab else { return };
                let mut env = self.env(ctx);
                let Some(view) = self.view.as_mut() else { return };
                let wanted = view.select_tab_key(&mut env, tab);
                if let Some(route) = route.as_ref().filter(|_| wanted.is_some()) {
                    view.route(&mut env, route);
                }
                let listeners = view.take_variable_requests();
                drop(env);
                self.request_variables(ctx, listeners);
            }
            MenuLink::Logs => {
                let showing = self.view.as_ref().is_some_and(View::is_showing);
                if !showing {
                    self.show(ctx);
                    let mut env = self.env(ctx);
                    if let Some(view) = self.view.as_mut() {
                        view.select_tab(&mut env, TabId::Monitor);
                    }
                }
                ctx.send("WiredGetRoomLogs", |w| {
                    w.int(1).int(view::ROOM_LOGS_PAGE_SIZE).int(-1).int(-1).str("");
                });
            }
        }
    }

    fn request_variables(&mut self, ctx: &mut Ctx, requests: Vec<(Listener, bool)>) {
        let now = ctx.time() * 1000.0;
        for (listener, refresh) in requests {
            match self.sync.get_all(listener, refresh, now) {
                Answer::Now(list) => {
                    let list = list.to_vec();
                    self.deliver(ctx, &[listener], &list);
                }
                Answer::Later(Some(SyncRequest::Hash)) => ctx.send("WiredGetAllVariablesHash", |_| {}),
                Answer::Later(_) => {}
            }
        }
    }

    fn deliver(&mut self, ctx: &mut Ctx, listeners: &[Listener], list: &[proto::messages::WiredVariable]) {
        let mut env = self.env(ctx);
        let Some(view) = self.view.as_mut() else { return };
        for l in listeners {
            view.variables(&mut env, *l, list);
        }
        let more = view.take_variable_requests();
        drop(env);
        self.request_variables(ctx, more);
    }

    fn permissions(&mut self, ctx: &mut Ctx, can_read: bool) {
        let mut env = self.env(ctx);
        let Some(view) = self.view.as_mut() else { return };
        match can_read {
            true => view.permissions_updated(&mut env),
            false => {
                view.hide(&mut env);
                self.view = None;
            }
        }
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
                }
            }
            "YouAreController" => {
                if ctx.state.room.is_some() && self.play_test {
                    let mut env = self.env(ctx);
                    let text = env.loc("wiredmenu.settings.preferences.notification.playtest");
                    notify(&mut env, text, NOTIFICATION_ICON, Some("wiredmenu/open/settings"));
                }
            }
            "WiredMenuError" => {
                let Ok(code) = r.short() else { return };
                let mut env = self.env(ctx);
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
                let mut env = self.env(ctx);
                if let Some(view) = self.view.as_mut() {
                    view.room_stats(&mut env, stats);
                }
            }
            "WiredErrorLogs" => {
                let Ok(errors) = parse_wired_error_logs(r) else { return };
                let mut env = self.env(ctx);
                if let Some(view) = self.view.as_mut() {
                    view.error_logs(&mut env, errors);
                }
            }
            "WiredRoomSettings" => {
                let Ok(settings) = WiredRoomSettings::parse(r) else { return };
                let mut env = self.env(ctx);
                if let Some(view) = self.view.as_mut() {
                    view.room_settings(&mut env, settings);
                }
            }
            "WiredVariablesForObject" => {
                let Ok(data) = WiredObjectInspection::parse(r) else { return };
                let mut env = self.env(ctx);
                let Some(view) = self.view.as_mut() else { return };
                view.inspection_data(&mut env, data);
                let more = view.take_variable_requests();
                drop(env);
                self.request_variables(ctx, more);
            }
            "WiredAllVariableHolders" => {
                let Ok(holders) = parse_all_variable_holders(r) else { return };
                let mut env = self.env(ctx);
                if let Some(view) = self.view.as_mut() {
                    view.holders(&mut env, holders);
                }
            }
            "WiredAllVariablesHash" => {
                let Ok(hash) = r.int() else { return };
                match self.sync.on_hash(hash, now) {
                    Ok(listeners) => {
                        let list = self.sync.sorted().to_vec();
                        self.deliver(ctx, &listeners, &list);
                    }
                    Err(SyncRequest::Diffs(hashes)) => ctx.send("WiredGetAllVariablesDiffs", |w| {
                        proto::messages::write_variable_hashes(w, hashes.iter().map(|(id, h)| (id.as_str(), *h)));
                    }),
                    Err(SyncRequest::Hash) => {}
                }
            }
            "WiredAllVariablesDiffs" => {
                let Ok(diffs) = WiredVariablesDiffs::parse(r) else { return };
                let listeners = self.sync.on_diffs(diffs, now);
                if !listeners.is_empty() {
                    let list = self.sync.sorted().to_vec();
                    self.deliver(ctx, &listeners, &list);
                }
            }
            "WiredTransactionLogList" => {
                let Ok(list) = WiredTransactionLogList::parse(r) else { return };
                let mut env = self.env(ctx);
                if let Some(view) = self.view.as_mut() {
                    view.transaction_logs(&mut env, list);
                }
            }
            _ => {}
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::Toolbar(ToolbarIcon::WiredMenu) => self.toggle(ctx),
            Event::WiredMenu(link) => self.link(ctx, link),
            Event::RoomLeft => {
                if let Some(mut view) = self.view.take() {
                    let mut env = self.env(ctx);
                    view.hide(&mut env);
                }
                self.sync.clear();
            }
            Event::Selected(Some(target)) => {
                let mut env = self.env(ctx);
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
                let mut env = self.env(ctx);
                match action {
                    ConfirmAction::WiredRollback => env.send("WiredUpdateRoom", |w| {
                        w.bool(true);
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
                let mut env = self.env(ctx);
                if let Some(view) = self.view.as_mut() {
                    view.press(&mut env, *x as i32, *y as i32);
                }
            }
            Event::Release { .. } => {
                if let Some(view) = self.view.as_mut() {
                    view.release();
                }
            }
            Event::Hover { x, y } => {
                if let Some(view) = self.view.as_mut() {
                    view.hover(*x as i32, *y as i32);
                }
            }
            Event::Wheel { steps, x, y } => {
                if let Some(view) = self.view.as_mut() {
                    view.wheel(*x as i32, *y as i32, *steps);
                }
            }
            Event::Click { x, y } => {
                let mut env = self.env(ctx);
                let Some(view) = self.view.as_mut() else { return };
                if let Some(text) = view.click(&mut env, *x as i32, *y as i32) {
                    let alert = Alert { kind: AlertKind::ConfirmThen(text.0), title: text.1.into(), summary: text.2.into() };
                    env.emit(Event::Alert(alert));
                }
                let more = view.take_variable_requests();
                let preferences = view.take_preferences();
                drop(env);
                if let Some(p) = preferences {
                    ctx.state.preferences.wired = p.clone();
                    ctx.send("WiredSetPreferences", |w| p.write(w));
                    if p.play_test != self.play_test {
                        self.play_test = p.play_test;
                        let mut env = self.env(ctx);
                        let state = if p.play_test { "enabled" } else { "disabled" };
                        let text = env.loc(&format!("wiredmenu.settings.preferences.notification.playtest.{state}"));
                        notify(&mut env, text, NOTIFICATION_ICON, Some("wiredmenu/open/settings"));
                    }
                }
                self.request_variables(ctx, more);
            }
            Event::DoubleClick { x, y } => {
                let Some(view) = self.view.as_mut() else { return };
                if let Some(text) = view.double_click(*x as i32, *y as i32) {
                    ctx.state.focus = Some(crate::host::Focus::new(NAME, CELL_FIELD, text));
                }
            }
            Event::Submit { focus } if focus.is(NAME, CELL_FIELD) => {
                let text = focus.text.clone();
                let mut env = self.env(ctx);
                if let Some(view) = self.view.as_mut() {
                    view.submit_cell(&mut env, &text);
                }
                ctx.state.focus = None;
            }
            Event::Cancel { focus } if focus.is(NAME, CELL_FIELD) => {
                if let Some(view) = self.view.as_mut() {
                    view.cancel_cell();
                }
                ctx.state.focus = None;
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let Some(view) = self.view.as_mut() else { return };
        let typed = ctx.state.focus.as_ref().filter(|f| f.is(NAME, CELL_FIELD)).map(|f| f.text.clone());
        view.typed(typed.as_deref());
        let mut env = Env::new(ctx, self.zone.clone());
        view.update(&mut env);
        let more = view.take_variable_requests();
        drop(env);
        self.request_variables(ctx, more);
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(view) = self.view.as_mut() else { return };
        let Some(boot) = ctx.state.boot.clone() else { return };
        let now = ctx.time() * 1000.0;
        view.draw(&boot.content.ui, ctx.state, frame, now);
    }
}
