use std::fmt::Write;

use markup::html::Element;
use plugins::ui::{ButtonLook, Kind, TextLook, Widget};

use super::elements::{element, name_of, named, section, shape, sized, style, wide};
use super::letters::{Ground, darken};
use super::measures::{ARROWS_WIDTH, LEAST_LABEL, MENU_WIDTH, Measures, PageShape, SLIDER_WIDTH, SWITCH_WIDTH, is_flexible};
use super::names::Name;
use super::avatars::sized_avatar;
use super::pictures::{FACE, FURNI_VIEW, ICON, avatar_size};
use super::shares::{Asked, columns as columns_of, shares};
use super::slot::{SLOT, SLOT_GAP};
use super::styled::put_on;
use super::style::{
    BOX_PADDING, BUTTON_PADDING, CARD_LINE_HEIGHT, CARD_PADDING, CARD_STYLE, FRAME_PADDING, GAP, LINE_HEIGHT, ROW_PADDING, STYLE, WHOLE_PADDING,
};
use super::header::{TOP_GAP, first_tabs, only_tabs, open_tab, split};
use crate::widgets::slider;

pub const FRAME: &str = "plugin_window";
pub const USUAL_FRAME: u32 = 0x41_8D_B0;
pub const BODY: &str = "plugin_body";
pub const SCROLL: &str = "plugin_scroll";
pub const ROWS: &str = "plugin_rows";
pub const OWNER: &str = "plugin_owner";

const SWATCH_WIDTH: i32 = 44;
const FIELD_WIDTH: i32 = 190;
const LONGEST_NUMBER: u32 = 16;
const HOLE_PADDING: i32 = 3;
pub const MORE: usize = 0;
const LESS: usize = 1;
const LONG_INPUT_LABEL: i32 = 130;
const QUIET: i32 = 18;
pub const QUIET_EDGES: i32 = 8;
pub const PEN: (i32, i32) = (17, 18);
const LEAST_LIST: i32 = 40;

struct InputLook {
    lines: u32,
    is_secret: bool,
    longest: u32,
    has_arrows: bool,
}

fn arrow(id: u32, by: usize) -> Element {
    let dot = |(across, down): (i32, i32)| {
        let down = if by == LESS { 2 - down } else { down };
        element("div", "dot-ink").with("tags", "#icon").with("style", format!("left: {across}px; top: {down}px"))
    };
    let tip = element("div", "tip-of-it").holding([(2, 0), (1, 1), (3, 1), (0, 2), (4, 2)].map(dot));
    let ground = element("div", "arrow-ground").with("tags", "#bg");
    let region = element("ui-region", "arrow dynamic-brightness-and-shadow-under");
    named(region, Name::Option(id, by as u32)).holding([ground, tip])
}

fn arrows(id: u32) -> Element {
    let both = element("div", "arrows").holding([arrow(id, MORE), element("div", "between"), arrow(id, LESS)]);
    element("div", "side").holding([element("div", "wall"), both])
}

fn amount(value: f64, step: f64) -> String {
    if step >= 1.0 && value.fract() == 0.0 { format!("{value:.0}") } else { format!("{value:.2}") }
}

fn quiet_field(id: u32, longest: u32, is_secret: bool, width: i32) -> Element {
    let edges = [line_at("quiet-across", (width, QUIET - 2)), line_at("quiet-down", (width - 2, QUIET)), line_at("quiet-ground", (width - 2, QUIET - 2))];
    let shown = element("div", "quiet-box").holding(edges);
    let write = named(element("input", "write quiet-write"), Name::Field(id)).with("max_chars", longest.to_string());
    let write = if is_secret { write.with("type", "password") } else { write };
    let write = sized(write, (width - PEN.0 - QUIET_EDGES, CARD_LINE_HEIGHT + 2));
    let pen = element("img", "quiet-pen").with("src", "common_small_pen").with("params", "").with("style", format!("left: {}px; width: {}px; height: {}px", width - PEN.0 - 2, PEN.0, PEN.1));
    let field = element("ui-region", "quiet").with("style", format!("width: {width}px"));
    named(field, Name::Widget(id)).holding([shown, write, pen])
}

