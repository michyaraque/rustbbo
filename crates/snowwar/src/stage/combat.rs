use proto::messages::games::{GameMode, SnowmanOutcome};

use super::{HumanRef, ObjectRef, Stage};
use crate::event::{Effect, SoundCue};
use crate::grid::TilePosition;
use crate::human::Human;
use crate::snowball::Snowball;
use crate::supply::SnowballMachine;
use crate::target::Snowman;

const SCORE_ON_HIT: i32 = 1;
const SCORE_ON_KNOCK_DOWN: i32 = 5;

impl Stage {
    pub(super) fn strike(&mut self, snowball: &Snowball) -> bool {
        let tile = TilePosition::containing(snowball.location);
        let direction = snowball.direction.direction8();
        let around = [tile, tile.neighbour(direction), tile.neighbour(direction.rotated(-1)), tile.neighbour(direction.rotated(1))];
        let struck = if self.grid.has_tile(tile) {
            let occupants = around.iter().filter_map(|position| self.grid.tile(*position)?.occupant);
            occupants.map(|occupant| occupant.object).find(|object| self.collides(*object, snowball))
        } else {
            None
        };
        let struck = struck.or_else(|| self.nearest_human_struck(snowball));
        if let Some(object) = struck {
            self.receive_hit(object, snowball);
        }
        struck.is_some()
    }

    fn nearest_human_struck(&self, snowball: &Snowball) -> Option<ObjectRef> {
        self.objects
            .iter()
            .filter_map(|(_, object)| match object {
                ObjectRef::Human(human) => Some((*object, self.human_at(*human))),
                _ => None,
            })
            .filter(|(object, human)| human.active && self.collides(*object, snowball))
            .min_by_key(|(_, human)| human.id)
            .map(|(object, _)| object)
    }

    fn collides(&self, object: ObjectRef, snowball: &Snowball) -> bool {
        match object {
            ObjectRef::Human(index) => {
                let human = self.human_at(index);
                human.can_be_hit() && snowball.thrower != Some(index) && snowball.hits(human.location, Human::RADIUS, Human::HEIGHT)
            }
            ObjectRef::Machine(index) => {
                snowball.hits(self.machines[index].tile.location(), SnowballMachine::RADIUS, SnowballMachine::RADIUS)
            }
            ObjectRef::Pile(index) => {
                let pile = &self.piles[index];
                snowball.hits(pile.tile.location(), pile.radius(), pile.radius())
            }
            ObjectRef::Tree(index) => {
                let tree = &self.trees[index];
                snowball.hits(tree.tile.location(), tree.radius(), tree.height.into())
            }
            ObjectRef::Snowman(index) => {
                let snowman = &self.snowmen[index];
                snowball.hits(snowman.location, Snowman::RADIUS, snowman.height.into())
            }
            ObjectRef::Snowball(_) => false,
        }
    }

    fn receive_hit(&mut self, object: ObjectRef, snowball: &Snowball) {
        match object {
            ObjectRef::Human(victim) => {
                if let Some(attacker) = snowball.thrower {
                    self.hit_human(victim, attacker, snowball);
                }
                self.effects.push(Effect::Sound(SoundCue::Hit));
            }
            ObjectRef::Tree(index) => {
                let tree = &mut self.trees[index];
                if tree.is_standing() {
                    tree.hits += 1;
                }
                if !tree.is_standing()
                    && let Some(tile) = self.grid.tile_mut(tree.tile)
                {
                    tile.occupant = None;
                }
            }
            ObjectRef::Snowman(index) => {
                let is_enemy = |thrower: &Human| thrower.is_bot() && thrower.active && !thrower.is_defeated_bot();
                if snowball.thrower.is_some_and(|thrower| is_enemy(self.human_at(thrower))) {
                    self.snowmen[index].take_hit();
                }
            }
            ObjectRef::Machine(_) | ObjectRef::Pile(_) | ObjectRef::Snowball(_) => {}
        }
    }

    fn are_opponents(&self, victim: HumanRef, attacker: HumanRef) -> bool {
        let (victim, attacker) = (self.human_at(victim), self.human_at(attacker));
        !victim.is_ghost() && (victim.team != attacker.team || self.mode == GameMode::DeathMatch)
    }

    fn hit_human(&mut self, victim: HumanRef, attacker: HumanRef, snowball: &Snowball) {
        if !self.are_opponents(victim, attacker) {
            return;
        }
        if self.human_at(victim).hit_points > 0 {
            if self.human_at(victim).hit_points == 1 {
                self.humans[victim.0].fall_down(snowball.direction, &mut self.effects);
                self.add_score(attacker, SCORE_ON_KNOCK_DOWN);
                self.effects.push(Effect::Sound(SoundCue::KnockDown));
            }
            self.human_at_mut(victim).hit_points -= 1;
            if self.human_at(victim).is_defeated_bot() {
                self.bot_defeated(victim);
            }
            let (hit, thrower) = (self.human_at(victim), self.human_at(attacker));
            if !hit.is_bot() && !thrower.is_bot() {
                let effect = Effect::PlayerHit { victim: hit.id, attacker: thrower.id };
                self.effects.push(effect);
            }
        }
        self.add_score(attacker, SCORE_ON_HIT);
    }

    fn add_score(&mut self, human: HumanRef, points: i32) {
        let human = self.human_at_mut(human);
        human.score += points;
        let team = human.team;
        if let Some(score) = usize::try_from(team).ok().and_then(|team| self.team_scores.get_mut(team.checked_sub(1)?)) {
            *score += points;
        }
    }

    fn bot_defeated(&mut self, bot: HumanRef) {
        let human = self.human_at(bot);
        let id = human.id;
        if !human.active || self.defeated_bots.contains(&id) {
            return;
        }
        self.defeated_bots.push(id);
        self.humans[bot.0].leave_tiles(bot, &mut self.grid);
        for index in 0..self.objects.len() {
            let (id, object) = self.objects[index];
            if let ObjectRef::Snowball(snowball) = object
                && self.snowballs[snowball].thrower == Some(bot)
            {
                self.doom(id, object);
            }
        }
        if let Some(index) = self.snowman_index() {
            self.snowmen[index].enemy_defeated();
        }
    }

    pub(crate) fn start_wave(&mut self, snowman: ObjectRef, wave: i32, enemies: i32) {
        let ObjectRef::Snowman(index) = snowman else { return };
        if !self.snowmen[index].start_wave(wave, enemies) {
            return;
        }
        for index in 0..self.objects.len() {
            let (id, object) = self.objects[index];
            if let ObjectRef::Human(human) = object
                && self.human_at(human).is_defeated_bot()
            {
                self.doom(id, object);
            }
        }
        self.defeated_bots.clear();
    }

    pub(crate) fn finish_snowman(&mut self, snowman: ObjectRef, outcome: SnowmanOutcome) {
        if let ObjectRef::Snowman(index) = snowman {
            self.snowmen[index].finish(outcome);
        }
    }
}
