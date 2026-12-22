use proto::messages::games::*;

use super::super::room::Sink;
use super::{DemoSnowstorm, FIELD, JOIN_EVERY, OWN_USER, Sent, Step};

const OWN_FIGURE: &str = "hr-115-42.hd-195-19.ch-3030-82.lg-275-1408.sh-295-62";
pub(super) const GUESTS: [(i32, &str, &str); 3] = [
    (901, "Frostina", "hr-515-33.hd-600-3.ch-630-92.lg-700-82.sh-725-62"),
    (902, "Icicle", "hr-100-61.hd-180-7.ch-215-92.lg-280-64.sh-300-91"),
    (903, "Flurry", "hr-890-35.hd-600-8.ch-822-73.lg-720-82.sh-740-62"),
];

pub(super) fn player(index: usize, mode: GameMode) -> LobbyPlayer {
    let (user_id, name, figure) = if index == 0 { (OWN_USER, "Demo", OWN_FIGURE) } else { GUESTS[index - 1] };
    LobbyPlayer {
        user_id,
        name: name.into(),
        figure: figure.into(),
        gender: if index.is_multiple_of(2) { "M" } else { "F" }.into(),
        team: if mode == GameMode::Teams { index as i32 % 2 + 1 } else { 1 },
        skill_level: 4 + index as i32 * 7,
        total_score: 120 + index as i32 * 40,
        score_to_next_level: 300,
    }
}

pub(super) fn teams(mode: GameMode) -> i32 {
    if mode == GameMode::DeathMatch { 1 } else { 2 }
}

pub(super) fn lobby(mode: GameMode, players: usize) -> GameLobby {
    GameLobby {
        game_id: 77,
        level_name: "demo".into(),
        game_type: SNOW_WAR_GAME_TYPE,
        field_type: FIELD,
        teams: teams(mode),
        maximum_players: GUESTS.len() as i32 + 1,
        owner: "Demo".into(),
        level_entry_id: 1,
        players: (0..players).map(|index| player(index, mode)).collect(),
        mode,
    }
}

impl DemoSnowstorm {
    pub(super) fn open_lobby(&mut self, out: &mut impl Sink) -> Sent {
        self.step = Step::Joining(1);
        self.arena = None;
        self.wait(JOIN_EVERY);
        let lobby = lobby(self.mode, 1);
        out.send("Game2GameCreated", |w| lobby.write(w))
    }
}
