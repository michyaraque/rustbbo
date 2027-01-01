use super::super::area::{Area, turned};
use crate::api::{Furniture, Inventory, Room};
use crate::belongings::OwnedFurni;
use crate::objects::Tile;
use crate::room::{Direction, Furni, FurniId};

const KINDS: [(&str, (i32, i32)); 6] = [
    ("tile_stackmagic", (1, 1)),
    ("tile_stackmagic1", (2, 1)),
    ("tile_stackmagic2", (2, 2)),
    ("tile_stackmagic4x4", (4, 4)),
    ("tile_stackmagic6x6", (6, 6)),
    ("tile_stackmagic8x8", (8, 8)),
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Place {
    pub tile: Tile,
    pub direction: Direction,
    pub height: f32,
}

impl Place {
    pub(super) fn of(furni: &Furni) -> Option<Self> {
        furni.tile.map(|tile| Self { tile, direction: furni.direction, height: furni.height })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Source {
    InTheRoom(FurniId, Place),
    Mine(OwnedFurni),
    Lent,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Pick {
    pub source: Source,
    pub code: &'static str,
    pub at: Tile,
    pub direction: Direction,
}

pub(super) fn area_of(furni: &Furni) -> Option<Area> {
    let size = (i32::from(furni.class.width), i32::from(furni.class.length));
    Some(Area::of_size(furni.tile?, turned(size, furni.direction)))
}

pub(super) fn is_pad(code: &str) -> bool {
    KINDS.iter().any(|(known, _)| *known == code)
}

fn place_for(size: (i32, i32), wanted: Area) -> Option<(Tile, Direction)> {
    let directions: &[Direction] = if size.0 == size.1 { &[Direction::North] } else { &[Direction::North, Direction::East] };
    let on_floor = |area: Area| area.tiles().all(|tile| Room.floor_height(tile).is_some());
    directions.iter().find_map(|&direction| {
        let (width, length) = turned(size, direction);
        let shifts = (0..length).flat_map(|y| (0..width).map(move |x| (x, y)));
        let mut corners = shifts.map(|(x, y)| Tile { x: wanted.from.x - x, y: wanted.from.y - y });
        let fits = |corner: &Tile| {
            let covered = Area::of_size(*corner, (width, length));
            covered.covers(wanted) && on_floor(covered)
        };
        corners.find(fits).map(|corner| (corner, direction))
    })
}

fn source(code: &str) -> Option<Source> {
    let here = Furniture.of_class(code).into_iter().find_map(|furni| Some(Source::InTheRoom(furni.id, Place::of(&furni)?)));
    here.or_else(|| Inventory.find(code).map(Source::Mine)).or_else(|| Inventory.is_lent(code).then_some(Source::Lent))
}

pub(super) fn choose(wanted: Area) -> Option<Pick> {
    KINDS.iter().find_map(|&(code, size)| {
        let (at, direction) = place_for(size, wanted)?;
        Some(Pick { source: source(code)?, code, at, direction })
    })
}
