use proto::messages::{WiredClickUserResponse, WiredContextMenuItem, WiredContextMenuOptionSelected};
use ui::window::Frame;

use crate::content::UiContent;
use crate::engine::text::TextCache;
use crate::widgets::context_menu::anchor::{Anchor, ObjectRect};
use crate::widgets::context_menu::wired::{Pick, WiredMenu};

pub const NORMAL_KEY: &str = "wired.context_menu.normal";

pub enum Choice {
    Selected(WiredContextMenuOptionSelected),
    Normal(i32),
}

#[derive(Debug, Default)]
pub struct Wait {
    index: Option<i32>,
    early: Option<WiredClickUserResponse>,
}

impl Wait {
    pub fn on(index: i32) -> Self {
        Self { index: Some(index), early: None }
    }

    pub fn start(&mut self, index: i32) -> Option<WiredClickUserResponse> {
        let early = self.early.take_if(|response| response.index == index);
        self.index = early.is_none().then_some(index);
        early
    }

    pub fn answered(&mut self, response: WiredClickUserResponse) -> Option<WiredClickUserResponse> {
        if self.index.take_if(|index| *index == response.index).is_some() {
            return Some(response);
        }
        self.early = Some(response);
        None
    }
}

pub struct Subject<'a> {
    pub index: i32,
    pub name: &'a str,
    pub clearance: i32,
}

pub struct WiredAvatarMenu {
    pub menu: WiredMenu,
    pub index: Option<i32>,
    anchor: Anchor,
    clearance: i32,
    pub mouse_over: bool,
}

impl WiredAvatarMenu {
    pub fn new(ui: &UiContent) -> Self {
        Self { menu: WiredMenu::new(ui), index: None, anchor: Anchor::default(), clearance: 0, mouse_over: false }
    }

    pub fn show(
        &mut self,
        ui: &UiContent,
        cache: &mut TextCache,
        subject: Subject<'_>,
        items: &[WiredContextMenuItem],
        normal: Option<&str>,
    ) {
        self.index = Some(subject.index);
        self.clearance = subject.clearance;
        self.anchor = Anchor::default();
        self.mouse_over = false;
        self.menu.initialize(ui, cache, subject.name, items, normal);
    }

    pub fn hide(&mut self) {
        self.index = None;
        self.mouse_over = false;
        self.menu.clear();
    }

    pub fn clicked(&self, x: i32, y: i32) -> Option<Choice> {
        let index = self.index?;
        Some(match self.menu.clicked(&self.menu.window.hit(x, y)?)? {
            Pick::Option(option) => Choice::Selected(WiredContextMenuOptionSelected { user: true, target: index, option }),
            Pick::Normal => Choice::Normal(index),
        })
    }

    pub fn hover(&mut self, frame: &Frame, x: i32, y: i32) {
        if self.index.is_none() {
            return;
        }
        self.mouse_over = self.menu.window.accepts(frame, x, y);
        self.menu.window.hover(x, y, false);
        self.menu.hover(x, y);
    }

    pub fn place(&mut self, (rect, location): (ObjectRect, (f64, f64))) {
        if self.mouse_over {
            return;
        }
        let b = self.menu.window.root.rect;
        let (x, y) = self.anchor.place(rect, location, (b.w, b.h), self.clearance);
        self.menu.window.origin = (x - b.x, y - b.y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn response(index: i32) -> WiredClickUserResponse {
        WiredClickUserResponse { index, open_menu: true, menu: Vec::new() }
    }

    #[test]
    fn a_waiting_menu_takes_only_the_answer_about_its_unit() {
        let mut wait = Wait::default();
        assert_eq!(wait.start(5), None);
        assert_eq!(wait.answered(response(6)), None);
        assert_eq!(wait.answered(response(5)), Some(response(5)));
        assert_eq!(wait.answered(response(5)), None, "nothing waits any more");
    }

    #[test]
    fn an_answer_that_comes_before_the_pet_info_is_kept_for_it() {
        let mut wait = Wait::default();
        assert_eq!(wait.answered(response(5)), None);
        assert_eq!(wait.start(5), Some(response(5)));
        assert_eq!(wait.start(5), None, "an answer is used once");
        assert_eq!(wait.answered(response(5)), Some(response(5)));
    }
}
