use ui::layout::Node;
use ui::param::PARENT_CONTEXT;
use ui::window::Window;

const ICON_REGION_WIDTH: i32 = 45;
const RIGHT_PADDING: i32 = 10;
const EXTRA_WIDTH: i32 = 150;
const COLLAPSED_AREA: i32 = 185;
const BORDER_OVERHANG: i32 = 10;
const BORDER_SINK: i32 = 3;
const COUNTER: &str = "unseen_counter";
const COUNTER_MARGIN: i32 = 0;
const COUNTER_TEXT: &str = "count";
const ME_MENU: &str = "MEMENU";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarState {
    Room,
    Hotel,
}

impl BarState {
    fn tag(self, collapsed: bool) -> &'static str {
        match (self, collapsed) {
            (_, true) => "VISIBLE_COLLAPSED",
            (BarState::Room, false) => "VISIBLE_ROOM",
            (BarState::Hotel, false) => "VISIBLE_HOTEL",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Features {
    pub builders_club: bool,
    pub games: bool,
    pub stories: bool,
    pub camera: bool,
}

pub struct BottomBar {
    pub border: Window,
    pub bar: Window,
    pub collapsed: bool,
    pub wired_menu: bool,
    features: Features,
}

fn toggles(node: &mut Node, visit: &mut impl FnMut(&mut Node)) {
    for child in &mut node.children {
        if child.has_tag("TOGGLE") {
            visit(child);
        }
        toggles(child, visit);
    }
}

fn count_visible_toggles(node: &Node) -> i32 {
    node.children.iter().map(|c| i32::from(c.visible && c.has_tag("TOGGLE")) + if c.visible { count_visible_toggles(c) } else { 0 }).sum()
}

fn fit_counters(node: &mut Node, padding: i32) {
    let width = node.rect.w;
    for child in &mut node.children {
        if &*child.name == COUNTER {
            if let Some(text) = child.find(COUNTER_TEXT) {
                child.rect.w = text.rect.x + text.rect.w + padding;
                child.rect.x = width - child.rect.w - COUNTER_MARGIN;
            }
        } else {
            fit_counters(child, padding);
        }
    }
}

impl BottomBar {
    pub fn new(border: Node, bar: Node, features: Features) -> Self {
        Self { border: Window::new(border), bar: Window::new(bar), collapsed: false, wired_menu: false, features }
    }

    pub fn set_state(&mut self, state: BarState) {
        let tag = state.tag(self.collapsed);
        let (features, collapsed, wired_menu) = (self.features, self.collapsed, self.wired_menu);
        let in_room = state == BarState::Room;
        toggles(&mut self.bar.root, &mut |n| {
            let shown = n.has_tag(tag);
            n.visible = match &*n.name {
                "STORIES" if !collapsed => shown && features.stories,
                "BUILDER" if !collapsed => shown && features.builders_club,
                "GAMES" => shown && features.games,
                "CAMERA" => in_room && features.camera,
                "WIRED_MENU" => in_room && wired_menu,
                _ => shown,
            };
        });
        self.bar.show("collapse_left", !collapsed);
        self.bar.show("collapse_right", collapsed);
        self.bar.arrange();
    }

    pub fn set_unseen(&mut self, region: &str, count: i32, template: &Node) {
        let Some(icon) = self.bar.node_mut(region) else { return };
        let width = icon.rect.w;
        if !icon.children.iter().any(|c| &*c.name == COUNTER) {
            let mut counter = template.clone();
            counter.name = COUNTER.into();
            if region == ME_MENU {
                counter.params &= !PARENT_CONTEXT;
            }
            counter.rect.x = width - counter.rect.w - COUNTER_MARGIN;
            counter.rect.y = COUNTER_MARGIN;
            icon.children.push(counter);
        }
        let Some(counter) = icon.children.iter_mut().find(|c| &*c.name == COUNTER) else { return };
        counter.visible = count != 0;
        if let Some(text) = counter.find_mut(COUNTER_TEXT) {
            text.caption = if count < 0 { " ".to_string() } else { count.to_string() };
        }
    }

    pub fn fit_counters(&mut self, template: &Node) {
        let Some(text) = template.find(COUNTER_TEXT) else { return };
        let padding = template.rect.w - text.rect.x - text.rect.w;
        fit_counters(&mut self.bar.root, padding);
    }

    pub fn width(&self) -> i32 {
        ICON_REGION_WIDTH * (count_visible_toggles(&self.bar.root) + 1) + RIGHT_PADDING + EXTRA_WIDTH
    }

    pub fn area(&self) -> i32 {
        if self.collapsed {
            return COLLAPSED_AREA;
        }
        let items = self.bar.root.find("toolbar_items").map_or(0, |n| n.rect.x);
        let line = self.bar.root.find("line").filter(|l| l.visible).map_or(0, |n| n.rect.x);
        items + line
    }

    pub fn place(&mut self, width: i32, height: i32) {
        let border = self.border.root.rect;
        self.border.origin = (-BORDER_OVERHANG - border.x, height - (border.h - BORDER_SINK) - border.y);
        self.border.root.resize(width + 2 * BORDER_OVERHANG, border.h);
        let bar_width = self.width();
        let bar = self.bar.root.rect;
        self.bar.root.resize(bar_width, bar.h);
        self.bar.origin = (-bar.x, height - bar.h - bar.y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui::layout::Layout;

    const XML: &str = r#"<layout><window><container x="0" y="0" width="623" height="46" params="0" style="9" name="main_toolbar"><children>
        <container x="0" y="1" width="15" height="46" params="16" style="3" name="arrow_container_left" tags="TOGGLE%2CVISIBLE_ROOM"><children>
          <region x="0" y="-2" width="15" height="45" params="1" style="0" name="collapse_left"/></children></container>
        <boxsizer x="19" y="0" width="607" height="46" params="16" style="0" name="toolbar_items"><children>
          <region x="0" y="1" width="45" height="41" params="1" style="0" name="RECEPTION" tags="TOGGLE%2CVISIBLE_ROOM"/>
          <region x="53" y="1" width="45" height="41" params="1" style="0" name="HOME" tags="TOGGLE%2CVISIBLE_HOTEL"/>
          <region x="106" y="1" width="45" height="41" params="1" style="0" name="GAMES" tags="TOGGLE%2CVISIBLE_ROOM"/>
          <region x="159" y="1" width="45" height="41" params="1" style="0" name="CATALOGUE" tags="TOGGLE%2CVISIBLE_ROOM%2CVISIBLE_HOTEL"/>
          <static_bitmap x="636" y="1" width="1" height="40" params="16" style="3" name="line"/>
        </children><variables><var key="spacing" value="8" type="int"/><var key="padding_vertical" value="1" type="int"/></variables></boxsizer>
      </children></container></window></layout>"#;

    #[test]
    fn room_state_packs_visible_icons_and_sizes_the_bar() {
        let bar = Layout::parse(XML, |_| None).unwrap().root;
        let features = Features { builders_club: true, games: false, stories: false, camera: false };
        let mut b = BottomBar::new(bar.clone(), bar, features);
        b.set_state(BarState::Room);
        let catalogue = b.bar.root.find("CATALOGUE").unwrap().rect;
        assert_eq!((catalogue.x, catalogue.y), (53, 1));
        assert!(!b.bar.root.find("HOME").unwrap().visible);
        assert_eq!(b.area(), 19 + 106);
        assert_eq!(b.width(), 45 * 4 + 160);
    }

    #[test]
    fn counters_hug_their_number_and_keep_the_right_edge() {
        const COUNTER_XML: &str = r#"<layout><window><border x="3" y="0" width="29" height="18" params="262160" style="7" name="unseen_item_container"><children>
            <text x="4" y="0" width="21" height="16" params="4194320" style="100" name="count" caption="999"/>
          </children></border></window></layout>"#;
        let bar = Layout::parse(XML, |_| None).unwrap().root;
        let template = Layout::parse(COUNTER_XML, |_| None).unwrap().root;
        let features = Features { builders_club: true, games: false, stories: false, camera: false };
        let mut b = BottomBar::new(bar.clone(), bar, features);
        b.set_unseen("CATALOGUE", 3, &template);
        b.bar.node_mut("count").unwrap().rect.w = 9;
        b.fit_counters(&template);
        let counter = b.bar.node_mut(COUNTER).unwrap().rect;
        assert_eq!((counter.x, counter.w), (45 - 17, 17));
    }
}
