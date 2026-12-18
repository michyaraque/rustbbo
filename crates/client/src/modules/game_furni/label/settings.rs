use assets::gamedata::Variables;
use proto::messages::{FurnitureLabel, LABEL_VISIBILITY_EVERYONE, LABEL_VISIBILITY_WIRED_INSPECTORS};
use ui::window::{Context, Window};

use crate::content::UiContent;
use crate::dropdown::{self, DropPopup, Menus};

pub const COLORS: [i32; 8] = [4278912, 2651759, 4157508, 8416562, 8409402, 8404554, 6834048, 5592405];
const COLOR_NAMES: [&str; 8] = ["blue", "teal", "green", "gold", "orange", "red", "purple", "charcoal"];
const COLOR_MENU: &str = "color_dropdown";
const VISIBILITY_MENU: &str = "visibility_dropdown";
const PREVIEW: &str = "color_preview";
const ALWAYS_OPEN_SECTION: &str = "always_open_section";
const ALWAYS_OPEN: &str = "always_open_checkbox";

pub struct Saved {
    pub furni_id: i32,
    pub color: i32,
    pub visibility: i32,
    pub always_open: bool,
}

pub enum Click {
    Close,
    Save(Saved),
    Menu(&'static str),
    Nothing,
}

pub struct LabelSettings {
    pub window: Window,
    pub popup: Option<DropPopup>,
    pub drag: Option<(i32, i32)>,
    furni_id: i32,
    always_open: bool,
}

impl Menus for LabelSettings {
    const MENUS: &'static [&'static str] = &[COLOR_MENU, VISIBILITY_MENU];

    fn window(&self) -> &Window {
        &self.window
    }

    fn window_mut(&mut self) -> &mut Window {
        &mut self.window
    }
}

fn localize(texts: &Variables, key: &str, fallback: &str) -> String {
    texts.get(key).unwrap_or_else(|| fallback.to_string())
}

fn capitalized(name: &str) -> String {
    let mut chars = name.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

impl LabelSettings {
    pub fn open(ui: &UiContent, texts: &Variables, furni_id: i32, data: &FurnitureLabel, screen: (i32, i32)) -> Self {
        let mut window = Window::new(ui.furniture_label_settings.root.clone()).in_context(Context::Widgets);
        let colors = COLOR_NAMES
            .iter()
            .map(|name| localize(texts, &format!("widget.furniture_label.settings.color.{name}"), &capitalized(name)))
            .collect();
        let color = COLORS.iter().position(|&c| c == data.bubble_color).unwrap_or(0);
        dropdown::populate(&mut window, COLOR_MENU, colors, color as i32);
        let visibility = vec![
            localize(texts, "widget.furniture_label.settings.visibility.everyone", "Everyone"),
            localize(texts, "widget.furniture_label.settings.visibility.wired", "Users with Wired inspection rights"),
        ];
        let selection = if data.visibility == LABEL_VISIBILITY_EVERYONE { 0 } else { 1 };
        dropdown::populate(&mut window, VISIBILITY_MENU, visibility, selection);
        window.arrange();
        let r = window.root.rect;
        window.origin = ((screen.0 - r.w) / 2 - r.x, (screen.1 - r.h) / 2 - r.y);
        let mut settings = Self { window, popup: None, drag: None, furni_id, always_open: data.always_open };
        settings.update_color_preview();
        settings.update_always_open_availability();
        settings
    }

    fn color_index(&self) -> usize {
        self.selection(COLOR_MENU).filter(|&i| i < COLORS.len()).unwrap_or(0)
    }

    fn everyone(&self) -> bool {
        self.selection(VISIBILITY_MENU) == Some(0)
    }

    fn update_color_preview(&mut self) {
        let color = COLORS[self.color_index()];
        if let Some(n) = self.window.node_mut(PREVIEW) {
            n.color = Some(color as u32 & 0xFF_FFFF);
        }
    }

    fn update_always_open_availability(&mut self) {
        let disabled = !self.everyone();
        if let Some(section) = self.window.node_mut(ALWAYS_OPEN_SECTION) {
            crate::windows::disable_section(section, disabled);
        }
        if !disabled {
            self.window.select(ALWAYS_OPEN, self.always_open);
        }
    }

    pub fn picked(&mut self, menu: &str, index: usize) {
        if !self.select(menu, index) {
            return;
        }
        match menu {
            COLOR_MENU => self.update_color_preview(),
            VISIBILITY_MENU => self.update_always_open_availability(),
            _ => {}
        }
    }

    pub fn click(&mut self, path: &[String]) -> Click {
        if let Some(menu) = self.menu_at(path) {
            return Click::Menu(menu);
        }
        match path.last().map(String::as_str) {
            Some("header_button_close" | "cancel_button") => Click::Close,
            Some("save_button") => Click::Save(self.saved()),
            Some(ALWAYS_OPEN) if self.everyone() => {
                self.always_open = !self.always_open;
                self.window.select(ALWAYS_OPEN, self.always_open);
                Click::Nothing
            }
            _ => Click::Nothing,
        }
    }

    fn saved(&self) -> Saved {
        let everyone = self.everyone();
        Saved {
            furni_id: self.furni_id,
            color: COLORS[self.color_index()],
            visibility: if everyone { LABEL_VISIBILITY_EVERYONE } else { LABEL_VISIBILITY_WIRED_INSPECTORS },
            always_open: everyone && self.always_open,
        }
    }
}
