use proto::messages::FlatCategory;
use ui::layout::Node;
use ui::param::PARENT_CONTEXT;
use ui::skin::Rect;
use ui::window::Window;

use crate::dropdown::{Menus, populate};
use crate::field_errors::{self, Originals};

pub const NAME_INPUT: &str = "room_name_input";
pub const DESC_INPUT: &str = "room_desc_input";
const NAME_MAX: usize = 25;
const DESC_MAX: usize = 128;
const MIN_NAME: usize = 2;
const ROOM_LIMIT_HC: i32 = 75;
const ROOM_LIMIT_NON_SUBSCRIBER: i32 = 50;
const VISITORS_FIRST: i32 = 10;
const VISITORS_STEP: usize = 5;
const COMMUNITY: i32 = 7;
const EMPLOYEE: i32 = 4;
const LAYOUT_PREFIX: &str = "layout_";
const LAYOUT_LIST: &str = "layout_item_list";
const CATEGORIES: &str = "categories_list";
const VISITORS: &str = "visitors_list";
const TRADE: &str = "trade_settings_list";
const TRADE_MODES: [&str; 3] = [
    "${navigator.roomsettings.trade_not_allowed}",
    "${navigator.roomsettings.trade_not_with_Controller}",
    "${navigator.roomsettings.trade_allowed}",
];
const THUMBNAIL_URI: &str = "${image.library.url}newroom/model_";
const SELECTED_TEXT: &str = "0xffffff";
const UNSELECTED_TEXT: &str = "0x000000";
const SELECTED_TEXT_BACKGROUND: u32 = 0x6E8184;
const UNSELECTED_TEXT_BACKGROUND: u32 = 0xCBCBCB;
const ARROW: &str = "select_arrow";
const ARROW_TOP: i32 = 0;
const ARROW_BOTTOM: i32 = 15;
const ARROW_TICK: f32 = 0.1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Requirement {
    None,
    Club,
    Vip,
    Staff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomLayout {
    pub requirement: Requirement,
    pub tiles: i32,
    pub name: &'static str,
}

const fn layout(requirement: Requirement, tiles: i32, name: &'static str) -> RoomLayout {
    RoomLayout { requirement, tiles, name }
}

pub const LAYOUTS: [RoomLayout; 37] = [
    layout(Requirement::None, 104, "a"),
    layout(Requirement::None, 94, "b"),
    layout(Requirement::None, 36, "c"),
    layout(Requirement::None, 84, "d"),
    layout(Requirement::None, 80, "e"),
    layout(Requirement::None, 80, "f"),
    layout(Requirement::None, 416, "i"),
    layout(Requirement::None, 320, "j"),
    layout(Requirement::None, 448, "k"),
    layout(Requirement::None, 352, "l"),
    layout(Requirement::None, 384, "m"),
    layout(Requirement::None, 372, "n"),
    layout(Requirement::Club, 80, "g"),
    layout(Requirement::Club, 74, "h"),
    layout(Requirement::Club, 416, "o"),
    layout(Requirement::Club, 352, "p"),
    layout(Requirement::Club, 304, "q"),
    layout(Requirement::Club, 336, "r"),
    layout(Requirement::Club, 748, "u"),
    layout(Requirement::Club, 438, "v"),
    layout(Requirement::Vip, 540, "t"),
    layout(Requirement::Vip, 512, "w"),
    layout(Requirement::Vip, 396, "x"),
    layout(Requirement::Vip, 440, "y"),
    layout(Requirement::Vip, 456, "z"),
    layout(Requirement::Vip, 208, "0"),
    layout(Requirement::Vip, 1009, "1"),
    layout(Requirement::Vip, 1044, "2"),
    layout(Requirement::Vip, 183, "3"),
    layout(Requirement::Vip, 254, "4"),
    layout(Requirement::Vip, 1024, "5"),
    layout(Requirement::Vip, 801, "6"),
    layout(Requirement::Vip, 354, "7"),
    layout(Requirement::Vip, 888, "8"),
    layout(Requirement::Vip, 926, "9"),
    layout(Requirement::Staff, 2500, "snowwar1"),
    layout(Requirement::Staff, 2500, "snowwar2"),
];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Access {
    pub club: bool,
    pub vip: bool,
    pub security: i32,
    pub club_buy_disabled: bool,
}

impl Access {
    fn listed(self, requirement: Requirement) -> bool {
        requirement != Requirement::Staff || self.security >= EMPLOYEE
    }

    fn allowed(self, requirement: Requirement) -> bool {
        match requirement {
            Requirement::None => true,
            Requirement::Club => self.club,
            Requirement::Vip => self.vip,
            Requirement::Staff => self.security >= EMPLOYEE,
        }
    }

    fn visitor_limit(self) -> i32 {
        if self.vip { ROOM_LIMIT_HC } else { ROOM_LIMIT_NON_SUBSCRIBER }
    }
}

pub fn visitor_options(limit: i32) -> Vec<String> {
    (VISITORS_FIRST..=limit).step_by(VISITORS_STEP).map(|v| v.to_string()).collect()
}

pub fn selectable_categories(categories: &[FlatCategory], security: i32) -> impl Iterator<Item = &FlatCategory> {
    categories.iter().filter(move |c| c.visible && !c.automatic && (!c.staff_only || security >= COMMUNITY))
}

fn trimmed_len(text: &str) -> usize {
    text.trim_matches(' ').encode_utf16().count()
}

#[derive(Debug, Clone)]
pub struct InfoField {
    pub input: &'static str,
    info: String,
    showing_info: bool,
    text: String,
    max: usize,
}

impl InfoField {
    fn new(input: &'static str, info: String, max: usize) -> Self {
        Self { input, showing_info: !info.is_empty(), info, text: String::new(), max }
    }

    fn reset(&mut self) {
        self.text.clear();
        self.showing_info = !self.info.is_empty();
    }

    fn caption(&self) -> &str {
        if self.showing_info { &self.info } else { &self.text }
    }

    pub fn value(&self) -> &str {
        if self.showing_info { "" } else { &self.text }
    }

    fn valid(&self) -> bool {
        !self.showing_info && trimmed_len(self.value()) > MIN_NAME
    }

    fn focus(&mut self) -> bool {
        let cleared = self.showing_info;
        if cleared {
            self.showing_info = false;
            self.text.clear();
        }
        cleared
    }

    pub fn accept(&mut self, typed: &str) -> &str {
        self.text = typed.chars().take(self.max).collect();
        &self.text
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreateClick {
    Close,
    Create,
    Layout(usize),
    Menu(&'static str),
    Input(&'static str),
    ClubPromo,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateFlat {
    pub name: String,
    pub description: String,
    pub model: String,
    pub category: i32,
    pub max_visitors: i32,
    pub trade_mode: i32,
}

pub struct CreateTemplates<'a> {
    pub thumbnail: &'a Node,
    pub vip_promo: &'a Node,
}

pub struct CreateRoomView {
    pub window: Window,
    pub name: InfoField,
    pub desc: InfoField,
    selected: usize,
    categories: Vec<i32>,
    errors: Originals,
    arrow_down: bool,
    arrow_clock: f32,
}

impl Menus for CreateRoomView {
    const MENUS: &'static [&'static str] = &[CATEGORIES, VISITORS, TRADE];

    fn window(&self) -> &Window {
        &self.window
    }

    fn window_mut(&mut self) -> &mut Window {
        &mut self.window
    }
}

impl CreateRoomView {
    pub fn new(template: &Node, name_info: String, desc_info: String, localize: impl Fn(&str) -> String) -> Self {
        let mut window = Window::new(template.clone());
        populate(&mut window, TRADE, TRADE_MODES.iter().map(|t| localize(t)).collect(), 0);
        Self {
            window,
            name: InfoField::new(NAME_INPUT, name_info, NAME_MAX),
            desc: InfoField::new(DESC_INPUT, desc_info, DESC_MAX),
            selected: 0,
            categories: Vec::new(),
            errors: Originals::new(),
            arrow_down: true,
            arrow_clock: 0.0,
        }
    }

    pub fn set_categories(&mut self, categories: &[FlatCategory], security: i32, localize: impl Fn(&str) -> String) {
        let listed: Vec<&FlatCategory> = selectable_categories(categories, security).collect();
        self.categories = listed.iter().map(|c| c.id).collect();
        populate(&mut self.window, CATEGORIES, listed.iter().map(|c| localize(&c.visible_name())).collect(), 0);
    }

    pub fn refresh(&mut self, templates: &CreateTemplates, access: Access, tile_size: &str) {
        field_errors::clear(&mut self.window.root, &mut self.errors);
        self.name.reset();
        self.desc.reset();
        self.select(TRADE, 0);
        self.select(CATEGORIES, 0);
        self.selected = 0;
        self.fill_thumbnails(templates, access, tile_size);
        populate(&mut self.window, VISITORS, visitor_options(access.visitor_limit()), 0);
        self.show_inputs(None);
        self.refresh_selection();
        self.window.arrange();
    }

    fn fill_thumbnails(&mut self, templates: &CreateTemplates, access: Access, tile_size: &str) {
        let width = templates.thumbnail.rect.w;
        let height = templates.thumbnail.rect.h;
        let mut rows: Vec<Node> = Vec::new();
        let mut column = 0;
        for (index, layout) in LAYOUTS.iter().enumerate().filter(|(_, l)| access.listed(l.requirement)) {
            if column == 0 {
                rows.push(Node {
                    kind: "container".into(),
                    params: PARENT_CONTEXT,
                    rect: Rect::new(0, 0, 2 * width, height),
                    ..Node::default()
                });
            }
            let mut thumbnail = templates.thumbnail.clone();
            thumbnail.name = format!("{LAYOUT_PREFIX}{index}").into();
            thumbnail.rect.x = if column == 0 { 0 } else { width };
            if let Some(pic) = thumbnail.find_mut("bg_pic") {
                pic.vars.insert("asset_uri".into(), format!("{THUMBNAIL_URI}{}.png", layout.name).into());
            }
            if let Some(text) = thumbnail.find_mut("tile_size_txt") {
                text.caption = format!("{} {tile_size}", layout.tiles);
            }
            if let Some(icon) = thumbnail.find_mut("club_icon") {
                icon.visible = matches!(layout.requirement, Requirement::Club | Requirement::Vip);
            }
            for name in ["tile_icon_black", "tile_icon_white", ARROW] {
                if let Some(bitmap) = thumbnail.find_mut(name) {
                    bitmap.vars.insert("asset_uri".into(), format!("{name}_png").into());
                }
            }
            if let Some(row) = rows.last_mut() {
                row.children.push(thumbnail);
            }
            column = 1 - column;
        }
        if !access.vip && !access.club_buy_disabled {
            rows.push(templates.vip_promo.clone());
        }
        if let Some(list) = self.window.root.find_mut(LAYOUT_LIST) {
            match list.find_tag_mut("_ITEMLIST") {
                Some(items) => items.children = rows,
                None => list.children = rows,
            }
            list.scroll = 0;
        }
    }

    fn refresh_selection(&mut self) {
        let selected = self.selected;
        let Some(list) = self.window.root.find_mut(LAYOUT_LIST) else { return };
        for index in 0..LAYOUTS.len() {
            let Some(view) = list.find_mut(&format!("{LAYOUT_PREFIX}{index}")) else { continue };
            let on = index == selected;
            for (name, visible) in [("bg_sel", on), ("bg_unsel", !on), ("tile_icon_black", !on), ("tile_icon_white", on), (ARROW, on)] {
                if let Some(n) = view.find_mut(name) {
                    n.visible = visible;
                }
            }
            if let Some(text) = view.find_mut("tile_size_txt") {
                text.vars.insert("text_color".into(), if on { SELECTED_TEXT } else { UNSELECTED_TEXT }.into());
                text.color = Some(if on { SELECTED_TEXT_BACKGROUND } else { UNSELECTED_TEXT_BACKGROUND });
            }
        }
    }

    pub fn choose(&mut self, index: usize, access: Access) -> bool {
        let Some(layout) = LAYOUTS.get(index) else { return true };
        if !access.allowed(layout.requirement) {
            return false;
        }
        self.selected = index;
        self.arrow_down = true;
        self.refresh_selection();
        true
    }

    pub fn focus(&mut self, input: &'static str) -> String {
        let field = if input == NAME_INPUT { &mut self.name } else { &mut self.desc };
        if field.focus() {
            field_errors::restore_background(&mut self.window.root, &self.errors, input);
        }
        field.value().to_string()
    }

    pub fn show_inputs(&mut self, typing: Option<&'static str>) {
        for field in [&self.name, &self.desc] {
            let caption = field.caption().to_string();
            let caret = typing == Some(field.input);
            if let Some(input) = self.window.node_mut(field.input) {
                input.caption = caption;
                input.vars.insert("caret".into(), if caret { "true" } else { "false" }.into());
            }
        }
    }

    pub fn field_mut(&mut self, input: &str) -> Option<&mut InfoField> {
        match input {
            NAME_INPUT => Some(&mut self.name),
            DESC_INPUT => Some(&mut self.desc),
            _ => None,
        }
    }

    pub fn show_name_error(&mut self, template: &Node, message: String, text_width: i32) {
        field_errors::display(&mut self.window.root, template, NAME_INPUT, message, text_width, &mut self.errors);
        self.window.arrange();
    }

    pub fn submit(&mut self) -> Option<CreateFlat> {
        if !self.name.valid() {
            return None;
        }
        field_errors::restore_background(&mut self.window.root, &self.errors, NAME_INPUT);
        let visitors = self.selection(VISITORS).and_then(|i| self.window.root.find(VISITORS).and_then(|m| m.items.get(i)).cloned());
        let category = self.selection(CATEGORIES).and_then(|i| self.categories.get(i)).copied().unwrap_or(0);
        Some(CreateFlat {
            name: self.name.value().to_string(),
            description: self.desc.value().to_string(),
            model: format!("model_{}", LAYOUTS[self.selected].name),
            category,
            max_visitors: visitors.and_then(|v| v.parse().ok()).unwrap_or(VISITORS_FIRST),
            trade_mode: self.selection(TRADE).map_or(0, |i| i as i32),
        })
    }

    pub fn animate(&mut self, dt: f32) {
        self.arrow_clock += dt;
        if self.arrow_clock < ARROW_TICK {
            return;
        }
        self.arrow_clock -= ARROW_TICK;
        let name = format!("{LAYOUT_PREFIX}{}", self.selected);
        let Some(arrow) = self.window.root.find_mut(&name).and_then(|v| v.find_mut(ARROW)) else { return };
        let y = arrow.rect.y;
        let step = if (y - ARROW_TOP).abs() < 2 || (y - ARROW_BOTTOM).abs() < 2 { 1 } else { 2 };
        let mut next = if self.arrow_down { y + step } else { y - step };
        if next < ARROW_TOP {
            self.arrow_down = true;
            next = ARROW_TOP + 1;
        } else if next > ARROW_BOTTOM {
            self.arrow_down = false;
            next = ARROW_BOTTOM - 1;
        }
        arrow.rect.y = next;
        self.window.arrange();
    }

    pub fn classify(&self, path: &[String]) -> Option<CreateClick> {
        if let Some(menu) = self.menu_at(path) {
            return Some(CreateClick::Menu(menu));
        }
        path.iter().rev().find_map(|n| match n.as_str() {
            "header_button_close" | "back_button" => Some(CreateClick::Close),
            "create_button" => Some(CreateClick::Create),
            "link" => Some(CreateClick::ClubPromo),
            NAME_INPUT => Some(CreateClick::Input(NAME_INPUT)),
            DESC_INPUT => Some(CreateClick::Input(DESC_INPUT)),
            name => name.strip_prefix(LAYOUT_PREFIX).and_then(|i| i.parse().ok()).map(CreateClick::Layout),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn category(id: i32, visible: bool, automatic: bool, staff_only: bool) -> FlatCategory {
        FlatCategory {
            id,
            name: format!("c{id}"),
            visible,
            automatic,
            automatic_key: String::new(),
            global_key: String::new(),
            staff_only,
        }
    }

    #[test]
    fn visitor_limits_follow_club_level() {
        assert_eq!(visitor_options(50).first().map(String::as_str), Some("10"));
        assert_eq!(visitor_options(50).len(), 9);
        assert_eq!(visitor_options(75).last().map(String::as_str), Some("75"));
        assert_eq!(Access { vip: true, ..Access::default() }.visitor_limit(), 75);
        assert_eq!(Access::default().visitor_limit(), 50);
    }

    #[test]
    fn layouts_are_listed_and_allowed_by_club_level() {
        let basic = Access::default();
        let listed = LAYOUTS.iter().filter(|l| basic.listed(l.requirement)).count();
        assert_eq!(listed, 35);
        assert!(!basic.allowed(Requirement::Club));
        let staff = Access { security: EMPLOYEE, ..Access::default() };
        assert_eq!(LAYOUTS.iter().filter(|l| staff.listed(l.requirement)).count(), 37);
        assert!(Access { club: true, ..Access::default() }.allowed(Requirement::Club));
    }

    #[test]
    fn categories_skip_hidden_automatic_and_staff_only() {
        let all = [category(1, true, false, false), category(2, false, false, false), category(3, true, true, false), category(4, true, false, true)];
        assert_eq!(selectable_categories(&all, 0).map(|c| c.id).collect::<Vec<_>>(), [1]);
        assert_eq!(selectable_categories(&all, COMMUNITY).map(|c| c.id).collect::<Vec<_>>(), [1, 4]);
    }

    #[test]
    fn info_text_is_cleared_on_focus_and_names_need_three_characters() {
        let mut name = InfoField::new(NAME_INPUT, "Name your room".into(), NAME_MAX);
        assert_eq!(name.caption(), "Name your room");
        assert!(!name.valid());
        assert!(name.focus());
        assert_eq!(name.caption(), "");
        name.accept("  ab  ");
        assert!(!name.valid());
        name.accept(" abc");
        assert!(name.valid());
        assert_eq!(name.accept(&"x".repeat(40)).len(), NAME_MAX);
        name.reset();
        assert_eq!(name.value(), "");
    }
}
