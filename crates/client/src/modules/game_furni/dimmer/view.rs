use assets::gamedata::Variables;
use ui::layout::Node;
use ui::skin::State as Look;
use ui::window::Window;

use super::presets::Setting;
use crate::content::furni_dialogs::DimmerLayouts;
use crate::modules::game_furni::dialog::Dialog;
use crate::modules::game_furni::hex_color;
use crate::modules::game_furni::slider::{self, AREA, Slider, set_asset};
use crate::scene::room_tint::RoomTint;

const COLORS: [u32; 7] = [0x74F5F5, 0x0053F7, 0xE759DE, 0xEA4532, 0xF2F851, 0x82F349, 0];
const MIN_BRIGHTNESS: i32 = 76;
const MAX_BRIGHTNESS: i32 = 255;
pub const BACKGROUND_ONLY: i32 = 2;
const WHOLE_ROOM: i32 = 1;
pub const HEX_FIELD: &str = "hex_color";
const TABS: [&str; 3] = ["tab_1", "tab_2", "tab_3"];
const GRID: &str = "color_grid";
const TYPE: &str = "type_checkbox";
const LIGHTING: &str = "lighting_checkbox";
const APPLY: &str = "apply_button";
const ON_OFF: &str = "on_off_button";
const CELL_PREFIX: &str = "dimmer_color_";
const CELL_SIZE: (i32, i32) = (27, 22);
const CELL_BACKGROUND: u32 = 0xFFFFFF;
const CELL_ASSETS: [(&str, &str); 3] =
    [("BG_BORDER", "dimmer_color_frame"), ("COLOR_IMAGE", "dimmer_color_button"), ("COLOR_CHOSEN", "dimmer_color_selected")];
const CHOSEN: &str = "chosen";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Close,
    Tab(usize),
    Color(u32),
    Type,
    Lighting,
    Apply,
    OnOff,
    Hex,
}

pub fn classify(path: &[String]) -> Option<Click> {
    path.iter().rev().find_map(|name| match name.as_str() {
        "header_button_close" => Some(Click::Close),
        TYPE => Some(Click::Type),
        LIGHTING => Some(Click::Lighting),
        APPLY => Some(Click::Apply),
        ON_OFF => Some(Click::OnOff),
        HEX_FIELD => Some(Click::Hex),
        name => match TABS.iter().position(|tab| *tab == name) {
            Some(tab) => Some(Click::Tab(tab)),
            None => name.strip_prefix(CELL_PREFIX)?.parse().ok().and_then(|index: usize| COLORS.get(index)).copied().map(Click::Color),
        },
    })
}

#[derive(Debug, Clone, Copy)]
pub struct Status {
    pub on: bool,
    pub hex_is_valid: bool,
}

pub struct DimmerView {
    pub dialog: Dialog,
    pub slider: Slider,
    pub setting: Setting,
    min_brightness: i32,
    captions: [String; 2],
}

fn cell(template: &Node, index: usize, color: u32) -> Node {
    let mut cell = template.clone();
    cell.name = format!("{CELL_PREFIX}{index}").into();
    cell.background = true;
    cell.color = Some(CELL_BACKGROUND);
    cell.resize(CELL_SIZE.0, CELL_SIZE.1);
    for (tag, asset) in CELL_ASSETS {
        if let Some(node) = cell.find_tag_mut(tag) {
            node.vars.insert("asset_uri".into(), asset.into());
        }
    }
    if let Some(node) = cell.find_mut("color") {
        node.color = Some(color);
    }
    if let Some(node) = cell.find_mut(CHOSEN) {
        node.visible = false;
    }
    cell
}

pub fn build(layouts: &DimmerLayouts, texts: &Variables) -> Window {
    let mut window = Window::new(layouts.window.root.clone());
    if let Some(grid) = window.node_mut(GRID) {
        grid.children = COLORS.iter().enumerate().map(|(index, &color)| cell(&layouts.color_cell.root, index, color)).collect();
    }
    for (label, key) in [("hex_color_label", "widget.color.hex"), ("lighting_label", "widget.dimmer.preserve_lights")] {
        if let Some(text) = texts.get(key) {
            window.caption(label, text);
        }
    }
    if let Some(field) = window.node_mut(HEX_FIELD) {
        field.vars.insert("max_chars".into(), hex_color::MAX_CHARS.into());
    }
    set_asset(&mut window, &["off_image"], "dimmer_info");
    window
}

