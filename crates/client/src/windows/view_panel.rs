use render::Quad;
use ui::layout::{Node, localize};
use ui::window::Window;

use crate::content::UiContent;
use crate::content::localization::fill;
use crate::engine::text::TextCache;
use crate::host::{Ctx, Event, Frame, State};
use crate::modules::game_messenger::time::friendly_key;
use crate::widgets::{composite, countdown};
use crate::windows::html_labels::HtmlLabels;
use crate::windows::{WindowPainter, autosize, modal, panel::wheel};

const STAMP_INTERVAL: f64 = 60.0;
pub const AGO: &str = ".ago";
const STAMP_THRESHOLD: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    Window,
    Modal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Placement {
    Settled,
    Centred,
    Raised,
}

struct Stamp {
    name: &'static str,
    since: f64,
}

struct Count {
    name: &'static str,
    digits: usize,
    seconds: i32,
    since: f64,
    shown: i32,
}

impl Count {
    fn left(&self, now: f64) -> i32 {
        (self.seconds - (now - self.since) as i32).max(0)
    }
}

pub struct Panel {
    pub window: Window,
    pub labels: HtmlLabels,
    layer: Layer,
    grab: Option<(i32, i32)>,
    placement: Placement,
    fitted: (i32, i32),
    unsettled: bool,
    raise: bool,
    stamps: Vec<Stamp>,
    stamped: f64,
    count: Option<Count>,
}

pub fn template(state: &mut State, view: &str) -> Option<Node> {
    let boot = state.boot.clone()?;
    let (ui, texts) = (&boot.content.ui, &boot.gamedata.texts);
    let mut root = state.views.root(view, ui, texts, &mut state.text, &[])?;
    composite::build(&mut root, ui, &|text: &str| localize(text, |key| texts.get(key)));
    Some(root)
}

pub fn friendly(state: &State, seconds: f64, suffix: &str, threshold: f64) -> String {
    let (key, amount) = friendly_key(seconds, suffix, threshold);
    let text = state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(&key)).unwrap_or(key);
    fill(&text, "amount", &amount.to_string())
}

impl Panel {
    pub fn open(ctx: &mut Ctx, view: &str, layer: Layer) -> Option<Self> {
        let root = template(ctx.state, view)?;
        let window = if layer == Layer::Modal { modal::window(root) } else { Window::new(root) };
        Some(Self { layer, ..Self::of(ctx, window) })
    }

    pub fn of(ctx: &Ctx, window: Window) -> Self {
        Self {
            window,
            labels: HtmlLabels::default(),
            layer: Layer::Window,
            grab: None,
            placement: Placement::Settled,
            fitted: (0, 0),
            unsettled: true,
            raise: true,
            stamps: Vec::new(),
            stamped: ctx.time(),
            count: None,
        }
    }

    pub fn centred(mut self) -> Self {
        self.placement = Placement::Centred;
        self
    }

    pub fn raised(mut self) -> Self {
        self.placement = Placement::Raised;
        self
    }

    pub fn measured(mut self) -> Self {
        self.unsettled = false;
        self
    }

    pub fn anchored(mut self) -> Self {
        self.window.anchored = true;
        self.raise = false;
        self
    }

    pub fn at(mut self, origin: (i32, i32)) -> Self {
        self.window.origin = origin;
        self
    }

    pub fn resettle(&mut self) {
        self.unsettled = true;
    }

    pub fn caption(&mut self, name: &str, text: impl Into<String>) {
        self.window.caption(name, text);
        self.unsettled = true;
    }

    pub fn title(&mut self, text: &str) {
        let root = match self.layer {
            Layer::Window => Some(&mut *self.window.root),
            Layer::Modal => modal::dialog_mut(&mut self.window),
        };
        if let Some(root) = root {
            root.set_caption(text);
        }
    }

    pub fn image(&mut self, name: &str, asset: impl Into<Box<str>>) {
        if let Some(node) = self.window.node_mut(name) {
            node.vars.insert("asset_uri".into(), asset.into());
        }
    }

    pub fn show(&mut self, name: &str, visible: bool) {
        self.window.show(name, visible);
        self.unsettled = true;
    }

    pub fn html(&mut self, state: &mut State, name: &str, html: &str) {
        let Some(boot) = state.boot.clone() else { return };
        if let Some(node) = self.window.node_mut(name) {
            self.labels.attach(node, name, html, &boot.content.ui, &mut state.text);
            self.unsettled = true;
        }
    }

