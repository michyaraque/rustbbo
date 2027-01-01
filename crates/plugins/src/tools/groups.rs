use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use super::area::{Area, turned};
use super::listing::{height, letters};
use super::numbers::{called, in_ranges};
use crate::color::Color;
use crate::objects::Tile;
use crate::room::{Direction, Furni};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Look {
    centimeters: i32,
    direction: Direction,
    state: i32,
    color: Option<Color>,
}

impl Look {
    fn of(furni: &Furni, color: Option<Color>) -> Self {
        Self { centimeters: (furni.height * 100.0).round() as i32, direction: furni.direction, state: furni.state, color }
    }

    fn told(self) -> String {
        let mut text = letters(self.direction).to_owned();
        if self.centimeters > 0 {
            text.push_str(&format!("^{}", height(self.centimeters as f32 / 100.0)));
        }
        if self.state != 0 {
            text.push_str(&format!("#{}", self.state));
        }
        text + &self.color.map(colored).unwrap_or_default()
    }
}

pub(super) fn colored(color: Color) -> String {
    format!("=#{:06x}", color.number())
}

pub(super) fn piece(furni: &Furni) -> String {
    let number = called(furni.id);
    match furni.tile {
        Some(Tile { x, y }) => format!("{number}@{x},{y}{}", Look::of(furni, None).told()),
        None if furni.state != 0 => format!("{number}#{}", furni.state),
        None => number,
    }
}

fn rectangle<'f>(tiles: &mut BTreeMap<(i32, i32), &'f Furni>, (width, length): (i32, i32)) -> Option<(Area, Vec<&'f Furni>)> {
    let &(top, left) = tiles.keys().next()?;
    let columns = (0..).take_while(|column| tiles.contains_key(&(top, left + column * width))).count() as i32;
    let is_whole = |row: &i32| (0..columns).all(|column| tiles.contains_key(&(top + row * length, left + column * width)));
    let rows = (0..).take_while(is_whole).count() as i32;
    let places = (0..rows).flat_map(|row| (0..columns).map(move |column| (top + row * length, left + column * width)));
    let furni = places.filter_map(|place| tiles.remove(&place)).collect();
    Some((Area::of_size(Tile { x: left, y: top }, (columns * width, rows * length)), furni))
}

fn one(furni: &Furni, Tile { x, y }: Tile, look: Look) -> String {
    format!("{}@{x},{y}{}", called(furni.id), look.told())
}

pub(super) fn grouped(furni: &[(&Furni, Option<Color>)]) -> Vec<String> {
    let mut alike: BTreeMap<Look, BTreeMap<(i32, i32), &Furni>> = BTreeMap::new();
    let (mut alone, mut apart) = (Vec::new(), Vec::new());
    for &(furni, color) in furni {
        let Some(tile) = furni.tile else {
            alone.push(piece(furni));
            continue;
        };
        let look = Look::of(furni, color);
        match alike.entry(look).or_default().entry((tile.y, tile.x)) {
            Entry::Vacant(place) => _ = place.insert(furni),
            Entry::Occupied(_) => apart.push((furni, tile, look)),
        }
    }
    let mut told = Vec::new();
    for (look, mut tiles) in alike {
        let class = tiles.values().next().map(|furni| &furni.class);
        let (width, length) = class.map_or((1, 1), |class| turned((class.width.into(), class.length.into()), look.direction));
        let size = (width.max(1), length.max(1));
        while let Some((area, together)) = rectangle(&mut tiles, size) {
            told.push(match together[..] {
                [alone] => one(alone, area.from, look),
                _ => {
                    let Area { from, to } = area;
                    let numbers = in_ranges(together.iter().map(|furni| furni.id));
                    format!("{numbers}@{},{}..{},{}{}", from.x, from.y, to.x, to.y, look.told())
                }
            });
        }
    }
    told.extend(apart.into_iter().map(|(furni, tile, look)| one(furni, tile, look)));
    told.extend(alone);
    told
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::room::FurniClass;

    fn furni(number: i32, (x, y): (i32, i32), (width, length): (u8, u8)) -> Furni {
        let class = FurniClass { width, length, ..FurniClass::default() };
        Furni { id: number.into(), class, tile: Some(Tile { x, y }), ..Furni::default() }
    }

    fn told(furni: &[Furni]) -> Vec<String> {
        grouped(&furni.iter().map(|furni| (furni, None)).collect::<Vec<_>>())
    }

    #[test]
    fn what_fills_an_area_is_told_together_and_numbered_row_by_row() {
        let floor: Vec<Furni> = (0..12).rev().map(|at| furni(2_147_418_112 + at * 3, (2 + at % 4, 5 + at / 4), (1, 1))).collect();
        assert_eq!(told(&floor), ["f1..f12@2,5..5,7N"]);
        let mut hole = floor.clone();
        hole.retain(|furni| furni.tile != Some(Tile { x: 3, y: 6 }));
        assert_eq!(told(&hole), ["f1..f4@2,5..5,5N", "f5,f9@2,6..2,7N", "f7,f8,f11,f12@4,6..5,7N", "f10@3,7N"]);
    }

    #[test]
    fn what_is_larger_fills_by_its_size_and_what_is_different_is_apart() {
        let beds = [furni(1_000_001, (0, 0), (2, 3)), furni(1_000_002, (2, 0), (2, 3)), furni(1_000_003, (5, 0), (2, 3))];
        assert_eq!(told(&beds), ["f1,f2@0,0..3,2N", "f3@5,0N"]);
        let mut lamps: Vec<Furni> = (0..3).map(|at| furni(2_000_000 + at, (at, 9), (1, 1))).collect();
        (lamps[1].state, lamps[2].height) = (1, 1.5);
        assert_eq!(told(&lamps), ["f4@0,9N", "f5@1,9N#1", "f6@2,9N^1.5"]);
        let twins = [furni(3_000_000, (4, 4), (1, 1)), furni(3_000_001, (4, 4), (1, 1))];
        assert_eq!(told(&twins), ["f7@4,4N", "f8@4,4N"]);
    }
}
