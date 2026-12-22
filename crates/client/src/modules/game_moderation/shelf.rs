use ui::desktop::Frame as Desktop;
use ui::layout::Node;
use ui::window::Window;

use super::event::{Anchor, Side};
use super::look::Look;
use crate::host::{Ctx, Event, Frame};
use crate::windows::WindowPainter;
use crate::windows::panel::{self, Drag};

const GAP: i32 = 5;

pub trait Tool {
    type Key: PartialEq;

    fn key(&self) -> &Self::Key;

    fn window(&self) -> &Window;

    fn window_mut(&mut self) -> &mut Window;

    fn prepare(&mut self, look: &mut Look);
}

pub struct Click {
    pub index: usize,
    pub path: Vec<String>,
}

struct Shelved<T> {
    tool: T,
    drag: Drag,
}

pub struct Shelf<T> {
    open: Vec<Shelved<T>>,
}

impl<T> Default for Shelf<T> {
    fn default() -> Self {
        Self { open: Vec::new() }
    }
}

pub fn instantiate(ctx: &mut Ctx, view: &str) -> Option<Node> {
    let boot = ctx.state.boot.clone()?;
    let state = &mut *ctx.state;
    state.views.root(view, &boot.content.ui, &boot.gamedata.texts, &mut state.text, &[])
}

pub fn move_to(window: &mut Window, (x, y): (i32, i32)) {
    window.origin = (x - window.root.rect.x, y - window.root.rect.y);
}

pub fn clamp_inside(window: &mut Window, desktop: (i32, i32)) {
    let bounds = window.bounds();
    move_to(window, (bounds.x.min(desktop.0 - bounds.w).max(0), bounds.y.min(desktop.1 - bounds.h).max(0)));
}

pub fn place(window: &mut Window, anchor: Option<Anchor>, desktop: (i32, i32)) {
    let size = window.root.rect;
    let at = match anchor {
        Some(Anchor { rect, side: Side::Right }) => (rect.x + rect.w + GAP, rect.y),
        Some(Anchor { rect, side: Side::Below }) => (rect.x, rect.y + rect.h + GAP),
        None => ((desktop.0 - size.w) / 2, (desktop.1 - size.h) / 2),
    };
    move_to(window, at);
    clamp_inside(window, desktop);
}

impl<T: Tool> Shelf<T> {
    pub fn is_empty(&self) -> bool {
        self.open.is_empty()
    }

    pub fn close(&mut self, key: &T::Key) -> bool {
        let before = self.open.len();
        self.open.retain(|shelved| shelved.tool.key() != key);
        before != self.open.len()
    }

    pub fn put(&mut self, tool: T) {
        self.open.push(Shelved { tool, drag: Drag::default() });
    }

    pub fn show(&mut self, mut tool: T, anchor: Option<Anchor>, desktop: (i32, i32)) {
        place(tool.window_mut(), anchor, desktop);
        self.put(tool);
    }

    pub fn get(&self, index: usize) -> Option<&T> {
        self.open.get(index).map(|shelved| &shelved.tool)
    }

    pub fn get_mut(&mut self, index: usize) -> Option<&mut T> {
        self.open.get_mut(index).map(|shelved| &mut shelved.tool)
    }

    pub fn find_mut(&mut self, key: &T::Key) -> Option<&mut T> {
        self.iter_mut().find(|tool| tool.key() == key)
    }

    pub fn remove(&mut self, index: usize) {
        if index < self.open.len() {
            self.open.remove(index);
        }
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.open.iter_mut().map(|shelved| &mut shelved.tool)
    }

    pub fn handle(&mut self, desktop: &Desktop, event: &Event) -> Option<Click> {
        match *event {
            Event::Press { x, y } => {
                let pressed = |shelved: &mut Shelved<T>| shelved.drag.press(shelved.tool.window(), desktop, x as i32, y as i32);
                self.open.iter_mut().any(pressed);
            }
            Event::Hover { x, y } => {
                for shelved in &mut self.open {
                    shelved.drag.hover(shelved.tool.window_mut(), x as i32, y as i32);
                }
            }
            Event::Release { .. } => self.open.iter_mut().for_each(|shelved| shelved.drag.release()),
            Event::Wheel { steps, x, y } => {
                for tool in self.iter_mut().filter(|tool| tool.window().accepts(desktop, x as i32, y as i32)) {
                    panel::wheel(tool.window_mut(), steps, x as i32, y as i32);
                }
            }
            Event::Click { x, y } => {
                let clicked = |shelved: &Shelved<T>| panel::clicked(shelved.tool.window(), desktop, x as i32, y as i32);
                return self.open.iter().enumerate().find_map(|(index, shelved)| Some(Click { index, path: clicked(shelved)? }));
            }
            _ => {}
        }
        None
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if self.open.is_empty() {
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        let state = &mut *ctx.state;
        for tool in self.iter_mut() {
            tool.prepare(&mut Look { ui, texts: &boot.gamedata.texts, cache: &mut state.text });
            WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(tool.window_mut(), &mut state.ui);
        }
    }
}

#[cfg(test)]
mod tests {
    use ui::skin::Rect;

    use super::*;

    fn window(w: i32, h: i32) -> Window {
        Window::new(Node { rect: Rect::new(60, 4, w, h), ..Node::default() })
    }

    fn placed(anchor: Option<Anchor>) -> (i32, i32) {
        let mut window = window(100, 50);
        place(&mut window, anchor, (400, 300));
        let bounds = window.bounds();
        (bounds.x, bounds.y)
    }

    #[test]
    fn tools_open_beside_their_caller_and_stay_inside_the_desktop() {
        let caller = Rect::new(20, 30, 80, 40);
        assert_eq!(placed(None), (150, 125));
        assert_eq!(placed(Some(Anchor::right_of(caller))), (105, 30));
        assert_eq!(placed(Some(Anchor::below(caller))), (20, 75));
        assert_eq!(placed(Some(Anchor::right_of(Rect::new(350, 290, 80, 40)))), (300, 250));
    }

    #[test]
    fn showing_an_open_tool_again_closes_it() {
        struct Numbered(i32, Window);
        impl Tool for Numbered {
            type Key = i32;
            fn key(&self) -> &i32 {
                &self.0
            }
            fn window(&self) -> &Window {
                &self.1
            }
            fn window_mut(&mut self) -> &mut Window {
                &mut self.1
            }
            fn prepare(&mut self, _: &mut Look) {}
        }
        let mut shelf = Shelf::default();
        assert!(!shelf.close(&1));
        shelf.show(Numbered(1, window(10, 10)), None, (100, 100));
        shelf.show(Numbered(2, window(10, 10)), None, (100, 100));
        assert!(shelf.close(&1) && !shelf.is_empty());
        assert!(shelf.find_mut(&1).is_none() && shelf.find_mut(&2).is_some());
    }
}
