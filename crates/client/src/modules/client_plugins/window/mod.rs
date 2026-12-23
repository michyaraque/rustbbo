mod board;
mod elements;
mod embedded;
mod letters;
mod markup;
mod measures;
mod names;
mod page;
mod palette;
mod pictures;
mod question;

mod seat;
mod shares;
mod style;
mod tabs;
mod tidy;

use plugins::actions::{Argument, Panel as Side, Place};
use plugins::ui::Widget;
use ui::skin::Rect;
use ui::window::{Context, Window};

use self::board::Board;
pub use self::board::Outcome;
pub use self::embedded::Embedded;
pub use self::markup::FRAME;
pub use self::pictures::{Painter, Subject, avatar_size};
pub use self::question::{Answer, Asker, Purpose, Writes};
pub use self::tidy::{shorten, tidy};
use super::cover::Cover;
use super::running::Running;
use crate::host::{Ctx, Event, Frame};
use crate::windows::view_panel::{Panel, is_close};

const SCREEN_MARGIN: i32 = 60;
const LEAST: (i32, i32) = (180, 90);
const LEAST_ROOM: i32 = 60;
const FRAME_HEIGHT: i32 = 60;
const CARD_WIDTH: i32 = 190;
const SETTINGS_WIDTH: i32 = 380;

pub enum Step {
    Nothing,
    Close,
    Did(Outcome),
}

/// A window of a plugin on the screen.
pub struct PluginWindow {
    pub plugin: String,
    pub action: usize,
    pub given: Argument,
    pub panel: Option<Side>,
    pub is_hidden: bool,
    title: String,
    size: (i32, i32),
    is_resizable: bool,
    screen: (i32, i32),
    board: Board,
    frame: Panel,
}

pub struct Shape {
    pub title: String,
    pub size: (i32, i32),
    pub is_resizable: bool,
}

fn shape(plugin: &Running, action: usize) -> Option<Shape> {
    plugin.action(action)?.places.iter().find_map(|place| match place {
        Place::Window { title, width, height, is_resizable } => Some(Shape {
            title: plugin.cover().phrases().say(title),
            size: ((*width as i32).max(LEAST.0), *height as i32),
            is_resizable: *is_resizable,
        }),
        Place::Settings => Some(Shape { title: plugin.cover().name().to_owned(), size: (SETTINGS_WIDTH, 0), is_resizable: false }),
        Place::Tab { label, .. } => {
            Some(Shape { title: plugin.cover().phrases().say(label), size: (SETTINGS_WIDTH, 0), is_resizable: false })
        }
        _ => None,
    })
}

fn room(ctx: &Ctx) -> (i32, i32) {
    let (width, height) = ctx.state.screen.size();
    (width - 2, (height - SCREEN_MARGIN).max(LEAST_ROOM + FRAME_HEIGHT))
}

impl PluginWindow {
    pub fn open(ctx: &mut Ctx, plugin: &Running, action: usize, widgets: Vec<Widget>, at: Option<Rect>) -> Option<Self> {
        Self::shaped(ctx, plugin.cover(), (action, shape(plugin, action)?), widgets, at)
    }

    /// One with nothing drawn in it yet.
    fn blank(ctx: &mut Ctx, plugin: &Cover, action: usize, Shape { title, size, is_resizable }: Shape) -> Self {
        Self {
            plugin: plugin.about().id.clone(),
            action,
            given: Argument::Nothing,
            panel: None,
            is_hidden: false,
            title,
            size,
            is_resizable,
            screen: ctx.state.screen.size(),
            board: Board::new(),
            frame: Panel::of(ctx, Window::new(ui::layout::Node::default())),
        }
    }

    /// A window that is not of any method of a plugin.
    pub fn shaped(ctx: &mut Ctx, plugin: &Cover, (action, shape): (usize, Shape), widgets: Vec<Widget>, at: Option<Rect>) -> Option<Self> {
        let Shape { title, mut size, is_resizable } = shape;
        if let Some(at) = at.filter(|_| is_resizable) {
            size = (at.w.max(LEAST.0), at.h.max(LEAST.1));
        }
        let mut window = Self::blank(ctx, plugin, action, Shape { title, size, is_resizable });
        window.board.fill(ctx, plugin, widgets);
        let root = window.compose(ctx, plugin)?;
        let panel = Panel::of(ctx, Window::new(root));
        window.frame = match at {
            Some(at) => panel.at((at.x, at.y)),
            None => panel.centred(),
        };
        window.frame.window.set_scalable(is_resizable);
        Some(window)
    }

