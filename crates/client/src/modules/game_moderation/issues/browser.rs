use assets::gamedata::Variables;
use ui::layout::Node;
use ui::skin::State;
use ui::window::Window;

use super::super::look::{Look, caption, has, numbered};
use super::book::{Holder, IssueBook};
use super::bundle::Bundle;
use super::icons::Icons;
use super::names;
use crate::windows::lazy_list::LazyList;

pub const VIEW: &str = "issue_browser";
const TABS: &str = "tab_context";
const TAB_CONTENT: &str = "_CONTENT";
const LIST: &str = "issue_list";
const ICON: &str = "target_icon";
const ROW_PREFIX: &str = "bundle_";
const STRIPES: [u32; 2] = [0xB2_E6FA, 0xFF_FFFF];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserClick {
    Close,
    PickNext,
    ReleaseAll,
    Tab(usize),
    Pick(i32),
    Handle(i32),
    Release(i32),
}

struct Tab {
    button: &'static str,
    view: &'static str,
    holder: Holder,
}

const TABS_SHOWN: [Tab; 3] = [
    Tab { button: "open_issues", view: "open_issues_prototype", holder: Holder::Nobody },
    Tab { button: "my_issues", view: "my_issues_prototype", holder: Holder::Me },
    Tab { button: "picked_issues", view: "picked_issues_prototype", holder: Holder::Others },
];

pub struct Glance<'a> {
    pub book: &'a IssueBook,
    pub me: i32,
    pub limit: usize,
    pub now_ms: f64,
}

pub struct Browser {
    pub window: Window,
    templates: [Option<Node>; TABS_SHOWN.len()],
    rows: LazyList,
    shown: Vec<i32>,
    icons: Option<Icons>,
    active: usize,
    width: i32,
    dirty: bool,
}

pub fn classify(path: &[String]) -> Option<BrowserClick> {
    if let Some(bundle) = numbered(path, ROW_PREFIX) {
        let bundle = i32::try_from(bundle).ok()?;
        return path.iter().rev().find_map(|name| match name.as_str() {
            "pick_button" => Some(BrowserClick::Pick(bundle)),
            "handle_button" => Some(BrowserClick::Handle(bundle)),
            "release_button" => Some(BrowserClick::Release(bundle)),
            _ => None,
        });
    }
    if let Some(tab) = TABS_SHOWN.iter().position(|tab| has(path, tab.button)) {
        return Some(BrowserClick::Tab(tab));
    }
    path.iter().rev().find_map(|name| match name.as_str() {
        "header_button_close" => Some(BrowserClick::Close),
        "auto_pick" => Some(BrowserClick::PickNext),
        "release_all" => Some(BrowserClick::ReleaseAll),
        _ => None,
    })
}

fn show_icon(row: &mut Node, asset: &str) {
    if let Some(icon) = row.find_mut(ICON) {
        for (name, value) in [("asset_uri", asset), ("stretched_x", "false"), ("stretched_y", "false")] {
            icon.vars.insert(name.into(), value.into());
        }
    }
}

fn row(template: &Node, bundle: &Bundle, index: usize, texts: &Variables, icons: Option<&Icons>, now_ms: f64) -> Option<Node> {
    let first = &bundle.first()?.issue;
    let mut row = template.clone();
    row.name = format!("{ROW_PREFIX}{}", bundle.id).into();
    row.color = Some(STRIPES[index % STRIPES.len()]);
    caption(&mut row, "score", &first.priority.to_string());
    caption(&mut row, "source", names::source(first.category_id));
    caption(&mut row, "category", &names::category(texts, first.reported_category_id));
    caption(&mut row, "target_name", if first.reported_id == 0 { "" } else { &first.reported_name });
    caption(&mut row, "time", &bundle.open_time(now_ms));
    caption(&mut row, "msgs", &bundle.messages().to_string());
    caption(&mut row, "picker", &bundle.picker_name);
    if let Some(icons) = icons {
        show_icon(&mut row, if first.reported_id == 0 { &icons.room } else { &icons.user });
    }
    Some(row)
}

