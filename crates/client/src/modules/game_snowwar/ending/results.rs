use proto::messages::games::{GameMode, SnowmanOutcome};
use ui::layout::Node;
use ui::window::Window;

use super::rows::{Rows, Seat};
use super::{arena_preview, hide_scores};
use crate::content::localization::Params;
use crate::host::{Boot, State};
use crate::modules::game_snowwar::pictures::{caption, color_strokes, font_size, picture, show, text_color};
use crate::modules::game_snowwar::slots::{Image, facing, team_outfit};
use crate::modules::game_snowwar::{Results, ResultsState};

const BLUE: u32 = 0x1077AC;
const RED: u32 = 0xFD6859;
const NEUTRAL: u32 = 0x7D8A9A;
const NO_GAMES: u32 = 0xFF0000;
const READY: u32 = 0x55CC00;
const DISABLED: u32 = 0xCCCCCC;
const SECOND_TEAM: i32 = 2;
const TITLE: &str = "endingInformation";
const HEADER: &str = "headerContainer";
const REMATCH: &str = "button_rematch";
const PLAY_AGAIN: &str = "button_play_again";
const COOPERATIVE_FONT: &str = "20";

#[derive(Debug, Clone, PartialEq, Eq)]
struct Shape {
    state: ResultsState,
    players: Vec<i32>,
    lobby: Vec<i32>,
}

#[derive(Default)]
pub struct ResultsView {
    pub rows: Rows,
    pub plays_again: bool,
    shape: Option<Shape>,
    has_summary: bool,
}

fn team_color(team: i32) -> u32 {
    if team == SECOND_TEAM { RED } else { BLUE }
}

struct Highlight {
    container: &'static str,
    user_id: i32,
    count: fn(&crate::modules::game_snowwar::ResultPlayer) -> i32,
}

impl ResultsView {
    pub fn refresh(&mut self, window: &mut Window, state: &mut State, now_ms: f64) {
        let Some(boot) = state.boot.clone() else { return };
        let Some(results) = state.snow_war.results.clone() else { return };
        let mode = state.snow_war.mode;
        let root = &mut window.root;
        if !std::mem::replace(&mut self.has_summary, true) {
            show(root, "loadingContainer", false);
            self.summarize(root, &boot, &results, mode);
        }
        let shape = Shape {
            state: match results.state {
                ResultsState::PendingRematch => ResultsState::Results,
                state => state,
            },
            players: results.players.iter().map(|entry| entry.player.user_id).collect(),
            lobby: results.lobby_players.iter().map(|player| player.user_id).collect(),
        };
        if self.shape.as_ref() != Some(&shape) {
            self.rebuild(root, state, &boot, &results, mode);
            self.shape = Some(shape);
        }
        if results.state == ResultsState::AfterGame {
            self.rows.stop_glowing(root);
        } else {
            results.players.iter().filter(|entry| entry.will_rejoin).for_each(|entry| self.rows.glow(entry.player.user_id, now_ms));
        }
        self.update_title(root, &boot, &results);
        self.update_buttons(window, state, &boot, &results);
    }

    fn summarize(&mut self, root: &mut Node, boot: &Boot, results: &Results, mode: GameMode) {
        let text = |key: &str| boot.gamedata.texts.get(key).unwrap_or_default();
        for &(team, score) in &results.team_scores {
            caption(root, if team == SECOND_TEAM { "team2Score" } else { "team1Score" }, &score.to_string());
        }
        if results.result.death_match || mode == GameMode::Cooperative {
            show(root, "team1Score", false);
            show(root, "team2Score", false);
        }
        let winner = results.result.winner_id;
        let (color, title) = if mode == GameMode::Cooperative {
            font_size(root, TITLE, COOPERATIVE_FONT);
            let is_defended = results.snowman == SnowmanOutcome::Defended;
            (if is_defended { BLUE } else { NEUTRAL }, text(if is_defended { "snowwar.pve.win" } else { "snowwar.pve.loss" }))
        } else if results.result.is_tie() {
            (NEUTRAL, text("snowwar.result.tie"))
        } else if results.result.death_match {
            let name = results.players.iter().find(|entry| entry.player.user_id == winner).map(|entry| entry.player.name.as_str());
            (NEUTRAL, text("snowwar.player_wins").fill_param("name", name.unwrap_or_default()))
        } else {
            (team_color(winner), text(&format!("snowwar.team_{winner}_wins")))
        };
        if let Some(header) = root.find_mut(HEADER) {
            color_strokes(header, color);
        }
        caption(root, TITLE, &title);
    }