impl DimmerView {
    pub fn new(mut dialog: Dialog, texts: &Variables) -> Self {
        let slider = Slider::painted(&mut dialog.window, &["brightness_container", AREA]);
        let captions = ["on", "off"].map(|action| texts.get(&format!("widget.dimmer.button.{action}")).unwrap_or_default());
        Self { dialog, slider, setting: Setting::default(), min_brightness: 0, captions }
    }

    fn span(&self) -> (i32, i32) {
        (self.min_brightness, MAX_BRIGHTNESS)
    }

    fn place_slider(&mut self) {
        let x = slider::position_of(self.setting.brightness, self.span(), self.slider.range());
        self.slider.place(&mut self.dialog.window, x);
    }

    pub fn show(&mut self, tab: usize, setting: Setting) {
        for (index, name) in TABS.into_iter().enumerate() {
            self.dialog.window.select(name, index == tab);
        }
        self.setting = Setting { effect: self.setting.effect, ..setting };
        self.place_slider();
        self.mark_color(setting.color);
        self.dialog.window.select(LIGHTING, setting.keeps_furni_lights);
        self.set_effect(setting.effect);
    }

    pub fn set_effect(&mut self, effect: i32) {
        if effect != WHOLE_ROOM && effect != BACKGROUND_ONLY {
            return;
        }
        self.setting.effect = effect;
        self.dialog.window.select(TYPE, effect == BACKGROUND_ONLY);
        self.min_brightness = MIN_BRIGHTNESS;
        self.place_slider();
    }

    pub fn toggle_effect(&mut self) {
        let selected = self.dialog.window.root.find(TYPE).is_some_and(|node| node.state == Look::Selected);
        self.set_effect(if selected { WHOLE_ROOM } else { BACKGROUND_ONLY });
    }

    pub fn toggle_lighting(&mut self) {
        self.setting.keeps_furni_lights = !self.setting.keeps_furni_lights;
        self.dialog.window.select(LIGHTING, self.setting.keeps_furni_lights);
    }

    pub fn take_brightness(&mut self) {
        self.setting.brightness = slider::value_at(self.slider.position(&self.dialog.window), self.span(), self.slider.range());
        self.place_slider();
    }

    pub fn mark_color(&mut self, color: u32) {
        self.setting.color = color;
        if let Some(swatch) = self.dialog.window.node_mut("hex_swatch") {
            swatch.color = Some(color);
        }
        let Some(grid) = self.dialog.window.node_mut(GRID) else { return };
        for (cell, own) in grid.children.iter_mut().zip(COLORS) {
            if let Some(chosen) = cell.find_mut(CHOSEN) {
                chosen.visible = own == color;
            }
        }
    }

    pub fn refresh(&mut self, Status { on, hex_is_valid }: Status) {
        let [turn_on, turn_off] = &self.captions;
        self.dialog.show_caption(ON_OFF, if on { turn_off } else { turn_on });
        self.dialog.window.show("tabbedview", on);
        self.dialog.window.show("off_border", !on);
        self.dialog.window.enable(APPLY, on && hex_is_valid);
    }

    pub fn tint(&self) -> RoomTint {
        RoomTint {
            color: self.setting.color,
            brightness: self.setting.brightness.clamp(0, MAX_BRIGHTNESS) as u8,
            background_only: self.setting.effect == BACKGROUND_ONLY,
            keeps_furni_lights: self.setting.keeps_furni_lights,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(names: &[&str]) -> Vec<String> {
        names.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn clicks_find_their_control() {
        assert_eq!(classify(&path(&["dimmer_ui", "tab_context", "tab_2"])), Some(Click::Tab(1)));
        assert_eq!(classify(&path(&["dimmer_ui", GRID, "dimmer_color_6"])), Some(Click::Color(0)));
        assert_eq!(classify(&path(&["dimmer_ui", GRID, "dimmer_color_7"])), None);
        assert_eq!(classify(&path(&["dimmer_ui", ON_OFF, "_BTN_TEXT"])), Some(Click::OnOff));
        assert_eq!(classify(&path(&["dimmer_ui"])), None);
    }
}
