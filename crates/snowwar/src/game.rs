use crate::arena::{Arena, PULSE_MILLISECONDS, SUBTURNS_PER_TURN};
use crate::event::Effect;
use crate::ghost::GhostMode;
use crate::grid::TilePosition;
use crate::human::{Human, Posture};
use crate::stage::{HumanRef, OwnPlayer, Stage};
use proto::messages::games::{
    FullGameStatus, GameLevel, GameMode, GameObject, GameStatus, MakeSnowball, RequestFullStatusUpdate, SetMoveTarget,
    ThrowSnowballAtHuman, ThrowSnowballAtPosition, Trajectory,
};
use std::collections::VecDeque;

const TOLERATED_TURNS_BEHIND: i32 = 3;
const TOLERATED_SUBTURNS_BEHIND: i32 = 3;
const GHOST_TURNS_CHECKED: i32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Desync {
    Behind,
    Checksum,
    Requested,
    Ghost,
}

#[derive(Debug, Clone)]
pub struct Game {
    arena: Arena,
    own_user: i32,
    own_id: Option<i32>,
    ghost_mode: GhostMode,
    current_subturn: i32,
    target_subturn: i32,
    elapsed: f64,
    last_server_turn: i32,
    server_checksums: VecDeque<(i32, i32)>,
    awaits_full_status: bool,
    wants_full_status: bool,
}

impl Game {
    pub fn new(level: &GameLevel, mode: GameMode, teams: i32, own_user: i32, ghost_mode: GhostMode) -> Self {
        Self {
            arena: Arena::new(Stage::new(level, mode, teams)),
            own_user,
            own_id: None,
            ghost_mode,
            current_subturn: 0,
            target_subturn: 0,
            elapsed: 0.0,
            last_server_turn: 0,
            server_checksums: VecDeque::new(),
            awaits_full_status: false,
            wants_full_status: false,
        }
    }

    pub fn arena(&self) -> &Arena {
        &self.arena
    }

    pub fn stage(&self) -> &Stage {
        self.arena.stage()
    }

    pub fn set_mode(&mut self, mode: GameMode) {
        self.arena.stage.mode = mode;
    }

    pub fn own_id(&self) -> Option<i32> {
        self.own_id
    }

    pub fn own_human(&self) -> Option<&Human> {
        self.stage().human(self.own_id?)
    }

    fn own_ref(&self) -> Option<HumanRef> {
        self.stage().find_human(self.own_id?)
    }

    fn ghost_ref(&self) -> Option<HumanRef> {
        self.stage().find_human(self.own_human()?.ghost_id())
    }

    pub fn subturns_played(&self) -> i32 {
        self.current_subturn
    }

    pub fn elapsed_seconds(&self) -> i32 {
        (f64::from(self.current_subturn) * PULSE_MILLISECONDS / 1000.0) as i32
    }

