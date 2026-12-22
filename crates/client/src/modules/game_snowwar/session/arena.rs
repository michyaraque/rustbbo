use framework::Bus;
use proto::messages::games::{
    EnterArena, ExitGame, FullGameStatus, GameChat, GameChatFromPlayer, GameLevel, GameStatus, LoadStageReady, SnowmanOutcome,
    StageStarting,
};
use snowwar::{GhostMode, TilePosition};

use super::super::event::{ArenaChat, ArenaChatKind, SnowWarEvent};
use super::super::playing::Match;
use super::super::{emit, play, post};
use super::{LeaveNotice, Phase, SnowWar};
use crate::host::{Client, Modifiers};
use crate::modules::game_sound::Cue;

const STAGE_READY_PERCENTAGE: i32 = 100;
const FIRST_TEAM: i32 = 1;
const CHAT_OFFSET: i32 = 300;
const FIRST_TEAM_CHAT_COLOR: u32 = 0x0000FF;
const SECOND_TEAM_CHAT_COLOR: u32 = 0xFF0000;

#[derive(Debug)]
pub struct ArenaField {
    pub field_type: i32,
    pub level: GameLevel,
}

impl SnowWar {
    pub(in crate::modules::game_snowwar) fn enter_arena(
        &mut self,
        entered: EnterArena,
        own_user: i32,
        ghost: GhostMode,
        bus: &mut Bus<Client>,
    ) {
        let EnterArena { field_type, teams, level, mode, .. } = entered;
        let is_new = self.playing.is_none();
        if is_new {
            self.mode = mode;
        }
        self.playing = Some(Box::new(Match::new(&level, self.mode, teams, own_user, ghost)));
        self.arena = Some(ArenaField { field_type, level });
        if is_new {
            self.end_arena_session(bus);
            self.has_arena_session = true;
        }
        emit(bus, SnowWarEvent::ArenaEntered);
        self.close_main_window(LeaveNotice::Skip, bus);
    }

    pub(in crate::modules::game_snowwar) fn load_stage(&mut self, bus: &mut Bus<Client>) {
        if self.arena.is_some() {
            emit(bus, SnowWarEvent::StageLoad);
        }
    }

    pub fn stage_is_ready(&self, bus: &mut Bus<Client>) {
        if self.playing.is_some() {
            post(bus, &LoadStageReady { percentage: STAGE_READY_PERCENTAGE });
        }
    }

    pub(in crate::modules::game_snowwar) fn start_stage(&mut self, stage: StageStarting, bus: &mut Bus<Client>) {
        if let Some(playing) = &mut self.playing {
            playing.game.start(stage.objects);
            playing.dispatch_effects(bus);
        }
        if self.arena.is_some() {
            self.close_loading(bus);
            play(bus, Cue::IgCountdown);
            self.phase = Phase::StageStarting;
            emit(bus, SnowWarEvent::StageStarting { countdown: stage.countdown });
        }
    }

    pub(in crate::modules::game_snowwar) fn run_stage(&mut self, seconds: i32, bus: &mut Bus<Client>) {
        if let Some(playing) = &mut self.playing {
            playing.game.restart_clock();
            if seconds > 0 {
                playing.stage_seconds = seconds;
            }
        }
        if seconds > 0 {
            self.phase = Phase::StageRunning;
            emit(bus, SnowWarEvent::StageRunning { seconds });
        } else {
            self.phase = Phase::StageEnding;
            emit(bus, SnowWarEvent::StageEnding);
        }
    }

    pub(in crate::modules::game_snowwar) fn end_stage(&mut self, seconds_to_next_state: i32, bus: &mut Bus<Client>) {
        if seconds_to_next_state == 0 {
            self.reset_game(bus);
            emit(bus, SnowWarEvent::StageEnding);
        }
    }

    pub fn exit_match(&mut self, bus: &mut Bus<Client>) {
        post(bus, &ExitGame { return_to_room: true });
        self.reset_game(bus);
        self.reset_arena(bus);
    }

    pub(super) fn leave_arena(&mut self, bus: &mut Bus<Client>) {
        self.reset(bus);
        self.arena_session_ended(bus);
    }

    pub(super) fn reset_arena(&mut self, bus: &mut Bus<Client>) {
        self.end_arena_session(bus);
        if self.arena.take().is_some() {
            emit(bus, SnowWarEvent::ArenaLeft);
        }
    }

    fn end_arena_session(&mut self, bus: &mut Bus<Client>) {
        if std::mem::take(&mut self.has_arena_session) {
            self.arena_session_ended(bus);
        }
    }

    fn arena_session_ended(&mut self, bus: &mut Bus<Client>) {
        if !self.is_game_starting() {
            self.reset(bus);
        }
    }

    pub(in crate::modules::game_snowwar) fn receive_status(&mut self, status: GameStatus) {
        if let Some(playing) = &mut self.playing {
            playing.receive(status);
        }
    }

    pub(in crate::modules::game_snowwar) fn receive_full_status(&mut self, full: FullGameStatus) {
        if let Some(playing) = &mut self.playing {
            self.mode = full.mode;
            playing.game.synchronize(full);
        }
    }

    pub fn snowman_outcome(&self) -> SnowmanOutcome {
        self.results.as_ref().map_or(SnowmanOutcome::Pending, |results| results.snowman)
    }

    fn running_match(&mut self) -> Option<&mut Match> {
        self.playing.as_deref_mut().filter(|_| self.phase == Phase::StageRunning)
    }

    pub fn click_tile(&mut self, tile: TilePosition, modifiers: Modifiers, bus: &mut Bus<Client>) {
        if let Some(playing) = self.running_match() {
            playing.click_tile(tile, modifiers, bus);
        }
    }

    pub fn click_human(&mut self, id: i32, modifiers: Modifiers, bus: &mut Bus<Client>) {
        if let Some(playing) = self.running_match() {
            playing.click_human(id, modifiers, bus);
        }
    }

    pub fn press_snowball_button(&mut self, bus: &mut Bus<Client>) {
        if let Some(playing) = &mut self.playing {
            playing.button.is_held = true;
        }
        if let Some(playing) = self.running_match() {
            playing.make_snowball(bus);
        }
    }

    pub fn release_snowball_button(&mut self) {
        if let Some(playing) = &mut self.playing {
            playing.button.is_held = false;
        }
    }

    pub fn say(&self, message: String, bus: &mut Bus<Client>) {
        post(bus, &GameChat(message));
    }

    pub(in crate::modules::game_snowwar) fn receive_chat(&self, chat: GameChatFromPlayer, bus: &mut Bus<Client>) {
        self.show_chat(chat.user_id, chat.message, ArenaChatKind::Message, bus);
    }

    pub fn show_chat(&self, user_id: i32, message: String, kind: ArenaChatKind, bus: &mut Bus<Client>) {
        let Some(player) = self.players.iter().find(|player| player.user_id == user_id) else { return };
        let is_first_team = player.team == FIRST_TEAM;
        let chat = ArenaChat {
            user_id,
            message,
            name: player.name.clone(),
            figure: player.figure.clone(),
            gender: player.gender.clone(),
            team: player.team,
            offset_x: if is_first_team { -CHAT_OFFSET } else { CHAT_OFFSET },
            color: if is_first_team { FIRST_TEAM_CHAT_COLOR } else { SECOND_TEAM_CHAT_COLOR },
            kind,
        };
        emit(bus, SnowWarEvent::Chat(Box::new(chat)));
    }
}
