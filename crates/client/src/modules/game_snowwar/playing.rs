use framework::Bus;
use proto::messages::games::{GameLevel, GameMode, GameStatus, Trajectory};
use snowwar::{Effect, Game, GhostMode, Human, Posture, SoundCue, TilePosition};

use super::event::SnowWarEvent;
use super::{emit, play, post};
use crate::host::{Client, Event, Modifiers};
use crate::modules::game_sound::{Cue, SoundRequest};

const MILLISECONDS: f64 = 1000.0;
const LAST_SECONDS: std::ops::RangeInclusive<i32> = 1..=5;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SnowballButton {
    pub is_held: bool,
    pub is_waiting: bool,
}

#[derive(Debug)]
pub struct Match {
    pub game: Game,
    pub button: SnowballButton,
    pub stage_seconds: i32,
    time_left: i32,
    is_walk_sounding: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pace {
    Starting,
    Running,
}

impl Match {
    pub(super) fn new(level: &GameLevel, mode: GameMode, teams: i32, own_user: i32, ghost: GhostMode) -> Self {
        Self {
            game: Game::new(level, mode, teams, own_user, ghost),
            button: SnowballButton::default(),
            stage_seconds: 0,
            time_left: 0,
            is_walk_sounding: false,
        }
    }

    pub fn time_left(&self) -> i32 {
        self.time_left
    }

    pub fn own_human(&self) -> Option<&Human> {
        self.game.own_human()
    }

    pub(super) fn receive(&mut self, status: GameStatus) {
        self.game.receive(status);
    }

    pub(super) fn advance(&mut self, dt: f32, pace: Pace, bus: &mut Bus<Client>) {
        let played = self.game.subturns_played();
        if let Some(request) = self.game.advance(f64::from(dt) * MILLISECONDS) {
            post(bus, &request);
        }
        self.dispatch_effects(bus);
        if pace == Pace::Starting || self.game.subturns_played() != played {
            self.update_walk_sound(bus);
            self.update_time_left(bus);
        }
    }

    pub(super) fn dispatch_effects(&mut self, bus: &mut Bus<Client>) {
        let own = self.game.own_id();
        let mut is_wait_over = false;
        for effect in self.game.drain_effects() {
            match effect {
                Effect::Sound(cue) => play(bus, sound(cue)),
                Effect::SnowballWaitOver { human } => is_wait_over |= Some(human) == own,
                Effect::PlayerHit { victim, .. } if Some(victim) == own => emit(bus, SnowWarEvent::OwnScoreLost),
                Effect::PlayerHit { attacker, .. } if Some(attacker) == own => emit(bus, SnowWarEvent::OwnScoreGained),
                Effect::PlayerHit { .. } => {}
                Effect::HumanRemoved { human } => emit(bus, SnowWarEvent::HumanRemoved { human }),
                Effect::SnowballRemoved { snowball, splash } => emit(bus, SnowWarEvent::SnowballRemoved { snowball, splash }),
                Effect::OutOfSync(desync) => emit(bus, SnowWarEvent::OutOfSync(desync)),
            }
        }
        if is_wait_over {
            self.finish_wait(bus);
        }
    }

    fn finish_wait(&mut self, bus: &mut Bus<Client>) {
        self.button.is_waiting = false;
        bus.emit(Event::Sound(SoundRequest::Stop(Cue::SwMakeSnowball)));
        emit(bus, SnowWarEvent::SnowballWaitOver);
        if self.button.is_held {
            self.make_snowball(bus);
        }
    }

    fn update_walk_sound(&mut self, bus: &mut Bus<Client>) {
        let is_anyone_running = self.game.stage().humans().any(|human| human.posture() == Posture::Run);
        if is_anyone_running == self.is_walk_sounding {
            return;
        }
        self.is_walk_sounding = is_anyone_running;
        let request = if is_anyone_running { SoundRequest::Loop(Cue::SwWalk, u32::MAX) } else { SoundRequest::Stop(Cue::SwWalk) };
        bus.emit(Event::Sound(request));
    }

    fn update_time_left(&mut self, bus: &mut Bus<Client>) {
        let left = self.stage_seconds - self.game.elapsed_seconds();
        if left == self.time_left || self.own_human().is_none() {
            return;
        }
        self.time_left = left;
        if LAST_SECONDS.contains(&left) {
            play(bus, Cue::CallForHelp);
        }
        emit(bus, SnowWarEvent::TimeLeft(left));
    }

    pub(super) fn make_snowball(&mut self, bus: &mut Bus<Client>) {
        if let Some(message) = self.game.make_snowball() {
            post(bus, &message);
            self.button.is_waiting = true;
            play(bus, Cue::SwMakeSnowball);
            emit(bus, SnowWarEvent::SnowballWaitStarted);
        }
    }

    pub(super) fn click_tile(&mut self, tile: TilePosition, modifiers: Modifiers, bus: &mut Bus<Client>) {
        match lob(modifiers) {
            Some(trajectory) => {
                if let Some(message) = self.game.throw_at(tile, trajectory) {
                    post(bus, &message);
                }
            }
            None => {
                if let Some(message) = self.game.move_to(tile) {
                    post(bus, &message);
                }
            }
        }
    }

    pub(super) fn click_human(&mut self, id: i32, modifiers: Modifiers, bus: &mut Bus<Client>) {
        let own = self.game.own_human();
        let is_own = Some(id) == self.game.own_id() || own.is_some_and(|own| own.ghost_id() == id);
        if is_own {
            self.make_snowball(bus);
            return;
        }
        let Some((own, other)) = own.zip(self.game.stage().human(id)) else { return };
        let is_rival = own.team != other.team || (self.game.stage().mode == GameMode::DeathMatch && !other.is_ghost());
        if is_rival && let Some(message) = self.game.throw_at_human(id, lob(modifiers).unwrap_or(Trajectory::DEFAULT)) {
            post(bus, &message);
        }
    }
}

fn lob(modifiers: Modifiers) -> Option<Trajectory> {
    match (modifiers.alt, modifiers.shift) {
        (true, true) => Some(Trajectory::SHORT_LOB),
        (true, false) => Some(Trajectory::LONG_LOB),
        (false, true) => Some(Trajectory::QUICK_THROW),
        (false, false) => None,
    }
}

fn sound(cue: SoundCue) -> Cue {
    match cue {
        SoundCue::GetSnowball => Cue::SwGetSnowball,
        SoundCue::Hit => Cue::SwHit1,
        SoundCue::KnockDown => Cue::SwHit3,
        SoundCue::Miss => Cue::SwMiss,
        SoundCue::Throw => Cue::SwThrow,
    }
}
