use proto::messages::{WiredClickUserResponse, WiredContextMenuItem, WiredFurniContextMenu};

const MENU_USER: i32 = 5;
const MENU_PET: i32 = 4;
const MENU_FURNI: i32 = 1002;

fn item(id: i32, name: &str, enabled: bool) -> WiredContextMenuItem {
    WiredContextMenuItem { id, name: name.into(), enabled }
}

pub fn click_user(index: i32) -> WiredClickUserResponse {
    let menu = match index {
        MENU_USER => vec![item(1, "Wave hello", true), item(2, "Challenge to a duel of rock paper scissors", true), item(3, "Locked option", false)],
        MENU_PET => vec![item(1, "Throw a ball", true)],
        _ => Vec::new(),
    };
    WiredClickUserResponse { index, open_menu: true, menu }
}

pub fn click_furni(id: i32) -> Option<WiredFurniContextMenu> {
    (id == MENU_FURNI).then(|| WiredFurniContextMenu { id, menu: vec![item(1, "Light up", true), item(2, "Reset", true)] })
}
