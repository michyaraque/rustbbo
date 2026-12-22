use proto::messages::games::LobbyPlayer;
use ui::layout::{Node, TOOL_TIP_CAPTION};

use super::set_first_picture;
use crate::host::State;
use crate::modules::game_snowwar::ResultPlayer;
use crate::modules::game_snowwar::pictures::{
    Animation, LOADING, Playing, caption, clear_picture, set_picture, show, show_default_pictures,
};
use crate::modules::game_snowwar::slots::{Image, Slots, facing, team_outfit};

const REMATCH: Animation = Animation {
    frames: &[
        "rematch_1",
        "rematch_2",
        "rematch_3",
        "rematch_4",
        "rematch_5",
        "rematch_6",
        "rematch_5",
        "rematch_4",
        "rematch_3",
        "rematch_2",
    ],
    frame_ms: 100.0,
};
const OWN_BACKGROUND: &str = "green_square";
const PLAYER: &str = "playerImage";
const SKILL: &str = "skillLevel";
const GLOW: &str = "playerScoreGlow";
const LOADING_ICON: &str = "loadingIcon";
const ADD_FRIEND: &str = "addFriend";
const HOVERED_FRIEND: &str = "add_friend_icon_green";
const SECOND_TEAM: i32 = 2;

pub struct Seat<'a> {
    pub player: &'a LobbyPlayer,
    pub column: i32,
}

struct Icon {
    row: String,
    part: &'static str,
    user_id: i32,
    playing: Playing,
}

struct Stranger {
    region: String,
    user_id: i32,
    name: String,
    team: i32,
    is_hovered: bool,
}

#[derive(Default)]
pub struct Rows {
    pub images: Slots,
    icons: Vec<Icon>,
    strangers: Vec<Stranger>,
}

fn list(column: i32) -> &'static str {
    if column == SECOND_TEAM { "team2PlayersList" } else { "team1PlayersList" }
}

fn row_name(user_id: i32) -> String {
    format!("player{user_id}")
}

fn friend_picture(team: i32) -> &'static str {
    if team == 1 { "add_friend_icon_blue" } else { "add_friend_icon_red" }
}

fn rename(row: &mut Node, name: &str, user_id: i32) -> Option<(String, (i32, i32))> {
    let node = row.find_mut(name)?;
    let renamed = format!("{name}.{user_id}");
    node.name = renamed.as_str().into();
    Some((renamed, (node.rect.w, node.rect.h)))
}

impl Rows {
    pub fn clear(&mut self, root: &mut Node) {
        self.images.clear();
        self.icons.clear();
        self.strangers.clear();
        for column in 1..=SECOND_TEAM {
            if let Some(list) = root.find_mut(list(column)) {
                list.children.clear();
            }
        }
    }

    fn portray(&mut self, row: &mut Node, user_id: i32, figure: &str, team: i32) {
        if let Some((slot, area)) = rename(row, PLAYER, user_id) {
            self.images.add(slot, area, Image::Player { outfit: team_outfit(figure, team), direction: facing(team) });
        }
    }

    fn rank(&mut self, row: &mut Node, player: &LobbyPlayer, team: i32) {
        caption(row, "playerName", &player.name);
        for name in ["playerStats", "playerScore", "playerTotalStats"] {
            show(row, name, false);
        }
        if let Some((slot, area)) = rename(row, SKILL, player.user_id) {
            self.images.add(slot, area, Image::Skill { level: player.skill_level, team });
        }
        if let Some(tooltip) = row.find_mut("scoreTooltip") {
            tooltip.visible = true;
            tooltip.vars.insert(TOOL_TIP_CAPTION.into(), format!("{}/{}", player.total_score, player.score_to_next_level).into());
        }
    }

    pub fn add_loading(&mut self, root: &mut Node, state: &mut State, seat: &Seat, is_own: bool, now_ms: f64) {
        let &Seat { player, column } = seat;
        let Some(mut row) = instantiate(state, "snowwar_results_player_team", column) else { return };
        if is_own && let Some(background) = row.find_mut("playerImageBackground") {
            set_picture(background, OWN_BACKGROUND);
        }
        self.portray(&mut row, player.user_id, &player.figure, player.team);
        self.rank(&mut row, player, player.team);
        show(&mut row, LOADING_ICON, true);
        self.icons.push(Icon {
            row: row_name(player.user_id),
            part: LOADING_ICON,
            user_id: player.user_id,
            playing: Playing::new(LOADING, now_ms),
        });
        append(root, column, row, player.user_id);
    }

