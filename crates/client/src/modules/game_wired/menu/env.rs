use proto::messages::WiredPreferences;
use proto::wire::Writer;
use ui::layout::Node;

use crate::host::{Ctx, Event};
use crate::session::notification::{Notification, NotificationIcon, NotificationStyle};

pub struct Env<'a, 'b> {
    pub(super) ctx: &'a mut Ctx<'b>,
    pub now: f64,
    pub epoch_ms: i64,
    pub zone: jiff::tz::TimeZone,
    pub read: bool,
    pub write: bool,
    pub owner_or_staff: bool,
    pub preferences: WiredPreferences,
}

impl<'a, 'b> Env<'a, 'b> {
    pub(super) fn new(ctx: &'a mut Ctx<'b>, zone: jiff::tz::TimeZone) -> Self {
        let now = ctx.time() * 1000.0;
        let epoch_ms = platform::clock::unix_millis();
        let owner_or_staff = owner_or_staff(ctx);
        let (read, write) = (ctx.state.wired_read(), ctx.state.wired_write());
        let preferences = ctx.state.preferences.wired.clone();
        Self { ctx, now, epoch_ms, zone, read, write, owner_or_staff, preferences }
    }

    pub fn history(&mut self) -> &mut crate::modules::game_wired::varpick::History {
        &mut self.ctx.state.wired_variable_history
    }

    pub fn room_id(&self) -> i32 {
        self.ctx.state.room.as_ref().map_or(0, |r| r.room_id)
    }

    pub fn screen(&self) -> (i32, i32) {
        self.ctx.state.screen.size()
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
        params.iter().fold(self.loc_or(key, default), |text, (name, value)| crate::content::localization::fill(&text, name, value))
    }

    pub fn variable(&self, key: &str) -> Option<String> {
        self.ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(key))
    }

    pub fn flag(&self, key: &str) -> bool {
        self.variable(key).is_some_and(|v| matches!(v.to_ascii_lowercase().as_str(), "1" | "true"))
    }

    pub(super) fn emit(&mut self, event: Event) {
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

pub(super) fn notify(env: &mut Env, text: String, icon: &str, link: Option<&str>) {
    let mut n = Notification::new(text, NotificationStyle::Info).icon(NotificationIcon::Asset(icon.into()));
    if let Some(link) = link {
        n = n.link(link);
    }
    env.emit(Event::Notify(n));
}
