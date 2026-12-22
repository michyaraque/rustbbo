use crate::human::Human;
use crate::snowball::Snowball;
use crate::stage::ObjectView;
use proto::messages::games::{
    GameObject, HumanData, HumanVariables, MachineData, PileData, SnowballData, SnowmanData, SnowmanVariables, TreeData,
};

impl ObjectView<'_> {
    pub(crate) fn to_data(self) -> Option<GameObject> {
        match self {
            Self::Human(human) => (human.active && !human.is_ghost()).then(|| GameObject::Human(human_data(human))),
            Self::Snowball(snowball) => snowball.active.then(|| GameObject::Snowball(snowball_data(snowball))),
            Self::Machine(machine) => machine.active.then(|| {
                let location = machine.tile.location();
                GameObject::Machine(MachineData {
                    id: machine.id,
                    x: wire(location.x),
                    y: wire(location.y),
                    direction: machine.direction.index(),
                    maximum_snowballs: machine.maximum_snowballs,
                    snowballs: machine.snowballs,
                    fuse_object_id: machine.fuse_object_id,
                })
            }),
            Self::Pile(pile) => pile.active.then(|| {
                let location = pile.tile.location();
                GameObject::Pile(PileData {
                    id: pile.id,
                    x: wire(location.x),
                    y: wire(location.y),
                    maximum_snowballs: pile.maximum_snowballs,
                    snowballs: pile.snowballs,
                    fuse_object_id: pile.fuse_object_id,
                })
            }),
            Self::Tree(tree) => tree.active.then(|| {
                let location = tree.tile.location();
                GameObject::Tree(TreeData {
                    id: tree.id,
                    x: wire(location.x),
                    y: wire(location.y),
                    direction: tree.direction.index(),
                    height: tree.height,
                    fuse_object_id: tree.fuse_object_id,
                    maximum_hits: tree.maximum_hits,
                    hits: tree.hits,
                })
            }),
            Self::Snowman(snowman) => snowman.active.then(|| {
                let variables = SnowmanVariables {
                    id: snowman.id,
                    x: wire(snowman.location.x),
                    y: wire(snowman.location.y),
                    direction: snowman.direction.index(),
                    collision_height: snowman.height,
                    maximum_hit_points: snowman.maximum_hit_points,
                    hit_points: snowman.hit_points,
                    current_wave: snowman.current_wave,
                    total_waves: snowman.total_waves,
                    enemies_remaining: snowman.enemies_remaining,
                };
                GameObject::Snowman(SnowmanData { variables, outcome: snowman.outcome })
            }),
        }
    }
}

fn wire(value: i64) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

fn human_data(human: &Human) -> HumanData {
    let next = human.next_tile.unwrap_or(human.tile);
    HumanData {
        variables: HumanVariables {
            id: human.id,
            x: wire(human.location.x),
            y: wire(human.location.y),
            tile_x: human.tile.x,
            tile_y: human.tile.y,
            body_direction: human.direction.index(),
            hit_points: human.hit_points,
            snowballs: human.snowballs,
            bot: human.bot,
            activity_timer: human.activity_timer,
            activity_state: human.activity.to_wire(),
            next_tile_x: next.x,
            next_tile_y: next.y,
            move_target_x: wire(human.move_target.x),
            move_target_y: wire(human.move_target.y),
            score: human.score,
            team: human.team,
            user_id: human.user_id,
        },
        name: human.name.clone(),
        mission: human.mission.clone(),
        figure: human.figure.clone(),
        gender: human.gender.clone(),
    }
}

fn snowball_data(snowball: &Snowball) -> SnowballData {
    SnowballData {
        id: snowball.id,
        x: wire(snowball.location.x),
        y: wire(snowball.location.y),
        z: wire(snowball.location.z),
        direction: snowball.direction.degrees(),
        trajectory: snowball.trajectory.0,
        time_to_live: wire(snowball.time_to_live),
        thrower: snowball.thrower_id,
        parabola_offset: wire(snowball.parabola_offset),
        planar_velocity: wire(snowball.planar_velocity),
    }
}
