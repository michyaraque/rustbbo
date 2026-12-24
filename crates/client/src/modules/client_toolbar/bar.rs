use ui::layout::Node;
use ui::param::PARENT_CONTEXT;
use ui::skin::Rect;
use ui::window::Window;

use crate::additions::ToolbarAddition;
use crate::widgets::counter;

const ICON_REGION_WIDTH: i32 = 45;
const RIGHT_PADDING: i32 = 10;
const EXTRA_WIDTH: i32 = 150;
const COLLAPSED_AREA: i32 = 185;
const BORDER_OVERHANG: i32 = 10;
const BORDER_SINK: i32 = 3;
const COUNTER_MARGIN: i32 = 0;
const ME_MENU: &str = "MEMENU";
const ADDITION: &str = "ADDITION_";
const MODEL: &str = "CAMERA";
const LIGHT: Rect = Rect::new(12, 35, 21, 4);
const LIGHT_COLOR: u32 = 0x8f_d3_4e;
const LIGHT_LOOK: [(&str, &str); 4] =
    [("shape", "round_rectangle"), ("radius", "2"), ("stroke_color", "0xff3b3933"), ("stroke_thickness", "1")];
const ITEMS: &str = "toolbar_items";
const LINE: &str = "line";
const ALWAYS: [&str; 4] = ["TOGGLE", "VISIBLE_ROOM", "VISIBLE_HOTEL", "VISIBLE_COLLAPSED"];

fn light() -> Node {
    let vars = LIGHT_LOOK.into_iter().map(|(name, value)| (name.into(), value.into())).collect();
    Node { kind: "shape".into(), rect: LIGHT, color: Some(LIGHT_COLOR), vars, ..Node::default() }
}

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
    pub features: Features,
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
        if region == ME_MENU {
            let mut own_context = template.clone();
            own_context.params &= !PARENT_CONTEXT;
            counter::set(icon, count, &own_context, COUNTER_MARGIN);
        } else {
            counter::set(icon, count, template, COUNTER_MARGIN);
        }
    }

    pub fn set_additions(&mut self, additions: &[ToolbarAddition], counter_template: &Node) {
        let Some(model) = self.bar.root.find(MODEL).cloned() else { return };
        let Some(items) = self.bar.node_mut(ITEMS) else { return };
        items.children.retain(|item| !item.name.starts_with(ADDITION));
        let at = items.children.iter().position(|item| &*item.name == LINE).unwrap_or(items.children.len());
        for (index, addition) in additions.iter().enumerate() {
            let mut item = model.clone();
            item.name = format!("{ADDITION}{}", addition.id).into();
            item.visible = true;
            item.tags = ALWAYS.map(Into::into).into();
            item.vars.insert(ui::layout::TOOL_TIP_CAPTION.into(), addition.tip.as_str().into());
            if let Some(picture) = item.children.first_mut() {
                picture.name = format!("picture_{}", addition.id).into();
                picture.vars.insert("asset_uri".into(), addition.image.as_str().into());
            }
            if addition.is_active {
                item.children.push(light());
            }
            counter::set(&mut item, addition.count.min(i32::MAX as u32) as i32, counter_template, COUNTER_MARGIN);
            items.children.insert(at + index, item);
        }
    }

    pub fn addition(region: &str) -> Option<u32> {
        region.strip_prefix(ADDITION)?.parse().ok()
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
        self.border.resize(width + 2 * BORDER_OVERHANG, border.h);
        let line = self.bar.root.find(LINE).map_or(0, |line| line.rect.w);
        let taken = self.area() + line;
        let bar = self.bar.root.rect;
        self.bar.resize(taken, bar.h);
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
    fn an_icon_that_is_on_has_a_light() {
        let html = HTML.replace("GAMES", "CAMERA");
        let features = Features { builders_club: true, games: false, stories: false, camera: true };
        let mut bar = BottomBar::new(crate::views::fixture(&html), crate::views::fixture(&html), features);
        let addition = |id, is_active| ToolbarAddition { id, image: String::new(), tip: String::new(), count: 0, is_active };
        bar.set_additions(&[addition(1, true), addition(2, false)], &Node::default());
        let lights = |name: &str| bar.bar.root.find(name).map(|icon| icon.children.iter().filter(|child| &*child.kind == "shape").count());
        assert_eq!((lights("ADDITION_1"), lights("ADDITION_2")), (Some(1), Some(0)));
    }

    #[test]
    fn the_bar_never_covers_the_chat_beside_it() {
        let html = HTML.replace("GAMES", "CAMERA");
        let features = Features { builders_club: true, games: false, stories: false, camera: true };
        let mut bar = BottomBar::new(crate::views::fixture(&html), crate::views::fixture(&html), features);
        let addition = |id| ToolbarAddition { id, image: String::new(), tip: String::new(), count: 0, is_active: false };
        for additions in [vec![], vec![addition(1)], vec![addition(1), addition(2)]] {
            bar.set_additions(&additions, &Node::default());
            bar.set_state(BarState::Room);
            bar.place(1920, 900);
            let last = additions.last().map_or("CAMERA".to_owned(), |last| format!("{ADDITION}{}", last.id));
            let icon = bar.bar.rect_of(&last).unwrap();
            assert!(bar.bar.contains(icon.x + icon.w - 1, icon.y + 1), "{last} can be clicked");
            let line = bar.bar.rect_of(LINE).unwrap();
            assert_eq!(bar.bar.bounds().w, line.x + line.w, "nothing is taken past the line after the icons");
        }
    }
}
