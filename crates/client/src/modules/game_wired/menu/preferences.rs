use proto::messages::WiredPreferences;

use super::env::{Env, notify};
use super::{NOTIFICATION_ICON, WiredMenu};
use crate::host::{Ctx, Event};

const UI_PICKER_ENABLED: &str = "wired.ui_picker_enabled";

impl WiredMenu {
    pub(super) fn set_ui_style(&mut self, ctx: &mut Ctx, ui_style: &str) {
        let picker =
            ctx.state.boot.as_ref().is_some_and(|b| crate::session::activity_points::flag(&b.gamedata.variables, UI_PICKER_ENABLED));
        self.style.set(ui_style, picker);
        ctx.state.wired_style = self.style.preferred;
    }

    pub(super) fn apply_preferences(&mut self, ctx: &mut Ctx, p: WiredPreferences) {
        self.set_ui_style(ctx, &p.ui_style);
        ctx.state.preferences.wired = p.clone();
        ctx.emit(Event::WiredMenuButtonChanged);
        ctx.send("WiredSetPreferences", |w| p.write(w));
        if p.play_test != self.play_test {
            self.play_test = p.play_test;
            let mut env = menu_env!(self, ctx);
            let state = if p.play_test { "enabled" } else { "disabled" };
            let text = env.loc(&format!("wiredmenu.settings.preferences.notification.playtest.{state}"));
            notify(&mut env, text, NOTIFICATION_ICON, Some("wiredmenu/open/settings"));
        }
    }
}
