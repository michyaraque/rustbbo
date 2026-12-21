use proto::messages::{WiredContextMenuItem, WiredContextMenuOptionSelected};
use ui::window::Frame;

use crate::content::UiContent;
use crate::engine::text::TextCache;
use crate::widgets::context_menu::anchor::{AVATAR_OFFSET, Anchor, ObjectRect};
use crate::widgets::context_menu::wired::{Pick, WiredMenu};

pub const NORMAL_KEY: &str = "wired.context_menu.normal";

pub enum Choice {
    Selected(WiredContextMenuOptionSelected),
    Normal(i32),
}

pub struct WiredAvatarMenu {
    pub menu: WiredMenu,
    pub index: Option<i32>,
    anchor: Anchor,
    pub mouse_over: bool,
}

impl WiredAvatarMenu {
    pub fn new(ui: &UiContent) -> Self {
        Self { menu: WiredMenu::new(ui), index: None, anchor: Anchor::default(), mouse_over: false }
    }

    pub fn show(&mut self, ui: &UiContent, cache: &mut TextCache, index: i32, name: &str, items: &[WiredContextMenuItem], normal: Option<&str>) {
        self.index = Some(index);
        self.anchor = Anchor::default();
        self.mouse_over = false;
        self.menu.initialize(ui, cache, name, items, normal);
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
        let (x, y) = self.anchor.place(rect, location, (b.w, b.h), AVATAR_OFFSET);
        self.menu.window.origin = (x - b.x, y - b.y);
    }
}
