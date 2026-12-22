use proto::messages::games::{GameObject, HumanData, MachineData, PileData, SnowballData, SnowmanData, TreeData};

use super::{HumanRef, ObjectRef, OwnPlayer, Stage};
use crate::event::Effect;
use crate::ghost::GhostMode;
use crate::grid::{Occupant, TilePosition};
use crate::human::Human;
use crate::location::Location;
use crate::snowball::Snowball;
use crate::supply::{SnowballMachine, SnowballPile};
use crate::target::{Snowman, Tree};

impl Stage {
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

    pub(super) fn detach(&mut self, id: i32, object: ObjectRef) {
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

    pub(super) fn doom(&mut self, id: i32, object: ObjectRef) {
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

    pub(super) fn list_snowball(&mut self, snowball: Snowball) {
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

    pub(crate) fn remove(&mut self, human: HumanRef) {
        let id = self.human_at(human).id;
        self.doom(id, ObjectRef::Human(human));
        self.humans[human.0].leave_tiles(human, &mut self.grid);
    }
}
