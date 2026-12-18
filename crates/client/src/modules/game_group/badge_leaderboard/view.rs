use proto::messages::BadgeLeaderboardEntry as Entry;
use ui::expand::INTERNAL;
use ui::layout::Node;
use ui::window::Window;

use super::rules::{self, PAGE_SIZE};

pub const MENU: &str = "hidden_dropdown";
pub const OWN_SLOT: &str = "canvas_own";
const LIST: &str = "ranking_list";
const TEMPLATE: &str = "entry_template";
const OWN: &str = "own_container";
const ENTRY_PREFIX: &str = "entry_";
const CANVAS: &str = "canvas";
const CANVAS_PREFIX: &str = "canvas_";
const EXTENDED_IMAGE: &str = "rank_type_extended_img";
const TITLES: [&str; 5] = ["title_txt_shadow_0", "title_txt_shadow_1", "title_txt_shadow_2", "title_txt_shadow_3", "title_txt"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Close,
    Dropdown,
    Previous,
    Next,
    Profile(Option<usize>),
}

pub fn classify(path: &[String]) -> Option<Action> {
    let entry = || path.iter().find_map(|p| p.strip_prefix(ENTRY_PREFIX).and_then(|i| i.parse().ok()));
    path.iter().rev().find_map(|name| {
        Some(match name.as_str() {
            "header_button_close" => Action::Close,
            "dropdown_region" | "dropdown_opener" => Action::Dropdown,
            "previous_btn" => Action::Previous,
            "next_btn" => Action::Next,
            "region_profile" => Action::Profile(entry()),
            _ => return None,
        })
    })
}

pub fn slot(index: usize) -> String {
    format!("{CANVAS_PREFIX}{index}")
}

pub struct View {
    pub window: Window,
    style: i32,
    image_y: i32,
}

impl View {
    pub fn build(layout: &Node) -> Self {
        let mut root = layout.clone();
        let style = root.style;
        let image_y = root.find(EXTENDED_IMAGE).map_or(0, |n| n.rect.y);
        if let Some(list) = root.find_mut(LIST)
            && let Some(at) = list.children.iter().position(|c| &*c.name == TEMPLATE)
        {
            let template = list.children.remove(at);
            for i in 0..PAGE_SIZE as usize {
                let mut entry = template.clone();
                entry.name = format!("{ENTRY_PREFIX}{i}").into();
                entry.visible = false;
                if let Some(canvas) = entry.find_mut(CANVAS) {
                    canvas.name = slot(i).into();
                }
                list.children.push(entry);
            }
        }
        if let Some(own) = root.find_mut(OWN) {
            own.visible = false;
            if let Some(canvas) = own.find_mut(CANVAS) {
                canvas.name = OWN_SLOT.into();
            }
        }
        let mut window = Window::new(root);
        window.visible = false;
        window.arrange();
        Self { window, style, image_y }
    }

    pub fn set_style(&mut self, style: i32) {
        if self.style == style {
            return;
        }
        restyle(&mut self.window.root, self.style, style, true);
        self.style = style;
    }

    pub fn set_title(&mut self, title: &str) {
        for name in TITLES {
            self.window.caption(name, title);
        }
    }

    pub fn set_info(&mut self, asset: &str, info: String, offset: i32) {
        let y = self.image_y + offset;
        if let Some(image) = self.window.node_mut(EXTENDED_IMAGE) {
            image.vars.insert("asset_uri".into(), asset.into());
            image.rect.y = y;
        }
        self.window.caption("rank_type_info", info);
    }

    pub fn set_menu(&mut self, options: Vec<String>, selection: usize) {
        crate::dropdown::populate(&mut self.window, MENU, options, selection as i32);
    }

    pub fn set_pager(&mut self, previous: bool, next: bool) {
        self.window.enable("previous_btn", previous);
        self.window.enable("next_btn", next);
    }

    pub fn clear(&mut self) {
        if let Some(list) = self.window.node_mut(LIST) {
            for entry in &mut list.children {
                entry.visible = false;
            }
        }
        self.window.show(OWN, false);
    }

    pub fn fill(&mut self, page: i32, entries: &[Entry], own: Option<&Entry>, row_asset: &str) {
        if let Some(list) = self.window.node_mut(LIST) {
            for (i, node) in list.children.iter_mut().enumerate() {
                let Some(entry) = entries.get(i) else {
                    node.visible = false;
                    continue;
                };
                node.visible = true;
                let even = (page * PAGE_SIZE + i as i32) % 2 == 0;
                show(node, "entry_bg_even", even);
                show(node, "entry_bg_uneven", !even);
                fill_entry(node, "rank_number", entry, row_asset);
            }
        }
        if let Some(node) = self.window.node_mut(OWN) {
            node.visible = own.is_some();
            if let Some(own) = own {
                fill_entry(node, "rank_own", own, row_asset);
            }
        }
        self.window.arrange();
    }