    /// A panel beside the room, which has no frame and cannot be moved.
    pub fn card(
        ctx: &mut Ctx,
        plugin: &Cover,
        action: usize,
        (title, at): (String, Side),
        given: Argument,
        widgets: Vec<Widget>,
    ) -> Option<Self> {
        let shape = Shape { title, size: (CARD_WIDTH, 0), is_resizable: false };
        let mut card = Self { given, panel: Some(at), is_hidden: true, ..Self::blank(ctx, plugin, action, shape) };
        card.board.fill(ctx, plugin, widgets);
        let root = card.compose(ctx, plugin)?;
        card.frame = Panel::of(ctx, Window::new(root).in_context(Context::Widgets)).anchored();
        Some(card)
    }

    pub fn size(&self) -> (i32, i32) {
        let rect = self.frame.window.root.rect;
        (rect.w, rect.h)
    }

    pub fn put(&mut self, origin: (i32, i32)) {
        self.frame.window.origin = origin;
        self.is_hidden = false;
    }

    fn compose(&self, ctx: &mut Ctx, plugin: &Cover) -> Option<ui::layout::Node> {
        if self.panel.is_some() {
            return self.board.card(ctx, plugin, &self.title, CARD_WIDTH);
        }
        let (width, height) = room(ctx);
        let width = self.size.0.min(width);
        if self.size.1 > 0 {
            let inside = (self.size.1.min(height) - FRAME_HEIGHT).max(LEAST_ROOM);
            return self.board.frame(ctx, plugin, &self.title, (width, Some(inside)));
        }
        let root = self.board.frame(ctx, plugin, &self.title, (width, None))?;
        if root.rect.h <= height {
            return Some(root);
        }
        self.board.frame(ctx, plugin, &self.title, (width, Some(height - FRAME_HEIGHT)))
    }

    pub fn raise(&mut self, ctx: &mut Ctx) {
        ctx.state.ui.activate(self.frame.window.id());
    }

    pub fn leave(&self, ctx: &mut Ctx) {
        self.board.leave(ctx);
    }

    /// Where it is, to open it there the next time.
    pub fn place(&self) -> Rect {
        let (x, y) = self.frame.window.origin;
        Rect::new(x, y, self.size.0, self.size.1)
    }

    pub fn show(&mut self, ctx: &mut Ctx, plugin: &Cover, widgets: Vec<Widget>) {
        if !self.board.shows(&widgets) {
            self.board.fill(ctx, plugin, widgets);
            self.rebuild(ctx, plugin);
        }
        self.board.agree(ctx);
    }

    fn rebuild(&mut self, ctx: &mut Ctx, plugin: &Cover) {
        let Some(mut root) = self.compose(ctx, plugin) else { return };
        let mut old = std::mem::take(&mut self.frame.window.root).into_node();
        Board::keep_scroll(&mut old, &mut root, &self.board);
        self.frame.window.replace_root(root);
        self.frame.window.set_scalable(self.is_resizable);
        self.frame.resettle();
        let (x, y) = ctx.state.ui.mouse;
        self.frame.window.hover(x, y, false);
    }

    pub fn typed(&mut self, ctx: &Ctx) -> Option<Outcome> {
        self.board.typed(ctx).map(Outcome::Touched)
    }

    pub fn event(&mut self, ctx: &mut Ctx, event: &Event) -> Step {
        let had_popup = self.board.has_popup() && matches!(event, Event::Click { .. } | Event::Wheel { .. });
        let followed = self.board.follow(ctx, event);
        if let Some(outcome) = followed {
            return Step::Did(outcome);
        }
        if had_popup {
            return Step::Nothing;
        }
        if let Event::Press { x, y } = *event {
            let (x, y) = (x as i32, y as i32);
            let window = &self.frame.window;
            if window.accepts(&ctx.state.ui, x, y)
                && let Some(path) = window.hit(x, y)
                && let Some(outcome) = self.board.press(window, &path, x)
            {
                return Step::Did(outcome);
            }
        }
        let Some(path) = self.frame.clicked(&ctx.state.ui, event) else { return Step::Nothing };
        if is_close(&path) {
            return Step::Close;
        }
        self.board.click(ctx, &self.frame.window, &path).map_or(Step::Nothing, Step::Did)
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame, plugin: &Cover) {
        if self.is_hidden {
            return;
        }
        let screen = ctx.state.screen.size();
        if std::mem::replace(&mut self.screen, screen) != screen {
            self.rebuild(ctx, plugin);
        }
        if let Some((width, height)) = self.frame.window.take_resize() {
            let before = if self.size.1 > 0 { self.size.1 } else { self.frame.window.root.rect.h - height };
            self.size = ((self.size.0 + width).max(LEAST.0), (before + height).max(LEAST.1));
            self.rebuild(ctx, plugin);
        }
        if self.board.turns_field(ctx)
            && let Some(root) = self.frame.window.root.find_mut(markup::FRAME)
        {
            self.board.write_fields(ctx, root);
        }
        let pictures = self.board.paint(ctx, plugin);
        self.frame.draw(ctx, frame, &pictures);
        self.board.draw_popup(ctx, frame);
    }
}
