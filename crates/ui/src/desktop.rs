use std::cell::Cell;
use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::guests::Guests;
use crate::sizes::Sizes;
use crate::layout::Node;
use crate::skin::Rect;
use crate::tooltip::ToolTips;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WindowId(u64);

impl WindowId {
    pub fn next() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Aim {
    at: (i32, i32),
    window: Option<WindowId>,
}

thread_local! {
    static AIM: Cell<Option<Aim>> = const { Cell::new(None) };
}

pub(crate) fn reaches(id: WindowId, x: i32, y: i32) -> bool {
    AIM.get().is_none_or(|aim| aim.at != (x, y) || aim.window.is_none_or(|w| w == id))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Context {
    Room,
    Widgets,
    #[default]
    Desktop,
    Popups,
    Modal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pointer {
    #[default]
    Arrow,
    Hand,
    Text,
    Write,
    Help,
    Crosshair,
    Move,
    Grab,
    Grabbing,
    Wait,
    NotAllowed,
    ZoomIn,
    ZoomOut,
    Hidden,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Stacked {
    id: WindowId,
    context: Context,
    quads: Range<usize>,
    close: Option<Rect>,
}

#[derive(Debug, Clone)]
struct Claim {
    rect: Rect,
    pointer: Option<Pointer>,
    window: Option<Stacked>,
    is_open: bool,
}

impl Claim {
    fn stacked(&self) -> bool {
        self.window.as_ref().is_some_and(|w| w.context != Context::Room)
    }
}

const MOVED: i32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Held {
    window: Option<WindowId>,
    surface: Rect,
    element: Option<Rect>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Turn {
    window: WindowId,
    at: (i32, i32),
    delta: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Grip {
    at: (i32, i32),
    held: Option<Held>,
    is_dragged: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Look {
    pub color: Option<u32>,
    pub transparency: u8,
}

#[derive(Debug, Clone)]
struct Listed {
    id: WindowId,
    names: Vec<Box<str>>,
    turn: u64,
}

#[derive(Debug, Clone)]
struct HelpButton {
    window: WindowId,
    rect: Rect,
    page: Box<str>,
}

const LISTED_NAMES: usize = 48;

fn first_names(root: &Node) -> Vec<Box<str>> {
    let mut level = vec![root];
    let mut names = Vec::new();
    while !level.is_empty() && names.len() < LISTED_NAMES {
        names.extend(level.iter().filter(|node| !node.name.is_empty()).map(|node| node.name.clone()));
        level = level.iter().flat_map(|node| &node.children).collect();
    }
    names.truncate(LISTED_NAMES);
    names
}

#[derive(Debug, Clone, Default)]
pub struct Roll {
    listed: Vec<Listed>,
    turn: u64,
    changes: u64,
}

impl Roll {
    pub fn turn(&mut self) {
        let (turn, before) = (self.turn, self.listed.len());
        self.listed.retain(|window| window.turn == turn);
        self.changes += u64::from(self.listed.len() != before);
        self.turn += 1;
    }

    pub fn note(&mut self, id: WindowId, root: &Node) {
        self.list(id, || first_names(root));
    }

    pub fn note_named(&mut self, id: WindowId, name: &str) {
        self.list(id, || vec![name.into()]);
    }

    fn list(&mut self, id: WindowId, names: impl FnOnce() -> Vec<Box<str>>) {
        let turn = self.turn;
        if let Some(window) = self.listed.iter_mut().find(|window| window.id == id) {
            window.turn = turn;
        } else {
            self.listed.push(Listed { id, names: names(), turn });
            self.changes += 1;
        }
    }

    pub fn changes(&self) -> u64 {
        self.changes
    }

    pub fn find(&self, name: &str) -> Option<WindowId> {
        self.listed.iter().find(|window| window.names.iter().any(|own| **own == *name)).map(|window| window.id)
    }

    pub fn names(&self) -> impl Iterator<Item = &[Box<str>]> {
        self.listed.iter().map(|window| window.names.as_slice())
    }
}

#[derive(Debug, Clone, Default)]
pub struct Frame {
    pub mouse: (i32, i32),
    pub pointer: Pointer,
    pointed: (i32, i32),
    pub down: bool,
    pub pressed: Option<(i32, i32)>,
    wheel: Option<Turn>,
    grip: Option<Grip>,
    pub time: f64,
    pub desktop: (i32, i32),
    pub tips: ToolTips,
    pub placeholder: crate::placeholder::Placeholders,
    claims: Vec<Claim>,
    last: Vec<Claim>,
    order: Vec<WindowId>,
    clock: u64,
    press_stamp: u64,
    raised: Vec<(u64, WindowId)>,
    helps: Vec<HelpButton>,
    floats: Vec<Range<usize>>,
    drawing: bool,
    segments: Vec<Range<usize>>,
    tail: usize,
    slots: Vec<usize>,
    ranked: Vec<usize>,
    spare: Vec<Claim>,
    pub look: Look,
    pub header: Option<u32>,
    pub roll: Roll,
    pub wording: crate::wording::Wording,
    pub guests: Guests,
    pub sizes: Sizes,
}

impl Frame {
    pub fn aim(&self, x: i32, y: i32) {
        let mut under = self.claims.iter().rev().filter(|c| c.rect.contains(x, y)).peekable();
        let is_covered = under.peek().is_some_and(|top| top.window.is_none());
        let first = under.find_map(|c| c.window.as_ref());
        let window = first.filter(|w| !(is_covered && w.context == Context::Room)).map(|w| w.id);
        AIM.set(Some(Aim { at: (x, y), window }));
    }

    pub fn aim_at(&self, id: WindowId, x: i32, y: i32) {
        AIM.set(Some(Aim { at: (x, y), window: Some(id) }));
    }

    pub fn rect_of(&self, id: WindowId) -> Option<Rect> {
        self.claims.iter().chain(&self.last).find(|claim| claim.window.as_ref().is_some_and(|window| window.id == id)).map(|claim| claim.rect)
    }

    pub fn close_button_of(&self, id: WindowId) -> Option<Rect> {
        self.last.iter().chain(&self.claims).rev().filter_map(|c| c.window.as_ref()).find(|w| w.id == id && w.close.is_some())?.close
    }

    pub fn unaim(&self) {
        AIM.set(None);
    }

    pub fn begin(&mut self) {
        AIM.set(None);
        std::mem::swap(&mut self.last, &mut self.claims);
        self.claims.clear();
        self.floats.clear();
        self.drawing = true;
        self.pointer = Pointer::Arrow;
        self.roll.turn();
    }

    pub fn end(&mut self) {
        self.drawing = false;
        self.pressed = None;
        self.wheel = None;
        self.tips.settle(self.time);
        let claims = &self.claims;
        self.helps.retain(|help| claims.iter().any(|c| c.window.as_ref().is_some_and(|w| w.id == help.window)));
        self.stack();
        let (x, y) = self.mouse;
        if let Some(claim) = self.claim_at(x, y) {
            self.pointer = claim.pointer.unwrap_or_default();
        }
        self.pointed = (x, y);
    }

    pub fn writes_at(&self, x: i32, y: i32) -> bool {
        let (across, down) = ((x - self.pointed.0).abs(), (y - self.pointed.1).abs());
        self.pointer == Pointer::Write && across < MOVED && down < MOVED
    }

    pub fn press(&mut self, x: i32, y: i32) {
        self.down = true;
        self.pressed = Some((x, y));
        self.press_stamp = self.tick();
        let held =
            self.claim_at(x, y).map(|c| Held { window: c.window.as_ref().map(|w| w.id), surface: c.rect, element: None });
        self.grip = Some(Grip { at: (x, y), held, is_dragged: false });
    }

    pub fn cancel_click(&mut self) {
        if let Some(grip) = self.grip.as_mut() {
            grip.is_dragged = true;
        }
    }

    pub fn turn_wheel(&mut self, at: (i32, i32), delta: i32) {
        let window = self.claim_at(at.0, at.1).and_then(|c| c.window.as_ref()).map(|w| w.id);
        let before = self.wheel.take();
        self.wheel = window.map(|window| {
            let pending = before.filter(|turn| turn.window == window).map_or(0, |turn| turn.delta);
            Turn { window, at, delta: pending + delta }
        });
    }

    pub fn keep_the_wheel(&mut self) {
        self.wheel = None;
    }

    pub(crate) fn take_turn(&mut self, id: WindowId) -> Option<((i32, i32), i32)> {
        self.wheel.take_if(|turn| turn.window == id).map(|turn| (turn.at, turn.delta))
    }

    pub fn hold(&mut self, id: WindowId, element: Rect) {
        if let Some(held) = self.grip.as_mut().and_then(|grip| grip.held.as_mut()).filter(|held| held.window == Some(id)) {
            held.element = Some(element);
        }
    }

    pub fn completes_click(&self, x: i32, y: i32) -> bool {
        let Some(grip) = self.grip else { return true };
        if grip.is_dragged {
            return false;
        }
        match (grip.held, self.claim_at(x, y)) {
            (None, over) => over.is_none(),
            (Some(_), None) => false,
            (Some(held), Some(over)) => self.is_same_element(held, over, grip.at, (x, y)),
        }
    }

    fn is_same_element(&self, held: Held, over: &Claim, from: (i32, i32), to: (i32, i32)) -> bool {
        let id = over.window.as_ref().map(|w| w.id);
        let Some(window) = held.window else {
            return id.is_none() && (over.rect.w, over.rect.h) == (held.surface.w, held.surface.h);
        };
        let mut rects = self.claims.iter().filter(|c| c.window.as_ref().is_some_and(|w| w.id == window)).map(|c| c.rect);
        let first = rects.next();
        let surface = (held.surface.w, held.surface.h);
        let current = first.into_iter().chain(rects).find(|rect| (rect.w, rect.h) == surface).or(first);
        let by = current.map_or((0, 0), |rect| (rect.x - held.surface.x, rect.y - held.surface.y));
        let was_dragged = by != (0, 0) && ((to.0 - from.0).abs() >= MOVED || (to.1 - from.1).abs() >= MOVED);
        if was_dragged || (current.is_some() && id != Some(window)) || id.is_none() {
            return false;
        }
        let element = held.element.unwrap_or(held.surface);
        Rect::new(element.x + by.0, element.y + by.1, element.w, element.h).contains(to.0, to.1)
    }

    fn claim_at(&self, x: i32, y: i32) -> Option<&Claim> {
        self.claims.iter().rev().find(|c| c.rect.contains(x, y))
    }

    pub fn release(&mut self) {
        self.down = false;
    }

    fn tick(&mut self) -> u64 {
        self.clock += 1;
        self.clock
    }

    pub fn activate(&mut self, id: WindowId) {
        let stamp = self.tick();
        self.raised.push((stamp, id));
    }

    pub fn activate_pressed(&mut self, id: WindowId) {
        self.raised.push((self.press_stamp, id));
    }

    pub fn receives(&self, id: WindowId, x: i32, y: i32) -> bool {
        self.last.iter().rev().find(|c| c.rect.contains(x, y)).is_none_or(|c| c.window.as_ref().is_some_and(|w| w.id == id))
    }

    pub fn receives_in(&self, area: Rect, x: i32, y: i32) -> bool {
        area.contains(x, y) && self.last.iter().rev().find(|c| c.rect.contains(x, y)).is_none_or(|c| c.window.is_none() && c.rect == area)
    }

    pub fn covers(&self, x: i32, y: i32) -> bool {
        self.claims.iter().any(|c| !c.is_open && c.rect.contains(x, y))
    }

    pub fn under_window(&self, x: i32, y: i32) -> bool {
        self.claims.iter().any(|c| c.window.is_some() && c.rect.contains(x, y))
    }

    pub fn window_on_top(&self, x: i32, y: i32) -> bool {
        self.claims.iter().rev().find(|c| c.rect.contains(x, y)).is_some_and(|c| c.window.is_some())
    }

    pub fn topmost(&self, id: WindowId, x: i32, y: i32) -> bool {
        self.claims.iter().rev().find(|c| c.rect.contains(x, y)).is_none_or(|c| c.window.as_ref().is_some_and(|w| w.id == id))
    }

    pub fn topmost_rect(&self, rect: Rect, x: i32, y: i32) -> bool {
        self.claims.iter().rev().find(|c| c.rect.contains(x, y)).is_none_or(|c| c.window.is_none() && c.rect == rect)
    }

    pub fn hidden_by_others(&self, id: WindowId) -> bool {
        let stacked = if self.drawing { &self.last } else { &self.claims };
        let window = |c: &Claim| c.window.as_ref().map(|w| (w.id, w.context, c.rect));
        let Some(at) = stacked.iter().position(|c| c.window.as_ref().is_some_and(|w| w.id == id)) else { return false };
        let Some((_, context, rect)) = window(&stacked[at]) else { return false };
        stacked[at + 1..].iter().filter_map(window).any(|(above, other, r)| {
            let overlap = r.intersect(rect);
            other == context && overlap.w > 0 && overlap.h > 0 && self.guests.host_of(above) != Some(id)
        })
    }

    pub fn claim_rect(&mut self, rect: Rect, pointer: Pointer) {
        self.claims.push(Claim { rect, pointer: Some(pointer), window: None, is_open: false });
    }

    pub fn claim_window(&mut self, id: WindowId, context: Context, rect: Rect, pointer: Option<Pointer>, quads: Range<usize>) {
        if self.guests.host_of(id).is_none() && !self.order.contains(&id) && !self.raised.iter().any(|&(_, r)| r == id) {
            let stamp = self.tick();
            self.raised.push((stamp, id));
        }
        self.claims.push(Claim { rect, pointer, window: Some(Stacked { id, context, quads, close: None }), is_open: false });
    }

    pub fn open_to_the_room(&mut self, id: WindowId) {
        if let Some(claim) = self.claims.iter_mut().rev().find(|c| c.window.as_ref().is_some_and(|w| w.id == id)) {
            claim.is_open = true;
        }
    }

    pub fn claimed_in(&self, context: Context) -> impl Iterator<Item = Rect> + '_ {
        let claimed = self.claims.iter().filter(move |claim| claim.window.as_ref().is_some_and(|window| window.context == context));
        claimed.map(|claim| claim.rect).filter(|rect| rect.w > 0)
    }

    pub fn point(&mut self, id: WindowId, pointer: Pointer) {
        let claim = self.claims.iter_mut().rev().find(|c| c.window.as_ref().is_some_and(|w| w.id == id));
        if let Some(claim) = claim {
            claim.pointer = Some(pointer);
        }
    }

    pub fn closable(&mut self, id: WindowId, button: Rect) {
        let claim = self.claims.iter_mut().rev().filter_map(|c| c.window.as_mut()).find(|w| w.id == id);
        if let Some(window) = claim {
            window.close = Some(button);
        }
    }

    pub fn helped(&mut self, id: WindowId, button: Option<(Rect, &str)>) {
        let known = self.helps.iter().position(|help| help.window == id);
        match (known, button) {
            (Some(at), Some((rect, page))) => {
                let help = &mut self.helps[at];
                help.rect = rect;
                if *help.page != *page {
                    help.page = page.into();
                }
            }
            (None, Some((rect, page))) => self.helps.push(HelpButton { window: id, rect, page: page.into() }),
            (Some(at), None) => {
                self.helps.swap_remove(at);
            }
            (None, None) => {}
        }
    }

    pub fn help_page_at(&self, x: i32, y: i32) -> Option<&str> {
        let help = self.helps.iter().find(|help| help.rect.contains(x, y) && self.topmost(help.window, x, y))?;
        Some(&help.page)
    }

    pub fn close_target(&self) -> Option<(i32, i32)> {
        let button = self.claims.iter().rev().filter_map(|c| c.window.as_ref()).find_map(|w| w.close)?;
        Some((button.x + button.w / 2, button.y + button.h / 2))
    }

    pub fn float(&mut self, quads: Range<usize>) {
        if !quads.is_empty() {
            self.floats.push(quads);
        }
    }

    pub fn restack<T: Copy>(&self, items: &mut Vec<T>, scratch: &mut Vec<T>) {
        if self.segments.is_empty() {
            return;
        }
        scratch.clear();
        for r in &self.segments {
            scratch.extend_from_slice(&items[r.start.min(items.len())..r.end.min(items.len())]);
        }
        scratch.extend_from_slice(&items[self.tail.min(items.len())..]);
        std::mem::swap(items, scratch);
    }

    fn rank(&self, id: WindowId) -> usize {
        self.order.iter().position(|o| *o == id).unwrap_or(usize::MAX)
    }

    fn context_of(&self, id: WindowId) -> Option<Context> {
        self.claims.iter().filter_map(|claim| claim.window.as_ref()).find(|window| window.id == id).map(|window| window.context)
    }

    fn order_windows(&mut self) {
        let claims = &self.claims;
        let claimed = |id: &WindowId| claims.iter().any(|c| c.window.as_ref().is_some_and(|w| w.id == *id));
        self.order.retain(claimed);
        self.raised.sort_by_key(|&(stamp, _)| stamp);
        for (_, id) in self.raised.drain(..) {
            let id = self.guests.host_of(id).unwrap_or(id);
            if let Some(i) = self.order.iter().position(|o| *o == id) {
                self.order.remove(i);
                self.order.push(id);
            } else if claims.iter().any(|c| c.window.as_ref().is_some_and(|w| w.id == id)) {
                self.order.push(id);
            }
        }
    }

    fn push_segment(&mut self, range: Range<usize>) {
        if range.is_empty() {
            return;
        }
        match self.segments.last_mut() {
            Some(last) if last.end == range.start => last.end = range.end,
            _ => self.segments.push(range),
        }
    }

    fn push_below(&mut self, range: Range<usize>) {
        let mut pos = range.start;
        for i in 0..self.floats.len() {
            let f = self.floats[i].clone();
            if f.start >= range.end || f.end <= pos {
                continue;
            }
            self.push_segment(pos..f.start.max(pos));
            pos = f.end.min(range.end);
        }
        self.push_segment(pos..range.end);
    }

    fn stack(&mut self) {
        self.segments.clear();
        self.tail = 0;
        self.order_windows();
        self.slots.clear();
        self.slots.extend((0..self.claims.len()).filter(|&i| self.claims[i].stacked()));
        let Some(&last) = self.slots.last() else { return };
        let mut ranked = std::mem::take(&mut self.ranked);
        ranked.clear();
        ranked.extend_from_slice(&self.slots);
        ranked.sort_by_key(|&i| {
            let (context, id) = self.claims[i].window.as_ref().map_or((Context::Desktop, WindowId(0)), |w| (w.context, w.id));
            match self.guests.host_of(id) {
                Some(host) => (self.context_of(host).unwrap_or(context), self.rank(host), 1),
                None => (context, self.rank(id), 0),
            }
        });
        let window = |claims: &[Claim], i: usize| claims[i].window.as_ref().map_or(0..0, |w| w.quads.clone());
        let mut end = 0;
        let mut pos = 0;
        for n in 0..self.slots.len() {
            let quads = window(&self.claims, self.slots[n]);
            self.push_below(pos..quads.start.max(pos));
            pos = pos.max(quads.end);
            end = end.max(quads.end);
        }
        for &i in &ranked {
            let quads = window(&self.claims, i);
            self.push_segment(quads);
        }
        for i in 0..self.floats.len() {
            let f = self.floats[i].clone();
            if f.end <= end {
                self.push_segment(f);
            }
        }
        self.tail = end;
        if self.segments.len() == 1 && self.segments[0] == (0..end) {
            self.segments.clear();
        }
        let mut stacked = std::mem::take(&mut self.spare);
        stacked.clear();
        stacked.extend(self.claims[..last].iter().filter(|c| !c.stacked()).cloned());
        stacked.extend(ranked.iter().map(|&i| self.claims[i].clone()));
        stacked.extend(self.claims[last + 1..].iter().cloned());
        self.ranked = ranked;
        self.spare = std::mem::replace(&mut self.claims, stacked);
    }
}

#[cfg(test)]
mod tests {
    use crate::layout::Node;

    #[test]
    fn the_roll_changes_only_when_a_window_appears_or_goes_away() {
        let (mut roll, id) = (super::Roll::default(), super::WindowId::next());
        let inside = Node { name: "shop".into(), ..Node::default() };
        let root = Node { children: vec![inside], ..Node::default() };
        for _ in 0..3 {
            roll.turn();
            roll.note(id, &root);
        }
        assert_eq!((roll.changes(), roll.find("shop")), (1, Some(id)));
        roll.turn();
        roll.turn();
        assert_eq!((roll.changes(), roll.find("shop")), (2, None));
    }

    use super::*;

    fn paint(frame: &mut Frame, quads: &mut Vec<u32>, id: WindowId, context: Context, rect: Rect, mark: u32) {
        let start = quads.len();
        quads.extend([mark, mark]);
        frame.claim_window(id, context, rect, Some(Pointer::Hand), start..quads.len());
    }

    fn draw(frame: &mut Frame, windows: &[(WindowId, Context, Rect, u32)]) -> Vec<u32> {
        frame.begin();
        let mut quads = vec![0];
        for (n, &(id, context, rect, mark)) in windows.iter().enumerate() {
            paint(frame, &mut quads, id, context, rect, mark);
            if n == 0 {
                quads.push(9);
                frame.claim_rect(Rect::new(500, 500, 10, 10), Pointer::Arrow);
            }
        }
        frame.end();
        let mut scratch = Vec::new();
        frame.restack(&mut quads, &mut scratch);
        quads
    }

    #[test]
    fn what_covers_a_window_of_the_room_takes_the_click() {
        let (mut frame, history) = (Frame::default(), WindowId::next());
        let tools = WindowId::next();
        let mut takes = |context: Context| {
            frame.begin();
            frame.claim_window(history, context, Rect::new(0, 0, 100, 100), None, 0..0);
            frame.claim_rect(Rect::new(0, 60, 40, 40), Pointer::Hand);
            frame.end();
            let reached = |x, y| {
                frame.aim(x, y);
                let reached = reaches(tools, x, y);
                frame.unaim();
                reached
            };
            (reached(10, 70), reached(10, 10))
        };
        assert_eq!(takes(Context::Room), (true, false));
        assert_eq!(takes(Context::Desktop), (false, false));
    }

    #[test]
    fn the_pointer_of_the_room_stays_where_nothing_covers_it() {
        let mut frame = Frame::default();
        let mut shown = |at: (i32, i32), pointer: Option<Pointer>| {
            frame.mouse = at;
            frame.begin();
            frame.pointer = Pointer::Hand;
            frame.claim_window(WindowId::next(), Context::Desktop, Rect::new(0, 0, 100, 100), pointer, 0..0);
            frame.end();
            frame.pointer
        };
        assert_eq!(shown((200, 200), None), Pointer::Hand);
        assert_eq!(shown((50, 50), None), Pointer::Arrow);
        assert_eq!(shown((50, 50), Some(Pointer::Hand)), Pointer::Hand);
    }

    #[test]
    fn a_press_writes_only_where_a_field_was_under_the_pointer() {
        let mut frame = Frame { mouse: (50, 50), ..Frame::default() };
        let mut writes = |pointer: Pointer, at: (i32, i32)| {
            frame.begin();
            frame.claim_rect(Rect::new(0, 0, 100, 100), pointer);
            frame.end();
            frame.writes_at(at.0, at.1)
        };
        assert!(writes(Pointer::Write, (50, 50)) && writes(Pointer::Write, (51, 49)));
        assert!(!writes(Pointer::Write, (90, 50)), "the pointer went on since the last picture");
        assert!(!writes(Pointer::Text, (50, 50)) && !writes(Pointer::Hand, (50, 50)));
    }

    #[test]
    fn escape_targets_the_close_button_of_the_highest_closable_window() {
        let mut frame = Frame::default();
        let (a, b, menu) = (WindowId::next(), WindowId::next(), WindowId::next());
        frame.begin();
        frame.claim_window(a, Context::Desktop, Rect::new(0, 0, 100, 100), None, 0..0);
        frame.closable(a, Rect::new(80, 4, 10, 10));
        frame.claim_window(b, Context::Desktop, Rect::new(50, 50, 100, 100), None, 0..0);
        frame.closable(b, Rect::new(130, 54, 10, 10));
        frame.claim_window(menu, Context::Popups, Rect::new(0, 0, 40, 40), None, 0..0);
        frame.end();
        assert_eq!(frame.close_target(), Some((135, 59)));
        frame.activate(a);
        frame.begin();
        frame.claim_window(a, Context::Desktop, Rect::new(0, 0, 100, 100), None, 0..0);
        frame.closable(a, Rect::new(80, 4, 10, 10));
        frame.claim_window(b, Context::Desktop, Rect::new(50, 50, 100, 100), None, 0..0);
        frame.end();
        assert_eq!(frame.close_target(), Some((85, 9)));
    }

    #[test]
    fn a_help_button_gives_its_page_while_its_window_is_on_top_there() {
        let mut frame = Frame::default();
        let (a, b) = (WindowId::next(), WindowId::next());
        let button = Rect::new(80, 4, 10, 10);
        let draw = |frame: &mut Frame, help: Option<(Rect, &str)>, is_covered: bool| {
            frame.begin();
            frame.claim_window(a, Context::Desktop, Rect::new(0, 0, 100, 100), None, 0..0);
            frame.helped(a, help);
            if is_covered {
                frame.claim_window(b, Context::Desktop, Rect::new(70, 0, 100, 100), None, 0..0);
            }
            frame.end();
        };
        draw(&mut frame, Some((button, "first")), false);
        assert_eq!((frame.help_page_at(85, 9), frame.help_page_at(10, 50)), (Some("first"), None));
        draw(&mut frame, Some((button, "second")), false);
        assert_eq!(frame.help_page_at(85, 9), Some("second"));
        draw(&mut frame, Some((button, "second")), true);
        assert_eq!(frame.help_page_at(85, 9), None);
        draw(&mut frame, None, false);
        assert_eq!(frame.help_page_at(85, 9), None);
        draw(&mut frame, Some((button, "second")), false);
        frame.begin();
        frame.end();
        assert!(frame.helps.is_empty());
    }

    #[test]
    fn a_click_needs_the_press_and_the_release_on_the_same_element() {
        let mut frame = Frame::default();
        let (a, b) = (WindowId::next(), WindowId::next());
        let windows =
            |dx: i32| [(a, Context::Desktop, Rect::new(dx, 0, 100, 100), 1), (b, Context::Desktop, Rect::new(200, 0, 100, 100), 2)];
        draw(&mut frame, &windows(0));
        assert!(frame.completes_click(400, 400), "nothing was pressed yet");
        frame.press(10, 10);
        assert!(frame.completes_click(90, 90), "the element is not known before a frame is drawn");
        frame.hold(b, Rect::new(200, 0, 5, 5));
        frame.hold(a, Rect::new(5, 5, 20, 20));
        assert!(frame.completes_click(20, 20) && !frame.completes_click(40, 40));
        assert!(!frame.completes_click(210, 10) && !frame.completes_click(400, 400));
        draw(&mut frame, &windows(50));
        assert!(!frame.completes_click(60, 10), "the window was dragged");
        frame.press(400, 400);
        assert!(frame.completes_click(420, 400) && !frame.completes_click(210, 10));
    }

    #[test]
    fn a_window_that_moves_by_itself_or_is_built_again_still_takes_the_click() {
        let mut frame = Frame::default();
        let (a, again) = (WindowId::next(), WindowId::next());
        draw(&mut frame, &[(a, Context::Desktop, Rect::new(0, 0, 100, 100), 1)]);
        frame.press(10, 10);
        frame.hold(a, Rect::new(5, 5, 20, 20));
        draw(&mut frame, &[(a, Context::Desktop, Rect::new(0, -4, 100, 100), 1)]);
        assert!(frame.completes_click(10, 10));
        draw(&mut frame, &[(again, Context::Desktop, Rect::new(0, 0, 100, 100), 1)]);
        assert!(frame.completes_click(11, 11) && !frame.completes_click(60, 60));
    }

    #[test]
    fn activation_raises_a_window_within_its_context_only() {
        let mut frame = Frame::default();
        let (a, b, menu) = (WindowId::next(), WindowId::next(), WindowId::next());
        let windows = [
            (menu, Context::Widgets, Rect::new(0, 0, 50, 50), 3),
            (a, Context::Desktop, Rect::new(0, 0, 100, 100), 1),
            (b, Context::Desktop, Rect::new(50, 50, 100, 100), 2),
        ];
        assert_eq!(draw(&mut frame, &windows), vec![0, 9, 3, 3, 1, 1, 2, 2]);
        assert!(frame.topmost(b, 60, 60) && !frame.topmost(a, 60, 60));
        frame.activate(a);
        assert_eq!(draw(&mut frame, &windows), vec![0, 9, 3, 3, 2, 2, 1, 1]);
        assert!(frame.topmost(a, 60, 60) && frame.receives(b, 60, 60) && !frame.receives(a, 60, 60));
        assert_eq!(draw(&mut frame, &windows), vec![0, 9, 3, 3, 2, 2, 1, 1]);
        assert!(frame.receives(a, 60, 60));
        frame.activate(menu);
        assert_eq!(draw(&mut frame, &windows), vec![0, 9, 3, 3, 2, 2, 1, 1]);
    }

    #[test]
    fn a_guest_stays_right_over_its_host_and_raises_it() {
        let mut frame = Frame::default();
        let (host, other, guest) = (WindowId::next(), WindowId::next(), WindowId::next());
        let windows = [
            (host, Context::Widgets, Rect::new(0, 0, 100, 100), 1),
            (other, Context::Widgets, Rect::new(50, 0, 100, 100), 2),
            (guest, Context::Desktop, Rect::new(0, 60, 100, 40), 3),
        ];
        frame.guests.seat([(guest, host)]);
        assert_eq!(draw(&mut frame, &windows), vec![0, 9, 1, 1, 3, 3, 2, 2]);
        frame.activate(host);
        assert_eq!(draw(&mut frame, &windows), vec![0, 9, 2, 2, 1, 1, 3, 3]);
        assert!(!frame.hidden_by_others(host), "its guest is a part of it");
        frame.activate(other);
        draw(&mut frame, &windows);
        frame.activate(guest);
        assert_eq!(draw(&mut frame, &windows), vec![0, 9, 2, 2, 1, 1, 3, 3]);
    }

    #[test]
    fn an_aimed_point_reaches_only_the_topmost_window_under_it() {
        let mut frame = Frame::default();
        let (a, b) = (WindowId::next(), WindowId::next());
        draw(&mut frame, &[(a, Context::Desktop, Rect::new(0, 0, 100, 100), 1), (b, Context::Desktop, Rect::new(50, 50, 100, 100), 2)]);
        frame.aim(60, 60);
        assert!(reaches(b, 60, 60) && !reaches(a, 60, 60) && reaches(a, 10, 10));
        frame.aim(10, 10);
        assert!(reaches(a, 10, 10) && !reaches(b, 10, 10));
        frame.aim(400, 400);
        assert!(reaches(a, 400, 400) && reaches(b, 400, 400));
        frame.unaim();
        assert!(reaches(a, 60, 60));
    }

    #[test]
    fn a_window_shown_again_comes_to_the_front() {
        let mut frame = Frame::default();
        let (a, b) = (WindowId::next(), WindowId::next());
        let (ra, rb) = (Rect::new(0, 0, 10, 10), Rect::new(0, 0, 10, 10));
        draw(&mut frame, &[(a, Context::Desktop, ra, 1), (b, Context::Desktop, rb, 2)]);
        draw(&mut frame, &[(b, Context::Desktop, rb, 2)]);
        assert_eq!(draw(&mut frame, &[(a, Context::Desktop, ra, 1), (b, Context::Desktop, rb, 2)]), vec![0, 9, 2, 2, 1, 1]);
        draw(&mut frame, &[(a, Context::Desktop, ra, 1)]);
        assert_eq!(draw(&mut frame, &[(a, Context::Desktop, ra, 1), (b, Context::Desktop, rb, 2)]), vec![0, 9, 1, 1, 2, 2]);
        frame.activate(a);
        assert_eq!(draw(&mut frame, &[(a, Context::Desktop, ra, 1), (b, Context::Desktop, rb, 2)]), vec![0, 9, 2, 2, 1, 1]);
        assert_eq!(frame.order.len(), 2);
    }

    #[test]
    fn room_windows_keep_their_draw_order_under_later_loose_quads() {
        let mut frame = Frame::default();
        let (board, window) = (WindowId::next(), WindowId::next());
        let r = Rect::new(0, 0, 10, 10);
        frame.begin();
        let mut quads = vec![0];
        paint(&mut frame, &mut quads, board, Context::Room, r, 1);
        quads.push(7);
        paint(&mut frame, &mut quads, window, Context::Desktop, r, 2);
        frame.end();
        frame.restack(&mut quads, &mut Vec::new());
        assert_eq!(quads, vec![0, 1, 1, 7, 2, 2]);
        assert!(frame.under_window(5, 5));
    }

    #[test]
    fn higher_contexts_stay_above_lower_ones_whatever_the_draw_order() {
        let mut frame = Frame::default();
        let (popup, window, widget) = (WindowId::next(), WindowId::next(), WindowId::next());
        let r = Rect::new(0, 0, 10, 10);
        let windows = [(popup, Context::Popups, r, 1), (window, Context::Desktop, r, 2), (widget, Context::Widgets, r, 3)];
        assert_eq!(draw(&mut frame, &windows), vec![0, 9, 3, 3, 2, 2, 1, 1]);
        frame.activate(window);
        assert_eq!(draw(&mut frame, &windows), vec![0, 9, 3, 3, 2, 2, 1, 1]);
        assert!(frame.topmost(popup, 5, 5));
    }

    #[test]
    fn a_window_opened_by_a_click_stays_above_the_window_pressed_for_it() {
        let mut frame = Frame::default();
        let (profile, editor) = (WindowId::next(), WindowId::next());
        let r = Rect::new(0, 0, 10, 10);
        draw(&mut frame, &[(profile, Context::Desktop, r, 1)]);
        frame.press(5, 5);
        frame.begin();
        let mut quads = vec![0];
        frame.activate_pressed(profile);
        paint(&mut frame, &mut quads, editor, Context::Desktop, r, 2);
        paint(&mut frame, &mut quads, profile, Context::Desktop, r, 1);
        frame.end();
        frame.restack(&mut quads, &mut Vec::new());
        assert_eq!(quads, vec![0, 1, 1, 2, 2]);
        assert!(frame.topmost(editor, 5, 5));
    }

    #[test]
    fn floated_quads_rise_above_every_window_and_loose_quads_sink_below() {
        let mut frame = Frame::default();
        let (a, b) = (WindowId::next(), WindowId::next());
        let r = Rect::new(0, 0, 10, 10);
        frame.begin();
        let mut quads = vec![0];
        paint(&mut frame, &mut quads, a, Context::Desktop, r, 1);
        quads.push(7);
        frame.float(quads.len() - 1..quads.len());
        quads.push(8);
        paint(&mut frame, &mut quads, b, Context::Desktop, r, 2);
        quads.push(6);
        frame.end();
        frame.restack(&mut quads, &mut Vec::new());
        assert_eq!(quads, vec![0, 8, 1, 1, 2, 2, 7, 6]);
    }

    #[test]
    fn a_window_is_hidden_only_by_overlapping_windows_above_it_in_its_context() {
        let mut frame = Frame::default();
        let (a, b, c, popup) = (WindowId::next(), WindowId::next(), WindowId::next(), WindowId::next());
        let windows = [
            (a, Context::Desktop, Rect::new(0, 0, 100, 100), 1),
            (b, Context::Desktop, Rect::new(200, 0, 50, 50), 2),
            (popup, Context::Popups, Rect::new(0, 0, 50, 50), 4),
        ];
        draw(&mut frame, &windows);
        assert!(!frame.hidden_by_others(a) && !frame.hidden_by_others(b) && !frame.hidden_by_others(c));
        let windows = [windows[0], windows[1], windows[2], (c, Context::Desktop, Rect::new(90, 90, 20, 20), 3)];
        draw(&mut frame, &windows);
        assert!(frame.hidden_by_others(a) && !frame.hidden_by_others(c));
        frame.activate(a);
        draw(&mut frame, &windows);
        assert!(!frame.hidden_by_others(a) && frame.hidden_by_others(c));
    }
}
