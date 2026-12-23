use proto::messages::{INSPECTION_TYPE_FURNI, INSPECTION_TYPE_USER};

use crate::host::State;

const MENU_ENABLED: &str = "wired.menu.enabled";
const INSPECTION_LINK: &str = "wiredmenu/open/inspection";

impl State {
    fn wired_menu_enabled(&self) -> bool {
        self.boot
            .as_ref()
            .and_then(|b| b.gamedata.variables.get(MENU_ENABLED))
            .is_some_and(|v| matches!(v.to_ascii_lowercase().as_str(), "1" | "true"))
    }

    /// Whether the hotel answers what is asked about the wired of the room.
    pub fn may_inspect_wired(&self) -> bool {
        self.wired_menu_enabled() && self.wired_read()
    }

    pub fn wired_menu_button(&self) -> bool {
        self.may_inspect_wired() && self.preferences.wired.menu_button
    }

    pub fn wired_inspect_button(&self) -> bool {
        self.may_inspect_wired() && self.preferences.wired.inspect_button
    }
}

pub fn inspect_unit_link(room_index: i32) -> String {
    format!("{INSPECTION_LINK}/{INSPECTION_TYPE_USER}/{room_index}")
}

pub fn inspect_furni_link(id: i32, wall: bool) -> String {
    format!("{INSPECTION_LINK}/{INSPECTION_TYPE_FURNI}/{}", if wall { -id } else { id })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inspection_links_follow_the_wired_menu_routes() {
        assert_eq!(inspect_unit_link(3), "wiredmenu/open/inspection/1/3");
        assert_eq!(inspect_furni_link(12, false), "wiredmenu/open/inspection/0/12");
        assert_eq!(inspect_furni_link(12, true), "wiredmenu/open/inspection/0/-12");
    }
}
