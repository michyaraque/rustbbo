use std::cell::Cell;
use std::collections::BTreeMap;
use std::fmt::Write;
use std::time::Duration;

use super::Told;
use super::area::Area;
use super::groups::{colored, grouped, piece};
use super::numbers;
use super::words::{in_singular, with_words};
use crate::api::{Clock, Furniture, Inventory, Room};
use crate::belongings::{Belongings, OwnedKind};
use crate::color::Color;
use crate::objects::Tile;
use crate::room::{Direction, Furni, FurniClass};

const PATIENCE: Duration = Duration::from_secs(8);
const LONGEST: usize = 9_000;
const MOST_NAMES: usize = 40;
const MOST_LIKE: usize = 8;
const MOST_KINDS: usize = 30;
const MOST_CODES: usize = 120;
const HEIGHTS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
const NO_FLOOR: char = 'x';
const NO_ROOM: &str = "the player is not in a room";
const NOTHING: &str = "none";
const LETTERS: [(&str, Direction); 8] = [
    ("N", Direction::North),
    ("NE", Direction::NorthEast),
    ("E", Direction::East),
    ("SE", Direction::SouthEast),
    ("S", Direction::South),
    ("SW", Direction::SouthWest),
    ("W", Direction::West),
    ("NW", Direction::NorthWest),
];

pub(super) fn letters(direction: Direction) -> &'static str {
    LETTERS.iter().find(|(_, known)| *known == direction).map_or("N", |(letters, _)| letters)
}

pub(super) fn direction(text: &str) -> Option<Direction> {
    LETTERS.iter().find(|(letters, _)| letters.eq_ignore_ascii_case(text)).map(|(_, direction)| *direction)
}

