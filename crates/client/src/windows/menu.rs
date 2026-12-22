use ui::window::WindowId;

use crate::host::{Ctx, Event, Frame};
use crate::windows::dropdown::DropPopup;
use crate::windows::{WindowPainter, panel};

#[derive(Default)]
pub struct Menu {
    popup: Option<DropPopup>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choice {
    pub owner: WindowId,
    pub menu: &'static str,
    pub index: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuClick {
    Elsewhere,
    Dismissed,
    Chosen(Choice),
}

impl Menu {
    pub fn open(&mut self, ctx: &mut Ctx, window: &ui::window::Window, menu: &'static str) {
        let enabled = window.root.find(menu).is_some_and(|node| node.state != ui::skin::State::Disabled && !node.items.is_empty());
        let Some(boot) = ctx.state.boot.clone().filter(|_| enabled) else { return };
        self.popup = DropPopup::open(&boot.content.ui, &mut ctx.state.text, window, menu, ctx.state.ui.desktop);
    }

    pub fn click(&mut self, event: &Event, owner_menu: impl FnOnce(WindowId, &str) -> Option<ui::skin::Rect>) -> MenuClick {
        let &Event::Click { x, y } = event else { return MenuClick::Elsewhere };
        let (x, y) = (x as i32, y as i32);
        let Some(popup) = self.popup.take() else { return MenuClick::Elsewhere };
        if let Some(index) = popup.picked(x, y) {
            return MenuClick::Chosen(Choice { owner: popup.owner, menu: popup.menu, index });
        }
        let again = owner_menu(popup.owner, popup.menu).is_some_and(|rect| rect.contains(x, y));
        if again || popup.window.contains(x, y) { MenuClick::Dismissed } else { MenuClick::Elsewhere }
    }

    pub fn track(&mut self, event: &Event) {
        let Some(popup) = self.popup.as_mut() else { return };
        match *event {
            Event::Hover { x, y } => popup.window.hover(x as i32, y as i32, false),
            Event::Wheel { steps, x, y } => panel::wheel(&mut popup.window, steps, x as i32, y as i32),
            _ => {}
        }
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(popup) = self.popup.as_mut() else { return };
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return };
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .window(&mut popup.window, &mut state.ui);
    }
}
