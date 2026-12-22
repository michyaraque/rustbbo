use proto::messages::{ForumData, UpdateForumSettings};
use ui::layout::Node;
use ui::skin::State as WidgetState;
use ui::window::Window;

use super::rows::{GROUP_ICON, Look};
use super::top;
use crate::imaging::badge_slots::BadgeSlots;
use crate::host::{Ctx, Frame};
use crate::windows::{WindowPainter, autosize};

const LEVELS: i32 = 4;
const ADMINS: i32 = 2;
const DISABLED_BLEND: f32 = 0.5;
const SELECTORS: [&str; 4] = ["read_selector", "post_message_selector", "post_thread_selector", "moderate_selector"];
const SEEN: [&str; 4] = ["forum.can.read.seen", "forum.can.post.seen", "forum.can.start.thread.seen", "forum.can.moderate.seen"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Close,
    Group,
    Accept,
    Level { selector: usize, level: i32 },
}

fn selector_of(path: &[String]) -> Option<(usize, usize)> {
    path.iter().enumerate().find_map(|(at, name)| Some((SELECTORS.iter().position(|selector| selector == name)?, at)))
}

pub fn classify(path: &[String]) -> Option<Click> {
    if let Some((selector, at)) = selector_of(path) {
        let level = path.get(at + 1)?.parse().ok()?;
        return Some(Click::Level { selector, level });
    }
    path.iter().rev().find_map(|name| {
        Some(match name.as_str() {
            "header_button_close" | "cancel_btn" => Click::Close,
            "top_click_area" => Click::Group,
            "ok_btn" => Click::Accept,
            _ => return None,
        })
    })
}

pub fn hovered(path: &[String]) -> Option<&'static str> {
    selector_of(path).map(|(selector, _)| SEEN[selector])
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Levels([i32; 4]);

impl Levels {
    fn of(forum: &ForumData) -> Self {
        Self([forum.read_permissions, forum.post_message_permissions, forum.post_thread_permissions, forum.moderate_permissions]).raised()
    }

    fn minimum(self, selector: usize) -> i32 {
        match selector {
            0 => 0,
            3 => ADMINS,
            other => self.0[other - 1],
        }
    }

    fn raised(mut self) -> Self {
        for selector in 0..self.0.len() {
            self.0[selector] = self.0[selector].max(self.minimum(selector));
        }
        self
    }
}

pub struct SettingsWindow {
    pub window: Window,
    forum: ForumData,
    levels: Levels,
    badges: BadgeSlots,
    dirty: bool,
    activate: bool,
}

fn section<'a>(node: &'a mut Node, selector: &str) -> Option<&'a mut Node> {
    if node.children.iter().any(|child| &*child.name == selector) {
        return Some(node);
    }
    node.children.iter_mut().find_map(|child| section(child, selector))
}

fn show_level(section: &mut Node, selector: &str, minimum: i32, chosen: i32) {
    for level in 0..LEVELS {
        let blend = if level < minimum { DISABLED_BLEND } else { 1.0 };
        if let Some(label) = section.find_mut(&format!("label{level}")) {
            label.blend = blend;
        }
        let button = section.find_mut(selector).and_then(|options| options.find_mut(&level.to_string()));
        if let Some(button) = button {
            button.blend = blend;
            button.state = if level < minimum {
                WidgetState::Disabled
            } else if level == chosen {
                WidgetState::Selected
            } else {
                WidgetState::Default
            };
        }
    }
}

impl SettingsWindow {
    pub fn new(forum: &ForumData, beside: (i32, i32), desktop_width: i32, look: &Look) -> Self {
        let mut window = Window::new(look.ui.forums.settings.root.clone());
        let rect = window.root.rect;
        window.origin = (beside.0.min(desktop_width - rect.w) - rect.x, beside.1 - rect.y);
        let mut settings =
            Self { window, forum: ForumData::default(), levels: Levels([0; 4]), badges: BadgeSlots::default(), dirty: true, activate: true };
        settings.fill(forum);
        settings
    }

    fn fill(&mut self, forum: &ForumData) {
        self.forum.clone_from(forum);
        self.levels = Levels::of(forum);
        top::show_group(&mut self.window.root, forum);
        self.badges.show(GROUP_ICON.to_owned(), &forum.summary.icon);
        self.show_levels();
        self.dirty = true;
    }

    pub fn focus(&mut self, forum: &ForumData) {
        if self.forum != *forum {
            self.fill(forum);
        }
        self.activate = true;
    }

    pub fn group_id(&self) -> i32 {
        self.forum.summary.group_id
    }

    fn show_levels(&mut self) {
        for (index, selector) in SELECTORS.into_iter().enumerate() {
            if let Some(section) = section(&mut self.window.root, selector) {
                show_level(section, selector, self.levels.minimum(index), self.levels.0[index]);
            }
        }
    }

    pub fn choose(&mut self, selector: usize, level: i32) {
        self.levels.0[selector] = level;
        self.levels = self.levels.raised();
        self.show_levels();
    }

    pub fn update(&self) -> UpdateForumSettings {
        let [read, post_messages, post_threads, moderate] = self.levels.0;
        UpdateForumSettings { group_id: self.group_id(), read, post_messages, post_threads, moderate }
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        self.badges.load(ctx, &mut self.window.root);
        let state = &mut *ctx.state;
        if std::mem::take(&mut self.dirty) {
            autosize(&mut self.window, ui, &mut state.text);
        }
        WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(&mut self.window, &mut state.ui);
        if std::mem::take(&mut self.activate) {
            state.ui.activate(self.window.id());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn posting_never_needs_less_than_reading() {
        let forum = ForumData { read_permissions: 1, post_thread_permissions: 2, moderate_permissions: 0, ..ForumData::default() };
        assert_eq!(Levels::of(&forum), Levels([1, 1, 2, ADMINS]));
        let mut levels = Levels::of(&forum);
        levels.0[0] = 2;
        assert_eq!(levels.raised(), Levels([2, 2, 2, 2]));
    }

    #[test]
    fn radio_buttons_name_their_level() {
        let path = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
        let radio = path(&["frame", "", "post_thread_selector", "3"]);
        assert_eq!(classify(&radio), Some(Click::Level { selector: 2, level: 3 }));
        assert_eq!(hovered(&radio), Some("forum.can.start.thread.seen"));
        assert_eq!(classify(&path(&["frame", "ok_btn"])), Some(Click::Accept));
    }
}