    fn highlight(&mut self, root: &mut Node, results: &Results, highlight: &Highlight) {
        let Some(container) = root.find_mut(highlight.container) else { return };
        let entry = results.players.iter().find(|entry| entry.player.user_id == highlight.user_id);
        let Some(entry) = entry.filter(|entry| (highlight.count)(entry) != 0) else {
            container.visible = false;
            return;
        };
        picture(container, "backgroundImage", if entry.team == SECOND_TEAM { "red_square" } else { "blue_square" });
        caption(container, "playerName", &entry.player.name);
        color_strokes(container, team_color(entry.team));
        if let Some(image) = container.children.iter_mut().find(|child| child.name.starts_with("playerImage")) {
            let slot = format!("playerImage.{}", highlight.container);
            image.name = slot.as_str().into();
            let outfit = team_outfit(&entry.player.figure, entry.team);
            self.rows.images.add(slot, (image.rect.w, image.rect.h), Image::Player { outfit, direction: facing(entry.team) });
        }
    }

    fn rebuild(&mut self, root: &mut Node, state: &mut State, boot: &Boot, results: &Results, mode: GameMode) {
        self.rows.clear(root);
        let is_final = matches!(results.state, ResultsState::Results | ResultsState::PendingRematch | ResultsState::AfterGame);
        for entry in &results.players {
            self.rows.add_result(root, state, entry, is_final);
        }
        if is_final {
            let highlights = &results.highlights;
            for highlight in [
                Highlight {
                    container: "mostHitsContainer",
                    user_id: highlights.most_hits_player,
                    count: |entry| entry.player.stats.snowball_hits,
                },
                Highlight {
                    container: "mostKillsContainer",
                    user_id: highlights.most_kills_player,
                    count: |entry| entry.player.stats.kills,
                },
            ] {
                self.highlight(root, results, &highlight);
            }
            return;
        }
        hide_scores(root);
        if results.state != ResultsState::Lobby {
            return;
        }
        show(root, "loadingContainer", true);
        show(root, "loadingText", false);
        if let Some(arena) = results.next_arena {
            arena_preview(root, arena.field_type);
            caption(root, "arenaName", &arena.localized(|key| boot.gamedata.texts.get(key)));
        }
        if let Some(header) = root.find_mut(HEADER) {
            color_strokes(header, BLUE);
        }
        let mut seats: Vec<Seat> = results
            .lobby_players
            .iter()
            .enumerate()
            .map(|(index, player)| Seat { player, column: if mode == GameMode::Cooperative { player.team } else { index as i32 % 2 + 1 } })
            .collect();
        seats.sort_by_key(|seat| std::cmp::Reverse(seat.player.skill_level));
        for seat in &seats {
            self.rows.add_lobby(root, state, seat);
        }
    }

    fn update_title(&self, root: &mut Node, boot: &Boot, results: &Results) {
        let text = |key: &str| boot.gamedata.texts.get(key).unwrap_or_default();
        let title = match (results.state, results.countdown.is_some()) {
            (ResultsState::Lobby, true) => {
                text("snowwar.lobby_game_start_countdown").fill_param("seconds", &results.seconds_left().to_string())
            }
            (ResultsState::Lobby | ResultsState::Waiting, _) => text("snowwar.lobby_waiting_for_more_players"),
            _ => return,
        };
        caption(root, TITLE, &title);
    }

    fn update_buttons(&self, window: &mut Window, state: &State, boot: &Boot, results: &Results) {
        let text = |key: &str| boot.gamedata.texts.get(key).unwrap_or_default();
        let directory = &state.snow_war.directory;
        let games = directory.free_games_left;
        let is_after_game = results.state == ResultsState::AfterGame;
        let is_pending = results.state == ResultsState::PendingRematch;
        let has_buttons = matches!(results.state, ResultsState::Results | ResultsState::PendingRematch | ResultsState::AfterGame);
        let shows_games = has_buttons && !is_pending && !self.plays_again && !directory.has_unlimited_games && games != -1;
        let root = &mut window.root;
        show(root, "buttonsContainer", has_buttons);
        show(root, "statusContainer", shows_games);
        caption(root, "games_left", &games.to_string());
        if let Some(stroke) = root.find_mut("games_left_stroke") {
            text_color(stroke, if games == 0 { NO_GAMES } else { BLUE });
        }
        show(root, "status.text_get_vip", false);
        show(root, "status.text_get_more_games", true);
        show(root, "button_buy_games", games == 0);
        show(root, REMATCH, games != 0 && !is_after_game);
        show(root, PLAY_AGAIN, games != 0 && is_after_game && !self.plays_again);
        let (key, color) = if is_pending { ("snowwar.please_wait", DISABLED) } else { ("snowwar.rematch", READY) };
        for (name, color) in [(REMATCH, color), (PLAY_AGAIN, READY)] {
            if let Some(button) = root.find_mut(name) {
                button.colorize(color);
            }
        }
        caption(root, REMATCH, &text(key).fill_param("seconds", &results.seconds_left().to_string()));
        window.enable(REMATCH, !is_pending);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn teams_keep_their_colours() {
        assert_eq!((team_color(1), team_color(2)), (BLUE, RED));
    }
}
