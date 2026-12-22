use proto::messages::QuestData;
use ui::window::Window;

use super::entry;
use super::locale::Locale;
use super::nodes;
use crate::windows::panel;
use crate::content::QuestLayouts;

const QUEST_LIST_SPACING: &str = "10";
const LIST: &str = "quest_list";
const ENTRY_PREFIX: &str = "entry_";
const HAS_CLUB: &str = "hc.has.double_duckets.info";
const HAS_CLUB_DEFAULT: &str = "You get double duckets as you are an HC member!";
const GET_CLUB: &str = "hc.get.double_duckets.info";
const GET_CLUB_DEFAULT: &str = "Get HC membership to gain double duckets!";
const GET_CLUB_BUTTON: &str = "get_hc_btn";
pub const REFRESH_PERIOD_IN_MSECS: f64 = 1000.0;

#[derive(Debug, Clone)]
pub struct Quest {
    pub data: QuestData,
    pub received: f64,
}

impl Quest {
    pub fn seconds_left(&self, now: f64) -> i64 {
        if self.data.seconds_left <= 0 {
            return 0;
        }
        self.data.seconds_left as i64 - (now - self.received).floor() as i64
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListClick {
    Close,
    Accept(i32),
    Reject(i32),
    GetClub,
}

#[derive(Default)]
pub struct QuestsList {
    pub window: Option<Window>,
    pub quests: Vec<Quest>,
    open_on_quests: bool,
    pub has_accepted: bool,
    reminded: bool,
    msecs_to_refresh: f64,
    pub dirty: bool,
    pub centered: bool,
}

pub fn entry_index(path: &[String]) -> Option<usize> {
    path.iter().find_map(|p| p.strip_prefix(ENTRY_PREFIX)?.parse().ok())
}

impl QuestsList {
    pub fn is_visible(&self) -> bool {
        self.window.as_ref().is_some_and(|w| w.visible)
    }

    pub fn close(&mut self) {
        if let Some(w) = self.window.as_mut() {
            w.visible = false;
        }
    }

    pub fn set_open_on_quests_event(&mut self) {
        self.open_on_quests = true;
    }

    pub fn take_reminder(&mut self) -> bool {
        !self.has_accepted && !std::mem::replace(&mut self.reminded, true)
    }

    pub fn on_toolbar_click(&mut self) -> bool {
        self.reminded = true;
        self.set_open_on_quests_event();
        if self.is_visible() {
            self.close();
            return false;
        }
        true
    }

    pub fn on_quests(&mut self, quests: Vec<Quest>, locale: &Locale) {
        let open = std::mem::take(&mut self.open_on_quests);
        self.has_accepted = quests.iter().any(|q| q.data.accepted);
        self.quests = quests.into_iter().filter(|q| !locale.is_seasonal(&q.data)).collect();
        if self.is_visible() || open {
            self.dirty = true;
            if let Some(w) = self.window.as_mut() {
                w.visible = true;
            }
            if self.window.is_none() {
                self.centered = false;
            }
        }
    }

    pub fn tick(&mut self, dt: f64, now: f64) -> Vec<i32> {
        if !self.is_visible() {
            return Vec::new();
        }
        self.msecs_to_refresh -= dt;
        if self.msecs_to_refresh > 0.0 {
            return Vec::new();
        }
        self.msecs_to_refresh = REFRESH_PERIOD_IN_MSECS;
        if self.quests.iter().any(|q| q.data.seasonal) {
            self.dirty = true;
        }
        self.quests.iter().filter(|q| q.data.seasonal && q.data.accepted && q.seconds_left(now) < 0).map(|q| q.data.id).collect()
    }

    pub fn rebuild(&mut self, layouts: &QuestLayouts, locale: &Locale, has_club: bool, now: f64) {
        self.dirty = false;
        let window = self.window.get_or_insert_with(|| {
            let mut root = layouts.list.root.clone();
            nodes::prepare(&mut root, locale);
            nodes::make_viewport(&mut root, LIST);
            if let Some(list) = root.find_mut(LIST) {
                list.vars.insert("spacing".into(), QUEST_LIST_SPACING.into());
            }
            let text = if has_club { locale.get(HAS_CLUB, HAS_CLUB_DEFAULT) } else { locale.get(GET_CLUB, GET_CLUB_DEFAULT) };
            nodes::caption(&mut root, "hc_info_text", &text);
            nodes::show(&mut root, GET_CLUB_BUTTON, !has_club);
            Window::new(root)
        });
        window.visible = true;
        let Some(list) = window.root.find_mut(LIST) else { return };
        let scroll = list.scroll;
        list.children = self
            .quests
            .iter()
            .enumerate()
            .map(|(i, q)| {
                let mut node = entry::build(layouts, locale);
                node.name = format!("{ENTRY_PREFIX}{i}").into();
                let left = q.seconds_left(now);
                entry::refresh(&mut node, &q.data, locale, left);
                node.visible = !q.data.seasonal || left >= 0;
                node
            })
            .collect();
        list.scroll = scroll;
    }

    pub fn arrange(&mut self) {
        let Some(window) = self.window.as_mut() else { return };
        if let Some(list) = window.root.find_mut(LIST) {
            for e in &mut list.children {
                entry::arrange(e);
            }
        }
        window.arrange();
        let clamped = window.root.find_mut(LIST).is_some_and(|list| {
            let max = (list.extent - list.rect.h).max(0);
            let over = list.scroll > max;
            list.scroll = list.scroll.min(max);
            over
        });
        if clamped {
            window.arrange();
        }
    }

    pub fn click(&self, path: &[String]) -> Option<ListClick> {
        if panel::is_close(path) {
            return Some(ListClick::Close);
        }
        if panel::has(path, GET_CLUB_BUTTON) {
            return Some(ListClick::GetClub);
        }
        let quest = self.quests.get(entry_index(path)?)?;
        if panel::has(path, entry::ACCEPT) {
            return Some(ListClick::Accept(quest.data.id));
        }
        if panel::has(path, entry::CANCEL) {
            return Some(ListClick::Reject(quest.data.id));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entry_paths_resolve_to_their_index() {
        let path: Vec<String> = ["quest_main_window", "quest_list", "entry_2", "quest_container", "accept_button"].map(String::from).into();
        assert_eq!(entry_index(&path), Some(2));
        let seasonal = Quest { data: QuestData { seasonal: true, seconds_left: 10, ..Default::default() }, received: 5.0 };
        assert_eq!(seasonal.seconds_left(12.5), 3);
    }
}
