use assets::gamedata::Gamedata;
use avatar::figure::FigureEntry;
use ui::layout::Node;
use ui::window::Window;

use super::activity::{self, Activities};

pub const TOOLS_WIDTH: i32 = 150;
const TAB_WIDTH: i32 = 127;
const TAB_HEIGHT: i32 = 36;
const TAB_SLACK: i32 = 16;
const MIN_TABS: usize = 3;
const BOTTOM_OFFSET: i32 = 1;
const FRIEND_COLOR: u32 = 0x9DBF5A;
const FRIEND_EXPOSED: u32 = 0xD3F794;
const FIND_COLOR: u32 = 0x7FC8DE;
const FIND_EXPOSED: u32 = 0x91E1F9;
const FIND_ICON: &str = "find_friends_icon_png";
const FIND_HIDDEN: [&str; 3] = ["text", "spacer", "button"];
const FIND_EXPANDED_HEIGHT: i32 = 164;
const CONTROLS_X: i32 = 30;
const FACEBOOK_ICON: &str = "fb_icon_small_png";
const ROOT_ORDER: [&str; 5] = ["friendtools", "button_left_page", "list", "button_right_page", "collapse_right"];

#[derive(Debug, Clone)]
pub struct BarFriend {
    pub id: i32,
    pub name: String,
    pub real_name: String,
    pub allow_follow: bool,
    pub figure: Vec<FigureEntry>,
    pub activities: Activities,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Friend(i32),
    Find(usize),
}

impl Tab {
    pub fn node_name(self) -> String {
        match self {
            Tab::Friend(id) => format!("friend_{id}"),
            Tab::Find(i) => format!("find_{i}"),
        }
    }

    pub fn face_slot(id: i32) -> String {
        format!("face_{id}")
    }

    fn colors(self) -> (u32, u32) {
        match self {
            Tab::Friend(_) => (FRIEND_COLOR, FRIEND_EXPOSED),
            Tab::Find(_) => (FIND_COLOR, FIND_EXPOSED),
        }
    }
}

pub struct Templates {
    pub bar: Node,
    pub friend: Node,
    pub find: Node,
    pub controls: Node,
    pub facebook: Node,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MessengerIcon {
    pub visible: bool,
    pub blink: Option<bool>,
}

pub struct FriendBar {
    pub window: Window,
    pub messenger: MessengerIcon,
    pub collapsed: bool,
    pub start: usize,
    pub tabs: Vec<Tab>,
    pub selected: Option<Tab>,
    templates: Templates,
    hovered: Option<Tab>,
}

fn friend_tab(template: &Node, friend: &BarFriend) -> Node {
    let mut node = template.clone();
    node.name = Tab::Friend(friend.id).node_name().into();
    node.rect.x = 0;
    node.rect.y = 0;
    node.color = Some(FRIEND_COLOR);
    if let Some(n) = node.find_mut("name") {
        n.caption = friend.name.clone();
    }
    if let Some(n) = node.find_mut("canvas") {
        n.name = Tab::face_slot(friend.id).into();
    }
    if let Some(n) = node.find_mut("bubble") {
        n.visible = false;
    }
    if let Some(icons) = node.find_mut("icons") {
        icons.children = friend.activities.icons();
    }
    node
}

fn find_tab(template: &Node, index: usize) -> Node {
    let mut node = template.clone();
    node.name = Tab::Find(index).node_name().into();
    node.rect = ui::skin::Rect::new(0, 0, TAB_WIDTH, TAB_HEIGHT);
    node.color = Some(FIND_COLOR);
    for name in FIND_HIDDEN {
        if let Some(n) = node.find_mut(name) {
            n.visible = false;
        }
    }
    if let Some(icon) = node.find_mut("icon") {
        icon.vars.insert("asset_uri".into(), FIND_ICON.into());
    }
    node
}

impl FriendBar {
    pub fn new(templates: Templates) -> Self {
        Self {
            window: Window::new(templates.bar.clone()),
            messenger: MessengerIcon::default(),
            collapsed: false,
            start: 0,
            tabs: Vec::new(),
            selected: None,
            templates,
            hovered: None,
        }
    }

    pub fn max_tabs(width: i32) -> usize {
        ((width - TOOLS_WIDTH - TAB_SLACK) / (TAB_WIDTH + 3)).max(0) as usize
    }

