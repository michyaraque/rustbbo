use crate::host::State;

const MENU_ENABLED: &str = "wired.menu.enabled";

impl State {
    fn wired_menu_enabled(&self) -> bool {
        self.boot
            .as_ref()
            .and_then(|b| b.gamedata.variables.get(MENU_ENABLED))
            .is_some_and(|v| matches!(v.to_ascii_lowercase().as_str(), "1" | "true"))
    }

    pub fn wired_menu_button(&self) -> bool {
        self.wired_menu_enabled() && self.wired_read() && self.preferences.wired.menu_button
    }
}
