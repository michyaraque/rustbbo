use serde_json::{Value, json};

use super::ToolInput;
use crate::objects::Tile;
use crate::room::Direction;

const AREA: &str = "an area, as 2,3..6,8";
const BETWEEN: &str = "..";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Area {
    pub from: Tile,
    pub to: Tile,
}

pub(super) fn tile(text: &str) -> Option<Tile> {
    let (x, y) = text.split_once(',')?;
    Some(Tile { x: x.trim().parse().ok()?, y: y.trim().parse().ok()? })
}

pub(super) fn turned((width, length): (i32, i32), direction: Direction) -> (i32, i32) {
    if matches!(direction, Direction::East | Direction::West) { (length, width) } else { (width, length) }
}

impl Area {
    pub fn between(one: Tile, other: Tile) -> Self {
        let corner = |choose: fn(i32, i32) -> i32| Tile { x: choose(one.x, other.x), y: choose(one.y, other.y) };
        Self { from: corner(i32::min), to: corner(i32::max) }
    }

    pub fn of_size(from: Tile, (width, length): (i32, i32)) -> Self {
        Self { from, to: Tile { x: from.x + width.max(1) - 1, y: from.y + length.max(1) - 1 } }
    }

    pub fn written(text: &str) -> Option<Self> {
        let (one, other) = text.split_once(BETWEEN).unwrap_or((text, text));
        Some(Self::between(tile(one)?, tile(other)?))
    }

    pub fn has(self, tile: Tile) -> bool {
        (self.from.x..=self.to.x).contains(&tile.x) && (self.from.y..=self.to.y).contains(&tile.y)
    }

    pub fn with(self, other: Self) -> Self {
        Self {
            from: Tile { x: self.from.x.min(other.from.x), y: self.from.y.min(other.from.y) },
            to: Tile { x: self.to.x.max(other.to.x), y: self.to.y.max(other.to.y) },
        }
    }

    pub fn covers(self, other: Self) -> bool {
        self.has(other.from) && self.has(other.to)
    }

    pub fn touches(self, other: Self) -> bool {
        self.from.x <= other.to.x && other.from.x <= self.to.x && self.from.y <= other.to.y && other.from.y <= self.to.y
    }

    pub fn tiles(self) -> impl Iterator<Item = Tile> {
        (self.from.y..=self.to.y).flat_map(move |y| (self.from.x..=self.to.x).map(move |x| Tile { x, y }))
    }

    pub fn filled_with(self, (width, length): (i32, i32)) -> impl Iterator<Item = Tile> {
        let (width, length) = (width.max(1), length.max(1));
        let corners = (self.from.y..=self.to.y).step_by(length as usize);
        let corners = corners.flat_map(move |y| (self.from.x..=self.to.x).step_by(width as usize).map(move |x| Tile { x, y }));
        corners.filter(move |&corner| self.covers(Self::of_size(corner, (width, length))))
    }
}

impl ToolInput for Area {
    fn schema() -> Value {
        json!({ "type": "string" })
    }

    fn read(value: &Value) -> Result<Self, String> {
        value.as_str().and_then(Self::written).ok_or_else(|| AREA.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_area_has_its_corners_in_any_order() {
        let area = Area::read(&json!("5,1..2,4")).expect("an area");
        assert_eq!(area, Area { from: Tile { x: 2, y: 1 }, to: Tile { x: 5, y: 4 } });
        assert!(area.has(Tile { x: 2, y: 4 }) && !area.has(Tile { x: 6, y: 2 }));
        assert_eq!(Area::written("3,3").map(|area| area.tiles().count()), Some(1));
        assert!(Area::read(&json!("here")).is_err() && Area::read(&json!(4)).is_err());
    }

    #[test]
    fn an_area_is_filled_with_what_fits_whole() {
        let corners = |area: &str, size| Area::written(area).expect("an area").filled_with(size).map(|at| (at.x, at.y)).collect::<Vec<_>>();
        assert_eq!(corners("0,0..3,2", (2, 2)), [(0, 0), (2, 0)]);
        assert_eq!(corners("0,0..1,1", (1, 1)).len(), 4);
        assert!(corners("0,0..1,1", (3, 1)).is_empty());
    }
}