impl Browser {
    pub fn new(root: Node, desktop: (i32, i32)) -> Self {
        let mut window = Window::new(root);
        let templates = TABS_SHOWN.map(|tab| {
            let list = window.node_at_mut(&[tab.view, LIST])?;
            (!list.children.is_empty()).then(|| list.children.remove(0))
        });
        for tab in &TABS_SHOWN {
            window.show(tab.view, false);
        }
        window.center(desktop);
        let mut browser =
            Self { window, templates, rows: LazyList::default(), shown: Vec::new(), icons: None, active: 0, width: 0, dirty: true };
        browser.select(0);
        browser
    }

    pub fn select(&mut self, active: usize) {
        self.active = active;
        let size = self.window.root.find(TABS).and_then(|tabs| tabs.find_tag(TAB_CONTENT)).map(|content| content.rect);
        for (index, tab) in TABS_SHOWN.iter().enumerate() {
            let chosen = index == active;
            if let Some(button) = self.window.node_mut(tab.button) {
                button.state = if chosen { State::Selected } else { State::Default };
            }
            let Some(view) = self.window.node_mut(tab.view) else { continue };
            view.visible = chosen;
            if let Some(size) = size.filter(|_| chosen) {
                view.resize(size.w, size.h);
            }
        }
        self.dirty = true;
    }

    pub fn set_icons(&mut self, icons: Icons) {
        self.icons = Some(icons);
        self.rows.invalidate();
    }

    pub fn refresh(&mut self, glance: &Glance) {
        self.shown = glance.book.ranked(TABS_SHOWN[self.active].holder, glance.me, glance.limit);
        let height = self.templates[self.active].as_ref().map_or(0, |template| template.rect.h);
        self.rows.set_heights(std::iter::repeat_n(height, self.shown.len()));
    }

    pub fn prepare(&mut self, glance: &Glance, look: &mut Look) {
        let Self { window, templates, rows, shown, icons, active, width, dirty } = self;
        let (Some(template), Some(list)) = (&templates[*active], window.node_at_mut(&[TABS_SHOWN[*active].view, LIST])) else { return };
        if std::mem::replace(width, list.rect.w) != list.rect.w {
            rows.invalidate();
        }
        let list_width = list.rect.w;
        let changed = rows.refresh(list, |index, height| {
            let bundle = glance.book.bundle(shown[index]);
            let mut node =
                bundle.and_then(|bundle| row(template, bundle, index, look.texts, icons.as_ref(), glance.now_ms)).unwrap_or_default();
            node.resize(list_width, height);
            node
        });
        if std::mem::take(dirty) || changed {
            look.arrange(window);
        }
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::Issue;

    use super::super::bundle::Case;
    use super::*;

    fn path(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn clicks_reach_the_bundle_of_their_row() {
        assert_eq!(classify(&path(&["issue_list", "bundle_12", "pick_button"])), Some(BrowserClick::Pick(12)));
        assert_eq!(classify(&path(&["issue_list", "bundle_3", "release_button"])), Some(BrowserClick::Release(3)));
        assert_eq!(classify(&path(&["issue_list", "bundle_3"])), None);
        assert_eq!(classify(&path(&["tab_context", "selector", "my_issues"])), Some(BrowserClick::Tab(1)));
        assert_eq!(classify(&path(&["my_issues_prototype", "release_all"])), Some(BrowserClick::ReleaseAll));
    }

    #[test]
    fn a_row_tells_the_first_issue_and_whether_it_is_about_a_user_or_a_room() {
        let names = ["score", "source", "target_name", ICON];
        let template = Node { children: names.map(|name| Node { name: name.into(), ..Node::default() }).into(), ..Node::default() };
        let icons = Icons { user: "user".into(), room: "room".into() };
        let shown = |reported_id: i32| {
            let issue = Issue { id: 1, priority: 4, category_id: 7, reported_id, reported_name: "Alma".into(), ..Issue::default() };
            let bundle = Bundle::new(9, Case { issue, received_ms: 0.0 });
            let row = row(&template, &bundle, 0, &Variables::default(), Some(&icons), 0.0).unwrap();
            let texts: Vec<String> = row.children[..3].iter().map(|node| node.caption.clone()).collect();
            (texts.join("|"), row.children[3].var("asset_uri").map(str::to_owned))
        };
        assert_eq!(shown(5), ("4|Room|Alma".into(), Some("user".into())));
        assert_eq!(shown(0), ("4|Room|".into(), Some("room".into())));
    }
}