pub(super) fn height(height: f32) -> String {
    let text = format!("{height:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

fn kind(FurniClass { code, name, width, length, .. }: &FurniClass) -> String {
    let name = if name == code { String::new() } else { format!(" {name}") };
    let size = if (*width, *length) == (1, 1) { String::new() } else { format!(" {width}x{length}") };
    format!("{code}{name}{size}")
}

fn uses(class: &FurniClass) -> String {
    let known = [(class.on_wall, " wall"), (class.can_sit, " sit"), (class.can_lie, " lie"), (class.can_walk, " walk")];
    known.iter().filter(|(is_so, _)| *is_so).map(|(_, word)| *word).collect()
}

pub(super) fn wanted(words: Option<&str>, area: Option<Area>) -> Vec<Furni> {
    numbers::follow_room();
    let mut furni = Furniture.all();
    furni.retain(|furni| area.is_none_or(|area| furni.tile.is_some_and(|tile| area.has(tile))));
    match words {
        Some(words) => with_words(furni, |furni| &furni.class, words),
        None => furni,
    }
}

fn instead(words: Option<&str>, known: &[FurniClass]) -> Option<String> {
    let words = words?;
    let mut names: Vec<&str> =
        known.iter().map(|class| if class.name.is_empty() { class.code.as_str() } else { class.name.as_str() }).collect();
    names.sort_unstable();
    names.dedup();
    names.truncate(MOST_NAMES);
    Some(format!("nothing is called `{words}`. There is: {}", if names.is_empty() { NOTHING.to_owned() } else { names.join(", ") }))
}

fn none_of(found: &[Furni], words: Option<&str>, area: Option<Area>) -> Option<String> {
    let words = words.filter(|_| found.is_empty())?;
    let elsewhere = area.map_or(0, |_| wanted(Some(words), None).len());
    if elsewhere > 0 { Some(format!("none there, and {elsewhere} in the rest of the room")) } else { instead(Some(words), &in_the_room()) }
}

fn in_the_room() -> Vec<FurniClass> {
    Furniture.all().into_iter().map(|furni| furni.class).collect()
}

pub(super) fn level_letter(height: Option<f32>) -> char {
    let letter = |height: f32| HEIGHTS.get(height.max(0.0) as usize).copied().map(char::from);
    height.and_then(letter).unwrap_or(NO_FLOOR)
}

pub(super) fn rows(area: Area, level: impl Fn(Tile) -> char) -> String {
    let mut rows: Vec<(i32, i32, String)> = Vec::new();
    for y in area.from.y..=area.to.y {
        let row: String = (area.from.x..=area.to.x).map(|x| level(Tile { x, y })).collect();
        match rows.last_mut() {
            Some((_, last, known)) if *known == row => *last = y,
            _ => rows.push((y, y, row)),
        }
    }
    let row = |(first, last, row): &(i32, i32, String)| {
        if first == last { format!("y{first} {row}") } else { format!("y{first}-{last} {row}") }
    };
    format!("floor from x{}:\n{}", area.from.x, rows.iter().map(row).collect::<Vec<_>>().join("\n"))
}

fn pieces(furni: &[&Furni]) -> (String, Vec<String>) {
    let can_be_painted = furni.first().is_some_and(|first| first.color().is_some());
    let colors: Vec<Option<Color>> = furni.iter().map(|furni| furni.color().filter(|_| can_be_painted)).collect();
    let shared = colors.first().copied().flatten().filter(|first| colors.iter().all(|color| *color == Some(*first)));
    let seen: Vec<_> = furni.iter().copied().zip(colors.into_iter().map(|color| color.filter(|_| shared.is_none()))).collect();
    (shared.map(|color| format!(" {}", colored(color))).unwrap_or_default(), grouped(&seen))
}

fn overview(kinds: &BTreeMap<&str, (&FurniClass, Vec<&Furni>)>) -> String {
    let mut text = String::from(
        " are too many to tell one by one: these are their kinds and where they are. Look again with words or an area for the detail",
    );
    let mut all: Vec<_> = kinds.values().collect();
    all.sort_by_key(|(_, furni)| std::cmp::Reverse(furni.len()));
    for (at, (class, furni)) in all.iter().enumerate() {
        if text.len() > LONGEST {
            let _ = write!(text, "\n(and {} kinds more)", all.len() - at);
            break;
        }
        let tiles = || furni.iter().filter_map(|furni| furni.tile);
        let around = tiles().map(|tile| Area::between(tile, tile)).reduce(Area::with);
        let place = around.map(|Area { from, to }| format!(" {},{}..{},{}", from.x, from.y, to.x, to.y)).unwrap_or_default();
        let name = if class.name.is_empty() { &class.code } else { &class.name };
        let _ = write!(text, "\n{name} x{}{place}", furni.len());
    }
    text
}

pub(super) fn look(words: Option<String>, area: Option<Area>) -> Result<String, &'static str> {
    let room = Room.info().ok_or(NO_ROOM)?;
    let mut text = String::new();
    if words.is_none() {
        let whole = Area::between(Tile { x: 0, y: 0 }, Tile { x: room.width - 1, y: room.length - 1 });
        let door = room.door.map(|door| format!(", door {},{}", door.x, door.y)).unwrap_or_default();
        let rights = if Room.can_build() { "" } else { ", the player cannot build here" };
        let shown = area.map_or(whole, |Area { from, to }| Area {
            from: Tile { x: from.x.max(0), y: from.y.max(0) },
            to: Tile { x: to.x.min(whole.to.x), y: to.y.min(whole.to.y) },
        });
        let _ = writeln!(
            text,
            "room {}x{}{door}{rights}\n{}",
            room.width,
            room.length,
            rows(shown, |tile| level_letter(Room.floor_height(tile)))
        );
    }
    let furni = wanted(words.as_deref(), area);
    if let Some(told) = none_of(&furni, words.as_deref(), area) {
        return Ok(told);
    }
    let _ = write!(text, "furni {}", furni.len());
    let mut kinds: BTreeMap<&str, (&FurniClass, Vec<&Furni>)> = BTreeMap::new();
    for furni in &furni {
        kinds.entry(&furni.class.code).or_insert_with(|| (&furni.class, Vec::new())).1.push(furni);
    }
    let mut detail = String::new();
    for (class, furni) in kinds.values() {
        let (shared, pieces) = pieces(furni);
        let _ = write!(detail, "\n{}{}{shared}: {}", kind(class), uses(class), pieces.join(" "));
    }
    text.push_str(&if detail.len() > LONGEST { overview(&kinds) } else { detail });
    Ok(text)
}

fn counted<'c>(classes: impl Iterator<Item = (&'c FurniClass, usize)>) -> String {
    let mut kinds: BTreeMap<&str, (&FurniClass, usize)> = BTreeMap::new();
    for (class, count) in classes {
        kinds.entry(&class.code).or_insert((class, 0)).1 += count;
    }
    let total: usize = kinds.values().map(|(_, count)| count).sum();
    let mut kinds: Vec<_> = kinds.into_values().collect();
    kinds.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    let lines = kinds.iter().take(MOST_KINDS).map(|(class, count)| format!("\n{} x{count}", kind(class)));
    let more = kinds.len().saturating_sub(MOST_KINDS);
    let more = if more > 0 { format!("\n(and {more} kinds more: ask with words)") } else { String::new() };
    format!("total {total}{}{more}", lines.collect::<String>())
}

