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

    const HTML: &str = r#"<div theme="classic" id="main_toolbar" class="absolute skin-9" params="">
          <div id="arrow_container_left" class="skin-3" tags="TOGGLE,VISIBLE_ROOM" params="use_parent_graphic_context">
            <ui-region id="collapse_left"/>
          </div>
          <ui-boxsizer id="toolbar_items" params="use_parent_graphic_context" padding_vertical="1" spacing="8">
            <ui-region id="RECEPTION" tags="TOGGLE,VISIBLE_ROOM"/>
            <ui-region id="HOME" tags="TOGGLE,VISIBLE_HOTEL"/>
            <ui-region id="GAMES" tags="TOGGLE,VISIBLE_ROOM"/>
            <ui-region id="CATALOGUE" tags="TOGGLE,VISIBLE_ROOM,VISIBLE_HOTEL"/>
            <img id="line" class="skin-3" params="use_parent_graphic_context"/>
          </ui-boxsizer>
        </div>

        <style>
        #main_toolbar {
          width: 623px;
          height: 46px;
        }

        #arrow_container_left {
          top: 1px;
          width: 15px;
          height: 46px;
        }

        #collapse_left {
          top: -2px;
          width: 15px;
          height: 45px;
        }

        #toolbar_items {
          left: 19px;
          width: 607px;
          height: 46px;
        }

        #RECEPTION {
          top: 1px;
          width: 45px;
          height: 41px;
        }

        #HOME {
          left: 53px;
          top: 1px;
          width: 45px;
          height: 41px;
        }

        #GAMES {
          left: 106px;
          top: 1px;
          width: 45px;
          height: 41px;
        }

        #CATALOGUE {
          left: 159px;
          top: 1px;
          width: 45px;
          height: 41px;
        }

        #line {
          left: 636px;
          top: 1px;
          width: 1px;
          height: 40px;
        }
        </style>"#;

    #[test]
    fn room_state_packs_visible_icons_and_sizes_the_bar() {
        let bar = crate::views::fixture(HTML);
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
        const COUNTER_HTML: &str = r#"<ui-border theme="classic" id="unseen_item_container" class="absolute skin-7" params="use_parent_graphic_context on_resize_align_right">
              <span id="count" class="skin-100" params="use_parent_graphic_context reflect_horizontal_resize_to_parent">999</span>
            </ui-border>

            <style>
            #unseen_item_container {
              left: 3px;
              width: 29px;
              height: 18px;
            }

            #count {
              left: 4px;
              width: 21px;
              height: 16px;
            }
            </style>"#;
        let bar = crate::views::fixture(HTML);
        let template = crate::views::fixture(COUNTER_HTML);
        let features = Features { builders_club: true, games: false, stories: false, camera: false };
        let mut b = BottomBar::new(bar.clone(), bar, features);
        b.set_unseen("CATALOGUE", 3, &template);
        b.bar.node_mut("count").unwrap().rect.w = 9;
        b.fit_counters(&template);
        let counter = b.bar.node_mut(COUNTER).unwrap().rect;
        assert_eq!((counter.x, counter.w), (45 - 17, 17));
    }
}
