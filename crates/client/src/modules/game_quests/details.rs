use proto::messages::QuestData;
use ui::layout::Node;
use ui::window::Window;

use super::entry;
use super::locale::{Locale, search_tag_key};
use super::nodes;
use crate::windows::panel;
use crate::content::QuestLayouts;

const HEADER_SIZE: i32 = 56;
const SPACING: i32 = 5;
const TEXT_HEIGHT_SPACING: i32 = 5;
const ENTRY_CONTAINER_LOCATION: (i32, i32) = (8, 8);
const QUEST_TYPES_WITH_CATALOG_LINK: [&str; 5] = ["PLACE_ITEM", "PLACE_FLOOR", "PLACE_WALLPAPER", "PET_DRINK", "PET_EAT"];
const ENTRY: &str = "entry_container";
const CONTENT_TAG: &str = "_CONTENT";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Link {
    Catalog,
    Navigator,
    Room,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Origin {
    #[default]
    Quests,
    Calendar,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DetailsClick {
    Close,
    Accept(i32),
    Reject(i32),
}

#[derive(Default)]
pub struct QuestDetails {
    pub window: Option<Window>,
    pub quest: Option<QuestData>,
    pub open_for_next_quest: bool,
    pub origin: Origin,
    pub layout_pending: bool,
    pub centered: bool,
    quest_height: i32,
}

impl QuestDetails {
    pub fn is_visible(&self) -> bool {
        self.window.as_ref().is_some_and(|w| w.visible)
    }

    pub fn close(&mut self) {
        if let Some(w) = self.window.as_mut() {
            w.visible = false;
        }
    }

    pub fn on_quest(&mut self, q: &QuestData, layouts: &QuestLayouts, locale: &Locale) {
        if self.open_for_next_quest {
            self.open_for_next_quest = false;
            self.open(q.clone(), Origin::Quests, layouts, locale);
        } else if self.quest.is_none() {
            self.close();
        }
    }

    pub fn on_completed(&mut self, q: &QuestData) {
        if self.quest.as_ref().is_none_or(|current| current.id == q.id) {
            self.close();
        }
    }

    pub fn on_cancelled(&mut self, chain: &str) {
        if self.quest.as_ref().is_none_or(|current| current.campaign_chain_code() == chain) {
            self.close();
        }
    }

    pub fn show(&mut self, q: QuestData, layouts: &QuestLayouts, locale: &Locale) {
        if self.is_visible() && self.quest.as_ref().is_some_and(|current| current.id == q.id) {
            self.close();
            return;
        }
        self.open(q, Origin::Quests, layouts, locale);
    }

    pub fn open(&mut self, q: QuestData, origin: Origin, layouts: &QuestLayouts, locale: &Locale) {
        let window = self.window.get_or_insert_with(|| Window::new(layouts.details.root.clone()));
        let Some(content) = window.root.find_tag_mut(CONTENT_TAG) else { return };
        content.children.retain(|c| &*c.name != ENTRY);
        let mut entry = entry::build(layouts, locale);
        entry.name = ENTRY.into();
        (entry.rect.x, entry.rect.y) = ENTRY_CONTAINER_LOCATION;
        self.quest_height = nodes::rect(&entry, entry::QUEST).map_or(0, |r| r.h);
        entry::refresh(&mut entry, &q, locale, q.seconds_left as i64);
        nodes::caption(&mut entry, entry::HINT, &locale.quest_hint(&q));
        nodes::show(&mut entry, entry::HINT, true);
        let links = links(&q, locale);
        nodes::show(&mut entry, entry::LINK, links.is_some());
        nodes::show(&mut entry, "link_catalog", links == Some(Link::Catalog));
        nodes::show(&mut entry, "link_navigator", links == Some(Link::Navigator));
        nodes::show(&mut entry, "link_room", links == Some(Link::Room));
        content.children.push(entry);
        window.visible = true;
        self.quest = Some(q);
        self.origin = origin;
        self.layout_pending = true;
    }

    pub fn fit(&mut self, hint_text_height: i32) {
        self.layout_pending = false;
        let base = self.quest_height;
        let Some(window) = self.window.as_mut() else { return };
        let Some(entry) = window.root.find_mut(ENTRY) else { return };
        entry::arrange(entry);
        let hint_height = hint_text_height + TEXT_HEIGHT_SPACING;
        let hint_y = nodes::rect(entry, entry::HINT).map_or(0, |r| r.y);
        nodes::with(entry, entry::HINT, |n| n.rect.h = hint_height);
        let link = nodes::visible(entry, entry::LINK);
        let link_height = nodes::with(entry, entry::LINK, |n| {
            n.rect.y = hint_y + hint_height + SPACING;
            n.rect.h
        })
        .unwrap_or(0);
        let grow = hint_height + if link { SPACING + link_height } else { 0 };
        if let Some(quest) = entry.find_mut(entry::QUEST) {
            let width = quest.rect.w;
            quest.resize(width, base + grow);
        }
        entry::set_height(entry);
        let height = entry.rect.h + HEADER_SIZE;
        let width = window.root.rect.w;
        window.root.resize(width, height);
        window.arrange();
    }

    pub fn hint(&self) -> Option<&Node> {
        self.window.as_ref()?.root.find(ENTRY)?.find(entry::HINT)
    }

    pub fn click(&self, path: &[String]) -> Option<DetailsClick> {
        if panel::is_close(path) {
            return Some(DetailsClick::Close);
        }
        let q = self.quest.as_ref()?;
        if panel::has(path, entry::ACCEPT) {
            return Some(DetailsClick::Accept(q.id));
        }
        if panel::has(path, entry::CANCEL) {
            return Some(DetailsClick::Reject(q.id));
        }
        None
    }

    pub fn link_at(&self, path: &[String], locale: &Locale) -> Option<Link> {
        if !panel::has(path, entry::LINK) {
            return None;
        }
        links(self.quest.as_ref()?, locale)
    }
}

fn links(q: &QuestData, locale: &Locale) -> Option<Link> {
    let catalog = QUEST_TYPES_WITH_CATALOG_LINK.contains(&q.kind.as_str());
    let navigator = locale.has(&search_tag_key(&q.campaign_key()));
    let room = locale.is_seasonal(q) && locale.has(&format!("quests.{}.roomids", locale.seasonal_prefix()));
    if catalog {
        Some(Link::Catalog)
    } else if navigator {
        Some(Link::Navigator)
    } else if room {
        Some(Link::Room)
    } else {
        None
    }
}
