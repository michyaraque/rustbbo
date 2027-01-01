use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::time::Duration;

use super::super::area::{Area, turned};
use super::super::groups::piece;
use super::super::listing::{self, height as written_height, letters};
use super::super::numbers;
use super::orders::{Order, Which, Wish};
use super::pad::{self, Pick, Place, Source, area_of};
use super::paint::{self, nearest};
use crate::api::{Clock, Furniture, Inventory, Room};
use crate::belongings::Belongings;
use crate::color::Color;
use crate::objects::Tile;
use crate::room::{Alike, Direction, Furni, FurniClass, FurniId, FurniLook};

const PACE: Duration = Duration::from_millis(100);
const PATIENCE: Duration = Duration::from_millis(1500);
const MOST_TRIES: usize = 2;
const MOST_USES: usize = 20;
const NEAR: f32 = 0.011;
const MOST_TOLD: usize = 25;
const NOTHING_DONE: &str = "nothing was done:";
const EVERY: &str = "*";
const GONE: &str = "it is not in the room";
const REFUSED: &str = "the hotel did not allow it: it does not fit there, somebody is on it or it belongs to another user";

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Task {
    Change { id: FurniId, tile: Option<Tile>, wish: Wish },
    Place { class: FurniClass, tile: Tile, wish: Wish },
    PickUp(FurniId),
    Paint { ids: Vec<FurniId>, color: Color },
}

#[derive(Debug, Clone, PartialEq)]
enum Goal {
    At { id: FurniId, tile: Tile, direction: Direction, height: Option<f32> },
    PadAt { id: Option<FurniId>, tile: Tile, direction: Direction, height: f32 },
    Keeps { id: FurniId, height: f32 },
    PadHere { pick: Pick, known: BTreeSet<FurniId> },
    New { class: FurniClass, tile: Tile, wish: Wish, known: BTreeSet<FurniId> },
    State { id: FurniId, state: i32, before: Option<i32> },
    Painted { id: FurniId, color: Color },
    PaintedTogether { ids: Vec<FurniId>, alike: Alike, color: Color },
    Gone(FurniId),
}

#[derive(Debug, Clone, PartialEq)]
struct Pad {
    id: FurniId,
    home: Option<Place>,
}

#[derive(Debug)]
struct Before {
    furni: Furni,
    color: Option<Color>,
    task: Task,
}

impl Before {
    fn of(furni: &Furni, tile: Option<Tile>, wish: Wish) -> Self {
        Self { furni: furni.clone(), color: furni.color(), task: Task::Change { id: furni.id, tile, wish } }
    }

