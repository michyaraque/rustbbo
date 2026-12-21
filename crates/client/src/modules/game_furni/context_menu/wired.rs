use assets::gamedata::Gamedata;
use proto::messages::{WiredContextMenuItem, WiredContextMenuOptionSelected};
use ui::window::Frame;

use super::menu::MENU_OFFSET;
use crate::content::UiContent;
use crate::engine::text::TextCache;
use crate::host::State;
use crate::widgets::context_menu::anchor::{Anchor, ObjectRect};
use crate::widgets::context_menu::wired::{Pick, WiredMenu};

const POSTER: &str = "poster";

pub struct WiredFurniMenu {
    pub menu: WiredMenu,
    pub target: i32,
    anchor: Anchor,
    mouse_over: bool,
}

pub fn title(state: &State, gamedata: &Gamedata, target: i32) -> Option<String> {
    if target < 0 {
        let furni = state.furni.wall.get(&-target)?;
        if let Some(number) = furni.class.strip_prefix(POSTER) {
            let key = format!("poster_{}_name", number.parse::<i32>().unwrap_or(0));
            return Some(gamedata.texts.get(&key).unwrap_or(key));
        }
        return Some(gamedata.furnidata.wall(furni.type_id).map_or_else(|| furni.class.to_string(), |d| d.name.to_string()));
    }
    let furni = state.furni.floor.get(&target)?;
    Some(gamedata.furnidata.floor(furni.object.type_id).map_or_else(|| furni.class.to_string(), |d| d.name.to_string()))
}

impl WiredFurniMenu {
    pub fn new(ui: &UiContent) -> Self {
        Self { menu: WiredMenu::new(ui), target: 0, anchor: Anchor::default(), mouse_over: false }
    }

    pub fn show(&mut self, ui: &UiContent, cache: &mut TextCache, target: i32, title: &str, items: &[WiredContextMenuItem]) {
        self.target = target;
        self.anchor = Anchor::default();
        self.mouse_over = false;
        self.menu.initialize(ui, cache, title, items, None);
    }

    pub fn clicked(&self, x: i32, y: i32) -> Option<WiredContextMenuOptionSelected> {
        match self.menu.clicked(&self.menu.window.hit(x, y)?)? {
            Pick::Option(option) => Some(WiredContextMenuOptionSelected { user: false, target: self.target, option }),
            Pick::Normal => None,
        }
    }

    pub fn hover(&mut self, frame: &Frame, x: i32, y: i32) {
        self.mouse_over = self.menu.window.accepts(frame, x, y);
        self.menu.window.hover(x, y, false);
        self.menu.hover(x, y);
    }

    pub fn place(&mut self, (rect, location): (ObjectRect, (f64, f64))) {
        if self.mouse_over {
            return;
        }
        let b = self.menu.window.root.rect;
        let (x, y) = self.anchor.place(rect, location, (b.w, b.h), MENU_OFFSET);
        self.menu.window.origin = (x - b.x, y - b.y);
    }
}