pub(super) fn count(words: Option<String>, area: Option<Area>) -> String {
    let furni = wanted(words.as_deref(), area);
    if let Some(told) = none_of(&furni, words.as_deref(), area) {
        return told;
    }
    counted(furni.iter().map(|furni| (&furni.class, 1)))
}

fn lines(classes: &[FurniClass]) -> String {
    let others = classes.iter().skip(MOST_KINDS).take(MOST_CODES).map(|class| class.code.as_str()).collect::<Vec<_>>();
    let more = classes.len().saturating_sub(MOST_KINDS + MOST_CODES);
    let mut lines: Vec<String> = classes.iter().take(MOST_KINDS).map(|class| format!("{}{}", kind(class), uses(class))).collect();
    if !others.is_empty() {
        lines.push(format!("and also, by their codes: {}", others.join(" ")));
    }
    if more > 0 {
        lines.push(format!("(and {more} more: ask with other words)"));
    }
    if lines.is_empty() { NOTHING.to_owned() } else { lines.join("\n") }
}

pub(super) fn find(words: String) -> String {
    let found = with_any(&words, |words| FurniClass::search(words));
    if found.is_empty() { format!("nothing is called `{words}`") } else { lines(&found) }
}

thread_local! {
    static ASKED: Cell<Option<Duration>> = const { Cell::new(None) };
}

pub(super) fn stop() {
    ASKED.set(None);
}

pub(super) fn placeable(words: Option<String>) -> Told {
    let kinds = Inventory.kinds();
    if !Inventory.is_loaded(Belongings::Furni) {
        let now = Clock.open_for();
        let asked = ASKED.get().unwrap_or(now);
        if now.saturating_sub(asked) < PATIENCE {
            ASKED.set(Some(asked));
            return Told::Later(String::new());
        }
        ASKED.set(None);
        return Told::Wrong("the inventory does not arrive from the hotel".to_owned());
    }
    ASKED.set(None);
    Told::Fine(placeable_of(kinds, words))
}

fn placeable_of(kinds: Vec<OwnedKind>, words: Option<String>) -> String {
    let Some(words) = words else {
        return format!("in the inventory: {}", counted(kinds.iter().map(|kind| (&kind.class, kind.count as usize))));
    };
    let known: Vec<FurniClass> = kinds.iter().map(|kind| kind.class.clone()).collect();
    let own = with_words(kinds, |kind| &kind.class, &words);
    let lent = lent_with(&words);
    if own.is_empty() && lent.is_empty() {
        return instead(Some(&words), &known).unwrap_or_default() + &like(&words);
    }
    let mut told = Vec::new();
    if !own.is_empty() {
        told.push(format!("in the inventory: {}", counted(own.iter().map(|kind| (&kind.class, kind.count as usize)))));
    }
    if !lent.is_empty() {
        told.push(format!("lent by the Builders Club, without end:\n{}", lines(&lent)));
    }
    told.join("\n")
}

fn with_any(words: &str, find: impl Fn(&str) -> Vec<FurniClass>) -> Vec<FurniClass> {
    let singular = in_singular(words);
    let all = [words, &singular].into_iter().map(&find).find(|found| !found.is_empty());
    all.unwrap_or_else(|| singular.split_whitespace().flat_map(find).collect())
}

fn lent_with(words: &str) -> Vec<FurniClass> {
    let mut lent = with_any(words, |words| Inventory.search_lent(words));
    lent.retain(|class| Inventory.is_lent(&class.code));
    lent
}

pub(super) fn like(name: &str) -> String {
    let own = with_words(Inventory.kinds(), |kind| &kind.class, name).into_iter().map(|kind| kind.class.code);
    let found: Vec<String> = own.chain(lent_with(name).into_iter().map(|class| class.code)).take(MOST_LIKE).collect();
    let here: Vec<String> = wanted(Some(name), None).iter().take(MOST_LIKE).map(piece).collect();
    let mut told = if found.is_empty() { String::new() } else { format!(". They can place {}", found.join(", ")) };
    if let Some((id, _)) = here.first().and_then(|first| first.split_once('@')) {
        told.push_str(&format!(". In the room there are {}: move one with its id, as `{id} x,y`", here.join(" ")));
    }
    told
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heights_are_written_short() {
        assert_eq!([0.0, 0.5, 10.0, 1.256].map(height), ["0", "0.5", "10", "1.26"]);
    }

    #[test]
    fn every_direction_is_read_as_it_is_written() {
        for &known in Direction::ALL {
            assert_eq!(direction(letters(known)), Some(known));
        }
        assert_eq!((direction("se"), direction("up")), (Some(Direction::SouthEast), None));
    }
}
