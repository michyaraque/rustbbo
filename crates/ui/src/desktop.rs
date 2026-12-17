use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Context {
    Widgets,
    #[default]
    Desktop,
    Popups,
    Modal,
}

const CONTEXTS: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pointer {
    #[default]
    Arrow,
    Hand,
    Text,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Stacked {
    id: WindowId,
    context: Context,
    quads: Range<usize>,
}

#[derive(Debug, Clone)]
struct Claim {
    rect: Rect,
    pointer: Option<Pointer>,
    window: Option<Stacked>,
}

#[derive(Debug, Clone, Default)]
pub struct Frame {
    pub mouse: (i32, i32),
    pub pointer: Pointer,
    pub down: bool,
    pub pressed: Option<(i32, i32)>,
    pub time: f64,
    pub desktop: (i32, i32),
    pub tips: ToolTips,
    claims: Vec<Claim>,
    last: Vec<Claim>,
    order: Vec<WindowId>,
    activated: Vec<WindowId>,
    segments: Vec<Range<usize>>,
    tail: usize,
    slots: Vec<usize>,
    ranked: Vec<usize>,
    spare: Vec<Claim>,
}

impl Frame {
    pub fn begin(&mut self) {
        std::mem::swap(&mut self.last, &mut self.claims);
        self.claims.clear();
        self.pointer = Pointer::Arrow;
    }

    pub fn end(&mut self) {
        self.pressed = None;
        self.tips.settle(self.time);
        self.stack();
        let (x, y) = self.mouse;
        self.pointer = self.claims.iter().rev().find(|c| c.rect.contains(x, y)).and_then(|c| c.pointer).unwrap_or_default();
    }

    pub fn press(&mut self, x: i32, y: i32) {
        self.down = true;
        self.pressed = Some((x, y));
    }

    pub fn release(&mut self) {
        self.down = false;
    }

    pub fn activate(&mut self, id: WindowId) {
        self.activated.push(id);
    }

    pub fn receives(&self, id: WindowId, x: i32, y: i32) -> bool {
        self.last.iter().rev().find(|c| c.rect.contains(x, y)).is_none_or(|c| c.window.as_ref().is_some_and(|w| w.id == id))
    }

    pub fn covers(&self, x: i32, y: i32) -> bool {
        self.claims.iter().any(|c| c.rect.contains(x, y))
    }

    pub fn topmost(&self, id: WindowId, x: i32, y: i32) -> bool {
        self.claims.iter().rev().find(|c| c.rect.contains(x, y)).is_none_or(|c| c.window.as_ref().is_some_and(|w| w.id == id))
    }

    pub fn claim_rect(&mut self, rect: Rect, pointer: Pointer) {
        self.claims.push(Claim { rect, pointer: Some(pointer), window: None });
    }

    pub fn claim_window(&mut self, id: WindowId, context: Context, rect: Rect, pointer: Option<Pointer>, quads: Range<usize>) {
        self.claims.push(Claim { rect, pointer, window: Some(Stacked { id, context, quads }) });
    }

    pub fn restack<T: Copy>(&self, items: &mut Vec<T>, scratch: &mut Vec<T>) {
        if self.segments.is_empty() {
            return;
        }
        scratch.clear();
        for r in &self.segments {
            scratch.extend_from_slice(&items[r.clone()]);
        }
        scratch.extend_from_slice(&items[self.tail.min(items.len())..]);
        std::mem::swap(items, scratch);
    }

    fn rank(&self, id: WindowId) -> usize {
        self.order.iter().position(|o| *o == id).unwrap_or(usize::MAX)
    }

    fn stack(&mut self) {
        self.segments.clear();
        let claims = &self.claims;
        self.order.retain(|id| claims.iter().any(|c| c.window.as_ref().is_some_and(|w| w.id == *id)));
        for w in claims.iter().filter_map(|c| c.window.as_ref()) {
            if !self.order.contains(&w.id) {
                self.order.push(w.id);
            }
        }
        for id in self.activated.drain(..) {
            if let Some(i) = self.order.iter().position(|o| *o == id) {
                let id = self.order.remove(i);
                self.order.push(id);
            }
        }
        self.slots.clear();
        self.slots.extend((0..self.claims.len()).filter(|&i| self.claims[i].window.is_some()));
        let mut ranked = std::mem::take(&mut self.ranked);
        ranked.clear();
        ranked.extend_from_slice(&self.slots);
        ranked.sort_by_key(|&i| {
            let w = self.claims[i].window.as_ref().map_or((Context::Desktop, WindowId(0)), |w| (w.context, w.id));
            (w.0, self.rank(w.1))
        });
        let mut starts = [0usize; CONTEXTS];
        for &i in &ranked {
            if let Some(w) = &self.claims[i].window {
                for start in starts.iter_mut().skip(w.context as usize + 1) {
                    *start += 1;
                }
            }
        }
        let mut cursor = [0usize; CONTEXTS];
        let mut moved = false;
        for slot in self.slots.iter_mut() {
            let Some(w) = &self.claims[*slot].window else { continue };
            let context = w.context as usize;
            let source = ranked[starts[context] + cursor[context]];
            cursor[context] += 1;
            moved |= source != *slot;
            ranked.push(source);
        }
        let assigned = ranked.split_off(self.slots.len());
        self.ranked = ranked;
        if !moved {
            return;
        }
        let mut pos = 0;
        let mut stacked = std::mem::take(&mut self.spare);
        stacked.clear();
        let mut next = assigned.iter();
        for (i, claim) in self.claims.iter().enumerate() {
            let Some(w) = &claim.window else {
                stacked.push(claim.clone());
                continue;
            };
            let source = next.next().copied().unwrap_or(i);
            if pos < w.quads.start {
                self.segments.push(pos..w.quads.start);
            }
            let chosen = self.claims[source].clone();
            if let Some(cw) = &chosen.window {
                self.segments.push(cw.quads.clone());
            }
            pos = w.quads.end;
            stacked.push(chosen);
        }
        self.tail = pos;
        self.spare = std::mem::replace(&mut self.claims, stacked);
    }
}

#[cfg(test)]
mod tests {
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
    fn activation_raises_a_window_within_its_context_only() {
        let mut frame = Frame::default();
        let (a, b, menu) = (WindowId::next(), WindowId::next(), WindowId::next());
        let windows = [
            (menu, Context::Widgets, Rect::new(0, 0, 50, 50), 3),
            (a, Context::Desktop, Rect::new(0, 0, 100, 100), 1),
            (b, Context::Desktop, Rect::new(50, 50, 100, 100), 2),
        ];
        assert_eq!(draw(&mut frame, &windows), vec![0, 3, 3, 9, 1, 1, 2, 2]);
        assert!(frame.topmost(b, 60, 60) && !frame.topmost(a, 60, 60));
        frame.activate(a);
        assert_eq!(draw(&mut frame, &windows), vec![0, 3, 3, 9, 2, 2, 1, 1]);
        assert!(frame.topmost(a, 60, 60) && frame.receives(b, 60, 60) && !frame.receives(a, 60, 60));
        assert_eq!(draw(&mut frame, &windows), vec![0, 3, 3, 9, 2, 2, 1, 1]);
        assert!(frame.receives(a, 60, 60));
        frame.activate(menu);
        assert_eq!(draw(&mut frame, &windows), vec![0, 3, 3, 9, 2, 2, 1, 1]);
    }

    #[test]
    fn a_window_shown_again_comes_to_the_front() {
        let mut frame = Frame::default();
        let (a, b) = (WindowId::next(), WindowId::next());
        let (ra, rb) = (Rect::new(0, 0, 10, 10), Rect::new(0, 0, 10, 10));
        draw(&mut frame, &[(a, Context::Desktop, ra, 1), (b, Context::Desktop, rb, 2)]);
        draw(&mut frame, &[(b, Context::Desktop, rb, 2)]);
        assert_eq!(draw(&mut frame, &[(a, Context::Desktop, ra, 1), (b, Context::Desktop, rb, 2)]), vec![0, 2, 2, 9, 1, 1]);
        draw(&mut frame, &[(a, Context::Desktop, ra, 1)]);
        assert_eq!(draw(&mut frame, &[(a, Context::Desktop, ra, 1), (b, Context::Desktop, rb, 2)]), vec![0, 1, 1, 9, 2, 2]);
        frame.activate(a);
        assert_eq!(draw(&mut frame, &[(a, Context::Desktop, ra, 1), (b, Context::Desktop, rb, 2)]), vec![0, 2, 2, 9, 1, 1]);
        assert_eq!(frame.order.len(), 2);
    }
}
