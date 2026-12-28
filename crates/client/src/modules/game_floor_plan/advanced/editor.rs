use std::collections::BTreeMap;

use room::line;

use super::pattern::Pattern;
use crate::modules::game_floor_plan::colors::LEVELS;
use crate::modules::game_floor_plan::draft::{Draft, Drawing, Origin};
use crate::modules::game_floor_plan::plan::{FloorPlan, MAX_SIDE_LENGTH};

const REMEMBERED: usize = 100;
const NO_FLOOR: i32 = -1;

pub type Spot = (i32, i32);

fn stepped(height: i32, step: i32) -> i32 {
    (height + step).clamp(0, height.max(LEVELS - 1))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tool {
    #[default]
    Paint,
    Erase,
    Raise,
    Lower,
    Door,
    Select,
    Move,
}

impl Tool {
    pub const ALL: [Self; 7] = [Self::Paint, Self::Erase, Self::Raise, Self::Lower, Self::Door, Self::Select, Self::Move];

    fn height(self, now: i32, chosen: i32) -> Option<i32> {
        match self {
            Self::Paint => Some(chosen),
            Self::Erase if now >= 0 => Some(NO_FLOOR),
            Self::Raise | Self::Lower if now >= 0 => self.step().map(|step| stepped(now, step)),
            _ => None,
        }
    }

    pub fn step(self) -> Option<i32> {
        match self {
            Self::Raise => Some(1),
            Self::Lower => Some(-1),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    Furni,
    TooLarge,
    DoorLine,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Mask(Vec<bool>);

impl Default for Mask {
    fn default() -> Self {
        Self(vec![false; (MAX_SIDE_LENGTH * MAX_SIDE_LENGTH) as usize])
    }
}

impl Mask {
    fn index((x, y): Spot) -> Option<usize> {
        let is_inside = (0..MAX_SIDE_LENGTH).contains(&x) && (0..MAX_SIDE_LENGTH).contains(&y);
        is_inside.then_some((y * MAX_SIDE_LENGTH + x) as usize)
    }

    fn add(&mut self, spot: Spot) -> bool {
        Self::index(spot).is_some_and(|at| !std::mem::replace(&mut self.0[at], true))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Regions {
    of: BTreeMap<Spot, u32>,
    last: u32,
}

impl Regions {
    pub fn has(&self, spot: Spot) -> bool {
        self.of.contains_key(&spot)
    }

    pub fn count(&self) -> usize {
        self.of.len()
    }

    fn clear(&mut self) {
        self.of.clear();
    }

    fn add(&mut self, spots: impl Iterator<Item = Spot>) {
        self.last += 1;
        self.of.extend(spots.filter(|spot| Mask::index(*spot).is_some()).map(|spot| (spot, self.last)));
    }

    fn take_away(&mut self, spots: impl Iterator<Item = Spot>) {
        for spot in spots {
            self.of.remove(&spot);
        }
    }

    fn spots(&self) -> Vec<Spot> {
        self.of.keys().copied().collect()
    }

    fn around(&self, spot: Spot) -> Vec<Spot> {
        let region = self.of.get(&spot);
        self.of.iter().filter(|(_, one)| Some(*one) == region).map(|(spot, _)| *spot).collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    from: Spot,
    to: Spot,
}

impl Area {
    pub fn has(&self, (x, y): Spot) -> bool {
        let within = |value: i32, one: i32, other: i32| (one.min(other)..=one.max(other)).contains(&value);
        within(x, self.from.0, self.to.0) && within(y, self.from.1, self.to.1)
    }

    pub fn size(&self) -> Spot {
        ((self.from.0 - self.to.0).abs() + 1, (self.from.1 - self.to.1).abs() + 1)
    }

    fn spots(self) -> impl Iterator<Item = Spot> {
        let (left, right) = (self.from.0.min(self.to.0), self.from.0.max(self.to.0));
        let (top, bottom) = (self.from.1.min(self.to.1), self.from.1.max(self.to.1));
        (top..=bottom).flat_map(move |y| (left..=right).map(move |x| (x, y)))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Stroke {
    Free { last: Spot, touched: Mask },
    Filling(Area),
    Selecting { area: Area, adds: bool },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Placing {
    pattern: Pattern,
    lifted: Option<Regions>,
}

#[derive(Debug, Default)]
struct History {
    before: Vec<Drawing>,
    after: Vec<Drawing>,
}

impl History {
    fn note(&mut self, drawing: Drawing) {
        if self.before.len() == REMEMBERED {
            self.before.remove(0);
        }
        self.before.push(drawing);
        self.after.clear();
    }
}

#[derive(Debug, Default)]
pub struct Editor {
    plan: FloorPlan,
    known: Drawing,
    history: History,
    pub tool: Tool,
    height: i32,
    selection: Regions,
    stroke: Option<Stroke>,
    placing: Option<Placing>,
    refusal: Option<Refusal>,
}

impl Editor {
    pub fn plan(&self) -> &FloorPlan {
        &self.plan
    }

    pub fn drawing(&self) -> &Drawing {
        &self.known
    }

    pub fn height(&self) -> i32 {
        self.height
    }

    pub fn set_height(&mut self, height: i32) {
        self.height = height.clamp(0, LEVELS - 1);
    }

    pub fn selection(&self) -> &Regions {
        &self.selection
    }

    pub fn is_lifted(&self, spot: Spot) -> bool {
        self.placing.as_ref().and_then(|placing| placing.lifted.as_ref()).is_some_and(|lifted| lifted.has(spot))
    }

    pub fn area(&self) -> Option<Area> {
        match self.stroke {
            Some(Stroke::Filling(area) | Stroke::Selecting { area, .. }) => Some(area),
            _ => None,
        }
    }

    pub fn is_deselecting(&self) -> bool {
        matches!(self.stroke, Some(Stroke::Selecting { adds: false, .. }))
    }

    pub fn is_drawing(&self) -> bool {
        self.stroke.is_some()
    }

    pub fn is_placing(&self) -> bool {
        self.placing.is_some()
    }

    pub fn is_placing_from_the_top(&self) -> bool {
        self.height > 0 && self.placing.as_ref().is_some_and(|placing| placing.pattern.goes_down())
    }

    pub fn can_undo(&self) -> bool {
        !self.history.before.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.history.after.is_empty()
    }

    pub fn take_refusal(&mut self) -> Option<Refusal> {
        self.refusal.take()
    }

    pub fn adopt(&mut self, draft: &Draft) {
        if draft.origin == Origin::Room {
            self.history = History::default();
        } else if draft.drawing != self.known {
            self.history.note(self.known.clone());
        }
        self.plan = FloorPlan::of(&draft.drawing, &draft.occupied, draft.large_allowed);
        self.known = draft.drawing.clone();
    }

    fn refuse(&mut self, why: Refusal) {
        self.refusal.get_or_insert(why);
    }

    fn set(&mut self, (x, y): Spot, height: i32) {
        let now = self.plan.height_at(x, y);
        if now == height || (now < 0 && height < 0) {
            return;
        }
        if self.plan.is_reserved(x, y) {
            return self.refuse(Refusal::Furni);
        }
        if !self.plan.check_size_limits(self.plan.width().max(x + 1), self.plan.height().max(y + 1)) {
            return self.refuse(Refusal::TooLarge);
        }
        if self.plan.set_height_at(x, y, height) != Ok(true) {
            self.refuse(Refusal::DoorLine);
        }
    }

    fn touch(&mut self, spot: Spot) {
        let (x, y) = spot;
        let now = self.plan.height_at(x, y);
        if self.tool == Tool::Door {
            if now >= 0 {
                self.plan.set_entry(x, y);
            }
        } else if let Some(height) = self.tool.height(now, self.height) {
            self.set(spot, height);
        }
    }

    fn settle(&mut self) -> bool {
        let drawing = self.plan.drawing();
        if drawing == self.known {
            return false;
        }
        self.history.note(std::mem::replace(&mut self.known, drawing));
        true
    }

    pub fn press(&mut self, spot: Spot, with_shift: bool) -> bool {
        self.refusal = None;
        if self.placing.is_some() {
            return self.place(spot);
        }
        if let Some(step) = self.tool.step().filter(|_| self.selection.has(spot)) {
            return self.shift(self.selection.around(spot), step);
        }
        let area = Area { from: spot, to: spot };
        self.stroke = match self.tool {
            Tool::Move => None,
            Tool::Select => Some(Stroke::Selecting { area, adds: !with_shift }),
            Tool::Paint | Tool::Erase | Tool::Raise | Tool::Lower if with_shift => Some(Stroke::Filling(area)),
            _ => {
                let mut touched = Mask::default();
                touched.add(spot);
                self.touch(spot);
                Some(Stroke::Free { last: spot, touched })
            }
        };
        false
    }

    pub fn drag(&mut self, spot: Spot) {
        let new = match &mut self.stroke {
            Some(Stroke::Filling(area) | Stroke::Selecting { area, .. }) => {
                area.to = spot;
                return;
            }
            Some(Stroke::Free { last, touched }) => {
                let mut points = Vec::new();
                line::points(*last, spot, &mut points);
                points.retain(|point| touched.add(*point));
                *last = spot;
                points
            }
            None => return,
        };
        for point in new {
            self.touch(point);
        }
    }

    pub fn release(&mut self) -> bool {
        match self.stroke.take() {
            Some(Stroke::Filling(area)) => area.spots().for_each(|spot| self.touch(spot)),
            Some(Stroke::Selecting { area, adds: true }) => self.selection.add(area.spots()),
            Some(Stroke::Selecting { area, adds: false }) => self.selection.take_away(area.spots()),
            _ => {}
        }
        self.settle()
    }

    pub fn undo(&mut self) -> bool {
        self.stroke = None;
        let Some(drawing) = self.history.before.pop() else { return false };
        let now = self.go_back_to(&drawing);
        self.history.after.push(now);
        true
    }

    pub fn redo(&mut self) -> bool {
        self.stroke = None;
        let Some(drawing) = self.history.after.pop() else { return false };
        let now = self.go_back_to(&drawing);
        self.history.before.push(now);
        true
    }

    fn go_back_to(&mut self, drawing: &Drawing) -> Drawing {
        self.plan.draw(drawing);
        std::mem::replace(&mut self.known, self.plan.drawing())
    }

    pub fn select_all(&mut self) {
        let plan = &self.plan;
        let all = (0..plan.height()).flat_map(|y| (0..plan.width()).map(move |x| (x, y)));
        self.selection.clear();
        self.selection.add(all.filter(|&(x, y)| plan.height_at(x, y) >= 0));
    }

    pub fn deselect(&mut self) {
        self.selection.clear();
    }

    pub fn fill(&mut self) -> bool {
        self.cover(self.height)
    }

    pub fn delete(&mut self) -> bool {
        self.cover(NO_FLOOR)
    }

    pub fn raise(&mut self, step: i32) -> bool {
        self.shift(self.selection.spots(), step)
    }

    fn shift(&mut self, spots: Vec<Spot>, step: i32) -> bool {
        self.refusal = None;
        for spot in spots {
            let now = self.plan.height_at(spot.0, spot.1);
            if now >= 0 {
                self.set(spot, stepped(now, step));
            }
        }
        self.settle()
    }

    fn cover(&mut self, height: i32) -> bool {
        self.refusal = None;
        for spot in self.selection.spots() {
            self.set(spot, height);
        }
        self.settle()
    }

    fn selected(&self) -> Option<Pattern> {
        let spots: Vec<_> = self.selection.spots().into_iter().filter(|&(x, y)| self.plan.height_at(x, y) >= 0).collect();
        let left = spots.iter().map(|spot| spot.0).min()?;
        let right = spots.iter().map(|spot| spot.0).max()?;
        let top = spots.iter().map(|spot| spot.1).min()?;
        let bottom = spots.iter().map(|spot| spot.1).max()?;
        let height = |spot: Spot| Some(self.plan.height_at(spot.0, spot.1)).filter(|&height| height >= 0 && self.selection.has(spot));
        Some(Pattern::copied((top..=bottom).map(|y| (left..=right).map(|x| height((x, y))).collect()).collect()))
    }

    pub fn copy(&mut self) {
        if let Some(pattern) = self.selected() {
            self.placing = Some(Placing { pattern, lifted: None });
        }
    }

    pub fn lift(&mut self) {
        if let Some(pattern) = self.selected() {
            self.placing = Some(Placing { pattern, lifted: Some(self.selection.clone()) });
        }
    }

    pub fn stamp(&mut self, pattern: Pattern) {
        self.stroke = None;
        self.placing = Some(Placing { pattern, lifted: None });
    }

    pub fn stop(&mut self) {
        self.placing = None;
        self.stroke = None;
    }

    pub fn turn(&mut self) {
        if let Some(placing) = &mut self.placing {
            placing.pattern.turn();
        }
    }

    fn corner(pattern: &Pattern, (x, y): Spot) -> Spot {
        let (width, length) = pattern.size();
        (x - width / 2, y - length / 2)
    }

    pub fn shadow(&self, pointer: Spot) -> Vec<(Spot, i32)> {
        let pattern = self.placing.as_ref().map(|placing| &placing.pattern);
        pattern.map(|pattern| pattern.tiles(self.height, Self::corner(pattern, pointer)).collect()).unwrap_or_default()
    }

    fn place(&mut self, pointer: Spot) -> bool {
        let tiles = self.shadow(pointer);
        let placed: Vec<_> = tiles.iter().map(|(spot, _)| *spot).collect();
        let lifted = self.placing.as_mut().and_then(|placing| placing.lifted.take());
        if let Some(lifted) = &lifted {
            for spot in lifted.spots() {
                self.set(spot, NO_FLOOR);
            }
            self.selection.clear();
            self.placing = None;
        }
        for (spot, height) in tiles {
            if spot.0 >= 0 && spot.1 >= 0 {
                self.set(spot, height);
            }
        }
        if lifted.is_some() {
            self.selection.add(placed.into_iter());
        }
        self.settle()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: &str = "xxxxxx\rx00000\rx00000\rx00000\r";

    fn draft(text: &str, occupied: &[Spot], origin: Origin) -> Draft {
        let mut plan = FloorPlan::default();
        plan.load(text);
        plan.occupied(occupied);
        Draft {
            drawing: plan.drawing(),
            origin,
            turn: 1,
            occupied: plan.reserved_tiles(),
            large_allowed: false,
            may_save: true,
            revision: plan.revision(),
        }
    }

    fn editor(text: &str, occupied: &[Spot]) -> Editor {
        let mut editor = Editor::default();
        editor.adopt(&draft(text, occupied, Origin::Room));
        editor
    }

    fn drag(editor: &mut Editor, from: Spot, to: Spot, with_shift: bool) -> bool {
        editor.press(from, with_shift);
        editor.drag(to);
        editor.release()
    }

    #[test]
    fn a_stroke_is_one_step_and_raises_each_tile_once() {
        let mut editor = editor(ROOM, &[]);
        editor.tool = Tool::Raise;
        editor.press((1, 1), false);
        for spot in [(5, 1), (1, 1), (5, 1)] {
            editor.drag(spot);
        }
        assert!(editor.release());
        assert_eq!(editor.plan().data(), "xxxxxx\rx11111\rx00000\rx00000\r");
        assert!(editor.undo() && !editor.can_undo() && editor.can_redo());
        assert_eq!(editor.plan().data(), ROOM);
        assert!(editor.redo() && !editor.redo());
        assert_eq!(editor.plan().data(), "xxxxxx\rx11111\rx00000\rx00000\r");
        editor.tool = Tool::Lower;
        assert!(drag(&mut editor, (5, 1), (4, 1), false));
        assert!(!drag(&mut editor, (1, 3), (5, 3), false), "nothing is lower than the ground");
        assert!(!editor.can_redo());
    }

    #[test]
    fn shift_fills_a_whole_area_when_it_ends() {
        let mut editor = editor(ROOM, &[]);
        editor.set_height(7);
        editor.press((4, 3), true);
        editor.drag((2, 2));
        assert_eq!((editor.plan().data().as_str(), editor.area().map(|area| area.size())), (ROOM, Some((3, 2))));
        assert!(editor.release());
        assert_eq!(editor.plan().data(), "xxxxxx\rx00000\rx07770\rx07770\r");
        editor.tool = Tool::Erase;
        assert!(drag(&mut editor, (1, 1), (5, 1), true));
        assert_eq!(editor.plan().data(), "xxxxxx\rxxxxxx\rx07770\rx07770\r");
    }

    #[test]
    fn what_is_selected_is_filled_deleted_copied_and_moved() {
        let mut editor = editor("xxxxxx\rx12000\rx34000\rx00000\r", &[]);
        editor.tool = Tool::Select;
        assert!(!drag(&mut editor, (1, 1), (2, 2), false));
        assert_eq!(editor.selection().count(), 4);
        editor.copy();
        assert!(editor.press((5, 3), false));
        assert_eq!(editor.plan().data(), "xxxxxx\rx12000\rx34012\rx00034\r");
        assert!(editor.is_placing(), "a copy can be placed again");
        editor.stop();
        assert!(editor.undo());
        editor.lift();
        assert!(editor.is_lifted((1, 1)));
        editor.turn();
        assert!(editor.press((5, 2), false));
        assert_eq!(editor.plan().data(), "xxxxxx\rxxx031\rxxx042\rx00000\r");
        assert!(!editor.is_placing() && editor.selection().has((4, 1)) && !editor.selection().has((1, 1)));
        editor.set_height(9);
        assert!(editor.fill());
        assert_eq!(editor.plan().data(), "xxxxxx\rxxx099\rxxx099\rx00000\r");
        assert!(editor.delete());
        assert_eq!(editor.plan().data(), "xxxxxx\rxxx0xx\rxxx0xx\rx00000\r");
        for _ in 0..3 {
            assert!(editor.undo());
        }
        assert_eq!(editor.plan().data(), "xxxxxx\rx12000\rx34000\rx00000\r");
        editor.select_all();
        assert_eq!(editor.selection().count(), 15);
        editor.deselect();
        editor.lift();
        assert!(!editor.is_placing(), "there is nothing to move");
    }

    #[test]
    fn it_says_why_a_tile_does_not_change() {
        let mut editor = editor(ROOM, &[(2, 2)]);
        editor.set_height(3);
        assert!(!drag(&mut editor, (2, 2), (2, 2), false));
        assert_eq!((editor.take_refusal(), editor.take_refusal()), (Some(Refusal::Furni), None));
        assert!(drag(&mut editor, (0, 1), (0, 1), false));
        assert_eq!(editor.take_refusal(), None);
        assert!(!drag(&mut editor, (0, 2), (0, 2), false));
        assert_eq!(editor.take_refusal(), Some(Refusal::DoorLine));
        assert!(!drag(&mut editor, (63, 63), (63, 63), false));
        assert_eq!(editor.take_refusal(), Some(Refusal::TooLarge));
        assert_eq!(editor.plan().width(), 6);
    }

    #[test]
    fn a_shape_goes_around_the_pointer_and_what_is_outside_is_left_out() {
        let mut editor = editor(ROOM, &[]);
        editor.stamp(Pattern::copied(vec![vec![Some(5); 3]; 3]));
        assert_eq!(editor.shadow((3, 2)).first(), Some(&((2, 1), 5)));
        assert!(editor.press((3, 2), false) && !editor.release());
        assert_eq!(editor.plan().data(), "xxxxxx\rx05550\rx05550\rx05550\r");
        assert!(!editor.press((-9, -9), false));
    }

    #[test]
    fn the_door_only_goes_on_the_floor() {
        let mut editor = editor(ROOM, &[]);
        editor.tool = Tool::Door;
        assert!(!drag(&mut editor, (0, 0), (0, 0), false));
        assert!(drag(&mut editor, (3, 1), (3, 1), false));
        assert_eq!(editor.plan().entry(), Some((3, 1)));
    }

    #[test]
    fn what_others_draw_can_be_undone_but_a_new_room_begins_again() {
        let mut editor = editor(ROOM, &[]);
        editor.adopt(&draft(ROOM, &[(1, 1)], Origin::Player));
        assert!(!editor.can_undo() && editor.plan().is_reserved(1, 1));
        editor.adopt(&draft("xxx\rx05\r", &[], Origin::Player));
        assert!(editor.undo());
        assert_eq!(editor.plan().data(), ROOM);
        editor.adopt(&draft("xx\rx0\r", &[], Origin::Room));
        assert!(!editor.can_undo() && !editor.can_redo());
    }

    #[test]
    fn many_regions_go_up_and_down_together_or_one_by_one() {
        let mut editor = editor("xxxxxx\rx10002\rx00000\rx00000\r", &[(3, 3)]);
        editor.tool = Tool::Select;
        drag(&mut editor, (1, 1), (1, 2), false);
        drag(&mut editor, (5, 1), (4, 1), false);
        drag(&mut editor, (3, 3), (4, 3), false);
        assert_eq!(editor.selection().count(), 6, "each drag adds a region");
        assert!(editor.raise(1));
        assert_eq!(editor.plan().data(), "xxxxxx\rx20013\rx10000\rx00010\r", "the relief stays");
        assert_eq!(editor.take_refusal(), Some(Refusal::Furni));
        editor.tool = Tool::Raise;
        assert!(editor.press((1, 2), false) && !editor.is_drawing());
        assert_eq!(editor.plan().data(), "xxxxxx\rx30013\rx20000\rx00010\r", "only the region under the pointer");
        assert!(editor.undo() && editor.raise(-1) && editor.raise(-1));
        assert_eq!(editor.plan().data(), "xxxxxx\rx00001\rx00000\rx00000\r", "nothing is lower than the ground");
        editor.tool = Tool::Select;
        editor.press((1, 1), true);
        assert!(editor.is_deselecting());
        editor.drag((5, 1));
        editor.release();
        assert_eq!(editor.selection().count(), 3);
    }
}
