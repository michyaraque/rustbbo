use assets::gamedata::Variables;
use ui::layout::Node;
use ui::window::{Context, Window};

use super::compose::{self, CONTENT, Parts};
use super::config::{GRID_SLOTS, LandingConfig, SLOTS, property};
use super::grid::GridLayout;
use super::kit::{Actions, Env, Kit};
use super::live::{Outbox, Reply, Request};
use super::movers::{Bounds, Movers};
use super::portraits::Seat;
use super::widget::{Change, FIXED, Widget};

const TIMING_VARIABLE: &str = "landing.view.bgtiming";
const PLACEHOLDER_PREFIX: &str = "widget_placeholder_";
const BOTTOM_PLACEHOLDER: &str = "widget_placeholder_bottom_slot";
const IMAGE: &str = "asset_uri";
const DIMMER: &str = "right_pane_dimmer";
const NAVIGATOR_PLACER: &str = "navigator_placer";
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
    out: Outbox,
    background: Node,
    scheduling: String,
    timing_code: String,
    movers_code: String,
    layout_images: Vec<(&'static str, Option<Box<str>>)>,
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
        || (node.var(IMAGE).filter(|uri| drawn && !uri.is_empty()).is_none_or(loaded)
            && node.children.iter().all(|c| images_settled(c, loaded)))
}

fn content_children(root: &Node) -> impl Iterator<Item = &Node> {
    root.find(CONTENT).into_iter().flat_map(|c| c.children.iter())
}

impl LandingView {
    pub fn new(mut background: Node, config: LandingConfig, variables: &Variables) -> Self {
        for (name, hidden) in [("warning", true), (DIMMER, config.hides_dimmer)] {
            if let Some(node) = background.find_mut(name).filter(|_| hidden) {
                node.visible = false;
            }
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
        let layout_images = BACKGROUNDS
            .into_iter()
            .filter_map(|name| Some((name, background.find(name)?.var(IMAGE).map(Into::into))))
            .collect();
        let has_grid = compose::has_grid(&background);
        let slots = std::array::from_fn(|i| {
            let slot = has_grid.then_some(&config.slots[i])?;
            Widget::create(&slot.widget, i + 1, slot.conf.clone(), slot.conf.clone())
        });
        let grid = GridLayout::new(config.left_pane, config.right_pane, config.ignore_bottom_right, (background.rect.w, background.rect.h));
        Self {
            config,
            actions: Actions::default(),
            out: Outbox::default(),
            background,
            scheduling: property(variables, TIMING_VARIABLE),
            timing_code: String::new(),
            movers_code: String::new(),
            layout_images,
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
        std::mem::take(&mut self.out.requests)
    }

    pub fn navigator_position(&self) -> Option<(i32, i32)> {
        fn walk(node: &Node, origin: (i32, i32)) -> Option<(i32, i32)> {
            let at = (origin.0 + node.rect.x, origin.1 + node.rect.y);
            if *node.name == *NAVIGATOR_PLACER { Some(at) } else { node.children.iter().find_map(|child| walk(child, at)) }
        }
        let origin = compose::centred_origin(&self.background, self.screen);
        walk(&self.background, origin)
    }

    pub fn activate(&mut self, now: f64, screen: (i32, i32)) {
        self.out.now = now;
        self.screen = screen;
        let Self { fixed, slots, out, .. } = self;
        for widget in fixed.iter_mut().map(|(_, w)| w).chain(slots.iter_mut().flatten()) {
            widget.refresh(out);
        }
        self.out.push(Request::TimingCode(self.scheduling.clone()));
        self.resize = true;
        self.dirty = true;
    }

    pub fn receive(&mut self, reply: &Reply, now: f64) {
        self.out.now = now;
        let Self { fixed, slots, out, .. } = self;
        for widget in fixed.iter_mut().map(|(_, w)| w).chain(slots.iter_mut().flatten()) {
            widget.receive(reply, out);
        }
    }

    pub fn on_timing_code(&mut self, variables: &Variables, scheduling: String, code: String, now: f64) {
        if scheduling == self.scheduling {
            self.set_backgrounds(variables, &code);
            self.movers.initialize(variables, &self.timing_code);
            self.movers_code = std::mem::replace(&mut self.timing_code, code.clone());
            self.timed = true;
            self.dirty = true;
        }
        self.receive(&Reply::TimingCode { scheduling, code }, now);
    }

    pub fn is_laid_out_as(&self, config: &LandingConfig, variables: &Variables) -> bool {
        self.config == *config && self.scheduling == property(variables, TIMING_VARIABLE)
    }

    pub fn renew_pictures(&mut self, variables: &Variables) {
        if !self.timed {
            return;
        }
        for (name, image) in &self.layout_images {
            let Some(node) = self.background.find_mut(name) else { continue };
            match image {
                Some(image) => node.vars.insert(IMAGE.into(), image.clone()),
                None => node.vars.remove(IMAGE),
            };
        }
        let code = std::mem::take(&mut self.timing_code);
        self.set_backgrounds(variables, &code);
        self.timing_code = code;
        self.movers.renew(variables, &self.movers_code);
        self.dirty = true;
    }

    pub fn click(&mut self, path: &[String], now: f64) {
        self.out.now = now;
        let Self { fixed, slots, out, .. } = self;
        for widget in fixed.iter_mut().map(|(_, w)| w).chain(slots.iter_mut().flatten()) {
            widget.click(path, out);
        }
    }

    pub fn hover(&mut self, x: i32, y: i32) {
        let Some(window) = self.window.as_mut() else { return };
        window.hover(x, y, false);
        let path = window.hit(x, y).unwrap_or_default();
        self.widgets_mut().for_each(|widget| widget.hover(&path));
    }

    pub fn seats(&mut self) -> impl Iterator<Item = &mut Seat> {
        self.widgets_mut().flat_map(|widget| widget.seats().iter_mut())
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
                node.vars.insert(IMAGE.into(), uri.into());
            }
        }
    }

    pub fn settled(&self, loaded: impl Fn(&str) -> bool) -> bool {
        self.timed && self.window.as_ref().is_some_and(|w| images_settled(&w.root, &loaded))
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
        self.out.now = env.now;
        let Self { config, actions, out, background, fixed, slots, separators, grid, movers, window, movers_path, dirty, resize, .. } =
            self;
        let mut kit = Kit::new(env, config, actions);
        let mut patched = false;
        for widget in fixed.iter_mut().map(|(_, w)| w).chain(slots.iter_mut().flatten()) {
            match widget.prepare(&mut kit, out) {
                Change::None => {}
                Change::Replaced => *dirty = true,
                Change::Redrawn => {
                    let swapped = !*dirty
                        && window
                            .as_mut()
                            .zip(widget.content())
                            .is_some_and(|(window, content)| compose::patch(&mut window.root, content.node()));
                    patched |= swapped;
                    *dirty |= !swapped;
                }
            }
        }
        let separators =
            separators.get_or_insert_with(|| kit.config.separators.clone().map(|t| t.map(|t| compose::separator(&mut kit, &t))));
        if !*dirty && !*resize {
            if let Some(window) = window.as_mut().filter(|_| patched) {
                window.hover(pointer.0, pointer.1, false);
            }
            return;
        }
        let input = compose::grid_input(&kit, slots, separators);
        let placement = if std::mem::take(resize) { grid.resize_to(screen, &input) } else { grid.apply(&input) };
        let parts = Parts { background, fixed, slots, separators, movers };
        let root = compose::compose(&kit, &parts, &placement, screen);
        *movers_path = compose::movers_path(&root);
        let mut composed = Window::new(root).in_context(Context::Room);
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
