use assets::gamedata::Variables;
use proto::messages::{GroupSection, ListedGroup};
use ui::layout::Node;
use ui::window::Window;

use super::row::{self, ACTIONS, ROW_PREFIX};
use super::texts::{text, text_with};
use crate::host::{Ctx, Frame};
use crate::imaging::badge_slots::BadgeSlots;
use crate::windows::dialog::{Caret, Dialog, named, show_input};
use crate::windows::{WindowPainter, autosize, disable_section, lists};

const VIEW: &str = "groups_overview";
const LIST: &str = "groups_list";
const LIST_CONTAINER: &str = "list_container";
const NAVIGATION: &str = "navigation_";
const SELECTION: &str = "selection";
const LABEL: &str = "label";
const CREATE: &str = "create_group";
const CREATE_BACKGROUND: &str = "create_group_background";
const STATUS: &str = "status_text";
const INPUT: &str = "search_input";
const PLACEHOLDER: &str = "search_placeholder";
const SEARCH_BORDER: &str = "search_border";
const PREVIOUS: &str = "previous_page";
const NEXT: &str = "next_page";
const REJECT_ALL: &str = "reject_all";
const CHOSEN_COLOR: u32 = 0x37_7F_99;
const HOVERED_COLOR: u32 = 0xDC_E9_ED;
const IDLE_COLOR: u32 = 0xF6_F6_F0;
const CHOSEN_TEXT: &str = "0xffffff";
const IDLE_TEXT: &str = "0x45463e";
const SEARCH_WIDTH: i32 = 498;
const SEARCH_WIDTH_BESIDE_REJECT: i32 = 392;
const SPARE_WIDTH: i32 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Close,
    Settings,
    RejectAll,
    Create,
    Previous,
    Next,
    Search,
    Section(GroupSection),
    Open(usize),
    HomeRoom(usize),
    Accept(usize),
    Reject(usize),
}

fn section_at(path: &[String]) -> Option<GroupSection> {
    path.iter().find_map(|part| GroupSection::from_wire(part.strip_prefix(NAVIGATION)?.parse().ok()?))
}

