use crate::event::{Effect, SoundCue};
use crate::ghost::GhostMode;
use crate::grid::{Grid, Occupant, TilePosition, ghost_id_of};
use crate::human::Human;
use crate::location::Location;
use crate::math::iterate_seed;
use crate::snowball::Snowball;
use crate::supply::{SnowballMachine, SnowballPile, take_snowballs};
use crate::target::{Snowman, Tree};
use proto::messages::games::{
    GameLevel, GameMode, GameObject, HUMAN_OBJECT, HumanData, MACHINE_OBJECT, MachineData, PILE_OBJECT, PileData, SNOWBALL_OBJECT,
    SNOWMAN_OBJECT, SnowballData, SnowmanData, SnowmanOutcome, TREE_OBJECT, Trajectory, TreeData,
};

const SCORE_ON_HIT: i32 = 1;
const SCORE_ON_KNOCK_DOWN: i32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct HumanRef(usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ObjectRef {
    Human(HumanRef),
    Snowball(usize),
    Machine(usize),
    Pile(usize),
    Tree(usize),
    Snowman(usize),
}

impl ObjectRef {
    pub fn is_human(self) -> bool {
        matches!(self, Self::Human(_))
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct OwnPlayer {
    pub user_id: i32,
    pub ghost_mode: GhostMode,
}

#[derive(Debug, Clone, Copy)]
pub enum ObjectView<'a> {
    Human(&'a Human),
    Snowball(&'a Snowball),
    Machine(&'a SnowballMachine),
    Pile(&'a SnowballPile),
    Tree(&'a Tree),
    Snowman(&'a Snowman),
}

#[derive(Debug, Clone, Default)]
pub struct Stage {
    pub mode: GameMode,
    grid: Grid,
    objects: Vec<(i32, ObjectRef)>,
    humans: Vec<Human>,
    snowballs: Vec<Snowball>,
    free_snowballs: Vec<usize>,
    machines: Vec<SnowballMachine>,
    piles: Vec<SnowballPile>,
    trees: Vec<Tree>,
    snowmen: Vec<Snowman>,
    doomed: Vec<i32>,
    defeated_bots: Vec<i32>,
    snowman_tile_blocked: bool,
    team_scores: Vec<i32>,
    effects: Vec<Effect>,
}

impl Stage {
    pub fn new(level: &GameLevel, mode: GameMode, teams: i32) -> Self {
        Self { mode, grid: Grid::new(level), team_scores: vec![0; teams.clamp(0, 8) as usize], ..Self::default() }
    }

    pub fn grid(&self) -> &Grid {
        &self.grid
    }

    pub fn team_scores(&self) -> &[i32] {
        &self.team_scores
    }

    pub fn objects(&self) -> impl Iterator<Item = ObjectView<'_>> {
        self.objects.iter().map(|(_, object)| self.view(*object))
    }

    pub fn humans(&self) -> impl Iterator<Item = &Human> {
        self.objects.iter().filter_map(|(_, object)| match object {
            ObjectRef::Human(human) => Some(self.human_at(*human)),
            _ => None,
        })
    }

    pub fn human(&self, id: i32) -> Option<&Human> {
        self.find_human(id).map(|human| self.human_at(human))
    }

    pub fn snapshot(&self) -> Vec<GameObject> {
        self.objects().filter_map(ObjectView::to_data).collect()
    }

    pub fn snowman(&self) -> Option<&Snowman> {
        self.snowman_index().map(|index| &self.snowmen[index])
    }

    pub fn drain_effects(&mut self) -> std::vec::Drain<'_, Effect> {
        self.effects.drain(..)
    }

    pub(crate) fn push_effect(&mut self, effect: Effect) {
        self.effects.push(effect);
    }

    fn view(&self, object: ObjectRef) -> ObjectView<'_> {
        match object {
            ObjectRef::Human(human) => ObjectView::Human(self.human_at(human)),
            ObjectRef::Snowball(index) => ObjectView::Snowball(&self.snowballs[index]),
            ObjectRef::Machine(index) => ObjectView::Machine(&self.machines[index]),
            ObjectRef::Pile(index) => ObjectView::Pile(&self.piles[index]),
            ObjectRef::Tree(index) => ObjectView::Tree(&self.trees[index]),
            ObjectRef::Snowman(index) => ObjectView::Snowman(&self.snowmen[index]),
        }
    }

    pub(crate) fn human_at(&self, human: HumanRef) -> &Human {
        &self.humans[human.0]
    }

    pub(crate) fn human_at_mut(&mut self, human: HumanRef) -> &mut Human {
        &mut self.humans[human.0]
    }

    pub(crate) fn find(&self, id: i32) -> Option<ObjectRef> {
        self.objects.iter().find(|(known, _)| *known == id).map(|(_, object)| *object)
    }

    pub(crate) fn find_human(&self, id: i32) -> Option<HumanRef> {
        match self.find(id)? {
            ObjectRef::Human(human) => Some(human),
            _ => None,
        }
    }

    fn snowman_index(&self) -> Option<usize> {
        self.objects.iter().find_map(|(_, object)| match object {
            ObjectRef::Snowman(index) => Some(*index),
            _ => None,
        })
    }

    fn list(&mut self, id: i32, object: ObjectRef) {
        if self.find(id).is_none() {
            self.objects.push((id, object));
        }
    }

    pub(crate) fn load(&mut self, objects: Vec<GameObject>, player: OwnPlayer) -> Option<i32> {
        self.remove_all();
        let mut own = None;
        for object in objects {
            match object {
                GameObject::Human(data) => {
                    let is_own = data.variables.bot == 0 && data.variables.user_id == player.user_id;
                    let human = self.add_human(data);
                    if is_own && let Some(human) = human {
                        own = Some(self.human_at(human).id);
                        if player.ghost_mode != GhostMode::Disabled {
                            self.add_ghost_of(human);
                        }
                    }
                }
                GameObject::Snowball(data) => self.add_snowball(&data),
                GameObject::Machine(data) => self.add_machine(&data),
                GameObject::Pile(data) => self.add_pile(&data),
                GameObject::Tree(data) => self.add_tree(&data),
                GameObject::Snowman(data) => self.add_snowman(&data),
            }
        }
        own
    }

    pub(crate) fn reload(&mut self, objects: Vec<GameObject>, player: OwnPlayer) -> Option<i32> {
        self.grid.clear_occupants();
        self.remove_all();
        self.humans.clear();
        self.snowballs.clear();
        self.free_snowballs.clear();
        self.machines.clear();
        self.piles.clear();
        self.trees.clear();
        self.snowmen.clear();
        self.load(objects, player)
    }

    fn remove_all(&mut self) {
        for (id, object) in std::mem::take(&mut self.objects) {
            self.detach(id, object);
        }
        self.defeated_bots.clear();
    }

    fn detach(&mut self, id: i32, object: ObjectRef) {
        match object {
            ObjectRef::Human(human) => {
                self.humans[human.0].leave_tiles(human, &mut self.grid);
                self.effects.push(Effect::HumanRemoved { human: id });
            }
            ObjectRef::Snowball(index) => {
                let snowball = &self.snowballs[index];
                let splash = (!snowball.active).then_some(snowball.location);
                self.effects.push(Effect::SnowballRemoved { snowball: id, splash });
                self.free_snowballs.push(index);
            }
            ObjectRef::Snowman(index) => {
                let position = TilePosition::containing(self.snowmen[index].location);
                if let Some(tile) = self.grid.tile_mut(position)
                    && tile.occupant.is_some_and(|occupant| occupant.object == object)
                {
                    tile.occupant = None;
                }
            }
            ObjectRef::Machine(_) | ObjectRef::Pile(_) | ObjectRef::Tree(_) => {}
        }
    }

    fn doom(&mut self, id: i32, object: ObjectRef) {
        self.doomed.push(id);
        match object {
            ObjectRef::Human(human) => self.humans[human.0].active = false,
            ObjectRef::Snowball(index) => self.snowballs[index].active = false,
            ObjectRef::Machine(index) => self.machines[index].active = false,
            ObjectRef::Pile(index) => self.piles[index].active = false,
            ObjectRef::Tree(index) => self.trees[index].active = false,
            ObjectRef::Snowman(index) => self.snowmen[index].active = false,
        }
    }

    fn occupy(&mut self, position: TilePosition, object: ObjectRef, id: i32) -> bool {
        self.grid.tile_mut(position).is_some_and(|tile| tile.occupy(Occupant { object, id }))
    }

    fn add_human(&mut self, data: HumanData) -> Option<HumanRef> {
        let human = HumanRef(self.humans.len());
        let entered = Human::enter(data, human, &mut self.grid)?;
        self.list(entered.id, ObjectRef::Human(human));
        self.humans.push(entered);
        Some(human)
    }

    fn add_ghost_of(&mut self, own: HumanRef) {
        let ghost = self.human_at(own).ghost_of();
        if self.find(ghost.id).is_none() {
            self.objects.push((ghost.id, ObjectRef::Human(HumanRef(self.humans.len()))));
            self.humans.push(ghost);
        }
    }

    pub(crate) fn join(&mut self, data: HumanData) {
        let tile = TilePosition { x: data.variables.tile_x, y: data.variables.tile_y };
        if self.find(data.variables.id).is_none() && self.grid.tile(tile).is_some_and(|tile| tile.is_free()) {
            self.add_human(data);
        }
    }

    fn list_snowball(&mut self, snowball: Snowball) {
        if self.find(snowball.id).is_some() {
            return;
        }
        let index = match self.free_snowballs.pop() {
            Some(index) => {
                self.snowballs[index] = snowball;
                index
            }
            None => {
                self.snowballs.push(snowball);
                self.snowballs.len() - 1
            }
        };
        self.objects.push((snowball.id, ObjectRef::Snowball(index)));
    }

    fn add_snowball(&mut self, data: &SnowballData) {
        let thrower = self.find_human(data.thrower);
        self.list_snowball(Snowball::from_data(data, thrower));
    }

    fn add_machine(&mut self, data: &MachineData) {
        let tile = TilePosition::containing(Location::flat(data.x, data.y));
        if !self.grid.has_tile(tile) {
            return;
        }
        let object = ObjectRef::Machine(self.machines.len());
        self.machines.push(SnowballMachine::new(data, tile));
        self.occupy(tile, object, data.id);
        self.list(data.id, object);
    }

    fn add_pile(&mut self, data: &PileData) {
        let tile = TilePosition::containing(Location::flat(data.x, data.y));
        if !self.grid.has_tile(tile) {
            return;
        }
        let object = ObjectRef::Pile(self.piles.len());
        self.piles.push(SnowballPile::new(data, tile));
        if data.snowballs > 0 {
            self.occupy(tile, object, data.id);
        }
        self.list(data.id, object);
    }

    fn add_tree(&mut self, data: &TreeData) {
        let position = TilePosition::containing(Location::flat(data.x, data.y));
        let tree = Tree::new(data, position);
        let object = ObjectRef::Tree(self.trees.len());
        let Some(tile) = self.grid.tile_mut(position) else { return };
        if tree.is_standing() {
            tile.occupy(Occupant { object, id: data.id });
        }
        tile.raise(-i64::from(data.height));
        tile.blocked = true;
        self.trees.push(tree);
        self.list(data.id, object);
    }

    fn add_snowman(&mut self, data: &SnowmanData) {
        let snowman = Snowman::new(data);
        let position = TilePosition::containing(snowman.location);
        let object = ObjectRef::Snowman(self.snowmen.len());
        if !self.occupy(position, object, snowman.id) {
            return;
        }
        if !self.snowman_tile_blocked
            && let Some(tile) = self.grid.tile_mut(position)
        {
            tile.blocked = true;
            tile.raise(-i64::from(snowman.height));
            self.snowman_tile_blocked = true;
        }
        self.snowmen.push(snowman);
        self.list(snowman.id, object);
    }

    pub(crate) fn subturn(&mut self) {
        for index in 0..self.objects.len() {
            match self.objects[index].1 {
                ObjectRef::Human(human) => self.humans[human.0].subturn(human, &mut self.grid, &mut self.effects),
                ObjectRef::Snowball(snowball) => self.fly(snowball),
                ObjectRef::Machine(_) | ObjectRef::Pile(_) | ObjectRef::Tree(_) | ObjectRef::Snowman(_) => {}
            }
        }
        for index in 0..self.doomed.len() {
            let id = self.doomed[index];
            if let Some(position) = self.objects.iter().position(|(known, _)| *known == id) {
                let (_, object) = self.objects.remove(position);
                self.detach(id, object);
            }
        }
        self.doomed.clear();
        if let Some(index) = self.snowman_index() {
            self.snowmen[index].resolve_outcome();
        }
    }

    fn fly(&mut self, index: usize) {
        if !self.snowballs[index].active {
            return;
        }
        self.snowballs[index].advance();
        let snowball = self.snowballs[index];
        if !self.strike(&snowball) {
            if !self.is_grounded(&snowball) {
                return;
            }
            self.effects.push(Effect::Sound(SoundCue::Miss));
        }
        self.doom(snowball.id, ObjectRef::Snowball(index));
    }

    fn is_grounded(&self, snowball: &Snowball) -> bool {
        let ground = self.grid.tile(TilePosition::containing(snowball.location)).map_or(0, |tile| tile.height);
        snowball.location.z < 1 || snowball.location.z < ground
    }

    fn strike(&mut self, snowball: &Snowball) -> bool {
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

    pub(crate) fn remove(&mut self, human: HumanRef) {
        let id = self.human_at(human).id;
        self.doom(id, ObjectRef::Human(human));
        self.humans[human.0].leave_tiles(human, &mut self.grid);
    }

    pub(crate) fn change_move_target(&mut self, human: HumanRef, target: Location) {
        self.humans[human.0].change_move_target(target, &mut self.effects);
    }

    pub(crate) fn throw(&mut self, human: HumanRef, target: Location) {
        self.human_at_mut(human).throw_at(target);
        self.effects.push(Effect::Sound(SoundCue::Throw));
    }

    pub(crate) fn create_snowball(&mut self, id: i32, human: HumanRef, target: Location, trajectory: Trajectory) {
        let thrower = self.human_at(human);
        if thrower.is_bot() && (!thrower.active || thrower.is_defeated_bot()) {
            return;
        }
        self.list_snowball(Snowball::thrown(id, thrower.location, target, trajectory, human, thrower.id));
    }

    pub(crate) fn fill_machine(&mut self, giver: ObjectRef) {
        if let ObjectRef::Machine(index) = giver {
            self.machines[index].create_snowball();
        }
    }

    pub(crate) fn give_snowball(&mut self, human: HumanRef, giver: ObjectRef) {
        if !self.human_at(human).has_room_for_snowballs() {
            return;
        }
        let taken = match giver {
            ObjectRef::Machine(index) => take_snowballs(&mut self.machines[index].snowballs, 1),
            ObjectRef::Pile(index) => {
                let pile = &mut self.piles[index];
                let taken = take_snowballs(&mut pile.snowballs, 1);
                if pile.snowballs <= 0
                    && let Some(tile) = self.grid.tile_mut(pile.tile)
                {
                    tile.occupant = None;
                }
                taken
            }
            _ => 0,
        };
        if taken <= 0 {
            return;
        }
        let picks_visibly = self.mode == GameMode::Cooperative;
        let receiver = self.human_at_mut(human);
        receiver.snowballs += taken;
        if picks_visibly {
            receiver.start_bot_picking();
        }
        let ghost = ghost_id_of(receiver.id);
        if let Some(ghost) = self.find_human(ghost) {
            self.human_at_mut(ghost).snowballs += taken;
        }
        self.effects.push(Effect::Sound(SoundCue::GetSnowball));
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

    pub(crate) fn checksum(&mut self, turn: i32) -> i64 {
        let mut total = i64::from(iterate_seed(turn));
        for index in 0..self.objects.len() {
            let object = self.objects[index].1;
            if let ObjectRef::Human(human) = object
                && self.human_at(human).is_ghost()
            {
                let ghost = self.human_at_mut(human);
                ghost.trail.record(turn, ghost.location);
                continue;
            }
            total += self.object_sum(object);
        }
        total
    }

    fn object_sum(&self, object: ObjectRef) -> i64 {
        let (active, kind) = match object {
            ObjectRef::Human(human) => (self.human_at(human).active, HUMAN_OBJECT),
            ObjectRef::Snowball(index) => (self.snowballs[index].active, SNOWBALL_OBJECT),
            ObjectRef::Machine(index) => (self.machines[index].active, MACHINE_OBJECT),
            ObjectRef::Pile(index) => (self.piles[index].active, PILE_OBJECT),
            ObjectRef::Tree(index) => (self.trees[index].active, TREE_OBJECT),
            ObjectRef::Snowman(index) => (self.snowmen[index].active, SNOWMAN_OBJECT),
        };
        if !active {
            return 0;
        }
        i64::from(kind)
            + match object {
                ObjectRef::Human(human) => weighted_sum(&self.human_at(human).variables()),
                ObjectRef::Snowball(index) => weighted_sum(&self.snowballs[index].variables()),
                ObjectRef::Machine(index) => weighted_sum(&self.machines[index].variables()),
                ObjectRef::Pile(index) => weighted_sum(&self.piles[index].variables()),
                ObjectRef::Tree(index) => weighted_sum(&self.trees[index].variables()),
                ObjectRef::Snowman(index) => weighted_sum(&self.snowmen[index].variables()),
            }
    }
}

fn weighted_sum(variables: &[i64]) -> i64 {
    variables.iter().zip(2..).map(|(value, weight)| value * weight).sum()
}
