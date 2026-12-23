use std::fmt::Write;

use markup::html::Element;
use plugins::ui::{Kind, TextLook, Widget};

use super::elements::{element, name_of, named, section, shape, sized, style, wide};
use super::letters::darken;
use super::measures::{LEAST_LABEL, MENU_WIDTH, Measures, SLIDER_WIDTH, is_flexible};
use super::names::Name;
use super::pictures::{ICON, avatar_size};
use super::shares::{Asked, shares};
use super::style::{
    BOX_PADDING, BUTTON_PADDING, CARD_PADDING, CARD_STYLE, FRAME_PADDING, GAP, LINE_HEIGHT, LIST_BAR, ROW_PADDING, STYLE, WHOLE_PADDING,
};
use super::tabs::Tabs;
use crate::widgets::slider;

pub const FRAME: &str = "plugin_window";
pub const BODY: &str = "plugin_body";
const SCROLL: &str = "plugin_scroll";
/// The picture of the plugin in the title of each of its windows, so that none looks like one of the client.
pub const OWNER: &str = "plugin_owner";

const SWITCH_WIDTH: i32 = 38;
const SWATCH_WIDTH: i32 = 44;
const FIELD_WIDTH: i32 = 190;
const LONG_INPUT_LABEL: i32 = 130;
const LEAST_LIST: i32 = 40;

fn amount(value: f64, step: f64) -> String {
    if step >= 1.0 && value.fract() == 0.0 { format!("{value:.0}") } else { format!("{value:.2}") }
}

