use crate::host::Screen;
use crate::modules::game_snowwar::ArenaChat;

pub(super) const PLAYER_INDEX: i32 = -1;
const BLUE_TEAM: i32 = 1;
const RED_TEAM_STYLE: i32 = 120;
const BLUE_TEAM_STYLE: i32 = 121;

pub(super) fn arena_style(chat: &ArenaChat) -> i32 {
    if chat.team == BLUE_TEAM { BLUE_TEAM_STYLE } else { RED_TEAM_STYLE }
}

pub(super) fn player_x(screen: &Screen, offset_x: f64) -> f64 {
    screen.width as f64 / 2.0 + offset_x
}