    pub fn finish_loading(&mut self, root: &mut Node, pending: &[i32]) {
        self.icons.retain(|icon| {
            let is_pending = pending.contains(&icon.user_id);
            if !is_pending && let Some(node) = root.find_mut(&icon.row).and_then(|row| row.find_mut(icon.part)) {
                clear_picture(node);
            }
            is_pending
        });
    }

    pub fn add_lobby(&mut self, root: &mut Node, state: &mut State, seat: &Seat) {
        let &Seat { player, column } = seat;
        let Some(mut row) = instantiate(state, "snowwar_lobby_player_team", column) else { return };
        self.portray(&mut row, player.user_id, &player.figure, column);
        self.rank(&mut row, player, column);
        append(root, column, row, player.user_id);
    }

    pub fn add_result(&mut self, root: &mut Node, state: &mut State, entry: &ResultPlayer, is_final: bool) {
        let player = &entry.player;
        let Some(mut row) = instantiate(state, "snowwar_results_player_team", entry.team) else { return };
        self.portray(&mut row, player.user_id, &player.figure, entry.team);
        caption(&mut row, "playerName", &player.name);
        show(&mut row, "playerTotalStats", false);
        caption(&mut row, "playerHits", &player.stats.snowball_hits.to_string());
        caption(&mut row, "playerKills", &player.stats.kills.to_string());
        caption(&mut row, "playerScore", &player.score.to_string());
        if !is_final {
            show(&mut row, "playerStats", false);
            show(&mut row, "playerScore", false);
        }
        let is_own = state.me.as_ref().is_some_and(|me| me.id == player.user_id);
        let is_stranger = state.social.can_ask_for_friend(player.user_id, state.friends.contains_key(&player.user_id));
        if is_stranger
            && !is_own
            && let Some((region, _)) = rename(&mut row, ADD_FRIEND, player.user_id)
        {
            show(&mut row, &region, true);
            self.strangers.push(Stranger {
                region,
                user_id: player.user_id,
                name: player.name.clone(),
                team: entry.team,
                is_hovered: false,
            });
        }
        append(root, entry.column, row, player.user_id);
    }

    pub fn glow(&mut self, user_id: i32, now_ms: f64) {
        if self.icons.iter().all(|icon| icon.user_id != user_id) {
            self.icons.push(Icon { row: row_name(user_id), part: GLOW, user_id, playing: Playing::new(REMATCH, now_ms) });
        }
    }

    pub fn stop_glowing(&mut self, root: &mut Node) {
        self.finish_loading(root, &[]);
    }

    pub fn animate(&mut self, root: &mut Node, now_ms: f64) {
        for icon in &mut self.icons {
            let Some(frame) = icon.playing.next(now_ms) else { continue };
            if let Some(node) = root.find_mut(&icon.row).and_then(|row| row.find_mut(icon.part)) {
                set_picture(node, frame);
            }
        }
    }

    pub fn ask_friend(&mut self, root: &mut Node, path: &[String]) -> Option<(i32, String)> {
        let index = self.strangers.iter().position(|stranger| path.contains(&stranger.region))?;
        let stranger = self.strangers.swap_remove(index);
        show(root, &stranger.region, false);
        Some((stranger.user_id, stranger.name))
    }

    pub fn hover_friend(&mut self, root: &mut Node, path: &[String]) {
        for stranger in &mut self.strangers {
            let is_hovered = path.contains(&stranger.region);
            if std::mem::replace(&mut stranger.is_hovered, is_hovered) != is_hovered {
                set_first_picture(root, &stranger.region, if is_hovered { HOVERED_FRIEND } else { friend_picture(stranger.team) });
            }
        }
    }
}

fn instantiate(state: &mut State, view: &str, team: i32) -> Option<Node> {
    let team = if team == SECOND_TEAM { SECOND_TEAM } else { 1 };
    let mut row = state.instantiate(&format!("{view}_{team}"))?;
    show_default_pictures(&mut row);
    Some(row)
}

fn append(root: &mut Node, column: i32, mut row: Node, user_id: i32) {
    row.name = row_name(user_id).into();
    if let Some(list) = root.find_mut(list(column)) {
        list.children.push(row);
    }
}