pub fn classify(path: &[String]) -> Option<Click> {
    if let Some(section) = section_at(path) {
        return Some(Click::Section(section));
    }
    if let Some(index) = path.iter().find_map(|part| part.strip_prefix(ROW_PREFIX)?.parse().ok()) {
        return path.iter().rev().find_map(|part| {
            Some(match part.as_str() {
                "open_group" | "details" => Click::Open(index),
                "home_room_link" => Click::HomeRoom(index),
                "accept" => Click::Accept(index),
                "reject" => Click::Reject(index),
                _ => return None,
            })
        });
    }
    path.iter().rev().find_map(|part| {
        Some(match part.as_str() {
            "header_button_close" => Click::Close,
            "settings" => Click::Settings,
            REJECT_ALL => Click::RejectAll,
            CREATE => Click::Create,
            PREVIOUS => Click::Previous,
            NEXT => Click::Next,
            INPUT => Click::Search,
            _ => return None,
        })
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Loading,
    Failed(i32),
    Ready,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Paging {
    pub index: i32,
    pub count: i32,
    pub total: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hovered {
    Section(GroupSection),
    Create,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scroll {
    Kept,
    Top,
}

pub struct OverviewWindow {
    pub dialog: Dialog,
    template: Node,
    badges: BadgeSlots,
    section: GroupSection,
    hovered: Option<Hovered>,
    dirty: bool,
}

fn disable(window: &mut Window, name: &str, disabled: bool) {
    if let Some(node) = window.node_mut(name) {
        disable_section(node, disabled);
    }
}

fn navigation(section: GroupSection) -> String {
    format!("{NAVIGATION}{}", section.to_wire())
}

pub fn empty_text(section: GroupSection, search: &str) -> String {
    match section {
        GroupSection::Trending | GroupSection::New if !search.is_empty() => format!("groups.empty.search.{}", section.to_wire()),
        _ => "groups.empty".to_owned(),
    }
}

impl OverviewWindow {
    pub fn open(ctx: &mut Ctx) -> Option<Self> {
        let mut window = Window::new(ctx.state.instantiate(VIEW)?);
        let items = lists::items_mut(&mut window.root, LIST)?;
        let template = items.children.drain(..).next()?;
        Some(Self {
            dialog: Dialog::new(window),
            template,
            badges: BadgeSlots::default(),
            section: GroupSection::default(),
            hovered: None,
            dirty: true,
        })
    }

    pub fn is_shown(&self) -> bool {
        self.dialog.window.visible
    }

    pub fn show(&mut self, ctx: &mut Ctx) {
        self.dialog.window.visible = true;
        ctx.state.ui.activate(self.dialog.window.id());
    }

    pub fn hide(&mut self) {
        self.dialog.window.visible = false;
        self.dialog.release();
    }

    pub fn show_section(&mut self, section: GroupSection, texts: &Variables) {
        self.section = section;
        for each in GroupSection::ALL {
            self.paint_section(each);
            let chosen = each == section;
            if let Some(label) = self.dialog.window.node_at_mut(&[&navigation(each), LABEL]) {
                label.vars.insert("text_color".into(), if chosen { CHOSEN_TEXT } else { IDLE_TEXT }.into());
                label.vars.insert("bold".into(), if chosen { "true" } else { "false" }.into());
            }
        }
        let window = &mut self.dialog.window;
        window.caption("section_title", text(texts, &format!("groups.list.{}", section.to_wire())));
        window.caption("section_description", text(texts, &format!("groups.list.description.{}", section.to_wire())));
        if let Some(border) = window.node_mut(SEARCH_BORDER) {
            let height = border.rect.h;
            border.resize(if section == GroupSection::Invitations { SEARCH_WIDTH_BESIDE_REJECT } else { SEARCH_WIDTH }, height);
        }
        self.dirty = true;
    }

    fn paint_section(&mut self, section: GroupSection) {
        let color = if section == self.section {
            CHOSEN_COLOR
        } else if self.hovered == Some(Hovered::Section(section)) {
            HOVERED_COLOR
        } else {
            IDLE_COLOR
        };
        if let Some(selection) = self.dialog.window.node_at_mut(&[&navigation(section), SELECTION]) {
            selection.color = Some(color);
        }
    }

    fn paint(&mut self, hovered: Hovered) {
        match hovered {
            Hovered::Section(section) => self.paint_section(section),
            Hovered::Create => {
                let color = if self.hovered == Some(Hovered::Create) { HOVERED_COLOR } else { IDLE_COLOR };
                if let Some(background) = self.dialog.window.node_mut(CREATE_BACKGROUND) {
                    background.color = Some(color);
                }
            }
        }
    }

    pub fn hover(&mut self, ctx: &Ctx, x: i32, y: i32) {
        self.dialog.hover(x, y);
        let path = self.dialog.clicked(&ctx.state.ui, x, y).unwrap_or_default();
        let hovered = section_at(&path).map(Hovered::Section).or_else(|| named(&path, CREATE).then_some(Hovered::Create));
        if hovered == self.hovered {
            return;
        }
        let left = std::mem::replace(&mut self.hovered, hovered);
        for changed in [left, hovered].into_iter().flatten() {
            self.paint(changed);
        }
    }

    pub fn show_count(&mut self, count: i32) {
        let window = &mut self.dialog.window;
        window.show("invitation_count_badge", count > 0);
        window.caption("invitation_count", count.to_string());
        self.dirty = true;
    }

    pub fn show_reject_all(&mut self, enabled: bool) {
        let shown = self.section == GroupSection::Invitations;
        self.dialog.window.show(REJECT_ALL, shown);
        disable(&mut self.dialog.window, REJECT_ALL, !enabled);
    }

    pub fn set_rows(&mut self, entries: &[ListedGroup], scroll: Scroll, texts: &Variables) {
        self.badges.clear();
        for (index, entry) in entries.iter().enumerate() {
            self.badges.show(row::badge_name(index), &entry.group.badge_code);
        }
        let rows = entries.iter().enumerate().map(|(index, entry)| row::build(&self.template, index, entry, self.section, texts)).collect();
        if let Some(items) = lists::items_mut(&mut self.dialog.window.root, LIST) {
            items.children = rows;
            if scroll == Scroll::Top {
                items.scroll = 0;
            }
        }
        self.dirty = true;
    }

    pub fn show_actions(&mut self, is_busy: impl Fn(usize) -> bool) {
        let Some(items) = lists::items_mut(&mut self.dialog.window.root, LIST) else { return };
        for (index, row) in items.children.iter_mut().enumerate() {
            if let Some(actions) = row.find_mut(ACTIONS) {
                disable_section(actions, is_busy(index));
            }
        }
    }

    pub fn show_status(&mut self, status: Status, empty: Option<&str>, paging: Paging, texts: &Variables) {
        let window = &mut self.dialog.window;
        let loading = status == Status::Loading;
        let caption = match status {
            Status::Loading => Some(text(texts, "groups.loading")),
            Status::Failed(code) => Some(text(texts, &format!("groups.result.{code}"))),
            Status::Ready => empty.map(|key| text(texts, key)),
        };
        window.show(STATUS, caption.is_some());
        if let Some(caption) = caption {
            window.caption(STATUS, caption);
        }
        disable(window, LIST_CONTAINER, loading);
        disable(window, PREVIOUS, loading || paging.index == 0);
        disable(window, NEXT, loading || paging.index + 1 >= paging.count);
        self.dirty = true;
    }

    pub fn show_page(&mut self, paging: Paging, texts: &Variables) {
        let params =
            [("page", &*(paging.index + 1).to_string()), ("pages", &*paging.count.to_string()), ("total", &*paging.total.to_string())];
        self.dialog.window.caption("page_text", text_with(texts, "groups.page", &params));
        self.dirty = true;
    }

    pub fn show_search(&mut self, search: &str, caret: Caret) {
        show_input(&mut self.dialog.window, INPUT, search, caret);
        self.dialog.window.show(PLACEHOLDER, search.is_empty());
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if !self.is_shown() {
            return;
        }
        self.dialog.place(ctx);
        self.badges.load(ctx, &mut self.dialog.window.root);
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return };
        let window = &mut self.dialog.window;
        if std::mem::take(&mut self.dirty) {
            autosize(window, &boot.content.ui, &mut state.text);
            let spare = if lists::shows_scroll_bar(&window.root, LIST) { 0 } else { SPARE_WIDTH };
            lists::set_row_width(&mut window.root, LIST, self.template.rect.w + spare);
            window.arrange();
        }
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(window, &mut state.ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|part| (*part).to_owned()).collect()
    }

    #[test]
    fn clicks_know_their_section_and_their_row() {
        assert_eq!(classify(&path(&["groups_window", "navigation", "navigation_3"])), Some(Click::Section(GroupSection::Invitations)));
        assert_eq!(classify(&path(&["groups_window", "group_row_4", "invitation_actions", "accept"])), Some(Click::Accept(4)));
        assert_eq!(classify(&path(&["groups_window", "group_row_0", "open_group"])), Some(Click::Open(0)));
        assert_eq!(classify(&path(&["groups_window", "group_row_0"])), None);
        assert_eq!(classify(&path(&["groups_window", "section_header", "settings"])), Some(Click::Settings));
    }

    #[test]
    fn only_the_public_lists_tell_that_a_search_found_nothing() {
        assert_eq!(empty_text(GroupSection::New, "pix"), "groups.empty.search.5");
        assert_eq!(empty_text(GroupSection::New, ""), "groups.empty");
        assert_eq!(empty_text(GroupSection::All, "pix"), "groups.empty");
    }
}
