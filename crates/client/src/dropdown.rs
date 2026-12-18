use ui::window::{Window, WindowId};

use crate::content::UiContent;
use crate::engine::text::TextCache;
use crate::windows::drop_list;

pub trait Menus {
    const MENUS: &'static [&'static str];

    fn window(&self) -> &Window;

    fn window_mut(&mut self) -> &mut Window;

    fn menu_at(&self, path: &[String]) -> Option<&'static str> {
        path.iter().rev().find_map(|n| Self::MENUS.iter().copied().find(|m| *m == n))
    }

    fn selection(&self, menu: &str) -> Option<usize> {
        self.window().root.find(menu).and_then(ui::dropmenu::selection)
    }

    fn select(&mut self, menu: &str, index: usize) -> bool {
        self.window_mut().node_mut(menu).is_some_and(|n| ui::dropmenu::select(n, index))
    }
}

pub fn populate(window: &mut Window, menu: &str, items: Vec<String>, selection: i32) {
    let Some(node) = window.node_mut(menu) else { return };
    ui::dropmenu::populate(node, items);
    if let Ok(index) = usize::try_from(selection) {
        ui::dropmenu::select(node, index);
    }
}

pub struct DropPopup {
    pub owner: WindowId,
    pub menu: &'static str,
    pub window: Window,
}

impl DropPopup {
    pub fn open(ui: &UiContent, text: &mut TextCache, owner: &Window, menu: &'static str, desktop: (i32, i32)) -> Option<Self> {
        let node = owner.root.find(menu)?;
        let rect = owner.rect_of(menu)?;
        let window = drop_list(ui, text, node, rect, ui::dropmenu::selection(node), desktop);
        Some(Self { owner: owner.id(), menu, window })
    }

    pub fn picked(&self, x: i32, y: i32) -> Option<usize> {
        picked(&self.window, x, y)
    }
}

pub fn picked(window: &Window, x: i32, y: i32) -> Option<usize> {
    ui::dropmenu::item_index(window.hit(x, y)?.last()?)
}