    fn has_changed(&self) -> bool {
        self.furni.now().is_some_and(|now| now != self.furni || now.color() != self.color)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Wrong {
    pub what: String,
    pub why: String,
}

#[derive(Debug, Default)]
pub(super) struct Work {
    tasks: VecDeque<Task>,
    goals: VecDeque<Goal>,
    pad: Option<Pad>,
    tries: usize,
    asked_at: Option<Duration>,
    total: usize,
    done: usize,
    has_failed: bool,
    is_closing: bool,
    now: Option<Task>,
    news: BTreeMap<String, Vec<String>>,
    wrong: Vec<Wrong>,
    moved_again: BTreeSet<FurniId>,
    before: Option<Before>,
    colors: Vec<(FurniId, Color)>,
    together: BTreeSet<FurniId>,
    picked: Option<(FurniId, Task)>,
    back: Vec<Task>,
}

fn size_of(class: &FurniClass) -> (i32, i32) {
    (i32::from(class.width), i32::from(class.length))
}

fn ids_of(code: &str) -> BTreeSet<FurniId> {
    Furniture.of_class(code).iter().map(|furni| furni.id).collect()
}

fn newest(code: &str, known: &BTreeSet<FurniId>, tile: Tile) -> Option<Furni> {
    Furniture.of_class(code).into_iter().find(|furni| !known.contains(&furni.id) && furni.tile == Some(tile))
}

fn rests_at(area: Area, wanted: f32) -> bool {
    area.tiles().all(|tile| Room.height(tile).is_some_and(|height| (height - wanted).abs() < NEAR))
}

fn place_new(class: &FurniClass, tile: Tile, direction: Direction, color: Option<Color>) {
    match Inventory.find(&class.code) {
        Some(own) => own.place_looking(tile, direction),
        None => Inventory.place_lent_at(&class.code, tile, FurniLook { direction: Some(direction), state: None, color }),
    }
}

impl Task {
    fn told(&self) -> String {
        match self {
            Self::Change { id, .. } | Self::PickUp(id) => Furniture.with_id(*id).map_or_else(|| numbers::known(*id), |furni| piece(&furni)),
            Self::Place { class, tile, .. } => format!("+{} {},{}", class.code, tile.x, tile.y),
            Self::Paint { ids, .. } => format!("{} furni", ids.len()),
        }
    }

    pub(super) fn furni(&self) -> usize {
        if let Self::Paint { ids, .. } = self { ids.len() } else { 1 }
    }
}

fn each_painted(ids: &[FurniId], color: Color) -> impl DoubleEndedIterator<Item = Task> {
    ids.iter().map(move |id| Task::Change { id: *id, tile: None, wish: Wish { color: Some(color), ..Wish::default() } })
}

fn changes(ids: Vec<FurniId>, wish: Wish) -> Vec<Task> {
    match wish.color {
        Some(color) if ids.len() >= paint::ENOUGH && wish == (Wish { color: Some(color), ..Wish::default() }) => {
            vec![Task::Paint { ids, color }]
        }
        _ => ids.into_iter().map(|id| Task::Change { id, tile: wish.area.map(|area| area.from), wish }).collect(),
    }
}

impl Goal {
    fn is_reached(&self, pad: Option<&Pad>) -> bool {
        let is_at = |id, tile: Tile, direction: Direction, height: Option<f32>| {
            Furniture.with_id(id).is_some_and(|furni| {
                let is_high = height.is_none_or(|height| (furni.height - height).abs() < NEAR);
                furni.tile == Some(tile) && furni.direction == direction && is_high
            })
        };
        match self {
            Self::At { id, tile, direction, height } => is_at(*id, *tile, *direction, *height),
            Self::PadAt { id, tile, direction, height } => {
                id.or(pad.map(|pad| pad.id)).is_some_and(|id| is_at(id, *tile, *direction, Some(*height)))
            }
            Self::Keeps { .. } => true,
            Self::PadHere { pick, known } => newest(pick.code, known, pick.at).is_some(),
            Self::New { class, tile, known, .. } => newest(&class.code, known, *tile).is_some(),
            Self::State { id, state, .. } => Furniture.with_id(*id).is_some_and(|furni| furni.state == *state),
            Self::Painted { id, color } => Furniture.color(*id) == Some(*color),
            Self::PaintedTogether { ids, color, .. } => ids.iter().all(|id| Furniture.color(*id) == Some(*color)),
            Self::Gone(id) => Furniture.with_id(*id).is_none(),
        }
    }

    fn goes_on(&self) -> bool {
        matches!(self, Self::State { id, before, .. } if Furniture.with_id(*id).map(|furni| furni.state) != *before)
    }

    fn most_tries(&self) -> usize {
        match self {
            Self::State { id, .. } => Furniture.with_id(*id).map_or(1, |furni| furni.class.states().len()).clamp(MOST_TRIES, MOST_USES),
            Self::PaintedTogether { .. } => 1,
            _ => MOST_TRIES,
        }
    }

    fn ask(&mut self, pad: Option<&Pad>) {
        match self {
            Self::At { id, tile, direction, .. } => Furniture.move_to(*id, *tile, *direction),
            Self::PadAt { id, tile, direction, height } => {
                let Some(furni) = id.or(pad.map(|pad| pad.id)).and_then(|id| Furniture.with_id(id)) else { return };
                if furni.tile != Some(*tile) || furni.direction != *direction {
                    Furniture.move_to(furni.id, *tile, *direction);
                }
                if (furni.height - *height).abs() >= NEAR {
                    furni.set_stack_height(*height);
                }
            }
            Self::Keeps { .. } => {}
            Self::PadHere { pick, .. } => match &pick.source {
                Source::Mine(own) => own.place_looking(pick.at, pick.direction),
                _ => Inventory.place_lent_at(pick.code, pick.at, FurniLook { direction: Some(pick.direction), ..FurniLook::default() }),
            },
            Self::New { class, tile, wish, .. } => place_new(class, *tile, wish.direction.unwrap_or_default(), wish.color),
            Self::State { id, before, .. } => {
                *before = Furniture.with_id(*id).map(|furni| furni.state);
                Furniture.use_it(*id);
            }
            Self::Painted { id, color } => Furniture.recolor(*id, *color),
            Self::PaintedTogether { ids, alike, color } => {
                ids.first().into_iter().for_each(|first| Furniture.recolor_alike(*first, *alike, *color));
            }
            Self::Gone(id) => Furniture.pick_up(*id),
        }
    }

    fn why_not(&self) -> String {
        match self {
            Self::At { id, tile, direction, height } => match Furniture.with_id(*id) {
                None => GONE.to_owned(),
                Some(furni) if furni.tile == Some(*tile) && furni.direction != *direction => {
                    format!("it cannot look {}: it looks {}", letters(*direction), letters(furni.direction))
                }
                Some(furni) if furni.tile == Some(*tile) && height.is_some() => {
                    format!("it is at the height {}", written_height(furni.height))
                }
                Some(_) => REFUSED.to_owned(),
            },
            Self::PadAt { .. } | Self::PadHere { .. } => "the stacking tile, which gives the height, could not be put there".to_owned(),
            Self::New { class, .. } if Inventory.count(&class.code) == 0 && !Inventory.is_lent(&class.code) => {
                format!("the player has none, and the Builders Club does not lend it here{}", listing::like(&class.name))
            }
            Self::State { id, .. } => match Furniture.with_id(*id) {
                Some(furni) => format!("using it does not give it that state: it is in {}", furni.state),
                None => GONE.to_owned(),
            },
            Self::Painted { .. } | Self::PaintedTogether { .. } => "the colour did not change".to_owned(),
            Self::New { .. } | Self::Gone(_) | Self::Keeps { .. } => REFUSED.to_owned(),
        }
    }
}

fn chosen(which: &Which, area: Option<Area>) -> Result<Vec<FurniId>, String> {
    let mut all = all_called(&which.name, area)?;
    if let Some(color) = which.color {
        paint::keep_painted(&mut all, color);
    }
    if all.is_empty() { Err("there is none there".to_owned()) } else { Ok(all.iter().map(|furni| furni.id).collect()) }
}

fn all_called(name: &str, area: Option<Area>) -> Result<Vec<Furni>, String> {
    let mut all = listing::wanted(None, area);
    if name == EVERY {
        all.retain(|furni| !pad::is_pad(&furni.class.code));
        return Ok(all);
    }
    if all.iter().any(|furni| furni.class.is_called(name)) {
        all.retain(|furni| furni.class.is_called(name));
        return Ok(all);
    }
    let found = listing::wanted(Some(name), area);
    if found.is_empty() { Err("there is none there".to_owned()) } else { Ok(found) }
}

pub(super) fn tasks(order: Order) -> Result<Vec<Task>, String> {
    Ok(match order {
        Order::Change(ids, wish) => changes(ids, wish),
        Order::ChangeAll(which, wish) => changes(chosen(&which, wish.area)?, Wish { area: None, ..wish }),
        Order::PickUpAll(which, area) => chosen(&which, area)?.into_iter().map(Task::PickUp).collect(),
        Order::PickUp(ids) => ids.into_iter().map(Task::PickUp).collect(),
        Order::Place(code, wish) => {
            let class = FurniClass::named(&code).ok_or_else(|| format!("there is no furni called `{code}`{}", listing::like(&code)))?;
            if class.on_wall {
                return Err("furni of the wall cannot be placed yet".to_owned());
            }
            let Some(area) = wish.area else { return Ok(Vec::new()) };
            let size = turned(size_of(&class), wish.direction.unwrap_or_default());
            let corners: Vec<Tile> = if area.from == area.to { vec![area.from] } else { area.filled_with(size).collect() };
            let place = |tile| Task::Place { class: class.clone(), tile, wish };
            corners.into_iter().filter(|tile| Room.floor_height(*tile).is_some()).map(place).collect()
        }
        Order::Undo => Vec::new(),
    })
}

impl Work {
    pub(super) fn new(tasks: Vec<Task>, wrong: Vec<Wrong>) -> Self {
        let (mut moved, mut moved_again) = (BTreeSet::new(), BTreeSet::new());
        for task in &tasks {
            if let Task::Change { id, tile: Some(_), .. } = task
                && !moved.insert(*id)
            {
                moved_again.insert(*id);
            }
        }
        Self { total: tasks.iter().map(Task::furni).sum(), tasks: tasks.into(), wrong, moved_again, ..Self::default() }
    }

    pub(super) fn progress(&self) -> String {
        let left: usize = self.tasks.iter().map(Task::furni).sum();
        format!("{}/{}", self.total - left, self.total)
    }

    pub(super) fn take_back(&mut self) -> Vec<Task> {
        self.remember();
        self.back.drain(..).rev().collect()
    }

    pub(super) fn step(&mut self) -> bool {
        loop {
            let Some(mut goal) = self.goals.pop_front() else { if self.next_task() { continue } else { return true } };
            if goal.is_reached(self.pad.as_ref()) {
                self.reached(goal);
                self.tries = 0;
                continue;
            }
            let now = Clock.open_for();
            let since = self.asked_at.map_or(Duration::MAX, |at| now.saturating_sub(at));
            let waits = self.tries > 0 && since < PATIENCE && !goal.goes_on();
            if waits || since < PACE {
                self.goals.push_front(goal);
                return false;
            }
            if self.tries >= goal.most_tries() {
                if let Goal::PaintedTogether { ids, color, .. } = goal {
                    self.paint_the_rest(&ids, color);
                    continue;
                }
                self.fail(&goal.why_not());
                continue;
            }
            goal.ask(self.pad.as_ref());
            (self.tries, self.asked_at) = (self.tries + 1, Some(now));
            self.goals.push_front(goal);
            return false;
        }
    }

    fn fail(&mut self, why: &str) {
        let what = self.now.as_ref().map(Task::told).unwrap_or_default();
        self.wrong.push(Wrong { what, why: why.to_owned() });
        self.goals.clear();
        (self.tries, self.has_failed) = (0, true);
    }

    fn reached(&mut self, goal: Goal) {
        match goal {
            Goal::PadHere { pick, known } => {
                self.pad = newest(pick.code, &known, pick.at).map(|furni| Pad { id: furni.id, home: None });
            }
            Goal::New { class, tile, wish, known } => {
                let Some(furni) = newest(&class.code, &known, tile) else { return };
                self.news.entry(class.code.clone()).or_default().push(piece(&furni));
                self.back.push(Task::PickUp(furni.id));
                let is_high = wish.height.is_none_or(|height| (furni.height - height).abs() < NEAR);
                if !is_high || wish.direction.is_some_and(|direction| direction != furni.direction) {
                    let direction = wish.direction.unwrap_or(furni.direction);
                    self.goals.push_back(Goal::At { id: furni.id, tile, direction, height: wish.height });
                }
                self.dress(&furni, wish);
            }
            Goal::Keeps { id, height } => {
                let fallen = Furniture.with_id(id).filter(|furni| (furni.height - height).abs() >= NEAR);
                if let Some((furni, (area, place))) = fallen.and_then(|furni| Some((furni.clone(), (area_of(&furni)?, Place::of(&furni)?))))
                    && self.prepare(area, Some(height), Some(&furni))
                {
                    self.goals.push_back(Goal::At { id, tile: place.tile, direction: place.direction, height: Some(height) });
                }
            }
            _ => {}
        }
    }

    fn dress(&mut self, furni: &Furni, wish: Wish) {
        if let Some(state) = wish.state {
            self.goals.push_back(Goal::State { id: furni.id, state, before: None });
        }
        if let Some(color) = wish.color {
            match nearest(&furni.palette(), color) {
                Some(color) => self.goals.push_back(Goal::Painted { id: furni.id, color }),
                None => {
                    self.wrong.push(Wrong {
                        what: piece(furni),
                        why: "it has no colour to change: only the blocks that can be recoloured have it".to_owned(),
                    });
                    self.has_failed = true;
                }
            }
        }
    }

    fn paint_the_rest(&mut self, ids: &[FurniId], color: Color) {
        let left: Vec<FurniId> = ids.iter().copied().filter(|id| Furniture.color(*id) != Some(color)).collect();
        self.done += ids.len() - left.len();
        (self.tries, self.now) = (0, None);
        each_painted(&left, color).rev().for_each(|task| self.tasks.push_front(task));
    }

    fn remember_colors(&mut self) {
        let together = std::mem::take(&mut self.together);
        for (id, color) in std::mem::take(&mut self.colors) {
            if Furniture.color(id).is_none_or(|now| now == color) {
                continue;
            }
            self.back.extend(each_painted(&[id], color));
            if !together.contains(&id) {
                self.total += 1;
                each_painted(&[id], color).for_each(|task| self.tasks.push_front(task));
            }
        }
    }

    fn remember(&mut self) {
        self.remember_colors();
        self.back.extend(self.before.take().filter(Before::has_changed).map(|before| before.task));
        let picked = self.picked.take().filter(|(id, _)| Furniture.with_id(*id).is_none());
        self.back.extend(picked.map(|(_, task)| task));
    }

    fn next_task(&mut self) -> bool {
        if let Some(last) = self.now.take()
            && !std::mem::take(&mut self.has_failed)
        {
            self.done += last.furni();
        }
        self.remember();
        let Some(task) = self.tasks.pop_front() else { return self.close() };
        self.now = Some(task.clone());
        match task {
            Task::Paint { ids, color } => match paint::together(&ids, color) {
                Some((alike, color)) => {
                    self.colors = paint::colors();
                    self.together = ids.iter().copied().collect();
                    self.goals.push_back(Goal::PaintedTogether { ids, alike, color });
                }
                None => {
                    self.now = None;
                    each_painted(&ids, color).rev().for_each(|task| self.tasks.push_front(task));
                }
            },
            Task::PickUp(id) => match Furniture.with_id(id) {
                Some(furni) => {
                    if let (Some(place), false) = (Place::of(&furni), furni.id.on_wall) {
                        let wish = Wish { direction: Some(place.direction), height: Some(place.height), ..Wish::default() };
                        let wish = Wish { state: Some(furni.state).filter(|state| *state != 0), ..wish };
                        self.picked = Some((id, Task::Place { class: furni.class, tile: place.tile, wish }));
                    }
                    self.goals.push_back(Goal::Gone(id));
                }
                None => self.fail(GONE),
            },
            Task::Place { class, tile, wish } => {
                let size = turned(size_of(&class), wish.direction.unwrap_or_default());
                if self.prepare(Area::of_size(tile, size), wish.height, None) {
                    let known = ids_of(&class.code);
                    self.goals.push_back(Goal::New { class, tile, wish, known });
                }
            }
            Task::Change { id, tile, wish } => match Furniture.with_id(id) {
                Some(furni) => self.change(&furni, tile, wish),
                None => self.fail(GONE),
            },
        }
        true
    }

    fn change(&mut self, furni: &Furni, tile: Option<Tile>, wish: Wish) {
        let moves = tile.is_some() || wish.direction.is_some() || wish.height.is_some();
        let Some(before) = Place::of(furni).filter(|_| !furni.id.on_wall) else {
            if moves {
                return self.fail("furni of the wall cannot be moved yet");
            }
            return self.dress(furni, wish);
        };
        let mut back = Wish { state: wish.state.map(|_| furni.state), color: wish.color.and_then(|_| furni.color()), ..Wish::default() };
        if moves {
            let (tile, direction) = (tile.unwrap_or(before.tile), wish.direction.unwrap_or(before.direction));
            (back.direction, back.height) = (Some(before.direction), Some(before.height));
            if pad::is_pad(&furni.class.code) {
                self.before = Some(Before::of(furni, Some(before.tile), back));
                let height = wish.height.unwrap_or(before.height);
                return self.goals.push_back(Goal::PadAt { id: Some(furni.id), tile, direction, height });
            }
            let area = Area::of_size(tile, turned(size_of(&furni.class), direction));
            if !self.prepare(area, wish.height, Some(furni)) {
                return;
            }
            self.goals.push_back(Goal::At { id: furni.id, tile, direction, height: wish.height });
            if tile == before.tile && wish.height.is_none() {
                self.goals.push_back(Goal::Keeps { id: furni.id, height: before.height });
            }
        }
        self.before = Some(Before::of(furni, moves.then_some(before.tile), back));
        self.dress(furni, wish);
    }

    fn prepare(&mut self, area: Area, height: Option<f32>, moved: Option<&Furni>) -> bool {
        let pad = self.pad.as_ref().and_then(|pad| Furniture.with_id(pad.id));
        let Some(height) = height else {
            let is_under = pad.as_ref().and_then(area_of).is_some_and(|covered| covered.touches(area));
            if is_under {
                self.leave_pad();
            }
            return true;
        };
        let stands_there = moved.and_then(area_of).is_some_and(|covered| covered.touches(area));
        if !stands_there && rests_at(area, height) {
            return true;
        }
        let under = pad.filter(|pad| area_of(pad).is_some_and(|covered| covered.covers(area)));
        if let Some(Place { tile, direction, .. }) = under.as_ref().and_then(Place::of) {
            self.goals.push_back(Goal::PadAt { id: None, tile, direction, height });
            return true;
        }
        let Some(pick) = pad::choose(area) else {
            self.fail("its height needs a stacking tile that covers it, and the player has none, in the room or in the inventory");
            return false;
        };
        let (tile, direction) = (pick.at, pick.direction);
        match pick.source {
            Source::InTheRoom(id, home) => {
                if self.pad.as_ref().is_none_or(|pad| pad.id != id) {
                    self.leave_pad();
                    self.pad = Some(Pad { id, home: Some(home) });
                }
            }
            Source::Mine(_) | Source::Lent => {
                self.leave_pad();
                let known = ids_of(pick.code);
                self.goals.push_back(Goal::PadHere { pick, known });
            }
        }
        self.goals.push_back(Goal::PadAt { id: None, tile, direction, height });
        true
    }

    fn leave_pad(&mut self) {
        let Some(pad) = &self.pad else { return };
        self.goals.push_back(match pad.home {
            Some(Place { tile, direction, height }) => Goal::PadAt { id: Some(pad.id), tile, direction, height },
            None => Goal::Gone(pad.id),
        });
    }

    fn close(&mut self) -> bool {
        if std::mem::replace(&mut self.is_closing, true) || self.pad.is_none() {
            return false;
        }
        self.leave_pad();
        true
    }

    pub(super) fn abandon(&mut self) {
        self.goals.clear();
        self.leave_pad();
        while let Some(mut goal) = self.goals.pop_front() {
            goal.ask(self.pad.as_ref());
        }
    }

    pub(super) fn report(&self) -> String {
        let mut lines =
            vec![if self.has_done_nothing() { NOTHING_DONE.to_owned() } else { format!("{} of {} done", self.done, self.total) }];
        lines.extend(self.news.iter().map(|(code, pieces)| format!("new {code}: {}", pieces.join(" "))));
        if !self.moved_again.is_empty() {
            let ids: Vec<String> = self.moved_again.iter().map(|id| numbers::known(*id)).collect();
            lines.push(format!(
                "{} was moved more than once: each id is one furni, and it is only where its last order says",
                ids.join(", ")
            ));
        }
        if !self.wrong.is_empty() {
            if !self.has_done_nothing() {
                lines.push("not done:".to_owned());
            }
            lines.extend(self.told_by_reason());
        }
        lines.join("\n")
    }

    fn told_by_reason(&self) -> Vec<String> {
        let mut reasons: Vec<(&str, Vec<&str>)> = Vec::new();
        for Wrong { what, why } in &self.wrong {
            match reasons.iter_mut().find(|(known, _)| known == why) {
                Some((_, whats)) => whats.push(what),
                None => reasons.push((why, vec![what])),
            }
        }
        let told = |(why, whats): &(&str, Vec<&str>)| {
            let more = whats.len().saturating_sub(MOST_TOLD);
            let more = if more > 0 { format!(" and {more} more") } else { String::new() };
            format!("{}{more}: {why}", whats.iter().take(MOST_TOLD).copied().collect::<Vec<_>>().join("; "))
        };
        reasons.iter().take(MOST_TOLD).map(told).collect()
    }

    pub(super) fn has_done_nothing(&self) -> bool {
        self.done == 0
    }

    pub(super) fn is_ready(&self) -> bool {
        !self.tasks.iter().any(|task| matches!(task, Task::Place { .. })) || Inventory.is_loaded(Belongings::Furni)
    }
}
