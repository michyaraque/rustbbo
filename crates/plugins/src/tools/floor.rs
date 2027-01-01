use std::cell::RefCell;
use std::time::Duration;

use super::Told;
use super::area::{Area, tile};
use super::listing::{direction, letters, level_letter, rows};
use crate::api::{Clock, FloorEditor, FloorPlan, Room};
use crate::objects::Tile;
use crate::room::Direction;
use crate::windows::Page;

const PATIENCE: Duration = Duration::from_secs(4);
const SETTLING: Duration = Duration::from_millis(700);
const DOOR: &str = "door";
const RESET: &str = "reset";
const NO_FLOOR: &str = "x";
const ENDS: [char; 2] = ['\n', ';'];

#[derive(Debug, Clone, PartialEq)]
enum Stroke {
    Height(Area, Option<u8>),
    Raise(Area, i32),
    Door(Tile, Option<Direction>),
    Reset,
}

#[derive(Debug, Clone)]
struct Work {
    orders: String,
    since: Duration,
    opened: Option<Duration>,
    drawn: Option<FloorPlan>,
    wrong: Vec<String>,
}

thread_local! {
    static NOW: RefCell<Option<Work>> = const { RefCell::new(None) };
    static BEFORE: RefCell<Option<FloorPlan>> = const { RefCell::new(None) };
}

fn height_of(word: &str) -> Option<u8> {
    let letter = |letter: char| letter.to_digit(36).filter(|_| word.len() == 1).map(|height| height as u8);
    let height = word.parse().ok().or_else(|| word.chars().next().and_then(letter));
    height.filter(|height| *height <= FloorPlan::HIGHEST)
}

fn strokes(text: &str) -> Vec<Result<Stroke, String>> {
    let mut all = Vec::new();
    for line in text.split(ENDS).map(str::trim).filter(|line| !line.is_empty()) {
        let words: Vec<&str> = line.split_whitespace().map(|word| word.trim_matches(',')).filter(|word| !word.is_empty()).collect();
        let mut left = words.as_slice();
        while !left.is_empty() {
            let length = match left {
                [word, ..] if word.eq_ignore_ascii_case(RESET) => 1,
                [word, _, looks, ..] if word.eq_ignore_ascii_case(DOOR) && direction(looks).is_some() => 3,
                _ => 2.min(left.len()),
            };
            let (stroke, rest) = left.split_at(length);
            all.push(read(stroke).ok_or_else(|| {
                format!("`{}` is not `2,2..6,6 1`, `2,2..6,6 x`, `2,2..6,6 +1`, `door 3,5 E` or `reset`", stroke.join(" "))
            }));
            left = rest;
        }
    }
    all
}

fn read(words: &[&str]) -> Option<Stroke> {
    match *words {
        [word] if word.eq_ignore_ascii_case(RESET) => Some(Stroke::Reset),
        [word, at] if word.eq_ignore_ascii_case(DOOR) => Some(Stroke::Door(tile(at)?, None)),
        [word, at, looks] if word.eq_ignore_ascii_case(DOOR) => Some(Stroke::Door(tile(at)?, direction(looks))),
        [area, change] => {
            let area = Area::written(area)?;
            if change.eq_ignore_ascii_case(NO_FLOOR) {
                Some(Stroke::Height(area, None))
            } else if change.starts_with(['+', '-']) {
                change.parse().ok().map(|by| Stroke::Raise(area, by))
            } else {
                height_of(change).map(|height| Stroke::Height(area, Some(height)))
            }
        }
        _ => None,
    }
}

fn draw(plan: &mut FloorPlan, stroke: &Stroke) {
    match stroke {
        Stroke::Height(area, height) => area.tiles().for_each(|tile| plan.set_height(tile, *height)),
        Stroke::Raise(area, by) => {
            for tile in area.tiles() {
                if let Some(height) = plan.height(tile) {
                    plan.set_height(tile, (i32::from(height) + by).clamp(0, i32::from(FloorPlan::HIGHEST)) as u8);
                }
            }
        }
        Stroke::Door(at, looks) => {
            plan.door = Some(*at);
            plan.door_direction = looks.unwrap_or(plan.door_direction);
        }
        Stroke::Reset => {
            if let Some(before) = BEFORE.with_borrow(Clone::clone) {
                *plan = before;
            }
        }
    }
}

fn all_tiles(plan: &FloorPlan) -> impl Iterator<Item = Tile> {
    Area::between(Tile { x: 0, y: 0 }, Tile { x: plan.width() - 1, y: plan.length() - 1 }).tiles()
}

