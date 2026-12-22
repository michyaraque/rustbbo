mod checksum;
mod combat;
mod objects;
mod snowballs;

use crate::event::Effect;
use crate::ghost::GhostMode;
use crate::grid::Grid;
use crate::human::Human;
use crate::location::Location;
use crate::snowball::Snowball;
use crate::supply::{SnowballMachine, SnowballPile};
use crate::target::{Snowman, Tree};
use proto::messages::games::{GameLevel, GameMode, GameObject};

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

    pub(crate) fn change_move_target(&mut self, human: HumanRef, target: Location) {
        self.humans[human.0].change_move_target(target, &mut self.effects);
    }
}