    pub fn rebuild(&mut self, friends: &[BarFriend], width: i32, gamedata: &Gamedata, message: &Node) {
        let max = Self::max_tabs(width);
        let total = friends.len() + 1;
        let shown = max.min(total);
        self.start = self.start.min(total - shown);
        self.tabs = friends.iter().skip(self.start).take(max).map(|f| Tab::Friend(f.id)).collect();
        let finds = if self.tabs.len() >= max { 0 } else { (max - self.tabs.len()).min(MIN_TABS.saturating_sub(self.tabs.len()).max(1)) };
        self.tabs.extend((0..finds).map(Tab::Find));
        let mut root = self.templates.bar.clone();
        if let Some(list) = root.find_mut("list") {
            list.children = self
                .tabs
                .iter()
                .map(|&tab| match tab {
                    Tab::Friend(id) => friend_tab(&self.templates.friend, friends.iter().find(|f| f.id == id).expect("listed friend")),
                    Tab::Find(i) => find_tab(&self.templates.find, i),
                })
                .collect();
        }
        self.window = Window::new(root);
        let paged = self.tabs.len() < total;
        self.window.show("button_left_page", paged && !self.collapsed);
        self.window.show("button_right_page", paged && !self.collapsed);
        self.window.enable("button_left_page", self.start > 0);
        self.window.enable("button_right_page", self.start + shown < total);
        for name in ["list", "collapse_right"] {
            self.window.show(name, !self.collapsed);
        }
        self.window.show("collapse_left", self.collapsed);
        self.window.show("line", !self.collapsed);
        self.apply_messenger();
        self.window.arrange();
        self.fit_finds(None);
        self.pack();
        self.hovered = None;
        if let Some(tab) = self.selected.filter(|t| self.tabs.contains(t)) {
            let friend = match tab {
                Tab::Friend(id) => friends.iter().find(|f| f.id == id),
                Tab::Find(_) => None,
            };
            self.expand(tab, friend, gamedata, message);
        } else {
            self.selected = None;
        }
    }

    pub fn apply_messenger(&mut self) {
        let MessengerIcon { visible, blink } = self.messenger;
        self.window.show("icon_messenger", visible);
        self.window.show("icon", blink.is_none());
        self.window.show("icon_1", blink == Some(false));
        self.window.show("icon_2", blink == Some(true));
    }

    fn expand(&mut self, tab: Tab, friend: Option<&BarFriend>, gamedata: &Gamedata, message: &Node) {
        let (controls, facebook) = (&self.templates.controls, &self.templates.facebook);
        let Some(node) = self.window.root.find_mut(&tab.node_name()) else { return };
        match (tab, friend) {
            (Tab::Friend(_), Some(friend)) => {
                let Some(pieces) = node.find_mut("pieces") else { return };
                if !friend.real_name.is_empty() {
                    let mut piece = facebook.clone();
                    piece.name = "facebook".into();
                    if let Some(n) = piece.find_mut("name") {
                        n.caption = friend.real_name.clone();
                    }
                    if let Some(n) = piece.find_mut("icon") {
                        n.vars.insert("asset_uri".into(), FACEBOOK_ICON.into());
                    }
                    pieces.children.push(piece);
                }
                pieces.children.extend(friend.activities.iter().map(|activity| activity::piece(message, activity, gamedata)));
                let mut piece = controls.clone();
                piece.name = "controls".into();
                if let Some(n) = piece.find_mut("btn_visit") {
                    n.visible = friend.allow_follow && friend.activities.game().is_none();
                }
                piece.rect.x = CONTROLS_X;
                pieces.children.push(piece);
                self.window.arrange();
                let height = self.window.root.find(&tab.node_name()).and_then(|n| n.find("pieces")).map_or(TAB_HEIGHT, |p| p.rect.h);
                if let Some(node) = self.window.root.find_mut(&tab.node_name()) {
                    node.rect.h = height;
                    node.rect.y = TAB_HEIGHT - height;
                }
            }
            (Tab::Find(_), _) => {
                for name in FIND_HIDDEN {
                    if let Some(n) = node.find_mut(name) {
                        n.visible = true;
                    }
                }
            }
            (Tab::Friend(_), None) => {}
        }
        self.window.arrange();
        self.fit_finds(Some(tab));
    }

    fn fit_finds(&mut self, expanded: Option<Tab>) {
        for &tab in self.tabs.iter().filter(|tab| matches!(tab, Tab::Find(_))) {
            if let Some(node) = self.window.root.find_mut(&tab.node_name()) {
                node.rect.h = if expanded == Some(tab) { FIND_EXPANDED_HEIGHT } else { TAB_HEIGHT };
                node.rect.y = TAB_HEIGHT - node.rect.h;
            }
        }
    }

