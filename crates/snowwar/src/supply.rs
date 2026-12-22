use crate::direction::Direction8;
use crate::grid::TilePosition;
use proto::messages::games::{MachineData, PileData};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnowballMachine {
    pub id: i32,
    pub fuse_object_id: i32,
    pub snowballs: i32,
    pub maximum_snowballs: i32,
    pub direction: Direction8,
    pub(crate) tile: TilePosition,
    pub(crate) active: bool,
}

impl SnowballMachine {
    pub(crate) const RADIUS: i64 = 1200;

    pub(crate) fn new(data: &MachineData, tile: TilePosition) -> Self {
        Self {
            id: data.id,
            fuse_object_id: data.fuse_object_id,
            snowballs: data.snowballs,
            maximum_snowballs: data.maximum_snowballs,
            direction: Direction8::from_index(data.direction).unwrap_or(Direction8::SouthEast),
            tile,
            active: true,
        }
    }

    pub(crate) fn create_snowball(&mut self) {
        if self.snowballs < self.maximum_snowballs {
            self.snowballs += 1;
        }
    }

    pub(crate) fn variables(&self) -> [i64; 7] {
        let location = self.tile.location();
        [
            self.id.into(),
            location.x,
            location.y,
            self.direction.index().into(),
            self.maximum_snowballs.into(),
            self.snowballs.into(),
            self.fuse_object_id.into(),
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnowballPile {
    pub id: i32,
    pub fuse_object_id: i32,
    pub snowballs: i32,
    pub maximum_snowballs: i32,
    pub(crate) tile: TilePosition,
    pub(crate) active: bool,
}

impl SnowballPile {
    const RADIUS_PER_SNOWBALL: i64 = 100;

    pub(crate) fn new(data: &PileData, tile: TilePosition) -> Self {
        Self {
            id: data.id,
            fuse_object_id: data.fuse_object_id,
            snowballs: data.snowballs,
            maximum_snowballs: data.maximum_snowballs,
            tile,
            active: true,
        }
    }

    pub(crate) fn radius(&self) -> i64 {
        i64::from(self.snowballs) * Self::RADIUS_PER_SNOWBALL
    }

    pub(crate) fn variables(&self) -> [i64; 6] {
        let location = self.tile.location();
        [self.id.into(), location.x, location.y, self.maximum_snowballs.into(), self.snowballs.into(), self.fuse_object_id.into()]
    }
}

pub(crate) fn take_snowballs(stock: &mut i32, wanted: i32) -> i32 {
    let taken = wanted.min(*stock);
    *stock -= taken;
    taken
}
