use std::rc::Rc;

use ui::skin::Rect;
use ui::window::{Frame, Pointer, WindowId};

use super::choices::{Clickable, Read};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    Open,
    Window(WindowId),
}

#[derive(Debug, Clone)]
pub struct Clicked {
    pub read: Rc<Read>,
    word: usize,
}

impl Clicked {
    pub fn clickable(&self) -> Option<&Clickable> {
        self.read.clickable.get(self.word)
    }
}

#[derive(Debug, Clone)]
struct Spot {
    rect: Rect,
    surface: Surface,
    text: u64,
    what: Clicked,
}

impl Spot {
    fn is_on_top(&self, ui: &Frame, x: i32, y: i32) -> bool {
        match self.surface {
            Surface::Open => ui.topmost_rect(self.rect, x, y),
            Surface::Window(id) => ui.topmost(id, x, y),
        }
    }
}

#[derive(Debug, Default)]
pub struct Spots {
    all: Vec<Spot>,
    lit: Option<Spot>,
}

impl Spots {
    fn find(&self, ui: &Frame, x: i32, y: i32) -> Option<&Spot> {
        self.all.iter().rev().find(|spot| spot.rect.contains(x, y) && spot.is_on_top(ui, x, y))
    }

    pub fn begin(&mut self, ui: &Frame) {
        self.lit = self.find(ui, ui.mouse.0, ui.mouse.1).cloned();
        self.all.clear();
    }

    pub fn at(&self, ui: &Frame, x: i32, y: i32) -> Option<Clicked> {
        self.find(ui, x, y).map(|spot| spot.what.clone())
    }

    pub fn lit(&self) -> Option<&Clicked> {
        self.lit.as_ref().map(|spot| &spot.what)
    }

    pub fn lights(&self, surface: Surface, text: u64, word: usize) -> bool {
        self.lit.as_ref().is_some_and(|spot| (spot.surface, spot.text, spot.what.word) == (surface, text, word))
    }

    pub fn point(&self, ui: &mut Frame, window: WindowId) {
        if self.lit.as_ref().is_some_and(|spot| spot.surface == Surface::Window(window)) {
            ui.point(window, Pointer::Hand);
        }
    }

    pub fn add(&mut self, rect: Rect, surface: Surface, text: u64, (read, word): (&Rc<Read>, usize)) {
        self.all.push(Spot { rect, surface, text, what: Clicked { read: Rc::clone(read), word } });
    }

    pub fn count(&self) -> usize {
        self.all.len()
    }

    pub fn claim(&self, first: usize, ui: &mut Frame) {
        for spot in self.all.iter().skip(first) {
            ui.claim_rect(spot.rect, Pointer::Hand);
        }
    }
}

#[cfg(test)]
mod tests {
    use plugins::events::{TextPlace, WordLook};

    use super::super::choices::{Author, Said};
    use super::*;

    #[test]
    fn the_words_under_the_pointer_are_lit_while_nothing_covers_them() {
        let said = Said { place: TextPlace::Bubble, author: Author::default(), text: ":sit".into() };
        let clickable = Clickable { range: 0..4, look: WordLook::Plain, color: None, tip: String::new(), plugin: "tools".into() };
        let read = Rc::new(Read { said: Rc::new(said), clickable: vec![clickable] });
        let (mut spots, mut ui) = (Spots::default(), Frame::default());
        ui.mouse = (2, 5);
        let rect = Rect::new(0, 0, 10, 10);
        spots.add(rect, Surface::Open, 7, (&read, 0));
        ui.claim_rect(rect, Pointer::Hand);
        spots.begin(&ui);
        assert!(spots.lights(Surface::Open, 7, 0) && !spots.lights(Surface::Open, 8, 0) && spots.count() == 0);
        spots.add(rect, Surface::Open, 7, (&read, 0));
        ui.claim_rect(Rect::new(0, 0, 90, 90), Pointer::Arrow);
        assert!(spots.at(&ui, 2, 5).is_none());
        spots.begin(&ui);
        assert!(spots.lit().is_none());
    }
}
