use assets::gamedata::Variables;
use proto::messages::{BonusRareInfo, SecondsUntil};
use ui::layout::Node;
use ui::window::{Context, Window};

use super::compose::{self, CONTENT, Parts};
use super::config::{GRID_SLOTS, LandingConfig, SLOTS, property};
use super::grid::GridLayout;
use super::kit::{Actions, Env, Kit, Request};
use super::movers::{Bounds, Movers};
use super::widget::{FIXED, Widget};

const TIMING_VARIABLE: &str = "landing.view.bgtiming";
const PLACEHOLDER_PREFIX: &str = "widget_placeholder_";
const BOTTOM_PLACEHOLDER: &str = "widget_placeholder_bottom_slot";
const BACKGROUNDS: [&str; 9] = [
    "background_back",
    "background_front",
    "background_gradient_top",
    "background_hotel_top",
    "background_gradient",
    "background_right",
    "background_horizon",
    "background_left",
    "background_left_bottom",
];

pub struct LandingView {
    pub config: LandingConfig,
    pub actions: Actions,
    requests: Vec<Request>,
    background: Node,
    scheduling: String,
    timing_code: String,
    timed: bool,
    fixed: Vec<(String, Widget)>,
    slots: [Option<Widget>; GRID_SLOTS],
    separators: Option<[Option<Node>; 2]>,
    grid: GridLayout,
    movers: Movers,
    pub window: Option<Window>,
    movers_path: Option<(usize, usize)>,
    screen: (i32, i32),
    dirty: bool,
    resize: bool,
}

fn images_settled(node: &Node, loaded: &impl Fn(&str) -> bool) -> bool {
    let drawn = node.rect.w > 0 && node.rect.h > 0;
    !node.visible
        || (node.var("asset_uri").filter(|uri| drawn && !uri.is_empty()).is_none_or(loaded) && node.children.iter().all(|c| images_settled(c, loaded)))
}

fn content_children(root: &Node) -> impl Iterator<Item = &Node> {
    root.find(CONTENT).into_iter().flat_map(|c| c.children.iter())
}

impl LandingView {
    pub fn new(template: &Node, variables: &Variables) -> Self {
        let config = LandingConfig::load(variables);
        let mut background = template.clone();
        if let Some(warning) = background.find_mut("warning") {
            warning.visible = false;
        }
        if let Some(bottom) = background.find_mut(CONTENT).and_then(|c| c.children.iter_mut().find(|c| &*c.name == BOTTOM_PLACEHOLDER)) {
            match config.slots[SLOTS - 1].widget.as_str() {
                "" => bottom.visible = false,
                name => bottom.name = format!("{PLACEHOLDER_PREFIX}{name}").into(),
            }
        }
        let fixed = FIXED
            .iter()
            .filter_map(|kind| {
                let placeholder = format!("{PLACEHOLDER_PREFIX}{kind}");
                content_children(&background).any(|c| *c.name == *placeholder).then_some(())?;
                let scheduling = property(variables, "landing.view.dynamic.slot.0.conf");
                Widget::create(kind, 0, String::new(), scheduling).map(|w| (placeholder, w))
            })
            .collect();
        let slots = std::array::from_fn(|i| {
            let slot = &config.slots[i];
            Widget::create(&slot.widget, i + 1, slot.conf.clone(), slot.conf.clone())
        });
        let grid = GridLayout::new(config.left_pane, config.right_pane, config.ignore_bottom_right);
        Self {
            config,
            actions: Actions::default(),
            requests: Vec::new(),
            background,
            scheduling: property(variables, TIMING_VARIABLE),
            timing_code: String::new(),
            timed: false,
            fixed,
            slots,
            separators: None,
            grid,
            movers: Movers::default(),
            window: None,
            movers_path: None,
            screen: (0, 0),
            dirty: true,
            resize: true,
        }
    }

    fn widgets_mut(&mut self) -> impl Iterator<Item = &mut Widget> {
        self.fixed.iter_mut().map(|(_, w)| w).chain(self.slots.iter_mut().flatten())
    }

    pub fn take_requests(&mut self) -> Vec<Request> {
        std::mem::take(&mut self.requests)
    }

    pub fn activate(&mut self) {
        for widget in self.fixed.iter().map(|(_, w)| w).chain(self.slots.iter().flatten()) {
            widget.refresh(&mut self.requests);
        }
        self.requests.push(Request::TimingCode(self.scheduling.clone()));
        self.resize = true;
        self.dirty = true;
    }

    pub fn on_seconds_until(&mut self, reply: &SecondsUntil, now: f64) {
        self.widgets_mut().for_each(|widget| widget.on_seconds_until(reply, now));
    }

