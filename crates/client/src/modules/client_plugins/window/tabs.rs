use markup::html::Element;
use plugins::ui::{TabHead, Widget};

use super::elements::{element, named, shape, sized, wide};
use super::markup::scroll_name;
use super::measures::Measures;
use super::names::Name;
use super::style::{GAP, LIST_BAR, TAB_PADDING};

const LINE: i32 = 28;
const SPACE: i32 = 4;
const ICON: i32 = 20;
const ICON_ROOM: i32 = ICON + SPACE;

/// The list of the tabs beside the page, when they do not all fit.
pub const ASIDE_LIST: &str = "plugin_tabs";
const ASIDE_LINE: i32 = 32;
const ASIDE_PADDING: i32 = 6;
const ASIDE_WIDTH: (i32, i32) = (104, 176);
const LEAST_PAGE: i32 = 280;

/// The tabs that are all a window has.
pub struct Tabs<'a> {
    pub id: u32,
    pub heads: &'a [TabHead],
    pub chosen: u32,
    pub body: &'a [Widget],
}

fn room_of(head: &TabHead) -> i32 {
    if head.icon.is_some() { ICON_ROOM } else { 0 }
}

fn placed(left: i32, top: i32, (width, height): (i32, i32), more: &str) -> String {
    format!("position: absolute; left: {left}px; top: {top}px; width: {width}px; height: {height}px; {more}")
}