    fn pack(&mut self) {
        let mut x = 0;
        for name in ROOT_ORDER {
            if let Some(n) = self.window.root.children.iter_mut().find(|c| &*c.name == name && c.visible) {
                n.rect.x = x;
                x += n.rect.w;
            }
        }
        self.window.root.rect.w = x;
    }

    pub fn drop_icon(&mut self, friend: &BarFriend, now_ms: f64) {
        let Some(icon) = friend.activities.dropping() else { return };
        let Some(tab) = self.window.root.find_mut(&Tab::Friend(friend.id).node_name()) else { return };
        if let Some(picture) = tab.find_mut("icons").and_then(|icons| icons.find_mut(icon)) {
            picture.rect.y = friend.activities.offset(now_ms);
        }
    }

    pub fn reserved(&self) -> i32 {
        if self.collapsed { TOOLS_WIDTH } else { self.window.root.rect.w }
    }

    pub fn place(&mut self, width: i32, height: i32) {
        let root = self.window.root.rect;
        self.window.origin = (width - self.reserved() - root.x, height - (root.h + BOTTOM_OFFSET) - root.y);
    }

    pub fn tab_at(&self, x: i32, y: i32) -> Option<Tab> {
        self.tabs
            .iter()
            .copied()
            .find(|t| self.window.rect_of(&t.node_name()).is_some_and(|r| x >= r.x && y >= r.y && x < r.x + r.w && y < r.y + r.h))
    }

    pub fn hover(&mut self, x: i32, y: i32) {
        self.window.hover(x, y, false);
        let hovered = self.tab_at(x, y).filter(|t| Some(*t) != self.selected);
        if hovered == self.hovered {
            return;
        }
        for (tab, exposed) in [(self.hovered, false), (hovered, true)] {
            let Some(tab) = tab else { continue };
            let Some(node) = self.window.root.find_mut(&tab.node_name()) else { continue };
            let (color, highlight) = tab.colors();
            node.color = Some(if exposed { highlight } else { color });
            for label in ["name", "title"] {
                if let Some(text) = node.find_mut(label) {
                    text.vars.insert("underline".into(), if exposed { "true" } else { "false" }.into());
                }
            }
        }
        self.hovered = hovered;
    }
}

#[cfg(test)]
mod tests {
    use assets::gamedata::{Furnidata, Variables};
    use ui::param::REFLECT_V;
    use ui::skin::Rect;

    use super::*;

    fn named(name: &str, kind: &str, height: i32, children: Vec<Node>) -> Node {
        Node { name: name.into(), kind: kind.into(), rect: Rect::new(0, 0, 100, height), children, ..Node::default() }
    }

    fn templates() -> Templates {
        let items = vec![named("header", "region", 31, vec![]), named("text", "text", 62, vec![])];
        let content = Node { params: REFLECT_V, ..named("tab_content", "itemlist", 140, items) };
        Templates {
            bar: named("bar", "container", 36, vec![named("list", "itemlist_horizontal", 36, vec![])]),
            friend: Node::default(),
            find: named("frame", "border", 164, vec![content]),
            controls: Node::default(),
            facebook: Node::default(),
        }
    }

    fn gamedata() -> Gamedata {
        Gamedata {
            variables: Variables::default(),
            texts: Variables::default(),
            furnidata: Furnidata::default(),
            resources: ahash::AHashMap::default(),
            pets: Default::default(),
        }
    }

    #[test]
    fn the_find_tabs_keep_their_height_when_their_text_hides() {
        let mut bar = FriendBar::new(templates());
        let height = |bar: &FriendBar, at: usize| bar.window.root.find(&Tab::Find(at).node_name()).map(|tab| (tab.rect.y, tab.rect.h));
        bar.rebuild(&[], 1000, &gamedata(), &Node::default());
        assert_eq!(bar.tabs, [Tab::Find(0), Tab::Find(1), Tab::Find(2)]);
        assert_eq!(height(&bar, 0), Some((0, TAB_HEIGHT)));
        bar.selected = Some(Tab::Find(1));
        bar.rebuild(&[], 1000, &gamedata(), &Node::default());
        assert_eq!(height(&bar, 1), Some((TAB_HEIGHT - FIND_EXPANDED_HEIGHT, FIND_EXPANDED_HEIGHT)));
        assert_eq!(height(&bar, 2), Some((0, TAB_HEIGHT)));
    }

    #[test]
    fn tabs_fill_the_space_with_find_friends_padding() {
        assert_eq!(FriendBar::max_tabs(150 + 16 + 3 * 130), 3);
        assert_eq!(FriendBar::max_tabs(100), 0);
    }
}
