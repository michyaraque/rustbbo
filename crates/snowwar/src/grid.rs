use crate::direction::Direction8;
use crate::location::Location;
use crate::stage::ObjectRef;
use proto::messages::games::{FuseObject, GameLevel};

pub const TILE_WIDTH: i64 = 3200;
pub const HALF_TILE_WIDTH: i64 = TILE_WIDTH / 2;
const HOLE: char = 'x';
const MAXIMUM_SIDE: i32 = 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TilePosition {
    pub x: i32,
    pub y: i32,
}

impl TilePosition {
    pub fn containing(location: Location) -> Self {
        let tile = |value: i64| i32::try_from((value + HALF_TILE_WIDTH) / TILE_WIDTH).unwrap_or(-1);
        Self { x: tile(location.x), y: tile(location.y) }
    }

    pub fn location(self) -> Location {
        Location::flat(i64::from(self.x) * TILE_WIDTH, i64::from(self.y) * TILE_WIDTH)
    }

    pub fn neighbour(self, direction: Direction8) -> Self {
        let (x, y) = direction.unit();
        Self { x: self.x + x, y: self.y + y }
    }

    pub(crate) fn contains(self, location: Location) -> bool {
        let center = self.location();
        (center.x - location.x).abs() < HALF_TILE_WIDTH && (center.y - location.y).abs() < HALF_TILE_WIDTH
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Occupant {
    pub object: ObjectRef,
    pub id: i32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Furniture {
    #[default]
    None,
    Walkable,
    Blocking,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Tile {
    pub occupant: Option<Occupant>,
    pub height: i64,
    pub blocked: bool,
    furniture: Furniture,
}

impl Tile {
    pub fn raise(&mut self, height: i64) {
        self.height = (self.height + height).max(0);
    }

    pub fn is_free(&self) -> bool {
        self.furniture != Furniture::Blocking && self.occupant.is_none() && !self.blocked
    }

    pub fn is_free_for_ghost(&self, ghost_id: i32) -> bool {
        let is_own_human = |occupant: Occupant| occupant.object.is_human() && ghost_id_of(occupant.id) == ghost_id;
        self.furniture != Furniture::Blocking && self.occupant.is_none_or(is_own_human) && !self.blocked
    }

    pub fn occupy(&mut self, occupant: Occupant) -> bool {
        let free = self.occupant.is_none();
        if free {
            self.occupant = Some(occupant);
        }
        free
    }

    pub fn remove_human(&mut self) {
        if self.occupant.is_some_and(|occupant| occupant.object.is_human()) {
            self.occupant = None;
        }
    }

    fn furnish(&mut self, object: &FuseObject) {
        self.furniture = match self.furniture {
            Furniture::None if object.can_stand_on => Furniture::Walkable,
            _ => Furniture::Blocking,
        };
        self.raise(i64::from(object.height));
    }
}

pub(crate) fn ghost_id_of(id: i32) -> i32 {
    id.wrapping_add(1).wrapping_neg()
}

#[derive(Debug, Clone, Default)]
pub struct Grid {
    width: i32,
    height: i32,
    tiles: Vec<Option<Tile>>,
}

impl Grid {
    pub(crate) fn new(level: &GameLevel) -> Self {
        let (width, height) = (level.width.clamp(0, MAXIMUM_SIDE), level.height.clamp(0, MAXIMUM_SIDE));
        let mut tiles = Vec::with_capacity(width as usize * height as usize);
        for row in level.height_map.split('\r').take(height as usize) {
            let mut columns = row.chars();
            tiles.extend((0..width).map(|_| (columns.next() != Some(HOLE)).then(Tile::default)));
        }
        tiles.resize(width as usize * height as usize, None);
        let mut grid = Self { width, height, tiles };
        level.fuse_objects.iter().for_each(|object| grid.furnish(object));
        grid
    }

    pub fn width(&self) -> i32 {
        self.width
    }

    pub fn height(&self) -> i32 {
        self.height
    }

    pub fn has_tile(&self, position: TilePosition) -> bool {
        self.tile(position).is_some()
    }

    fn index(&self, position: TilePosition) -> Option<usize> {
        let inside = (0..self.width).contains(&position.x) && (0..self.height).contains(&position.y);
        inside.then(|| position.y as usize * self.width as usize + position.x as usize)
    }

    pub(crate) fn tile(&self, position: TilePosition) -> Option<&Tile> {
        self.tiles[self.index(position)?].as_ref()
    }

    pub(crate) fn tile_mut(&mut self, position: TilePosition) -> Option<&mut Tile> {
        let index = self.index(position)?;
        self.tiles[index].as_mut()
    }

    pub(crate) fn clear_occupants(&mut self) {
        self.tiles.iter_mut().flatten().for_each(|tile| tile.occupant = None);
    }

    fn furnish(&mut self, object: &FuseObject) {
        let origin = TilePosition { x: object.x, y: object.y };
        let Some(tile) = self.tile_mut(origin) else { return };
        tile.furnish(object);
        let sideways = [Direction8::East.index(), Direction8::West.index()].contains(&object.direction);
        let (columns, rows) = if sideways { (object.y_dimension, object.x_dimension) } else { (object.x_dimension, object.y_dimension) };
        let row = (1..columns.min(self.width)).map(|x| TilePosition { x: origin.x + x, ..origin });
        let column = (1..rows.min(self.height)).map(|y| TilePosition { y: origin.y + y, ..origin });
        for position in row.chain(column) {
            if let Some(tile) = self.tile_mut(position) {
                tile.raise(i64::from(object.height));
                tile.blocked |= !object.can_stand_on;
            }
        }
    }
}
