use super::{SnowmanOutcome, parse_list, write_list};
use crate::wire::{Reader, WireResult, Writer};

pub const SNOWBALL_OBJECT: i32 = 1;
pub const TREE_OBJECT: i32 = 2;
pub const PILE_OBJECT: i32 = 3;
pub const MACHINE_OBJECT: i32 = 4;
pub const HUMAN_OBJECT: i32 = 5;
pub const SNOWMAN_OBJECT: i32 = 6;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Trajectory(pub i32);

impl Trajectory {
    pub const QUICK_THROW: Self = Self(0);
    pub const SHORT_LOB: Self = Self(1);
    pub const LONG_LOB: Self = Self(2);
    pub const DEFAULT: Self = Self(3);
}

int_record!(HumanVariables {
    id,
    x,
    y,
    tile_x,
    tile_y,
    body_direction,
    hit_points,
    snowballs,
    bot,
    activity_timer,
    activity_state,
    next_tile_x,
    next_tile_y,
    move_target_x,
    move_target_y,
    score,
    team,
    user_id,
});

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HumanData {
    pub variables: HumanVariables,
    pub name: String,
    pub mission: String,
    pub figure: String,
    pub gender: String,
}

impl HumanData {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { variables: HumanVariables::parse(r)?, name: r.string()?, mission: r.string()?, figure: r.string()?, gender: r.string()? })
    }

    pub fn write(&self, w: &mut Writer) {
        self.variables.write(w);
        w.str(&self.name).str(&self.mission).str(&self.figure).str(&self.gender);
    }
}

int_record!(SnowballData { id, x, y, z, direction, trajectory, time_to_live, thrower, parabola_offset, planar_velocity });
int_record!(TreeData { id, x, y, direction, height, fuse_object_id, maximum_hits, hits });
int_record!(PileData { id, x, y, maximum_snowballs, snowballs, fuse_object_id });
int_record!(MachineData { id, x, y, direction, maximum_snowballs, snowballs, fuse_object_id });
int_record!(SnowmanVariables {
    id,
    x,
    y,
    direction,
    collision_height,
    maximum_hit_points,
    hit_points,
    current_wave,
    total_waves,
    enemies_remaining,
});

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SnowmanData {
    pub variables: SnowmanVariables,
    pub outcome: SnowmanOutcome,
}

impl SnowmanData {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { variables: SnowmanVariables::parse(r)?, outcome: SnowmanOutcome::from_wire(r.int()?)? })
    }

    pub fn write(&self, w: &mut Writer) {
        self.variables.write(w);
        w.int(self.outcome.to_wire());
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GameObject {
    Human(HumanData),
    Snowball(SnowballData),
    Machine(MachineData),
    Pile(PileData),
    Tree(TreeData),
    Snowman(SnowmanData),
}

impl GameObject {
    fn parse(r: &mut Reader) -> WireResult<Option<Self>> {
        Ok(Some(match r.int()? {
            HUMAN_OBJECT => Self::Human(HumanData::parse(r)?),
            SNOWBALL_OBJECT => Self::Snowball(SnowballData::parse(r)?),
            MACHINE_OBJECT => Self::Machine(MachineData::parse(r)?),
            PILE_OBJECT => Self::Pile(PileData::parse(r)?),
            TREE_OBJECT => Self::Tree(TreeData::parse(r)?),
            SNOWMAN_OBJECT => Self::Snowman(SnowmanData::parse(r)?),
            _ => {
                r.int()?;
                return Ok(None);
            }
        }))
    }

    pub fn write(&self, w: &mut Writer) {
        match self {
            Self::Human(data) => data.write(w.int(HUMAN_OBJECT)),
            Self::Snowball(data) => data.write(w.int(SNOWBALL_OBJECT)),
            Self::Machine(data) => data.write(w.int(MACHINE_OBJECT)),
            Self::Pile(data) => data.write(w.int(PILE_OBJECT)),
            Self::Tree(data) => data.write(w.int(TREE_OBJECT)),
            Self::Snowman(data) => data.write(w.int(SNOWMAN_OBJECT)),
        }
    }
}

pub(super) fn parse_objects(r: &mut Reader) -> WireResult<Vec<GameObject>> {
    Ok(parse_list(r, GameObject::parse)?.into_iter().flatten().collect())
}

pub(super) fn write_objects(w: &mut Writer, objects: &[GameObject]) {
    write_list(w, objects, GameObject::write);
}