    pub fn on_bonus_rare(&mut self, info: &BonusRareInfo) {
        self.widgets_mut().for_each(|widget| widget.on_bonus_rare(info));
    }

    pub fn on_timing_code(&mut self, variables: &Variables, scheduling: &str, code: &str) {
        if scheduling == self.scheduling {
            self.set_backgrounds(variables, code);
            self.movers.initialize(variables, &self.timing_code);
            self.timing_code = code.to_string();
            self.timed = true;
            self.dirty = true;
        }
        for widget in self.widgets_mut() {
            widget.on_timing_code(scheduling, code);
        }
    }

    fn set_backgrounds(&mut self, variables: &Variables, code: &str) {
        let prefix = if code.is_empty() { String::new() } else { format!("{code}.") };
        for name in BACKGROUNDS {
            let Some(node) = self.background.find_mut(name) else { continue };
            if property(variables, &format!("landing.view.{prefix}{name}.visible")) == "false" {
                node.visible = false;
                continue;
            }
            node.visible = true;
            let uri = property(variables, &format!("landing.view.{prefix}{name}.uri"));
            if !uri.is_empty() {
                node.vars.insert("asset_uri".into(), uri.into());
            }
        }
    }

    pub fn fit_images(&mut self, image: impl Fn(&str) -> Option<(i32, i32)>) {
        let mut changed = false;
        for widget in self.widgets_mut() {
            if let Some(size) = widget.bitmap_uri().and_then(&image) {
                widget.fit_bitmap(size);
                changed = true;
            }
        }
        self.dirty |= changed;
    }

    pub fn settled(&self, loaded: impl Fn(&str) -> bool) -> bool {
        self.timed && self.window.as_ref().is_some_and(|w| images_settled(&w.root, &loaded))
    }

    pub fn set_avatar_size(&mut self, size: (i32, i32)) {
        let mut changed = false;
        for widget in self.widgets_mut() {
            changed |= widget.set_avatar_size(size);
        }
        self.dirty |= changed;
    }

    pub fn update_movers(&mut self, ms: f64, image: impl Fn(&str) -> Option<(i32, i32)>) {
        if self.movers.is_empty() {
            return;
        }
        let bounds = Bounds { width: self.screen.0, height: self.screen.1, desktop_height: self.screen.1 };
        self.movers.update(ms, bounds, image);
        let (Some(window), Some((content, movers))) = (self.window.as_mut(), self.movers_path) else { return };
        if let Some(container) = window.root.children.get_mut(content).and_then(|c| c.children.get_mut(movers)) {
            if container.children.len() != self.movers.len() {
                self.dirty = true;
                return;
            }
            self.movers.place(&mut container.children);
        }
    }

    pub fn prepare(&mut self, env: Env, screen: (i32, i32), pointer: (i32, i32)) {
        if screen != self.screen {
            self.screen = screen;
            self.resize = true;
        }
        let Self { config, actions, requests, background, fixed, slots, separators, grid, movers, window, movers_path, dirty, resize, .. } = self;
        let mut kit = Kit::new(env, config, actions);
        for widget in fixed.iter_mut().map(|(_, w)| w).chain(slots.iter_mut().flatten()) {
            *dirty |= widget.prepare(&mut kit, requests);
        }
        let separators =
            separators.get_or_insert_with(|| kit.config.separators.clone().map(|t| t.map(|t| compose::separator(&mut kit, &t))));
        if !*dirty && !*resize {
            return;
        }
        let input = compose::grid_input(&kit, slots, separators);
        let placement = if std::mem::take(resize) { grid.resize_to(screen, &input) } else { grid.apply(&input) };
        let parts = Parts { background, fixed, slots, separators, movers };
        let root = compose::compose(&kit, &parts, &placement, screen);
        *movers_path = compose::movers_path(&root);
        let mut composed = Window::new(root).in_context(Context::Widgets);
        composed.hover(pointer.0, pointer.1, false);
        *window = Some(composed);
        *dirty = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui::skin::Rect;

    fn image(uri: &str, w: i32) -> Node {
        let mut node = Node { rect: Rect::new(0, 0, w, 10), ..Node::default() };
        node.vars.insert("asset_uri".into(), uri.into());
        node
    }

    #[test]
    fn only_drawn_images_with_an_address_hold_the_view_back() {
        let mut root = Node { children: vec![image("a", 10), image("", 10), image("b", 0)], ..Node::default() };
        assert!(images_settled(&root, &|uri: &str| uri == "a"));
        root.children.push(image("c", 10));
        assert!(!images_settled(&root, &|uri: &str| uri == "a"));
        root.children[3].visible = false;
        assert!(images_settled(&root, &|uri: &str| uri == "a"));
    }
}
