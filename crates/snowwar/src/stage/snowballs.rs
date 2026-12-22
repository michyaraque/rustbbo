use proto::messages::games::{GameMode, Trajectory};

use super::{HumanRef, ObjectRef, Stage};
use crate::event::{Effect, SoundCue};
use crate::grid::{TilePosition, ghost_id_of};
use crate::location::Location;
use crate::snowball::Snowball;
use crate::supply::take_snowballs;

impl Stage {
    pub(super) fn fly(&mut self, index: usize) {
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
}