impl Measures<'_> {
    fn setting(&self, label: &str, control: Element, taken: i32, width: i32) -> Element {
        let has_room = label.is_empty() || width - ROW_PADDING - taken - 8 >= LEAST_LABEL;
        if has_room {
            return element("ui-border", "setting skin-15").holding([name_of(label), control]);
        }
        let label = element("p", "name skin-3 weight-bold wrap").saying(label);
        element("ui-border", "tall skin-15").holding([label, element("div", "line").holding([control])])
    }

    /// What is a part of something larger has no name of its own, so a click on it is a click on the whole.
    fn touchable(&self, element: Element, id: u32) -> Element {
        if self.is_part { element } else { named(element, Name::Widget(id)) }
    }

    fn text(&mut self, widget: &Widget, text: &str, look: &TextLook) -> Element {
        let mut class = String::from(if look.is_small { "note skin-3 wrap" } else { "words skin-3 wrap" });
        if look.is_bold {
            class.push_str(" weight-bold");
        }
        let words = self.touchable(element("p", &class), widget.id).with("params", "");
        let words = if widget.is_centred { words.with("auto_size", "center") } else { words };
        let words = match look.color {
            Some(color) => words.with("style", format!("color: #{:06x}", color.number())),
            None => words,
        };
        words.saying(text)
    }

    fn button(&mut self, id: u32, label: &str, width: i32) -> Element {
        let label = self.shortened(label, "13", width - BUTTON_PADDING);
        let room = self.button_width(&label).max(70).min(width);
        wide(named(element("button", "push skin-3 button-shiny-regular"), Name::Widget(id)), room).saying(&label)
    }

    fn input(&mut self, id: u32, label: &str, lines: u32, is_secret: bool, longest: u32, width: i32) -> Element {
        let inner = width - ROW_PADDING;
        let is_beside = lines == 1 && self.width_of(label, "12", true) <= LONG_INPUT_LABEL && inner >= FIELD_WIDTH + LONG_INPUT_LABEL;
        let room = if is_beside { FIELD_WIDTH } else { inner };
        let is_alone = label.is_empty() && lines == 1;
        let room = if is_alone { width } else { room };
        let height = lines.min(20) as i32 * LINE_HEIGHT + 2;
        let class = if lines > 1 { "write skin-3 wrap" } else { "write skin-3" };
        let mut write = sized(named(element("input", class), Name::Field(id)), (room - 8, height));
        if is_secret {
            write = write.with("type", "password");
        }
        if lines > 1 {
            write = write.with("multiline", "true");
        }
        if longest > 0 {
            write = write.with("max_chars", longest.to_string());
        }
        let field = wide(element("ui-border", "field skin-3"), room).holding([write]);
        if is_alone {
            return field;
        }
        if is_beside {
            return element("ui-border", "setting skin-15").holding([name_of(label), field]);
        }
        let label = (!label.is_empty()).then(|| element("p", "name skin-3 weight-bold wrap").saying(label));
        element("ui-border", "tall skin-15").holding(label.into_iter().chain([field]))
    }

    fn slider(&mut self, id: u32, label: &str, value: f64, step: f64, width: i32) -> Element {
        let parts = [
            shape(slider::TRACK, "track skin-3", "5", "0xff777777", "1"),
            shape(slider::FILL, "filled skin-3", "5", "0xff235061", "1"),
            shape(slider::KNOB, "knob skin-3", "4", "0xff333333", "1"),
        ];
        let area = named(element("ui-region", "slide"), Name::Slide(id)).holding(parts);
        let value = element("span", "amount skin-3 weight-bold").saying(amount(value, step));
        self.setting(label, element("div", "line").holding([area, value]), SLIDER_WIDTH, width)
    }

    fn radio(&mut self, id: u32, label: &str, options: &[String]) -> Element {
        let options = options.iter().enumerate().map(|(index, option)| {
            let dot = element("input", "dot skin-100").with("type", "radio").with("params", "");
            let words = element("p", "words share skin-3 wrap").saying(option);
            named(element("ui-region", "line"), Name::Option(id, index as u32)).holding([dot, words])
        });
        let title = (!label.is_empty()).then(|| element("p", "name skin-3 weight-bold wrap").saying(label));
        element("ui-border", "tall skin-15").holding(title.into_iter().chain([element("div", "stack").holding(options)]))
    }

    fn progress(&mut self, id: u32, label: &str, part: f32, width: i32) -> Element {
        let full = width - ROW_PADDING;
        let filled = ((full as f32 * part).round() as i32).clamp(0, full);
        let style = |color: &str, width: i32| format!("position: absolute; width: {width}px; height: 14px; --color: {color}");
        let track = shape("bar_track", "bar skin-3", "5", "0xff777777", "1").with("style", style("#cccccc00", full));
        let fill = shape("bar_fill", "bar skin-3", "5", "0xff235061", "1").with("style", style("#418db000", filled));
        let bar = sized(element("div", ""), (full, 14)).holding([Some(track), (filled > 6).then_some(fill)].into_iter().flatten());
        let words = [name_of(label), element("span", "amount skin-3 weight-bold").saying(format!("{:.0} %", part * 100.0))];
        named(element("ui-border", "tall skin-15"), Name::Widget(id)).holding([element("div", "line").holding(words), bar])
    }

    fn row(&mut self, widgets: &[Widget], width: i32) -> Element {
        let mut lines: Vec<(i32, Vec<(&Widget, i32)>)> = Vec::new();
        for widget in widgets {
            let least = self.least(widget).min(width);
            match lines.last_mut().filter(|(used, _)| used + GAP + least <= width) {
                Some((used, line)) => {
                    *used += GAP + least;
                    line.push((widget, least));
                }
                None => lines.push((least, vec![(widget, least)])),
            }
        }
        let mut drawn = Vec::with_capacity(lines.len());
        for (_, line) in lines {
            let asked: Vec<Asked> = line
                .iter()
                .map(|(widget, least)| Asked { least: *least, wanted: self.wanted(widget), can_grow: is_flexible(&widget.kind) })
                .collect();
            let rooms = shares(&asked, width - GAP * (asked.len() as i32 - 1));
            let cells =
                line.iter().zip(rooms).map(|((widget, _), room)| wide(element("div", ""), room).holding([self.widget(widget, room)]));
            let cells: Vec<Element> = cells.collect();
            drawn.push(element("div", "line").holding(cells));
        }
        element("div", "stack").holding(drawn)
    }

    fn grid(&mut self, columns: u32, cells: &[Widget], width: i32) -> Element {
        let columns = (columns as i32).clamp(1, (width / ICON).max(1));
        let room = (width + GAP) / columns - GAP;
        let mut lines = Vec::new();
        for line in cells.chunks(columns as usize) {
            let line: Vec<Element> = line.iter().map(|cell| wide(element("div", ""), room).holding([self.widget(cell, room)])).collect();
            lines.push(element("div", "cells").holding(line));
        }
        element("div", "stack").holding(lines)
    }

    pub fn all(&mut self, widgets: &[Widget], width: i32) -> Vec<Element> {
        widgets.iter().map(|widget| self.widget(widget, width)).collect()
    }

    pub fn list(&mut self, name: String, (width, height): (i32, i32), inside: Vec<Element>) -> Element {
        let rows = element("div", "stack").with("style", format!("width: {}px; flex-shrink: 0", width - LIST_BAR));
        let list = element("ui-scrollable-itemlist-vertical", "skin-100").with("id", name);
        sized(list, (width, height.max(LEAST_LIST))).holding([rows.holding(inside)])
    }

    fn picture(&self, widget: &Widget, size: (i32, i32), width: i32) -> Element {
        let around = if self.is_part { "div" } else { "ui-region" };
        let region = sized(self.touchable(element(around, ""), widget.id), size);
        let region = region.holding([sized(named(element("canvas", ""), Name::Picture(widget.id)), size).with("params", "")]);
        let before = (width - size.0) / 2;
        if !widget.is_centred || before <= 0 {
            return region;
        }
        let line = element("div", "").with("style", format!("width: {width}px; padding: 0px 0px 0px {before}px"));
        line.holding([region])
    }

    /// A row or a column that is clicked as one thing, in a box that says so.
    fn whole(&mut self, widget: &Widget, width: i32) -> Element {
        let was_part = std::mem::replace(&mut self.is_part, true);
        let inside = self.held(widget.kind.inside(), &widget.kind, width - WHOLE_PADDING);
        self.is_part = was_part;
        let region = wide(self.touchable(element("ui-region", "whole-area"), widget.id), width);
        region.holding([wide(element("ui-border", "whole skin-15"), width).holding([inside])])
    }

    fn held(&mut self, inside: &[Widget], kind: &Kind, width: i32) -> Element {
        if matches!(kind, Kind::Row(_)) { self.row(inside, width) } else { element("div", "tight").holding(self.all(inside, width)) }
    }

    fn widget(&mut self, widget: &Widget, width: i32) -> Element {
        let id = widget.id;
        let mut drawn = match &widget.kind {
            Kind::Text { text, look } => self.text(widget, text, look),
            Kind::Title(title) => section(title),
            Kind::Separator => element("div", "section").holding([element("div", "rule")]),
            Kind::Space(pixels) => sized(element("div", ""), (*pixels as i32, *pixels as i32)),
            Kind::Button { label, .. } => self.button(id, label, width),
            Kind::Link(label) => {
                let words = element("p", "link skin-3 underline").saying(label).with("params", "");
                let room = (self.width_of(label, "12", false) + 6).min(width);
                wide(named(element("ui-region", ""), Name::Widget(id)), room).holding([words.with("overflow_replace", "...")])
            }
            Kind::Toggle { label, .. } => {
                let switch = named(element("input", "switch skin-100"), Name::Widget(id)).with("type", "checkbox");
                self.setting(label, switch, SWITCH_WIDTH, width)
            }
            Kind::Input { label, lines, is_secret, longest, .. } => self.input(id, label, *lines, *is_secret, *longest, width),
            Kind::Slider { label, value, step, .. } => self.slider(id, label, *value, *step, width),
            Kind::Choice { label, options, .. } => {
                let menu = named(element("select", "menu skin-100"), Name::Widget(id));
                let menu = menu.holding(options.iter().map(|option| element("option", "").saying(option)));
                self.setting(label, menu, MENU_WIDTH, width)
            }
            Kind::Radio { label, options, .. } => self.radio(id, label, options),
            Kind::Color { label, value } => {
                let color = format!("position: absolute; width: 44px; height: 22px; --color: #{:06x}00", value.number());
                let swatch = shape("swatch", "skin-3", "4", "0xff777777", "1").with("style", color);
                let swatch = named(element("ui-region", "swatch"), Name::Widget(id)).holding([swatch]);
                self.setting(label, swatch, SWATCH_WIDTH, width)
            }
            Kind::Progress { label, part } => self.progress(id, label, *part, width),
            Kind::Image(image) => {
                let size = (self.picture)(image.file()).unwrap_or_default();
                self.picture(widget, (size.0.min(width), size.1), width)
            }
            Kind::Avatar { is_head, .. } => self.picture(widget, avatar_size(*is_head), width),
            Kind::Furni { .. } | Kind::Badge { .. } => self.picture(widget, (ICON, ICON), width),
            Kind::Row(_) | Kind::Column(_) if widget.is_whole => self.whole(widget, width),
            Kind::Row(inside) | Kind::Column(inside) => self.held(inside, &widget.kind, width),
            Kind::Grid { columns, cells } => self.grid(*columns, cells, width),
            Kind::List { height, rows } => {
                let inside = self.all(rows, width - LIST_BAR);
                self.list(Name::Rows(id).to_string(), (width, *height as i32), inside)
            }
            Kind::Group { title, inside } => {
                let inside = element("ui-border", "box skin-15").holding(self.all(inside, width - BOX_PADDING));
                let title = (!title.is_empty()).then(|| section(title));
                element("div", "tight").holding(title.into_iter().chain([inside]))
            }
            Kind::Tabs { heads, chosen, body } => {
                let mut lines = self.strip(id, heads, *chosen, width);
                lines.extend(self.all(body, width));
                element("div", "stack").holding(lines)
            }
            Kind::View { .. } => sized(named(element("div", ""), Name::View(id)), (self.view)(id).unwrap_or_default()),
        };
        if !widget.tip.is_empty() {
            drawn = drawn.with("title", widget.tip.as_str());
        }
        drawn
    }

    /// The widgets one below another, without a frame around them.
    pub fn body(&mut self, widgets: &[Widget], width: i32) -> Vec<Element> {
        let body = wide(element("div", "stack").with("id", BODY), width);
        let body = body.holding(self.all(widgets, width)).with("theme", "classic").with("params", "");
        vec![body, style(STYLE)]
    }

    /// The widgets in a box with a title, for the panels beside the room.
    pub fn card(&mut self, title: &str, widgets: &[Widget], width: i32) -> Vec<Element> {
        let inside = self.all(widgets, width - CARD_PADDING);
        let inside = element("div", "stack").with("id", BODY).holding(inside);
        let card = wide(element("ui-border", "card skin-1"), width).with("id", FRAME);
        let head = element("div", "tight").holding([element("span", "heading skin-3 weight-bold").saying(title), element("div", "rule")]);
        let mut card = card.holding([head, inside]).with("theme", "classic");
        darken(&mut card);
        vec![card, style(STYLE), style(CARD_STYLE)]
    }

    /// A window around the widgets, with the icon of its plugin in the title. With a height, what does not fit scrolls.
    pub fn window(&mut self, title: &str, size: (i32, Option<i32>), widgets: &[Widget]) -> Vec<Element> {
        let owner = element("canvas", "owner").with("id", OWNER).with("params", "");
        self.framed(title, size, widgets, vec![element("ui-border", "plate skin-15"), owner])
    }

    /// A question of a plugin. It needs no icon: its title is the name of the plugin.
    pub fn question(&mut self, title: &str, width: i32, widgets: &[Widget]) -> Vec<Element> {
        self.framed(title, (width, None), widgets, Vec::new())
    }

    fn framed(&mut self, title: &str, (width, height): (i32, Option<i32>), widgets: &[Widget], mark: Vec<Element>) -> Vec<Element> {
        let frame = element("ui-window", "skin-3").with("id", FRAME).with("theme", "classic").with("title", title).with("draggable", "");
        let room = width - FRAME_PADDING;
        let inside = match (widgets, height) {
            ([Widget { id, kind: Kind::Tabs { heads, chosen, body }, .. }], _) => {
                self.tabbed(widgets, &Tabs { id: *id, heads, chosen: *chosen, body }, room, height)
            }
            (_, Some(height)) => {
                let inside = self.all(widgets, room - LIST_BAR);
                vec![self.list(scroll_name(widgets), (room, height), inside)]
            }
            (_, None) => self.all(widgets, room),
        };
        let frame = frame.holding([element("main", "room").with("id", BODY).holding(inside)].into_iter().chain(mark));
        let mut own = String::from(STYLE);
        let _ = write!(own, "#{FRAME} {{ width: {width}px; --color: #418db0ff; }}");
        vec![frame, style(&own)]
    }
}

/// What scrolls in a window. When the window has only tabs, each one scrolls on its own.
pub fn scroll_name(widgets: &[Widget]) -> String {
    match widgets {
        [Widget { kind: Kind::Tabs { chosen, .. }, .. }] => format!("{SCROLL}_{chosen}"),
        _ => SCROLL.to_owned(),
    }
}
