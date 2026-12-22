use std::ops::RangeInclusive;

use assets::gamedata::{Gamedata, Variables, color_index};
use proto::messages::{GiftPurchase, GiftWrappingConfiguration};
use ui::layout::Node;
use ui::skin::State;
use ui::window::Window;

use super::suggestions::{Step, Suggestions, row_of};
use crate::content::localization::Params;
use crate::content::CatalogLayouts;

pub const BOX_IMAGE: &str = "product_image";
pub const AVATAR_IMAGE: &str = "avatar_image";
pub const NAME_FIELD: &str = "gift_name";
pub const MESSAGE_FIELD: &str = "gift_message";
pub const NAME_MAX: usize = 32;
pub const MESSAGE_MAX: usize = 140;
const VALENTINES_BOX: i32 = 8;
const VALENTINES_RIBBON: i32 = 10;
const PLAIN_BOXES: RangeInclusive<i32> = 3..=6;
const DISABLED_BLEND: f32 = 0.5;
const PALETTE_PREFIX: &str = "palette_";
const DEFAULT_BOX_INDEX: &str = "catalog.purchase.gift_wrapping.default_box_index";
const GIFT_CARD: &str = "catalog.gift_wrapping_new.gift_card";
const IMAGE_LIBRARY: &str = "image.library.url";
const INCOGNITO: &str = "gift_incognito";
const PREVIEW_DIRECTION: i32 = 180;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GiftClick {
    Give,
    Cancel,
    BoxPrev,
    BoxNext,
    RibbonPrev,
    RibbonNext,
    Color(i32),
    Name,
    Message,
    ShowFace,
    Suggestion(usize),
}

