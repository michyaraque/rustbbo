use avatar::figure::parse_figure;
use ui::layout::{Node, TOOL_TIP_CAPTION};

use crate::content::localization::Params;
use crate::modules::game_snowwar::pictures::{LOADING, Playing, caption, clear_picture, set_picture, show_default_pictures};
use crate::modules::game_snowwar::slots::{Image, Slots};
use crate::modules::game_snowwar::{Lobby, LobbyNotice};

pub const PLAYER_VIEW: &str = "snowwar_lobby_player";
const GRID: &str = "players_grid";
const IMAGE: &str = "image";
const NOTICE: &str = "wait_text";

pub struct LobbyPlayers {
    pub heads: Slots,
    seats: usize,
    shown: Vec<i32>,
    loading: Option<Playing>,
}

fn image_name(seat: usize) -> String {
    format!("{IMAGE}.{seat}")
}

fn notice(notice: LobbyNotice, text: impl Fn(&str) -> String) -> String {
    let (key, parameter) = match notice {
        LobbyNotice::StartsIn(seconds) => ("snowwar.lobby_game_start_countdown", Some(("seconds", seconds))),
        LobbyNotice::QueuePosition(position) => ("snowwar.lobby_arena_queue_position", Some(("position", position))),
        LobbyNotice::WaitingForPlayers => ("snowwar.lobby_waiting_for_more_players", None),
    };
    let template = text(key);
    match parameter {
        None if template.is_empty() => key.to_owned(),
        None => template,
        Some((name, value)) if template.is_empty() => format!("{key} %{name}% {value}"),
        Some((name, value)) => template.fill_param(name, &value.to_string()),
    }
}

impl LobbyPlayers {
    pub fn new(root: &mut Node, player: Option<Node>, seats: i32) -> Self {
        let seats = usize::try_from(seats).unwrap_or(0);
        if let (Some(mut player), Some(grid)) = (player, root.find_mut(GRID)) {
            show_default_pictures(&mut player);
            grid.children = (0..seats)
                .map(|seat| {
                    let mut cell = player.clone();
                    cell.name = format!("player.{seat}").into();
                    if let Some(image) = cell.find_mut(IMAGE) {
                        image.name = image_name(seat).into();
                    }
                    cell
                })
                .collect();
        }
        Self { heads: Slots::default(), seats, shown: Vec::new(), loading: None }
    }

    pub fn refresh(&mut self, root: &mut Node, lobby: &Lobby, text: impl Fn(&str) -> String) {
        caption(root, NOTICE, &notice(lobby.notice(), text));
        let is_same = self.loading.is_some() && lobby.players.iter().map(|player| player.user_id).eq(self.shown.iter().copied());
        if is_same {
            return;
        }
        self.shown = lobby.players.iter().map(|player| player.user_id).collect();
        self.heads.clear();
        for (seat, player) in lobby.players.iter().enumerate().take(self.seats) {
            let name = image_name(seat);
            let Some(image) = root.find_mut(&name) else { continue };
            clear_picture(image);
            self.heads.add(name, (image.rect.w, image.rect.h), Image::Head(parse_figure(&player.figure)));
            if let Some(cell) = root.find_mut(&format!("player.{seat}")) {
                cell.vars.insert(TOOL_TIP_CAPTION.into(), player.name.as_str().into());
            }
        }
        self.loading = None;
    }

    pub fn animate(&mut self, root: &mut Node, now_ms: f64) {
        let Some(frame) = self.loading.get_or_insert_with(|| Playing::new(LOADING, now_ms)).next(now_ms) else { return };
        for seat in self.shown.len()..self.seats {
            if let Some(image) = root.find_mut(&image_name(seat)) {
                set_picture(image, frame);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_notice_prefers_its_text_and_falls_back_to_the_key() {
        let known = |key: &str| if key.ends_with("queue_position") { "Position: %position%".to_owned() } else { String::new() };
        assert_eq!(notice(LobbyNotice::QueuePosition(4), known), "Position: 4");
        assert_eq!(notice(LobbyNotice::StartsIn(3), known), "snowwar.lobby_game_start_countdown %seconds% 3");
        assert_eq!(notice(LobbyNotice::WaitingForPlayers, known), "snowwar.lobby_waiting_for_more_players");
    }
}