    pub fn stamp(&mut self, state: &State, name: &'static str, seconds_ago: f64, now: f64) {
        self.stamps.push(Stamp { name, since: now - seconds_ago });
        self.write_stamps(state, now);
    }

    fn write_stamps(&mut self, state: &State, now: f64) {
        self.stamped = now;
        for stamp in &self.stamps {
            if let Some(label) = self.window.node_mut(stamp.name).and_then(|node| node.children.first_mut()) {
                label.caption = friendly(state, (now - stamp.since).max(0.0), AGO, STAMP_THRESHOLD);
            }
        }
        self.unsettled = true;
    }

    pub fn count_down(&mut self, name: &'static str, digits: usize, seconds: i32, now: f64) {
        if seconds >= 0 {
            self.count = Some(Count { name, digits, seconds, since: now, shown: -1 });
        }
    }

    pub fn tick(&mut self, state: &mut State, now: f64) {
        if !self.stamps.is_empty() && now - self.stamped >= STAMP_INTERVAL {
            self.write_stamps(state, now);
        }
        let Some((name, digits, left)) = self.count.as_mut().and_then(|count| {
            let left = count.left(now);
            (std::mem::replace(&mut count.shown, left) != left).then_some((count.name, count.digits, left))
        }) else {
            return;
        };
        let Some(boot) = state.boot.clone() else { return };
        let clock =
            countdown::clock(&boot.content.ui.landing.countdown.root, digits, left, |key| boot.gamedata.texts.get(key).unwrap_or_default());
        let mut clock = sized(clock, &boot.content.ui, &mut state.text);
        if let Some(widget) = self.window.node_mut(name) {
            countdown::paint(&mut clock, widget);
            widget.children = vec![clock];
        }
    }

    pub fn clicked(&mut self, ui: &ui::window::Frame, event: &Event) -> Option<Vec<String>> {
        match *event {
            Event::Press { x, y } => {
                let (x, y) = (x as i32, y as i32);
                if self.layer == Layer::Window && self.window.accepts(ui, x, y) && self.window.drag_handle(x, y) {
                    self.grab = Some((x - self.window.origin.0, y - self.window.origin.1));
                }
            }
            Event::Release { .. } => self.grab = None,
            Event::Hover { x, y } => {
                let (x, y) = (x as i32, y as i32);
                if let Some((dx, dy)) = self.grab {
                    self.window.origin = (x - dx, y - dy);
                }
                self.window.hover(x, y, false);
            }
            Event::Wheel { steps, x, y } => {
                if self.window.accepts(ui, x as i32, y as i32) {
                    wheel(&mut self.window, steps, x as i32, y as i32);
                }
            }
            Event::Click { x, y } => {
                let (x, y) = (x as i32, y as i32);
                if self.window.accepts(ui, x, y) && !self.window.is_disabled_at(x, y) {
                    return self.window.hit(x, y);
                }
            }
            _ => {}
        }
        None
    }

    pub fn settle(&mut self, state: &mut State) {
        let screen = state.screen.size();
        if std::mem::take(&mut self.unsettled) {
            let Some(boot) = state.boot.clone() else { return };
            autosize(&mut self.window, &boot.content.ui, &mut state.text);
            composite::settle(&mut self.window.root);
            self.fitted = (0, 0);
        }
        if self.layer == Layer::Modal {
            if self.fitted != screen {
                self.fitted = screen;
                modal::fit(&mut self.window, screen);
            }
            return;
        }
        let placement = std::mem::replace(&mut self.placement, Placement::Settled);
        if placement != Placement::Settled {
            self.window.center(screen);
        }
        if placement == Placement::Raised {
            self.window.origin.1 /= 4;
        }
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame, slots: &[(&str, &[Quad])]) {
        self.settle(ctx.state);
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return };
        self.labels.draw(&self.window, &mut state.text);
        let bitmaps: Vec<(&str, &[Quad])> = self.labels.bitmaps().chain(slots.iter().copied()).collect();
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&bitmaps)
            .window(&mut self.window, &mut state.ui);
        if std::mem::take(&mut self.raise) {
            state.ui.activate(self.window.id());
        }
    }
}

fn sized(node: Node, ui: &UiContent, text: &mut TextCache) -> Node {
    let mut window = Window::new(node);
    autosize(&mut window, ui, text);
    window.root.into_node()
}

pub fn has(path: &[String], name: &str) -> bool {
    path.iter().any(|part| part == name)
}

pub fn is_close(path: &[String]) -> bool {
    has(path, "header_button_close")
}