    pub fn resize_face(&mut self, name: &str, size: (i32, i32)) {
        if let Some(canvas) = self.window.node_mut(name).filter(|c| (c.rect.w, c.rect.h) != size) {
            canvas.resize_aligned(size.0, size.1);
        }
    }
}

fn show(node: &mut Node, name: &str, visible: bool) {
    if let Some(n) = node.find_mut(name) {
        n.visible = visible;
    }
}

fn fill_entry(node: &mut Node, rank_name: &str, entry: &Entry, row_asset: &str) {
    if let Some(n) = node.find_mut(rank_name) {
        n.caption = rules::rank_text(entry.rank);
    }
    if let Some(n) = node.find_mut("username_txt") {
        n.caption = entry.user_name.clone();
    }
    if let Some(n) = node.find_mut("score_txt") {
        n.caption = entry.score.to_string();
    }
    if let Some(n) = node.find_mut("rank_border") {
        n.color = Some(rules::rank_border(entry.rank));
    }
    if let Some(n) = node.find_mut("rank_type_img") {
        n.vars.insert("asset_uri".into(), row_asset.into());
    }
}

fn restyle(node: &mut Node, from: i32, to: i32, root: bool) {
    if node.style == from && (root || node.has_tag(INTERNAL)) {
        node.style = to;
    }
    for child in &mut node.children {
        restyle(child, from, to, false);
    }
}

pub fn widen_menu(popup: &mut Window, widths: &[i32]) {
    let widest = widths.iter().copied().max().unwrap_or(0);
    if widest <= popup.root.rect.w {
        return;
    }
    let grow = widest - popup.root.rect.w;
    popup.root.rect.w = widest;
    for item in &mut popup.root.children {
        item.resize(item.rect.w + grow, item.rect.h);
    }
    popup.arrange();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout() -> Node {
        let list = Node {
            name: LIST.into(),
            children: vec![Node {
                name: TEMPLATE.into(),
                children: vec![Node { name: CANVAS.into(), ..Node::default() }, Node { name: "rank_number".into(), ..Node::default() }],
                ..Node::default()
            }],
            ..Node::default()
        };
        let own = Node { name: OWN.into(), children: vec![Node { name: CANVAS.into(), ..Node::default() }], ..Node::default() };
        let header = Node { name: "titlebar".into(), style: 10000, tags: vec![INTERNAL.into()], ..Node::default() };
        let body = Node { name: "body".into(), style: 3, children: vec![list, own], ..Node::default() };
        Node { kind: "frame".into(), style: 10000, children: vec![header, body], ..Node::default() }
    }

    #[test]
    fn the_template_becomes_one_hidden_row_per_page_slot() {
        let view = View::build(&layout());
        let list = view.window.root.find(LIST).unwrap();
        assert_eq!(list.children.len(), PAGE_SIZE as usize);
        assert!(list.children.iter().all(|c| !c.visible));
        assert!(view.window.root.find(&slot(9)).is_some() && view.window.root.find(OWN_SLOT).is_some());
    }

    #[test]
    fn restyling_touches_the_frame_and_its_chrome_only() {
        let mut view = View::build(&layout());
        view.set_style(10004);
        assert_eq!(view.window.root.style, 10004);
        assert_eq!(view.window.root.find("titlebar").unwrap().style, 10004);
        assert_eq!(view.window.root.find("body").unwrap().style, 3);
    }

    #[test]
    fn rows_alternate_by_absolute_position() {
        let mut view = View::build(&layout());
        let entries: Vec<Entry> = (1..=3).map(|r| Entry { rank: r, ..Entry::default() }).collect();
        view.fill(1, &entries, None, "badge_rarity_badges_emblem");
        let list = view.window.root.find(LIST).unwrap();
        assert_eq!(list.children.iter().filter(|c| c.visible).count(), 3);
        assert_eq!(list.children[0].find("rank_number").map(|n| n.caption.as_str()), Some("1"));
        assert!(!view.window.root.find(OWN).unwrap().visible);
    }

    #[test]
    fn clicks_resolve_to_actions() {
        let path = |p: &[&str]| p.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(classify(&path(&["", "body", LIST, "entry_4", "region_profile"])), Some(Action::Profile(Some(4))));
        assert_eq!(classify(&path(&["", "body", OWN, "region_profile"])), Some(Action::Profile(None)));
        assert_eq!(classify(&path(&["", "titlebar", "header_button_close"])), Some(Action::Close));
    }
}