impl Measures<'_> {
    fn icon(&self, id: u32, index: usize, head: &TabHead, (left, line): (i32, i32)) -> Option<Element> {
        let (width, height) = (self.picture)(head.icon.as_ref()?.file()).map(|(width, height)| (width.min(ICON), height.min(ICON)))?;
        let canvas = named(element("canvas", ""), Name::TabIcon(id, index as u32));
        let at = placed(left + (ICON - width) / 2, (line - height) / 2, (width, height), "");
        Some(canvas.with("params", "").with("style", at))
    }

    fn widest(&mut self, heads: &[TabHead]) -> i32 {
        heads.iter().map(|head| self.width_of(&head.title, "12", true) + room_of(head)).max().unwrap_or_default() + TAB_PADDING
    }

    fn columns(&mut self, heads: &[TabHead], width: i32) -> usize {
        let widest = self.widest(heads);
        (1..=heads.len()).rev().find(|&count| (width + SPACE) / count as i32 - SPACE >= widest).unwrap_or(1)
    }

    fn region(&self, id: u32, index: usize, head: &TabHead, said: &str, size: (i32, i32)) -> Element {
        let region = sized(named(element("ui-region", ""), Name::Option(id, index as u32)), size);
        let tip = if head.tip.is_empty() && said != head.title { &head.title } else { &head.tip };
        if tip.is_empty() { region } else { region.with("title", tip.as_str()) }
    }

    /// The tabs in as many lines as they need.
    pub fn strip(&mut self, id: u32, heads: &[TabHead], chosen: u32, width: i32) -> Vec<Element> {
        let columns = self.columns(heads, width);
        let room = (width + SPACE) / columns as i32 - SPACE;
        let mut tabs = heads.iter().enumerate().map(|(index, head)| {
            let is_chosen = index as u32 == chosen;
            let face = if is_chosen {
                let face = element("button", "skin-3 button-shiny-regular").with("name", "tab_chosen").with("params", "");
                face.with("style", placed(0, 0, (room, LINE), "--color: #418db000"))
            } else {
                let face = shape("tab_other", "skin-3", "4", "0xffb7b7b7", "2");
                face.with("style", placed(1, 1, (room - 2, LINE - 2), "--color: #dddcdc00"))
            };
            let color = if is_chosen { "color: #ffffff" } else { "color: #444444" };
            let taken = room_of(head);
            let said = self.shortened(&head.title, "12", room - taken - TAB_PADDING / 2);
            let words = element("span", "tab-words skin-3 weight-bold").with("params", "");
            let words = words.with("style", placed(4 + taken, 5, (room - 8 - taken, 18), color));
            let words = words.with("auto_size", "center").saying(&said);
            let region = self.region(id, index, head, &said, (room, LINE));
            region.holding([Some(face), self.icon(id, index, head, (5, LINE)), Some(words)].into_iter().flatten())
        });
        let mut lines = Vec::new();
        loop {
            let line: Vec<Element> = tabs.by_ref().take(columns).collect();
            if line.is_empty() {
                return lines;
            }
            lines.push(element("div", "tabs").holding(line));
        }
    }

    /// How wide the column of the tabs is, when it is better than a strip: they do not fit in one line and the page has room.
    fn aside(&mut self, heads: &[TabHead], width: i32) -> Option<i32> {
        let column = (self.widest(heads) + 2 * ASIDE_PADDING).clamp(ASIDE_WIDTH.0, ASIDE_WIDTH.1);
        let is_aside = self.columns(heads, width) < heads.len() && width - column - GAP >= LEAST_PAGE;
        is_aside.then_some(column)
    }

    fn column(&mut self, tabs: &Tabs, width: i32, height: Option<i32>) -> Element {
        let whole = tabs.heads.len() as i32 * ASIDE_LINE + 2 * ASIDE_PADDING;
        let is_scrolled = height.is_some_and(|height| height < whole);
        let room = width - 2 * ASIDE_PADDING - if is_scrolled { LIST_BAR } else { 0 };
        let mut lines = Vec::with_capacity(tabs.heads.len());
        for (index, head) in tabs.heads.iter().enumerate() {
            let left = 8 + room_of(head);
            let said = self.shortened(&head.title, "12", room - left - 6);
            let face = (index as u32 == tabs.chosen).then(|| {
                let face = element("ui-border", "skin-15").with("name", "tab_chosen").with("params", "");
                face.with("style", placed(0, 0, (room, ASIDE_LINE), "--color: #c3d8df00"))
            });
            let words = element("span", "tab-words skin-3 weight-bold").with("params", "");
            let words = words.with("style", placed(left, 7, (room - left, 18), "color: #000000")).saying(&said);
            let region = self.region(tabs.id, index, head, &said, (room, ASIDE_LINE));
            lines.push(region.holding([face, self.icon(tabs.id, index, head, (6, ASIDE_LINE)), Some(words)].into_iter().flatten()));
        }
        let column = element("ui-border", "aside skin-15");
        match height {
            Some(height) if is_scrolled => {
                let size = (width - 2 * ASIDE_PADDING, height - 2 * ASIDE_PADDING);
                sized(column, (width, height)).holding([self.list(ASIDE_LIST.to_owned(), size, lines)])
            }
            Some(height) => sized(column, (width, height)).holding(lines),
            None => wide(column, width).holding(lines),
        }
    }

    /// The inside of a window that has only tabs. They stay in their place while the page scrolls.
    pub fn tabbed(&mut self, widgets: &[Widget], tabs: &Tabs, width: i32, height: Option<i32>) -> Vec<Element> {
        if let Some(column) = self.aside(tabs.heads, width) {
            let page = width - column - GAP;
            let aside = self.column(tabs, column, height);
            let page = match height {
                Some(height) => {
                    let inside = self.all(tabs.body, page - LIST_BAR);
                    self.list(scroll_name(widgets), (page, height), inside)
                }
                None => wide(element("div", "stack"), page).holding(self.all(tabs.body, page)),
            };
            return vec![element("div", "cells").holding([aside, page])];
        }
        let mut inside = self.strip(tabs.id, tabs.heads, tabs.chosen, width);
        match height {
            Some(height) => {
                let height = height - inside.len() as i32 * (LINE + GAP);
                let rows = self.all(tabs.body, width - LIST_BAR);
                inside.push(self.list(scroll_name(widgets), (width, height), rows));
            }
            None => inside.extend(self.all(tabs.body, width)),
        }
        inside
    }
}