pub fn classify(path: &[String]) -> Option<GiftClick> {
    path.iter().rev().find_map(|p| match p.as_str() {
        "give_gift_button" => Some(GiftClick::Give),
        "cancel_link_region" | "header_button_close" => Some(GiftClick::Cancel),
        "box_prev" => Some(GiftClick::BoxPrev),
        "box_next" => Some(GiftClick::BoxNext),
        "ribbon_prev" => Some(GiftClick::RibbonPrev),
        "ribbon_next" => Some(GiftClick::RibbonNext),
        "name_input" | "name_input_hint" | "name_border" => Some(GiftClick::Name),
        "message_input" | "message_input_hint" => Some(GiftClick::Message),
        "show_face_checkbox" => Some(GiftClick::ShowFace),
        other => {
            let color = || other.strip_prefix(PALETTE_PREFIX).and_then(|id| id.parse().ok()).map(GiftClick::Color);
            row_of(other).map(GiftClick::Suggestion).or_else(color)
        }
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub page_id: i32,
    pub offer_id: i32,
    pub extra: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoxLook {
    pub class: String,
    pub color: u16,
    pub frames: (i32, i32),
    pub direction: i32,
}

pub struct Sender<'a> {
    pub name: &'a str,
    pub moderator: bool,
}

pub struct GiftDialog {
    pub window: Window,
    target: Target,
    stuff_types: Vec<i32>,
    box_types: Vec<i32>,
    ribbon_types: Vec<i32>,
    default_stuff: i32,
    selected_stuff: i32,
    ribbon: i32,
    box_index: i32,
    moderator: bool,
    price: i32,
    pub show_face: bool,
    pub name: String,
    pub message: String,
    pub look: Option<BoxLook>,
    suggestion_row: Node,
    suggestions: Suggestions,
    typed: String,
}

fn text(texts: &Variables, key: &str) -> String {
    texts.get(key).unwrap_or_else(|| key.to_string())
}

fn enable_tree(node: &mut Node, enabled: bool) {
    node.blend = if enabled { 1.0 } else { DISABLED_BLEND };
    node.state = if enabled { State::Default } else { State::Disabled };
    for c in &mut node.children {
        enable_tree(c, enabled);
    }
}

fn wrap(index: i32, len: usize) -> i32 {
    let last = len as i32 - 1;
    if index < 0 {
        last
    } else if index > last {
        0
    } else {
        index
    }
}

impl GiftDialog {
    pub fn new(
        layouts: &CatalogLayouts,
        config: &GiftWrappingConfiguration,
        gamedata: &Gamedata,
        sender: Sender,
        target: Target,
        pick: usize,
    ) -> Self {
        let texts = &gamedata.texts;
        let mut root = layouts.gift_wrapping.root.clone();
        if let Some(card) = gamedata.variables.get(GIFT_CARD).filter(|c| !c.is_empty())
            && let Some(n) = root.find_mut("gift_card")
        {
            let library = gamedata.variables.get(IMAGE_LIBRARY).unwrap_or_default();
            n.vars.insert("asset_uri".into(), format!("{library}Giftcards/{card}.png").into());
        }
        for name in ["show_face_checkbox", "show_face_checkbox_title"] {
            if let Some(n) = root.find_mut(name) {
                n.visible = sender.moderator;
            }
        }
        if sender.moderator
            && let Some(n) = root.find_mut("show_face_checkbox")
        {
            n.state = State::Selected;
        }
        if let Some(n) = root.find_mut("message_from") {
            n.caption = text(texts, "catalog.gift_wrapping_new.message_from").fill_param("name", sender.name);
        }
        let mut stuff_types = Vec::new();
        let palette: Vec<Node> = config
            .stuff_types
            .iter()
            .filter_map(|&id| {
                let furni = gamedata.furnidata.floor(id)?;
                let mut item = layouts.gift_palette_item.root.clone();
                item.name = format!("{PALETTE_PREFIX}{id}").into();
                item.find_mut("color")?.color = Some(furni.colors.first().copied().unwrap_or(0));
                stuff_types.push(id);
                Some(item)
            })
            .collect();
        if let Some(grid) = root.find_mut("color_grid") {
            grid.children = palette;
        }
        let default_stuff = config.default_stuff_types.get(pick % config.default_stuff_types.len().max(1)).copied().unwrap_or(0);
        let mut box_types = config.box_types.clone();
        box_types.push(default_stuff);
        let box_index = gamedata.variables.get(DEFAULT_BOX_INDEX).and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
        let box_index = if box_index < 0 || box_index > box_types.len() as i32 - 1 { 0 } else { box_index };
        let mut window = Window::new(root);
        window.arrange();
        let mut dialog = Self {
            window,
            target,
            selected_stuff: config.stuff_types.first().copied().unwrap_or(0),
            ribbon: config.ribbon_types.first().copied().unwrap_or(0),
            stuff_types,
            box_types,
            ribbon_types: config.ribbon_types.clone(),
            default_stuff,
            box_index,
            moderator: sender.moderator,
            price: config.price,
            show_face: true,
            name: String::new(),
            message: String::new(),
            look: None,
            suggestion_row: layouts.gift_suggestion.root.clone(),
            suggestions: Suggestions::default(),
            typed: String::new(),
        };
        dialog.update_color_grid();
        dialog.update_preview(gamedata);
        dialog.set_texts(texts, None);
        dialog
    }

    fn is_default_box(&self) -> bool {
        self.box_types.get(self.box_index as usize) == Some(&self.default_stuff)
    }

    fn enable(&mut self, names: &[&str], enabled: bool) {
        for name in names {
            if let Some(n) = self.window.node_mut(name) {
                enable_tree(n, enabled);
            }
        }
    }

    fn enable_box_colors(&mut self, enabled: bool) {
        self.enable(&["box_color_title", "color_picker_container"], enabled);
    }

    fn enable_ribbons(&mut self, enabled: bool) {
        self.enable(&["ribbon_prev", "ribbon_next", "pick_ribbon_title"], enabled);
    }

    pub fn update_preview(&mut self, gamedata: &Gamedata) {
        if self.ribbon_types.is_empty() || self.box_types.is_empty() {
            return;
        }
        self.ribbon = wrap(self.ribbon, self.ribbon_types.len());
        self.box_index = wrap(self.box_index, self.box_types.len());
        let kind = self.box_types[self.box_index as usize];
        if kind == VALENTINES_BOX {
            self.ribbon = VALENTINES_RIBBON;
            if self.ribbon > self.ribbon_types.len() as i32 - 1 {
                self.ribbon = 0;
            }
        }
        let mut frames = (kind, self.ribbon_types[self.ribbon as usize]);
        let mut stuff = self.selected_stuff;
        if self.is_default_box() {
            self.enable_box_colors(false);
            self.enable_ribbons(false);
            stuff = self.default_stuff;
            frames = (0, 0);
        } else if kind == VALENTINES_BOX {
            self.enable_box_colors(false);
            self.enable_ribbons(false);
        } else {
            self.enable_box_colors(true);
            self.enable_ribbons(true);
            if PLAIN_BOXES.contains(&kind) {
                self.enable_box_colors(false);
            }
        }
        self.look = gamedata.furnidata.floor(stuff).map(|f| BoxLook {
            class: f.classname.to_string(),
            color: color_index(&f.classname),
            frames,
            direction: PREVIEW_DIRECTION,
        });
        self.update_labels(&gamedata.texts);
    }

    fn update_labels(&mut self, texts: &Variables) {
        let default = self.is_default_box();
        let kind = self.box_types.get(self.box_index as usize).copied().unwrap_or(0);
        let title = if default {
            text(texts, "catalog.gift_wrapping_new.box.default")
        } else {
            text(texts, &format!("catalog.gift_wrapping_new.box.{kind}"))
        };
        self.window.caption("pick_box_title", title);
        let price = if default { "catalog.gift_wrapping_new.freeprice" } else { "catalog.gift_wrapping_new.price" };
        self.window.caption("pick_box_price_title", text(texts, price).fill_param("price", &self.price.to_string()));
        self.window.show("small_coin", !default);
        let ribbon = text(texts, &format!("catalog.gift_wrapping_new.ribbon.{}", self.ribbon));
        self.window.caption("pick_ribbon_title", ribbon);
        self.window.arrange();
    }

    fn update_color_grid(&mut self) {
        let selected = format!("{PALETTE_PREFIX}{}", self.selected_stuff);
        let Some(grid) = self.window.node_mut("color_grid") else { return };
        for item in &mut grid.children {
            let on = *item.name == *selected;
            if let Some(n) = item.find_mut("selection") {
                n.visible = on;
            }
        }
    }

    pub fn press(&mut self, click: GiftClick, gamedata: &Gamedata) {
        match click {
            GiftClick::BoxPrev => self.box_index -= 1,
            GiftClick::BoxNext => self.box_index += 1,
            GiftClick::RibbonPrev => self.ribbon -= 1,
            GiftClick::RibbonNext => self.ribbon += 1,
            GiftClick::Color(id) if self.stuff_types.contains(&id) => {
                self.selected_stuff = id;
                self.update_color_grid();
            }
            GiftClick::ShowFace if self.moderator => {
                self.show_face = !self.show_face;
                let state = if self.show_face { State::Selected } else { State::Default };
                if let Some(n) = self.window.node_mut("show_face_checkbox") {
                    n.state = state;
                }
                self.window.show("message_from", self.show_face);
                if let Some(n) = self.window.node_mut(AVATAR_IMAGE) {
                    if self.show_face {
                        n.vars.remove("asset_uri");
                    } else {
                        n.vars.insert("asset_uri".into(), INCOGNITO.into());
                    }
                }
                return;
            }
            _ => return,
        }
        self.update_preview(gamedata);
    }

    pub fn set_texts(&mut self, texts: &Variables, focus: Option<&str>) {
        for (field, input, hint, key, value) in [
            (NAME_FIELD, "name_input", "name_input_hint", "catalog.gift_wrapping_new.name_hint", &self.name),
            (MESSAGE_FIELD, "message_input", "message_input_hint", "catalog.gift_wrapping_new.message_hint", &self.message),
        ] {
            if let Some(n) = self.window.root.find_mut(input) {
                n.caption = value.clone();
                n.vars.insert("caret".into(), if focus == Some(field) { "true" } else { "false" }.into());
            }
            if let Some(n) = self.window.root.find_mut(hint) {
                n.caption = text(texts, key);
                n.visible = value.is_empty();
            }
        }
    }

    pub fn name_changed(&self) -> bool {
        self.typed != self.name
    }

    pub fn suggest<'a>(&mut self, friends: impl Iterator<Item = &'a str>) {
        self.typed.clone_from(&self.name);
        let names = Suggestions::matching(friends, &self.typed);
        self.suggestions.show(&mut self.window, &self.suggestion_row, names, &self.typed);
    }

    pub fn suggest_everyone<'a>(&mut self, friends: impl Iterator<Item = &'a str>) {
        if self.name.is_empty() && !self.suggestions.is_open() {
            let names = Suggestions::matching(friends, "");
            self.suggestions.show(&mut self.window, &self.suggestion_row, names, "");
        }
    }

    pub fn step_suggestion(&mut self, step: Step) {
        self.suggestions.step(&mut self.window, step);
    }

    pub fn hover_suggestion(&mut self, x: i32, y: i32) {
        let row = self.window.hit(x, y).and_then(|path| path.iter().find_map(|name| row_of(name)));
        if let Some(row) = row {
            self.suggestions.highlight(&mut self.window, row);
        }
    }

    pub fn hide_suggestions(&mut self) {
        self.suggestions.hide(&mut self.window);
    }

    pub fn pick_suggestion(&mut self, row: Option<usize>) -> bool {
        let name = match row {
            Some(row) => self.suggestions.name(row),
            None => self.suggestions.chosen(),
        };
        let Some(name) = name.map(str::to_string) else { return false };
        self.set_receiver(name);
        self.hide_suggestions();
        true
    }

    pub fn set_receiver(&mut self, name: String) {
        self.typed.clone_from(&name);
        self.name = name;
    }

    pub fn show_head(&mut self, size: (i32, i32)) {
        if self.show_face {
            self.window.root.resize_child(AVATAR_IMAGE, size.0, size.1);
        }
    }

    pub fn enable_give(&mut self, enabled: bool) {
        self.window.enable("give_gift_button", enabled);
    }

    pub fn give(&mut self) -> GiftPurchase {
        let default = self.is_default_box();
        self.enable_give(false);
        GiftPurchase {
            page_id: self.target.page_id,
            offer_id: self.target.offer_id,
            extra: self.target.extra.clone(),
            receiver: self.name.clone(),
            message: self.message.clone(),
            stuff_type: if default { self.default_stuff } else { self.selected_stuff },
            box_type: if default { 0 } else { self.box_types[self.box_index as usize] },
            ribbon_type: if default { 0 } else { self.ribbon_types[self.ribbon as usize] },
            show_purchaser: !self.moderator || self.show_face,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(p: &[&str]) -> Vec<String> {
        p.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn clicks_map_to_gift_actions() {
        assert_eq!(classify(&path(&["frame", "box_picker_container", "box_next"])), Some(GiftClick::BoxNext));
        assert_eq!(classify(&path(&["frame", "color_grid", "palette_3372", "color"])), Some(GiftClick::Color(3372)));
        assert_eq!(classify(&path(&["frame", "cancel_link_region", "cancel_link"])), Some(GiftClick::Cancel));
        assert_eq!(classify(&path(&["frame", "suggestion_list", "suggestion_2", "name_text"])), Some(GiftClick::Suggestion(2)));
        assert_eq!(classify(&path(&["frame", "gift_card"])), None);
    }

    #[test]
    fn indices_wrap_around() {
        assert_eq!(wrap(-1, 4), 3);
        assert_eq!(wrap(4, 4), 0);
        assert_eq!(wrap(2, 4), 2);
    }
}