    pub fn drain_effects(&mut self) -> std::vec::Drain<'_, Effect> {
        self.arena.drain_effects()
    }

    pub fn start(&mut self, objects: Vec<GameObject>) {
        let own = self.arena.stage.load(objects, self.own_player());
        self.recognize(own);
    }

    pub fn restart_clock(&mut self) {
        self.current_subturn = 0;
        self.target_subturn = 0;
    }

    pub fn request_full_status(&mut self) {
        self.wants_full_status = true;
    }

    pub fn receive(&mut self, status: GameStatus) {
        let (turn, checksum) = (status.turn, status.checksum);
        for event in status.events {
            self.arena.schedule(turn.saturating_add(1), event);
        }
        self.last_server_turn = turn;
        self.server_checksums.retain(|(known, _)| *known != turn);
        self.server_checksums.push_back((turn, checksum));
        self.target_subturn = turn.saturating_add(1).saturating_mul(SUBTURNS_PER_TURN);
    }

    pub fn synchronize(&mut self, full: FullGameStatus) {
        self.set_mode(full.mode);
        let own = self.arena.stage.reload(full.objects, self.own_player());
        self.recognize(own);
        self.arena.seek(full.status.turn, full.status.checksum);
        self.server_checksums.clear();
        self.receive(full.status);
        self.current_subturn = self.target_subturn - SUBTURNS_PER_TURN;
        self.elapsed = PULSE_MILLISECONDS;
        self.awaits_full_status = false;
        if let Some(ghost) = self.ghost_ref() {
            let turn = self.last_server_turn;
            let ghost = self.arena.stage.human_at_mut(ghost);
            ghost.trail.record(turn, ghost.location);
        }
    }

    fn own_player(&self) -> OwnPlayer {
        OwnPlayer { user_id: self.own_user, ghost_mode: self.ghost_mode }
    }

    fn recognize(&mut self, own: Option<i32>) {
        self.own_id = own.or(self.own_id);
        if self.ghost_mode != GhostMode::Disabled {
            self.arena.mirror_to_ghost(self.own_id);
        }
    }

    pub fn advance(&mut self, milliseconds: f64) -> Option<RequestFullStatusUpdate> {
        self.elapsed += milliseconds;
        if self.awaits_full_status || self.elapsed <= PULSE_MILLISECONDS || self.current_subturn >= self.target_subturn {
            return None;
        }
        self.pulse();
        self.elapsed -= PULSE_MILLISECONDS;
        if self.elapsed > PULSE_MILLISECONDS {
            self.elapsed = 0.0;
        }
        for _ in TOLERATED_SUBTURNS_BEHIND..self.target_subturn - self.current_subturn {
            self.pulse();
        }
        if self.current_subturn % SUBTURNS_PER_TURN == 0 { self.verify() } else { None }
    }

    fn pulse(&mut self) {
        self.arena.pulse();
        self.current_subturn += 1;
    }

    fn verify(&mut self) -> Option<RequestFullStatusUpdate> {
        let turn = self.arena.turn() - 1;
        let computed = self.arena.checksum(turn);
        let expected = self.server_checksums.iter().find(|(known, _)| *known == turn).map(|(_, checksum)| i64::from(*checksum));
        self.server_checksums.retain(|(known, _)| *known >= turn);
        self.correct_ghost(turn);
        let differs = computed.zip(expected).is_some_and(|(computed, expected)| computed != expected);
        let (desync, reason) = if turn < self.last_server_turn - TOLERATED_TURNS_BEHIND {
            (Desync::Behind, 0)
        } else if differs {
            (Desync::Checksum, 1)
        } else if self.wants_full_status {
            (Desync::Requested, -1)
        } else {
            return None;
        };
        self.arena.stage.push_effect(Effect::OutOfSync(desync));
        self.wants_full_status = false;
        self.awaits_full_status = true;
        Some(RequestFullStatusUpdate { reason })
    }

    fn correct_ghost(&mut self, turn: i32) {
        let Some((own, ghost)) = self.own_ref().zip(self.ghost_ref()) else { return };
        let location = self.stage().human_at(own).location;
        let trail = &mut self.arena.stage.human_at_mut(ghost).trail;
        let is_near = (turn - GHOST_TURNS_CHECKED..turn + GHOST_TURNS_CHECKED).any(|turn| trail.was_near(turn, location));
        trail.forget(turn - GHOST_TURNS_CHECKED);
        if is_near || turn <= GHOST_TURNS_CHECKED {
            return;
        }
        let own = self.stage().human_at(own).clone();
        let ghost = self.arena.stage.human_at_mut(ghost);
        ghost.follow(&own);
        ghost.trail.record(turn, ghost.location);
        self.arena.stage.push_effect(Effect::OutOfSync(Desync::Ghost));
    }

    pub fn move_to(&mut self, tile: TilePosition) -> Option<SetMoveTarget> {
        let own = self.own_human()?;
        let may_lead = own.posture() != Posture::DieBack;
        let target = tile.location();
        if let Some(ghost) = self.ghost_ref().filter(|_| may_lead) {
            match self.ghost_mode {
                GhostMode::Immediate => self.arena.stage.change_move_target(ghost, target),
                GhostMode::OnSchedule | GhostMode::Disabled => self.arena.schedule_ghost_move(ghost, target),
            }
        }
        let (turn, subturn) = self.now();
        Some(SetMoveTarget { x: i32::try_from(target.x).ok()?, y: i32::try_from(target.y).ok()?, turn, subturn })
    }

    pub fn make_snowball(&mut self) -> Option<MakeSnowball> {
        self.own_human().filter(|own| own.can_make_snowballs())?;
        self.stop_ghost();
        let (turn, subturn) = self.now();
        Some(MakeSnowball { turn, subturn })
    }

    pub fn throw_at_human(&mut self, human: i32, trajectory: Trajectory) -> Option<ThrowSnowballAtHuman> {
        self.own_human().filter(|own| own.can_throw_snowballs())?;
        self.stop_ghost();
        let (turn, subturn) = self.now();
        Some(ThrowSnowballAtHuman { human, trajectory, turn, subturn })
    }

    pub fn throw_at(&mut self, tile: TilePosition, trajectory: Trajectory) -> Option<ThrowSnowballAtPosition> {
        self.own_human().filter(|own| own.can_throw_snowballs())?;
        self.stop_ghost();
        let (target, (turn, subturn)) = (tile.location(), self.now());
        Some(ThrowSnowballAtPosition { x: i32::try_from(target.x).ok()?, y: i32::try_from(target.y).ok()?, trajectory, turn, subturn })
    }

    fn now(&self) -> (i32, i32) {
        (self.arena.turn(), self.arena.subturn())
    }

    fn stop_ghost(&mut self) {
        if let Some(ghost) = self.ghost_ref() {
            self.arena.stage.human_at_mut(ghost).stop();
        }
    }
}