fn refused(wanted: &FloorPlan, now: &FloorPlan) -> usize {
    all_tiles(wanted).filter(|tile| wanted.height(*tile) != now.height(*tile)).count()
}

fn told(plan: &FloorPlan) -> String {
    let whole = Area::between(Tile { x: 0, y: 0 }, Tile { x: plan.width() - 1, y: plan.length() - 1 });
    let door = plan.door.map(|at| format!(", door {},{} {}", at.x, at.y, letters(plan.door_direction))).unwrap_or_default();
    let level = |tile| level_letter(plan.height(tile).map(f32::from));
    format!("{}x{}{door}\n{}", plan.width(), plan.length(), rows(whole, level))
}

fn report(wanted: &FloorPlan, now: &FloorPlan, wrong: &[String]) -> Told {
    let refused = refused(wanted, now);
    let mut text = format!(
        "drawn in the editor of the floor. Tell the player to save it there: until then nothing changes in the room. {}",
        told(now)
    );
    if refused > 0 {
        text.push_str(&format!("\n{refused} tiles stay as they were: they have furni on them, or the floor would be too large"));
    }
    if !wrong.is_empty() {
        text.push_str(&format!("\nnot done:\n{}", wrong.join("\n")));
    }
    Told::Fine(text)
}

fn begun(orders: String) -> Result<Work, String> {
    if Room.info().is_none() {
        return Err("the player is not in a room".to_owned());
    }
    let now = Clock.open_for();
    if FloorEditor.plan().is_none() {
        BEFORE.set(None);
        Page::FloorEditor.open();
        return Ok(Work { orders, since: now, opened: Some(now), drawn: None, wrong: Vec::new() });
    }
    Ok(Work { orders, since: now, opened: None, drawn: None, wrong: Vec::new() })
}

pub(super) fn run(orders: String) -> Told {
    let known = NOW.take().filter(|work| work.orders == orders);
    let mut work = match known.map_or_else(|| begun(orders), Ok) {
        Ok(work) => work,
        Err(why) => return Told::Wrong(why),
    };
    let now = Clock.open_for();
    let is_late = now.saturating_sub(work.since) >= PATIENCE;
    let Some(plan) = FloorEditor.plan() else {
        if is_late {
            return Told::Wrong("the editor of the floor does not open: only who can change the room has it".to_owned());
        }
        return wait(work);
    };
    if let Some(wanted) = &work.drawn {
        let is_done = refused(wanted, &plan) == 0 || now.saturating_sub(work.since) >= SETTLING;
        return if is_done { report(wanted, &plan, &work.wrong) } else { wait(work) };
    }
    if work.opened.is_some_and(|opened| now.saturating_sub(opened) < SETTLING) {
        return wait(work);
    }
    BEFORE.with_borrow_mut(|before| before.get_or_insert_with(|| plan.clone()).door_direction);
    let (mut wanted, mut drawn) = (plan, 0);
    for stroke in strokes(&work.orders) {
        match stroke {
            Ok(stroke) => {
                draw(&mut wanted, &stroke);
                drawn += 1;
            }
            Err(why) => work.wrong.push(why),
        }
    }
    if drawn == 0 {
        return Told::Wrong(if work.wrong.is_empty() { "there is nothing to draw".to_owned() } else { work.wrong.join("\n") });
    }
    FloorEditor.set_plan(&wanted);
    (work.drawn, work.since) = (Some(wanted), now);
    wait(work)
}

fn wait(work: Work) -> Told {
    NOW.set(Some(work));
    Told::Later(String::new())
}

pub(super) fn stop() {
    NOW.set(None);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_strokes_are_read_as_models_write_them() {
        let area = Area::written("2,2..6,6").expect("an area");
        let door = Stroke::Door(Tile { x: 3, y: 5 }, Some(Direction::East));
        let all = [Stroke::Height(area, Some(1)), Stroke::Height(area, None), Stroke::Raise(area, 2), Stroke::Raise(area, -1), door];
        let wanted: Vec<_> = all.into_iter().map(Ok).collect();
        assert_eq!(strokes("2,2..6,6 1\n2,2..6,6 X; 2,2..6,6 +2\n2,2..6,6 -1\ndoor 3,5 e"), wanted);
        assert_eq!(strokes("2,2..6,6 1, 2,2..6,6 x, 2,2..6,6 +2 2,2..6,6 -1, door 3,5 e"), wanted);
        assert_eq!((height_of("10"), height_of("a"), height_of("99"), height_of("up")), (Some(10), Some(10), None, None));
        assert!(["2,2..6,6 up", "here 1", "2,2"].iter().all(|wrong| strokes(wrong)[0].is_err()));
    }
}
