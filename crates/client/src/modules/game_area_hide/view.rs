use assets::gamedata::Variables;
use ui::window::{Context, Window};

use crate::area_selection::Area;
use crate::content::UiContent;

const DISABLED_BLEND: f32 = 0.5;
const SELECT: &str = "select_button";
const CLEAR: &str = "clear_button";
const APPLY: &str = "apply_button";
const ON_OFF: &str = "on_off_button";
const INVISIBILITY: &str = "invisiblity_checkbox";
const WALL_ITEMS: &str = "wallitems_checkbox";
const INVERT: &str = "invert_checkbox";
const CHECKBOXES: [&str; 3] = [INVISIBILITY, WALL_ITEMS, INVERT];
const TEXTS: [&str; 9] = [
    "hidearea_info",
    "areaselection_title",
    "areaselection_info",
    "options_title",
    "invisibility_txt",
    "invisibility_info",
    "wallitems_txt",
    "invert_txt",
    "invert_info",
];
pub const AUTO_SAVE: bool = true;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AreaHideData {
    pub on: bool,
    pub area: Area,
    pub invisibility: bool,
    pub wall_items: bool,
    pub invert: bool,
}

impl AreaHideData {
    pub fn from_values(value: impl Fn(usize) -> i32) -> Self {
        Self {
            on: value(0) != 0,
            area: Area { x: value(1), y: value(2), width: value(3), length: value(4) },
            invisibility: value(5) == 1,
            wall_items: value(6) == 1,
            invert: value(7) == 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Close,
    Toggle,
    Select,
    Clear,
    Changed,
    Nothing,
}

pub struct AreaHideWindow {
    pub window: Window,
    pub drag: Option<(i32, i32)>,
    pub furni_id: i32,
    pub data: AreaHideData,
    pub selecting: bool,
    pub selection_active: bool,
    pub layout_dirty: bool,
    unsaved: bool,
    on_caption: String,
    off_caption: String,
}

impl AreaHideWindow {
    pub fn open(ui: &UiContent, texts: &Variables, furni_id: i32, data: AreaHideData, screen: (i32, i32)) -> Self {
        let mut window = Window::new(ui.area_hide.root.clone()).in_context(Context::Widgets);
        window.show(APPLY, !AUTO_SAVE);
        window.arrange();
        let r = window.root.rect;
        window.origin = ((screen.0 - r.w) / 2 - r.x, (screen.1 - r.h) / 2 - r.y);
        Self {
            window,
            drag: None,
            furni_id,
            data,
            selecting: false,
            selection_active: false,
            layout_dirty: true,
            unsaved: false,
            on_caption: texts.get("widget.areahide.button.on").unwrap_or_default(),
            off_caption: texts.get("widget.areahide.button.off").unwrap_or_default(),
        }
    }

    pub fn wants_selection(&self) -> bool {
        !self.data.on
    }

    pub fn refresh(&mut self) {
        self.layout_dirty = true;
        let on = self.data.on;
        let caption = if on { self.off_caption.clone() } else { self.on_caption.clone() };
        self.window.caption(ON_OFF, caption);
        let blend = if on { DISABLED_BLEND } else { 1.0 };
        for (name, selected) in CHECKBOXES.into_iter().zip([self.data.invisibility, self.data.wall_items, self.data.invert]) {
            self.window.select(name, selected);
            if let Some(n) = self.window.node_mut(name) {
                n.blend = blend;
            }
        }
        for name in TEXTS {
            if let Some(n) = self.window.node_mut(name) {
                n.blend = blend;
            }
        }
        if on {
            for name in [SELECT, CLEAR, APPLY] {
                self.window.enable(name, false);
            }
            return;
        }
        self.window.enable(APPLY, self.unsaved);
        self.window.enable(SELECT, !(self.selecting || !self.selection_active));
        self.window.enable(CLEAR, self.selection_active);
    }

    pub fn area_selected(&mut self, area: Area) {
        self.data.area = area;
        self.selecting = false;
        self.unsaved = true;
    }

    pub fn saved(&mut self) {
        self.unsaved = false;
    }

    pub fn click(&mut self, path: &[String]) -> Click {
        let on = self.data.on;
        let click = match path.last().map(String::as_str) {
            Some("header_button_close") => Click::Close,
            Some(ON_OFF) => Click::Toggle,
            Some(SELECT) if !on && self.selection_active && !self.selecting => {
                self.selecting = true;
                Click::Select
            }
            Some(CLEAR) if !on && self.selection_active => Click::Clear,
            Some(name) if !on && CHECKBOXES.contains(&name) => {
                let flag = match name {
                    INVISIBILITY => &mut self.data.invisibility,
                    WALL_ITEMS => &mut self.data.wall_items,
                    _ => &mut self.data.invert,
                };
                *flag = !*flag;
                self.unsaved = true;
                Click::Changed
            }
            _ => Click::Nothing,
        };
        self.refresh();
        click
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stuff_values_map_to_the_reference_slots() {
        let values = [1, 2, 3, 4, 5, 1, 0, 1];
        let data = AreaHideData::from_values(|i| values[i]);
        assert_eq!(
            data,
            AreaHideData { on: true, area: Area { x: 2, y: 3, width: 4, length: 5 }, invisibility: true, wall_items: false, invert: true }
        );
    }
}
