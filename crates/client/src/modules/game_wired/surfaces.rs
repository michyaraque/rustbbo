use ui::layout::Node;
use ui::window::Window;

use super::{Wired, layout};

fn scroll_list(window: &Window) -> Option<&Node> {
    window.root.find(layout::SCROLL_VIEW).and_then(|v| v.find_tag(layout::ITEMLIST))
}

pub(super) fn scroll_by(window: &mut Window, x: i32, y: i32, delta: i32) {
    if !window.rect_of(layout::SCROLL_VIEW).is_some_and(|r| r.contains(x, y)) {
        return;
    }
    let current = scroll_offset(window);
    set_scroll_offset(window, current + delta);
}

pub(super) fn scroll_offset(window: &Window) -> i32 {
    scroll_list(window).map_or(0, |l| l.scroll)
}

pub(super) fn set_scroll_offset(window: &mut Window, scroll: i32) {
    let Some(view) = window.root.find_mut(layout::SCROLL_VIEW) else { return };
    if let Some(list) = view.find_tag_mut(layout::ITEMLIST) {
        list.scroll = scroll.clamp(0, (list.extent - list.rect.h).max(0));
    }
    layout::arrange_subtree(view);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Placement {
    pub(super) origin: (i32, i32),
    pub(super) scroll: i32,
}

impl Placement {
    pub(super) fn of(window: &Window) -> Self {
        Self { origin: window.origin, scroll: scroll_offset(window) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Surface {
    Main,
    Detached(usize),
}

impl Wired {
    pub(super) fn surface(&self, surface: Surface) -> Option<&Window> {
        match surface {
            Surface::Main => self.window.as_ref(),
            Surface::Detached(i) => self.detached.get(i)?.as_ref(),
        }
    }

    pub(super) fn surface_mut(&mut self, surface: Surface) -> Option<&mut Window> {
        match surface {
            Surface::Main => self.window.as_mut(),
            Surface::Detached(i) => self.detached.get_mut(i)?.as_mut(),
        }
    }

    fn surfaces(&self) -> impl Iterator<Item = Surface> + '_ {
        let detached = (0..self.detached.len()).rev().filter(|i| self.detached[*i].is_some()).map(Surface::Detached);
        detached.chain(self.window.is_some().then_some(Surface::Main))
    }

    pub(super) fn surface_at(&self, frame: &ui::window::Frame, x: i32, y: i32) -> Option<Surface> {
        self.surfaces().find(|s| self.surface(*s).is_some_and(|w| w.accepts(frame, x, y)))
    }

    pub(super) fn surface_under(&self, x: i32, y: i32) -> Option<Surface> {
        self.surfaces().find(|s| self.surface(*s).is_some_and(|w| w.contains(x, y)))
    }

    pub(super) fn window_with(&self, name: &str) -> Option<&Window> {
        self.surfaces().filter_map(|s| self.surface(s)).find(|w| w.rect_of(name).is_some())
    }
}