fn line_at(class: &str, size: (i32, i32)) -> Element {
    sized(element("div", class), size)
}

impl Measures<'_> {
    pub(super) fn setting(&self, label: &str, control: Element, taken: i32, width: i32) -> Element {
        let has_room = label.is_empty() || width - ROW_PADDING - taken - 8 >= LEAST_LABEL;
        if has_room {
            return element("ui-border", "setting skin-15").holding([name_of(label), control]);
        }
        let label = element("p", "name skin-3 weight-bold wrap").saying(label);
        element("ui-border", "tall skin-15").holding([label, element("div", "line").holding([control])])
    }

    fn touchable(&self, element: Element, id: u32) -> Element {
        if self.is_part { element } else { named(element, Name::Widget(id)) }
    }

    fn text(&mut self, widget: &Widget, text: &str, look: &TextLook, is_italic: bool) -> Element {
        let mut class = String::from(if look.is_small { "note skin-3 wrap" } else { "words skin-3 wrap" });
        if look.is_bold {
            class.push_str(" weight-bold");
        }
        let words = self.touchable(element("p", &class), widget.id).with("params", "");
        let words = if widget.is_centred { words.with("auto_size", "center") } else { words };
        let color = look.color.map(|color| format!("color: #{:06x}", color.number()));
        let style: Vec<String> = color.into_iter().chain(is_italic.then(|| "font-style: italic".to_owned())).collect();
        let words = if style.is_empty() { words } else { words.with("style", style.join("; ")) };
        words.saying(text)
    }

    pub(super) fn button(&mut self, id: u32, label: &str, width: i32) -> Element {
        let label = self.shortened(label, "13", width - BUTTON_PADDING);
        let room = self.button_width(&label).max(70).min(width);
        let push = named(element("button", "push skin-3 button-shiny-regular"), Name::Widget(id));
        push.with("style", format!("width: {room}px{}", self.card_dye())).saying(&label)
    }

    fn input(&mut self, id: u32, label: &str, look: InputLook, width: i32) -> Element {
        let InputLook { lines, is_secret, longest, has_arrows } = look;
        let inner = width - ROW_PADDING;
        let is_beside = lines == 1 && self.width_of(label, "12", true) <= LONG_INPUT_LABEL && inner >= FIELD_WIDTH + LONG_INPUT_LABEL;
        let room = if is_beside { FIELD_WIDTH } else { inner };
        let is_alone = label.is_empty() && lines == 1;
        if self.is_bare && is_alone && !has_arrows {
            return quiet_field(id, longest, is_secret, width);
        }
        let room = if is_alone { width } else { room };
        let is_dark = self.ground == Ground::Card;
        let height = lines.min(20) as i32 * if is_dark { CARD_LINE_HEIGHT } else { LINE_HEIGHT } + 2;
        let class = match (is_dark, lines > 1) {
            (true, false) => "write",
            (true, true) => "write wrap",
            (false, false) => "write skin-3",
            (false, true) => "write skin-3 wrap",
        };
        let mut write = sized(named(element("input", class), Name::Field(id)), (room - 8 - if has_arrows { ARROWS_WIDTH } else { 0 }, height));
        if is_secret {
            write = write.with("type", "password");
        }
        if lines > 1 {
            write = write.with("multiline", "true");
        }
        if longest > 0 {
            write = write.with("max_chars", longest.to_string());
        }
        let field = if is_dark {
            let inner = height + HOLE_PADDING;
            let hole = element("div", "hole").holding([element("div", "written").holding([write])]);
            let hole = hole.holding(has_arrows.then(|| arrows(id))).with("style", format!("height: {inner}px"));
            let line = |class, (width, height)| sized(element("div", class), (width, height));
            let lines = [line("across", (room, inner)), line("down", (room - 2, inner + 2))];
            wide(element("div", "edge"), room).holding(lines).holding([hole])
        } else {
            let arrows = has_arrows.then(|| arrows(id));
            let class = if is_alone { "field skin-4" } else { "field skin-3" };
            wide(element("ui-border", class), room).holding([element("div", "hole").holding([write]).holding(arrows)])
        };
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
        let edge = format!("0xff{:06x}", self.accent.edge());
        let parts = [
            shape(slider::TRACK, "track skin-3", "5", "0xff777777", "1"),
            shape(slider::FILL, "filled skin-3", "5", &edge, "1"),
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
        let edge = format!("0xff{:06x}", self.accent.edge());
        let fill = shape("bar_fill", "bar skin-3", "5", &edge, "1").with("style", style(&format!("#{:06x}00", self.accent.face()), filled));
        let bar = sized(element("div", ""), (full, 14)).holding([Some(track), (filled > 6).then_some(fill)].into_iter().flatten());
        let words = [name_of(label), element("span", "amount skin-3 weight-bold").saying(format!("{:.0} %", part * 100.0))];
        named(element("ui-border", "tall skin-15"), Name::Widget(id)).holding([element("div", "line").holding(words), bar])
    }

    pub(super) fn row(&mut self, widgets: &[Widget], width: i32) -> Element {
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
                .map(|(widget, least)| Asked { least: *least, wanted: self.wanted(widget), can_grow: widget.is_centred || (is_flexible(&widget.kind) && !self.is_bare_switch(&widget.kind)) })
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
        let is_of_slots = cells.iter().all(|cell| matches!(cell.kind, Kind::Slot(_)));
        let (least, gap) = if is_of_slots { (SLOT, SLOT_GAP) } else { (ICON, GAP) };
        let columns = (columns as i32).clamp(1, ((width + gap) / (least + gap)).max(1));
        let count = columns as usize;
        let rooms = if is_of_slots {
            vec![SLOT; count]
        } else {
            let needs: Vec<i32> = (0..count).map(|at| self.need_of(cells.iter().skip(at).step_by(count))).collect();
            columns_of(&needs, width - gap * (columns - 1))
        };
        let apart = format!("gap: {gap}px");
        let mut lines = Vec::new();
        for line in cells.chunks(count) {
            let cells = line.iter().zip(&rooms);
            let line: Vec<Element> = cells.map(|(cell, &room)| wide(element("div", ""), room).holding([self.widget(cell, room)])).collect();
            lines.push(element("div", "cells").with("style", &*apart).holding(line));
        }
        element("div", "stack").with("style", apart).holding(lines)
    }

    pub fn all(&mut self, widgets: &[Widget], width: i32) -> Vec<Element> {
        widgets.iter().map(|widget| self.widget(widget, width)).collect()
    }

    pub fn list(&mut self, name: String, (width, height): (i32, i32), inside: Vec<Element>) -> Element {
        self.scrolled(name, (width, height.max(LEAST_LIST)), inside)
    }

    fn picture(&self, widget: &Widget, size: (i32, i32), width: i32) -> Element {
        let around = if self.is_part { "div" } else { "ui-region" };
        let region = sized(self.touchable(element(around, ""), widget.id), size);
        let region = if widget.is_whole { region } else { region.with("interactive_cursor_disabled", "true") };
        let region = region.holding([sized(named(element("canvas", ""), Name::Picture(widget.id)), size).with("params", "")]);
        let before = (width - size.0) / 2;
        if !widget.is_centred || before <= 0 {
            return region;
        }
        let line = element("div", "").with("style", format!("width: {width}px; padding: 0px 0px 0px {before}px"));
        line.holding([region])
    }

    fn take_room_below(&mut self) -> i32 {
        std::mem::take(&mut self.room_below)
    }

    fn canvas(&self, id: u32, size: (i32, i32), width: i32) -> Element {
        let picture = sized(named(element("canvas", ""), Name::Picture(id)), size).with("params", "");
        sized(named(element("ui-region", ""), Name::Widget(id)), (size.0.min(width), size.1))
            .with("interactive_cursor_disabled", "true")
            .holding([picture])
    }

    fn whole(&mut self, widget: &Widget, width: i32) -> Element {
        let was_part = std::mem::replace(&mut self.is_part, true);
        let padding = if self.is_bare { 0 } else { WHOLE_PADDING };
        let inside = self.held(widget.kind.inside(), &widget.kind, width - padding);
        self.is_part = was_part;
        if self.is_bare {
            return wide(self.touchable(element("ui-region", "whole-area"), widget.id), width).holding([inside]);
        }
        let region = wide(self.touchable(element("ui-region", "whole-area"), widget.id), width);
        if self.is_styled(widget) {
            let place = format!("width: {width}px; padding: 4px {}px", WHOLE_PADDING / 2);
            return region.holding([element("div", "").with("style", place).holding([inside])]);
        }
        region.holding([wide(element("ui-border", "whole skin-15"), width).holding([inside])])
    }

    fn held(&mut self, inside: &[Widget], kind: &Kind, width: i32) -> Element {
        if matches!(kind, Kind::Row(_)) { self.row(inside, width) } else { element("div", "tight").holding(self.all(inside, width)) }
    }

    pub(super) fn widget(&mut self, widget: &Widget, width: i32) -> Element {
        let id = widget.id;
        let mut drawn = match &widget.kind {
            Kind::Text { text, look } => self.text(widget, text, look, false),
            Kind::ItalicText { text, look } => self.text(widget, text, look, true),
            Kind::Title(title) => section(title),
            Kind::Separator => element("div", "section").holding([element("div", "rule")]),
            Kind::Space(pixels) => sized(element("div", ""), (*pixels as i32, *pixels as i32)),
            Kind::Button { label, .. } if self.is_styled(widget) => self.styled_button(widget, label, &ButtonLook::default(), width),
            Kind::DressedButton { label, look, .. } if self.is_styled(widget) => self.styled_button(widget, label, look, width),
            Kind::Button { label, .. } => self.button(id, label, width),
            Kind::DressedButton { label, look, .. } => self.dressed_button(widget, label, look, width),
            Kind::Item { look, controls } => self.item(widget, look, controls, width),
            Kind::Sortable(rows) => self.sortable(id, rows, width),
            Kind::Table(look) => self.table(id, look, width),
            Kind::Noted { look, inside } => self.noted(look, inside, width),
            Kind::Alert { tone, text, button } => self.alert(widget, (*tone, text, button), width),
            Kind::Fold { title, is_open, inside } => self.fold(id, (title, *is_open), inside, width),
            Kind::Segments { label, options, chosen } => self.segments(id, label, options, (*chosen, width)),
            Kind::Link(label) => {
                let words = element("p", "link skin-3 underline").saying(label).with("params", "");
                let room = (self.width_of(label, "12", false) + 6).min(width);
                wide(named(element("ui-region", ""), Name::Widget(id)), room).holding([words.with("overflow_replace", "...")])
            }
            Kind::Toggle { label, .. } => {
                let switch = named(element("input", "switch skin-100"), Name::Widget(id)).with("type", "checkbox");
                if self.is_bare_switch(&widget.kind) { switch } else { self.setting(label, switch, SWITCH_WIDTH, width) }
            }
            Kind::Input { label, lines, is_secret, longest, .. } => {
                let look = InputLook { lines: *lines, is_secret: *is_secret, longest: *longest, has_arrows: false };
                self.input(id, label, look, width)
            },
            Kind::Number { label, step, .. } => {
                let look = InputLook { lines: 1, is_secret: false, longest: LONGEST_NUMBER, has_arrows: *step > 0.0 };
                self.input(id, label, look, width)
            }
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
            Kind::PosedAvatar { size, .. } => self.picture(widget, sized_avatar(*size), width),
            Kind::Barred { bar, inside } => {
                self.with_bar(bar, |measures| element("div", "tight").holding(measures.all(inside, width)))
            }
            Kind::Across(inside) => self.across(Name::Rows(id).to_string(), inside, width),
            Kind::Box { look, inside } => self.boxed(widget, look, inside, width),
            Kind::Face { .. } => self.picture(widget, FACE, width),
            Kind::FurniView { .. } => self.picture(widget, FURNI_VIEW, width),
            Kind::Slot(look) => self.slot(id, look),
            Kind::Canvas(look) => {
                let size = (look.width as i32, look.height as i32);
                let size = if look.is_stretched { (width, size.1 + self.take_room_below()) } else { size };
                self.canvas(id, size, width)
            }
            Kind::Furni { .. } | Kind::Badge { .. } => self.picture(widget, (ICON, ICON), width),
            Kind::Row(_) | Kind::Column(_) | Kind::Group { .. } if widget.is_whole => self.whole(widget, width),
            Kind::Row(inside) | Kind::Column(inside) => self.held(inside, &widget.kind, width),
            Kind::Grid { columns, cells } => self.grid(*columns, cells, width),
            Kind::List { height, rows } | Kind::ListFromBottom { height, rows } => {
                let inside = self.all(rows, width - self.bar_room());
                self.list(Name::Rows(id).to_string(), (width, *height as i32), inside)
            }
            Kind::ListFill { height, rows, .. } => {
                let inside = self.all(rows, width - self.bar_room());
                let height = *height as i32 + self.take_room_below();
                self.list(Name::Rows(id).to_string(), (width, height), inside)
            }
            Kind::Header { title, inside, .. } => {
                let title = (!title.is_empty()).then(|| section(title));
                element("div", "tight").holding(title.into_iter().chain(self.all(inside, width)))
            }
            Kind::Group { title, inside } => {
                let inside = element("ui-border", "box skin-15").holding(self.all(inside, width - BOX_PADDING));
                let title = (!title.is_empty()).then(|| section(title));
                element("div", "tight").holding(title.into_iter().chain([inside]))
            }
            Kind::RightClick | Kind::Frame(_) | Kind::Accent(_) | Kind::Scrollbar(_) | Kind::TabStyle(_) | Kind::Fade(_) | Kind::Key(_) => element("div", ""),
            Kind::Rich(pieces) => self.rich(widget, pieces, width),
            Kind::Code(text) => self.code(id, text, width),
            Kind::Garments { height, .. } | Kind::GarmentColors { height, .. } => self.clothes(id, (width, *height as i32)),
            Kind::Submits(inside) | Kind::Styled { inside, .. } => element("div", "tight").holding(self.all(inside, width)),
            Kind::Popup(inside) => element("ui-border", "box skin-15").holding(self.all(inside, width - BOX_PADDING)),
            Kind::Tabs { heads, chosen, body } => {
                let mut lines = self.strip(id, heads, *chosen, width);
                lines.extend(self.all(body, width));
                element("div", "stack").holding(lines)
            }
            Kind::View { .. } => {
                let PageShape { size, is_wide, is_high } = (self.view)(id).unwrap_or_default();
                let below = if is_high { self.take_room_below() } else { 0 };
                sized(named(element("div", ""), Name::View(id)), (if is_wide { width } else { size.0 }, size.1 + below))
            }
        };
        if let Some(paint) = self.paint_of(widget) {
            put_on(&mut drawn, &paint);
        }
        if !widget.tip.is_empty() {
            drawn = drawn.with("title", widget.tip.as_str());
        }
        if self.held.contains(&id) {
            let around = named(element("ui-region", "tight"), Name::Held(id)).with("interactive_cursor_disabled", "true");
            return around.holding([drawn]);
        }
        drawn
    }

    pub fn body(&mut self, widgets: &[Widget], width: i32) -> Vec<Element> {
        let body = wide(element("div", "stack").with("id", BODY), width);
        let body = body.holding(self.all(widgets, width)).with("theme", "classic").with("params", "");
        vec![body, style(STYLE)]
    }

    pub fn card(&mut self, title: &str, widgets: &[Widget], width: i32) -> Vec<Element> {
        let inside = self.all(widgets, width - CARD_PADDING);
        let inside = element("div", "stack").with("id", BODY).holding(inside);
        let card = wide(element("ui-border", "card skin-1"), width).with("id", FRAME);
        let head = element("div", "tight").holding([element("span", "heading skin-3 weight-bold").saying(title), element("div", "rule")]);
        let mut card = card.holding([head, inside]).with("theme", "classic");
        darken(&mut card);
        vec![card, style(STYLE), style(CARD_STYLE)]
    }

    pub fn inlay(&mut self, title: &str, widgets: &[Widget], width: i32) -> Vec<Element> {
        let inside = element("div", "stack").with("id", BODY).holding(self.all(widgets, width));
        let head = element("span", "heading skin-3 weight-bold").saying(title);
        let mut inlay = wide(element("div", "stack").with("id", FRAME), width).holding([head, inside]);
        inlay = inlay.with("theme", "classic").with("params", "");
        darken(&mut inlay);
        vec![inlay, style(STYLE), style(CARD_STYLE)]
    }

    pub fn section(&mut self, title: &str, widgets: &[Widget], (width, height): (i32, Option<i32>)) -> Vec<Element> {
        let owner = element("canvas", "badge").with("id", OWNER).with("params", "");
        let words = element("span", "heading skin-3 weight-bold").saying(title);
        let head = element("div", "section").holding([owner, words, element("div", "rule")]);
        let room = width - BOX_PADDING;
        let inside = match height {
            Some(height) => {
                let inside = self.all(widgets, room - self.bar_room());
                vec![self.list(scroll_name(widgets), (room, height), inside)]
            }
            None => self.all(widgets, room),
        };
        let inside = element("div", "stack").with("id", BODY).holding(inside);
        let section = wide(element("ui-border", "box skin-15").with("id", FRAME), width).holding([head, inside]);
        vec![section.with("theme", "classic").with("params", ""), style(STYLE)]
    }

    pub fn window(&mut self, (title, color): (&str, u32), size: (i32, Option<i32>), widgets: &[Widget]) -> Vec<Element> {
        let owner = element("canvas", "owner").with("id", OWNER).with("params", "");
        self.framed((title, color), size, widgets, vec![element("ui-border", "plate skin-15"), owner])
    }

    pub fn question(&mut self, title: &str, width: i32, widgets: &[Widget]) -> Vec<Element> {
        self.framed((title, USUAL_FRAME), (width, None), widgets, Vec::new())
    }

    fn framed(&mut self, (title, color): (&str, u32), (width, height): (i32, Option<i32>), widgets: &[Widget], mark: Vec<Element>) -> Vec<Element> {
        let mut own = String::from(STYLE);
        let frame = element("ui-window", "skin-3").with("id", FRAME).with("theme", "classic").with("title", title).with("draggable", "");
        let room = width - FRAME_PADDING;
        if let (Some(header), below) = split(widgets) {
            let (tabs, after) = first_tabs(below).map_or((None, below), |(tabs, after)| (Some(tabs), after));
            let taken = header.height(tabs.is_some());
            let height = height.map(|height| (height - taken).max(LEAST_LIST));
            let inside = self.under_header((tabs.as_ref().map_or(&[], |tabs| tabs.body), after), (room, height), scroll_name(widgets));
            let band = self.header(&header, tabs.as_ref(), width);
            let space = element("div", "").with("style", format!("height: {}px", taken - TOP_GAP));
            let main = element("main", "room").with("id", BODY).holding(std::iter::once(space).chain(inside));
            let _ = write!(own, "#{FRAME} {{ width: {width}px; --color: #{color:06x}ff; }}");
            return vec![frame.holding([main, band].into_iter().chain(mark)), style(&own)];
        }
        let inside = match (only_tabs(widgets), height) {
            (Some(tabs), _) => self.tabbed(widgets, &tabs, room, height),
            (_, Some(height)) => {
                let inside = self.all(widgets, room - self.bar_room());
                vec![self.list(scroll_name(widgets), (room, height), inside)]
            }
            (_, None) => self.all(widgets, room),
        };
        let frame = frame.holding([element("main", "room").with("id", BODY).holding(inside)].into_iter().chain(mark));
        let _ = write!(own, "#{FRAME} {{ width: {width}px; --color: #{color:06x}ff; }}");
        vec![frame, style(&own)]
    }
}

pub fn scroll_name(widgets: &[Widget]) -> String {
    open_tab(widgets).map_or_else(|| SCROLL.to_owned(), |open| format!("{SCROLL}_{open}"))
}
