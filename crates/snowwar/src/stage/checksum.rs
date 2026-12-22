use proto::messages::games::{HUMAN_OBJECT, MACHINE_OBJECT, PILE_OBJECT, SNOWBALL_OBJECT, SNOWMAN_OBJECT, TREE_OBJECT};

use super::{ObjectRef, Stage};
use crate::math::iterate_seed;

impl Stage {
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
