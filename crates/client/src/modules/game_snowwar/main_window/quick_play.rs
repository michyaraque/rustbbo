use proto::messages::games::GameMode;
use ui::window::Window;

use super::MODES;
use crate::modules::game_snowwar::Directory;
use crate::modules::game_snowwar::pictures::{caption, font_size, show, text_color};

const SELECTED_COLOR: u32 = 0x55CC00;
const MODE_COLOR: u32 = 0x1077AC;
const DISABLED_COLOR: u32 = 0xCCCCCC;
const NO_GAMES_COLOR: u32 = 0xFF0000;
const PLAY: &str = "play.button";
const PLAY_TEXT: &str = "play_text";
const GAMES: &str = "games_left";
const LARGE_TEXT: &str = "20";
const SMALL_TEXT: &str = "14";
const SECONDS_IN_MINUTE: i32 = 60;

#[derive(Debug, Clone, PartialEq, Eq)]
struct PlayButton {
    caption: Caption,
    color: u32,
    is_enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Caption {
    Key(&'static str),
    Time(i32),
}

fn description(mode: GameMode, is_available: bool) -> &'static str {
    match (mode, is_available) {
        (GameMode::Teams, _) => "snowwar.team.description",
        (GameMode::DeathMatch, true) => "snowwar.deathmatch.description",
        (GameMode::DeathMatch, false) => "snowwar.deathmatch.unavailable.description",
        (GameMode::Cooperative, true) => "snowwar.pve.description",
        (GameMode::Cooperative, false) => "snowwar.pve.unavailable.description",
    }
}

fn play_button(directory: &Directory) -> PlayButton {
    let blocked = directory.blocked_seconds();
    if blocked > 0 {
        return PlayButton { caption: Caption::Time(blocked), color: DISABLED_COLOR, is_enabled: false };
    }
    if !directory.has_games_left() {
        return PlayButton { caption: Caption::Key("catalog.vip.buy.title"), color: SELECTED_COLOR, is_enabled: true };
    }
    let is_available = directory.is_enabled(directory.selected_mode);
    let key = match (directory.selected_mode, is_available) {
        (GameMode::Teams, _) => "snowwar.play",
        (GameMode::DeathMatch, true) => "snowwar.deathmatch.play",
        (GameMode::DeathMatch, false) => "snowwar.deathmatch.unavailable",
        (GameMode::Cooperative, true) => "snowwar.pve.play",
        (GameMode::Cooperative, false) => "snowwar.pve.unavailable",
    };
    let color = if is_available { SELECTED_COLOR } else { DISABLED_COLOR };
    PlayButton { caption: Caption::Key(key), color, is_enabled: is_available }
}

pub fn refresh(window: &mut Window, directory: &Directory, text: impl Fn(&str) -> String) {
    let games = directory.free_games_left;
    let mode = directory.selected_mode;
    let button = play_button(directory);
    let root = &mut window.root;
    caption(root, GAMES, &games.to_string());
    let shows_games = !directory.has_unlimited_games && games != -1;
    show(root, "games_left_region", shows_games);
    if shows_games && let Some(stroke) = root.find_mut("games_left_stroke") {
        text_color(stroke, if games == 0 { NO_GAMES_COLOR } else { MODE_COLOR });
    }
    for (name, choice) in MODES {
        if let Some(node) = root.find_mut(name) {
            node.colorize(if choice == mode { SELECTED_COLOR } else { MODE_COLOR });
        }
    }
    caption(root, "mode_description", &text(description(mode, directory.is_enabled(mode))));
    let is_small = mode != GameMode::Teams && directory.has_games_left();
    font_size(root, PLAY_TEXT, if is_small { SMALL_TEXT } else { LARGE_TEXT });
    let label = match button.caption {
        Caption::Key(key) => text(key),
        Caption::Time(left) => format!("{}:{:02}", left / SECONDS_IN_MINUTE, left % SECONDS_IN_MINUTE),
    };
    caption(root, PLAY_TEXT, &label);
    if let Some(node) = root.find_mut(PLAY) {
        node.visible = directory.has_games_left();
        node.colorize(button.color);
    }
    window.enable(PLAY, button.is_enabled);
}

pub fn centre_play_text(window: &mut Window) {
    let Some(button) = window.node_mut(PLAY) else { return };
    let (width, height) = (button.rect.w, button.rect.h);
    if let Some(text) = button.find_mut(PLAY_TEXT) {
        (text.rect.x, text.rect.y) = ((width - text.rect.w) / 2, (height - text.rect.h + 1) / 2);
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::games::GameDirectoryStatus;

    use super::*;

    fn directory(games: i32, mode: GameMode) -> Directory {
        let mut directory = Directory::default();
        (directory.selected_mode, directory.free_games_left) = (mode, games);
        directory
    }

    #[test]
    fn the_play_button_follows_the_games_left_the_mode_and_the_block() {
        let key = |directory: &Directory| play_button(directory).caption;
        assert_eq!(key(&directory(3, GameMode::Teams)), Caption::Key("snowwar.play"));
        assert_eq!(key(&directory(0, GameMode::Teams)), Caption::Key("catalog.vip.buy.title"));
        let closed = play_button(&directory(3, GameMode::Cooperative));
        assert_eq!((closed.caption, closed.is_enabled), (Caption::Key("snowwar.pve.unavailable"), false));
        let mut open = directory(3, GameMode::DeathMatch);
        let status = GameDirectoryStatus { death_match_enabled: true, ..GameDirectoryStatus::default() };
        open.update_modes(&status);
        assert_eq!(key(&open), Caption::Key("snowwar.deathmatch.play"));
        open.block_for(75, 0.0);
        assert_eq!(play_button(&open), PlayButton { caption: Caption::Time(75), color: DISABLED_COLOR, is_enabled: false });
    }
}
