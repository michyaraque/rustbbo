use proto::messages::games::*;
use snowwar::{Human, Stage, TILE_WIDTH, TilePosition};

use super::field::{FURNITURE, human, is_beside};
use super::lobby::player;
use super::{DemoSnowstorm, MACHINE, OWN_USER, PILE, SIDE, SNOWMAN, WAVES};

const FIRST_BOT: i32 = 500;
const WAVE_ENEMIES: i32 = 2;

impl DemoSnowstorm {
    fn roll(&mut self, sides: u32) -> u32 {
        self.random = self.random.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (self.random >> 16) % sides
    }

    pub(super) fn decide(&mut self, stage: &Stage) -> Vec<GameEvent> {
        let mut events = Vec::new();
        for event in std::mem::take(&mut self.pending) {
            self.accept(stage, event, &mut events);
        }
        for human in stage.humans().filter(|human| human.id != OWN_USER && human.can_move() && !human.is_defeated_bot()) {
            if let Some(event) = self.guest_event(stage, human) {
                self.accept(stage, event, &mut events);
            }
        }
        let supplies = [(MACHINE, &FURNITURE[7]), (PILE, &FURNITURE[8])];
        for human in stage.humans().filter(|human| !human.is_moving && human.can_move() && human.can_make_snowballs()) {
            if let Some((machine, _)) = supplies.iter().find(|(_, piece)| is_beside(human, piece))
                && self.turns % 4 == 0
            {
                events.push(GameEvent::TakeFromMachine { human: human.id, machine: *machine });
            }
        }
        if self.turns % 20 == 0 {
            events.push(GameEvent::MachineCreatesSnowball { machine: MACHINE });
        }
        self.send_wave(stage, &mut events);
        events
    }

    fn accept(&mut self, stage: &Stage, event: GameEvent, events: &mut Vec<GameEvent>) {
        let throw = match event {
            GameEvent::ThrowAtHuman { human, target, trajectory } => {
                let Some(target) = stage.human(target) else { return };
                Some((human, target.location.x as i32, target.location.y as i32, trajectory))
            }
            GameEvent::ThrowAtPosition { human, x, y, trajectory } => Some((human, x, y, trajectory)),
            _ => None,
        };
        if let Some((human, x, y, trajectory)) = throw {
            if !stage.human(human).is_some_and(Human::can_throw_snowballs) {
                return;
            }
            events.extend([event, GameEvent::CreateSnowball { snowball: self.next_id, human, x, y, trajectory }]);
            self.next_id += 1;
        } else {
            events.push(event);
        }
    }

    fn guest_event(&mut self, stage: &Stage, human: &Human) -> Option<GameEvent> {
        match self.roll(24) {
            0 | 1 => {
                let tile = |roll: u32| (3 + roll as i32) * TILE_WIDTH as i32;
                let (x, y) = (tile(self.roll(SIDE as u32 - 6)), tile(self.roll(SIDE as u32 - 6)));
                Some(GameEvent::MoveTarget { human: human.id, x, y })
            }
            2 if human.can_throw_snowballs() => {
                if human.is_bot() {
                    let snowman = stage.snowman()?.location;
                    let (x, y) = (snowman.x as i32, snowman.y as i32);
                    return Some(GameEvent::ThrowAtPosition { human: human.id, x, y, trajectory: Trajectory::DEFAULT });
                }
                let is_rival = |other: &&Human| {
                    let is_enemy = other.team != human.team || self.mode == GameMode::DeathMatch;
                    other.id != human.id && is_enemy && !other.is_stunned() && !other.is_defeated_bot()
                };
                let target = stage
                    .humans()
                    .filter(is_rival)
                    .min_by_key(|other| (other.location.x - human.location.x).abs() + (other.location.y - human.location.y).abs())?;
                Some(GameEvent::ThrowAtHuman { human: human.id, target: target.id, trajectory: Trajectory::DEFAULT })
            }
            3 if human.snowballs < 3 => Some(GameEvent::MakeSnowball { human: human.id }),
            _ => None,
        }
    }

    fn send_wave(&mut self, stage: &Stage, events: &mut Vec<GameEvent>) {
        let Some(snowman) = stage.snowman() else { return };
        if snowman.enemies_remaining > 0 || snowman.current_wave >= WAVES || self.turns % 10 != 0 {
            return;
        }
        let wave = snowman.current_wave + 1;
        events.push(GameEvent::SnowmanWave { snowman: SNOWMAN, wave, enemies: WAVE_ENEMIES });
        for index in 0..WAVE_ENEMIES {
            let look = LobbyPlayer { user_id: 0, name: "Snow bandit".into(), team: 2, ..player(2, self.mode) };
            let tile = TilePosition { x: 10 + index * 3, y: 1 };
            events.push(GameEvent::CreateBot(Box::new(human(FIRST_BOT + wave * 10 + index, &look, tile, 1))));
        }
    }
}
