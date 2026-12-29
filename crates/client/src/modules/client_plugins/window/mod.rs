mod board;
mod canvas;
mod coat;
mod dragging;
mod elements;
mod embedded;
mod folding;
mod letters;
mod markup;
mod measures;
mod names;
mod page;
mod palette;
mod pictures;
mod popover;
mod question;
mod search_menu;
mod seat;
mod shares;
mod slot;
mod stretching;
mod strip;
mod style;
mod tabs;
mod tidy;

use plugins::actions::{Argument, Panel as Side, Place};
use plugins::keys::Shortcut;
use plugins::ui::{Change, Touch, Widget};
use plugins::windows::Page;
use ui::scrollbar::Range;
use ui::skin::Rect;
use ui::window::{Context, Window, WindowId};

pub use self::board::Outcome;
use self::board::{Board, Layout, Painted};
use self::canvas::Reply;
use self::dragging::Dragging;
pub use self::embedded::Embedded;
use self::folding::Folding;
pub use self::markup::FRAME;
use self::names::Name;
pub use self::pictures::{Painter, Subject, avatar_size};
use self::popover::{Anchor, Bar, Popover};
pub use self::question::{Answer, Asker, Purpose, Writes};
use self::stretching::Stretching;
use self::strip::Lean;
use self::style::LIST_BAR;
pub use self::tidy::{shorten, tidy, touch_pictures};
use super::cover::Cover;
use super::running::Running;
use crate::host::{Ctx, Event, Frame};
use crate::windows::WindowPainter;
use crate::windows::lists;
use crate::windows::path::{has, is_close};
use crate::windows::view_panel::Panel;

const SCREEN_MARGIN: i32 = 60;
const LEAST: (i32, i32) = (180, 90);
const LEAST_ROOM: i32 = 60;
const FRAME_HEIGHT: i32 = 60;
const CARD_WIDTH: i32 = 190;
const INLAY_WIDTH: i32 = 170;
const SECTION_FRAME: i32 = 42;
const SETTINGS_WIDTH: i32 = 380;
const ABOVE_GAP: i32 = 5;
const UPRIGHT_LEFT: i32 = 12;
const UPRIGHT_FLOOR: i32 = 236;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Home {
    Side,
    Stand(Side),
    Page(Page),
    Bottom,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StripPlace {
    pub corner: Option<(i32, i32)>,
    pub is_folded: bool,
    pub is_upright: bool,
}

const FOLDED: i32 = 1;
const UPRIGHT: i32 = 2;

impl StripPlace {
    pub fn read(saved: Rect) -> Self {
        let corner = (saved.h == 0).then_some((saved.x, saved.y));
        Self { corner, is_folded: saved.w & FOLDED != 0, is_upright: saved.w & UPRIGHT != 0 }
    }

    pub fn saved(self) -> Rect {
        let (x, y) = self.corner.unwrap_or_default();
        let shape = if self.is_folded { FOLDED } else { 0 } | if self.is_upright { UPRIGHT } else { 0 };
        Rect::new(x, y, shape, self.corner.is_none().into())
    }
}

pub enum Step {
    Nothing,
    Close,
    Did(Outcome),
}

pub struct PluginWindow {
    pub plugin: String,
    pub action: usize,
    pub given: Argument,
    pub home: Option<Home>,
    pub is_hidden: bool,
    title: String,
    size: (i32, i32),
    is_resizable: bool,
    screen: (i32, i32),
    board: Board,
    frame: Panel,
    above: Option<Window>,
    popover: Option<Popover>,
    left: Option<Touch>,
    grab: Option<(i32, i32)>,
    dragging: Dragging,
    pub strip: StripPlace,
    lean: Lean,
    unfolded: i32,
    is_stale: bool,
    folding: Option<Folding>,
    stretching: Option<Stretching>,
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

    fn blank(ctx: &mut Ctx, plugin: &Cover, action: usize, Shape { title, size, is_resizable }: Shape) -> Self {
        Self {
            plugin: plugin.about().id.clone(),
            action,
            given: Argument::Nothing,
            home: None,
            is_hidden: false,
            title,
            size,
            is_resizable,
            screen: ctx.state.screen.size(),
            board: Board::new(),
            frame: Panel::of(ctx, Window::new(ui::layout::Node::default())),
            above: None,
            popover: None,
            left: None,
            grab: None,
            dragging: Dragging::default(),
            strip: StripPlace::default(),
            lean: Lean::default(),
            unfolded: 0,
            is_stale: false,
            folding: None,
            stretching: None,
        }
    }

    pub fn shaped(ctx: &mut Ctx, plugin: &Cover, (action, shape): (usize, Shape), widgets: Vec<Widget>, at: Option<Rect>) -> Option<Self> {
        let Shape { title, mut size, is_resizable } = shape;
        if let Some(at) = at.filter(|_| is_resizable) {
            size = (at.w.max(LEAST.0), at.h.max(LEAST.1));
        }
        let mut window = Self::blank(ctx, plugin, action, Shape { title, size, is_resizable });
        window.board.show(ctx, plugin, widgets);
        let mut root = window.compose(ctx, plugin)?;
        window.board.measure_canvases(&root);
        Board::keep_scroll(&mut ui::layout::Node::default(), &mut root, &window.board);
        let panel = Panel::of(ctx, Window::new(root));
        window.frame = match at {
            Some(at) => panel.at((at.x, at.y)),
            None => panel.centred(),
        };
        window.frame.window.set_scalable(is_resizable);
        window.frame.settle(ctx.state);
        window.hang(ctx, plugin);
        Some(window)
    }

    pub fn card(
        ctx: &mut Ctx,
        plugin: &Cover,
        action: usize,
        (title, home): (String, Home),
        given: Argument,
        widgets: Vec<Widget>,
    ) -> Option<Self> {
        let shape = Shape { title, size: (CARD_WIDTH, 0), is_resizable: false };
        let mut card = Self { given, home: Some(home), is_hidden: true, ..Self::blank(ctx, plugin, action, shape) };
        if card.home == Some(Home::Bottom) {
            card.board.be_a_bar();
        }
        card.board.show(ctx, plugin, widgets);
        let mut root = card.compose(ctx, plugin)?;
        card.board.measure_canvases(&root);
        Board::keep_scroll(&mut ui::layout::Node::default(), &mut root, &card.board);
        card.frame = Panel::of(ctx, Window::new(root).in_context(Context::Widgets)).anchored();
        card.unfolded = card.size().0;
        card.leave_the_corner_empty();
        card.title_above(ctx, plugin);
        card.hang(ctx, plugin);
        Some(card)
    }

    fn bar_width(&self) -> Option<i32> {
        self.frame.window.root.find(strip::BAR).map(|bar| bar.rect.w)
    }

    fn above_the_bar(&self) -> i32 {
        self.frame.window.root.find(strip::BAR).map_or(0, |bar| bar.rect.y)
    }

    fn leave_the_corner_empty(&mut self) {
        let root = &self.frame.window.root;
        let (whole, above) = (root.rect, self.above_the_bar());
        let below = root.find(strip::ASIDE).filter(|aside| aside.rect.h > 0).map_or(strip::EAR_HEIGHT, |aside| aside.rect.y + aside.rect.h);
        let corner = root.find(strip::EAR).zip(root.find(strip::BAR)).map(|(ear, bar)| match self.lean {
            _ if !self.is_upright() => Rect::new(ear.rect.w, 0, whole.w - ear.rect.w, above),
            Lean::Right => Rect::new(bar.rect.w, below, whole.w - bar.rect.w, whole.h - below),
            Lean::Left => Rect::new(0, below, bar.rect.x, whole.h - below),
        });
        self.frame.window.empty_corner = corner.filter(|corner| corner.w > 0 && corner.h > 0);
    }

    pub fn is_upright(&self) -> bool {
        self.strip.is_upright && !self.strip.is_folded
    }

    fn left_of_the_bar(&self) -> i32 {
        self.frame.window.root.find(strip::BAR).map_or(0, |bar| bar.rect.x)
    }

    pub fn lean_inside(&mut self, screen: (i32, i32)) {
        let middle = self.frame.window.origin.0 + self.left_of_the_bar() + self.bar_width().unwrap_or_default() / 2;
        let lean = if middle > screen.0 / 2 { Lean::Left } else { Lean::Right };
        self.is_stale |= self.is_upright() && lean != self.lean;
        self.lean = lean;
    }

    fn turn(&mut self) {
        self.strip = StripPlace { corner: None, is_folded: false, is_upright: !self.strip.is_upright };
        (self.folding, self.stretching, self.is_stale) = (None, None, true);
    }

    pub fn settle_strip(&mut self, place: StripPlace) {
        self.is_stale = self.strip != place;
        self.strip = place;
    }

    fn fold(&mut self, now: f64) {
        let was_folded = self.strip.is_folded;
        self.strip.is_folded = !was_folded;
        if self.strip.is_upright {
            self.is_stale = true;
            return;
        }
        let folded = self.folding.as_ref().map_or(f64::from(u8::from(was_folded)), Folding::folded);
        self.folding = Some(if was_folded { Folding::opening(folded, now) } else { Folding::closing(folded, now) });
        self.is_stale = true;
    }

    pub fn follow_fold(&mut self, now: f64) {
        if let Some(stretching) = &mut self.stretching {
            let is_over = stretching.advance(now);
            if let Some(strip) = self.frame.window.root.find_mut(markup::FRAME) {
                stretching.shape(strip);
            }
            self.stretching.take_if(|_| is_over);
        }
        let Some(folding) = &mut self.folding else { return };
        let is_over = folding.advance(now);
        if let Some(strip) = self.frame.window.root.find_mut(markup::FRAME) {
            folding.shape(strip);
        }
        self.leave_the_corner_empty();
        if is_over {
            self.folding = None;
            self.is_stale = self.strip.is_folded;
        }
    }

    pub fn strip_origin(&self, middle: i32, bottom: i32, screen: (i32, i32)) -> (i32, i32) {
        let (width, height) = self.size();
        let default = if self.is_upright() {
            (UPRIGHT_LEFT, (screen.1 - UPRIGHT_FLOOR).min((screen.1 + height) / 2))
        } else {
            (middle - self.unfolded / 2, bottom)
        };
        let (left, bottom) = self.strip.corner.unwrap_or(default);
        let left = left - self.left_of_the_bar();
        (left.min(screen.0 - width).max(0), (bottom.min(screen.1) - height).max(0))
    }

    pub fn size(&self) -> (i32, i32) {
        let rect = self.frame.window.root.rect;
        (rect.w, rect.h)
    }

    pub fn id(&self) -> WindowId {
        self.frame.window.id()
    }

    pub fn fit(&mut self, ctx: &mut Ctx, plugin: &Cover, size: (i32, i32)) {
        if self.size != size {
            self.size = size;
            self.rebuild(ctx, plugin);
        }
    }

    fn section(&self, ctx: &mut Ctx, plugin: &Cover) -> Option<ui::layout::Node> {
        let (width, most) = self.size;
        let whole = self.board.section(ctx, plugin, &self.title, (width, None))?;
        if most == 0 || whole.rect.h <= most {
            return Some(whole);
        }
        self.board.section(ctx, plugin, &self.title, (width, Some((most - SECTION_FRAME).max(LEAST_ROOM))))
    }

    pub fn put(&mut self, origin: (i32, i32)) {
        self.frame.window.origin = origin;
        self.is_hidden = false;
    }

    fn compose(&self, ctx: &mut Ctx, plugin: &Cover) -> Option<ui::layout::Node> {
        match self.home {
            Some(Home::Side) => return self.board.card(ctx, plugin, &self.title, CARD_WIDTH),
            Some(Home::Stand(_)) => return self.board.inlay(ctx, plugin, &self.title, INLAY_WIDTH),
            Some(Home::Page(_)) => return self.section(ctx, plugin),
            Some(Home::Bottom) if self.strip.is_folded && self.folding.is_none() => return self.board.folded(ctx, plugin, &self.title),
            Some(Home::Bottom) if self.strip.is_upright => return self.board.upright_strip(ctx, plugin, self.lean),
            Some(Home::Bottom) => return self.board.strip(ctx, plugin),
            None => {}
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

    pub fn place(&self) -> Rect {
        let (x, y) = self.frame.window.origin;
        Rect::new(x, y, self.size.0, self.size.1)
    }

    pub fn kept_place(&self) -> Option<Rect> {
        match self.home {
            None => Some(self.place()),
            Some(Home::Bottom) => Some(self.strip.saved()),
            Some(_) => None,
        }
    }

    pub fn show(&mut self, ctx: &mut Ctx, plugin: &Cover, widgets: Vec<Widget>) {
        let before = self.board.fades_on();
        if self.board.show(ctx, plugin, widgets) == Layout::New {
            self.rebuild(ctx, plugin);
        }
        if before != self.board.fades_on() {
            self.frame.window.crossfade();
        }
        self.board.agree(ctx);
    }

    fn rebuild(&mut self, ctx: &mut Ctx, plugin: &Cover) {
        let before = self.bar_width();
        let Some(mut root) = self.compose(ctx, plugin) else { return };
        let mut old = std::mem::take(&mut self.frame.window.root).into_node();
        Board::keep_scroll(&mut old, &mut root, &self.board);
        self.board.measure_canvases(&root);
        self.frame.window.replace_root(root);
        self.frame.window.arrange();
        if Board::keep_rows_in_place(&old, &mut self.frame.window.root, &self.board) {
            self.frame.window.arrange();
        }
        self.frame.window.set_scalable(self.is_resizable);
        self.frame.resettle();
        self.leave_the_corner_empty();
        self.stretching = None;
        let widths = before
            .zip(self.bar_width())
            .filter(|(before, now)| before != now && self.folding.is_none() && !self.strip.is_folded && !self.strip.is_upright);
        if let Some(widths) = widths
            && let Some(strip) = self.frame.window.root.find_mut(markup::FRAME)
        {
            let stretching = Stretching::new(widths, strip, ctx.time());
            stretching.shape(strip);
            self.stretching = Some(stretching);
        }
        if let Some(folding) = &mut self.folding
            && let Some(strip) = self.frame.window.root.find_mut(markup::FRAME)
        {
            folding.measure(strip);
            folding.shape(strip);
        }
        self.title_above(ctx, plugin);
        self.hang(ctx, plugin);
    }

    fn rect_of(&self, id: u32) -> Option<Rect> {
        [Name::Widget(id), Name::Held(id)].iter().find_map(|name| self.frame.window.rect_of(&name.to_string()))
    }

    fn anchor(&self) -> Option<Anchor> {
        let from = self.board.hanging()?.from;
        let window = &self.frame.window;
        let (x, y) = window.origin;
        let whole = Rect::new(x, y, window.root.rect.w, window.root.rect.h);
        let ear = window.root.find(strip::EAR).map_or(0, |ear| ear.rect.w);
        let bar = window.rect_of(strip::BAR).filter(|_| self.home == Some(Home::Bottom)).map(|rect| Bar { rect, ear });
        let thing = from.and_then(|id| self.rect_of(id)).unwrap_or(whole);
        Some(Anchor { thing, bar, lean: self.is_upright().then_some(self.lean) })
    }

    fn hang(&mut self, ctx: &mut Ctx, plugin: &Cover) {
        let anchor = self.anchor().filter(|_| !self.strip.is_folded);
        let before = self.popover.take();
        self.popover = anchor.and_then(|anchor| Popover::of(ctx, plugin, &self.board, anchor, before));
        if let Some(popover) = &self.popover {
            self.board.measure_canvases(&popover.frame.window.root);
        }
    }

    fn follow_canvas(&mut self, ctx: &mut Ctx, event: &Event) -> Option<Step> {
        if !self.board.has_canvases() || self.board.has_popup() {
            return None;
        }
        let at = match *event {
            Event::Press { x, y }
            | Event::MiddlePress { x, y }
            | Event::Hover { x, y }
            | Event::RightClick { x, y }
            | Event::Wheel { x, y, .. } => Some((x as i32, y as i32)),
            _ => None,
        };
        let hanging = self.popover.as_ref().map(|popover| &popover.frame.window);
        let path = at
            .and_then(|(x, y)| self.popover.as_ref().and_then(|popover| popover.path_at(ctx, (x, y))).or_else(|| self.path_at(ctx, x, y)));
        let rect_of = |id: u32| {
            let name = Name::Widget(id).to_string();
            hanging.and_then(|window| window.rect_of(&name)).or_else(|| self.frame.window.rect_of(&name))
        };
        let reply = self.board.follow_canvas(ctx, event, path.as_deref(), rect_of)?;
        if let Event::Wheel { .. } = event {
            ctx.state.ui.keep_the_wheel();
        }
        Some(if let Reply::Told(touch) = reply { Step::Did(Outcome::Touched(touch)) } else { Step::Nothing })
    }

    fn follow_popover(&mut self, ctx: &mut Ctx, event: &Event) -> Option<Step> {
        let popover = self.popover.as_mut().filter(|_| !self.board.has_popup())?;
        let left = Touch { id: popover.id, change: Change::Clicked };
        match *event {
            Event::Press { x, y } => match popover.path_at(ctx, (x as i32, y as i32)) {
                Some(path) => return Some(self.board.press(&popover.frame.window, &path, x as i32).map_or(Step::Nothing, Step::Did)),
                None if !popover.frame.window.contains(x as i32, y as i32) => self.left = Some(left),
                None => {}
            },
            Event::Click { x, y } => {
                let path = popover.path_at(ctx, (x as i32, y as i32))?;
                return Some(self.board.click(ctx, &popover.frame.window, &path).map_or(Step::Nothing, Step::Did));
            }
            Event::RightClick { x, y } if !popover.frame.window.contains(x as i32, y as i32) => {
                return Some(Step::Did(self.right_click(ctx, x as i32, y as i32).unwrap_or(Outcome::Left(left))));
            }
            _ => {}
        }
        None
    }

    fn title_above(&mut self, ctx: &mut Ctx, plugin: &Cover) {
        if self.home == Some(Home::Bottom) {
            let title = self.board.title_above(ctx, plugin);
            self.above = title.map(|root| Window::new(root).in_context(Context::Widgets));
        }
    }

    fn path_at(&self, ctx: &Ctx, x: i32, y: i32) -> Option<Vec<String>> {
        let window = &self.frame.window;
        window.accepts(&ctx.state.ui, x, y).then(|| window.hit(x, y)).flatten()
    }

    pub fn key(&self, ctx: &Ctx, shortcut: Shortcut) -> Option<Touch> {
        let (x, y) = ctx.state.ui.mouse;
        let is_over = |window: &Window| window.accepts(&ctx.state.ui, x, y);
        let is_over = is_over(&self.frame.window) || self.popover.as_ref().is_some_and(|popover| is_over(&popover.frame.window));
        if is_over && !self.is_hidden { self.board.key(shortcut) } else { None }
    }

    fn right_click(&self, ctx: &Ctx, x: i32, y: i32) -> Option<Outcome> {
        let window = &self.frame.window;
        let is_seen = self.home == Some(Home::Bottom) && window.accepts(&ctx.state.ui, x, y);
        let is_on_the_tab = |id| is_seen && self.rect_of(id).is_some_and(|tab| tab.contains(x, y));
        self.board.right_click(self.path_at(ctx, x, y).as_deref(), is_on_the_tab)
    }

    fn follow_slots(&mut self, ctx: &mut Ctx, event: &Event) -> Option<Outcome> {
        match *event {
            Event::Press { x, y } => {
                let at = (x as i32, y as i32);
                let path = self.path_at(ctx, at.0, at.1);
                if path.as_ref().is_some_and(|path| has(path, strip::GRIP)) {
                    let (left, top) = self.frame.window.origin;
                    self.grab = Some((at.0 - left - self.left_of_the_bar(), at.1 - top - self.size().1));
                }
                self.board.press_slot(ctx, path.as_deref(), at);
                None
            }
            Event::Hover { x, y } => {
                let at = (x as i32, y as i32);
                if let Some((left, bottom)) = self.grab {
                    self.strip.corner = Some((at.0 - left, at.1 - bottom));
                }
                let path = self.path_at(ctx, at.0, at.1);
                self.board.hover_slot(ctx, path.as_deref(), at);
                if self.frame.window.contains(at.0, at.1) { None } else { self.board.pull_out() }
            }
            Event::RightClick { x, y } => self.right_click(ctx, x as i32, y as i32),
            Event::Release { x, y } => {
                self.grab = None;
                if self.board.drops_in_the_room(ctx, (x, y)) {
                    ctx.emit(Event::Click { x, y });
                }
                let path = self.path_at(ctx, x as i32, y as i32);
                self.board.release_slot(ctx, path.as_deref())
            }
            _ => None,
        }
    }

    pub fn typed(&mut self, ctx: &Ctx) -> Option<Outcome> {
        let typed = self.left.take().map(Outcome::Left).or_else(|| self.board.typed(ctx).map(Outcome::Touched));
        typed.or_else(|| self.board.reached_top(&self.frame.window.root).map(Outcome::Touched))
    }

    fn rows_at(&self, ctx: &Ctx, (x, y): (i32, i32)) -> Option<u32> {
        let path = self.path_at(ctx, x, y)?;
        let id = Name::rows(&path)?;
        let rows = self.frame.window.rect_of(&Name::Rows(id).to_string())?;
        let is_on_the_bar = x >= rows.x + rows.w - LIST_BAR;
        let is_free = !is_on_the_bar && !matches!(Name::touched(&path), Some(Name::Field(_) | Name::Slide(_) | Name::Option(..)));
        is_free.then_some(id)
    }

    fn drag_rows(&mut self, ctx: &Ctx, event: &Event) -> bool {
        match *event {
            Event::Press { x, y } => {
                let rows = self.rows_at(ctx, (x as i32, y as i32)).filter(|_| !self.board.has_popup());
                self.dragging.press(y as i32, rows);
            }
            Event::Hover { y, .. } => {
                if let Some((id, by)) = self.dragging.moved_to(y as i32)
                    && let Some(items) = lists::items_mut(&mut self.frame.window.root, &Name::Rows(id).to_string())
                {
                    let most = Range::of(items).max();
                    items.scroll = (items.scroll + by).clamp(0, most);
                    self.frame.window.arrange();
                }
            }
            Event::Release { .. } => self.dragging.release(),
            Event::Click { .. } => return self.dragging.takes_click(),
            _ => {}
        }
        false
    }

    pub fn event(&mut self, ctx: &mut Ctx, event: &Event) -> Step {
        if self.drag_rows(ctx, event) {
            return Step::Nothing;
        }
        let had_popup = self.board.has_popup() && matches!(event, Event::Click { .. } | Event::Wheel { .. });
        if let Some(step) = self.follow_canvas(ctx, event).or_else(|| self.follow_popover(ctx, event)) {
            return step;
        }
        if let Some(outcome) = self.follow_slots(ctx, event) {
            return Step::Did(outcome);
        }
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
        if has(&path, strip::FOLD) {
            self.fold(ctx.time());
            return Step::Nothing;
        }
        if has(&path, strip::TURN) {
            self.turn();
            return Step::Nothing;
        }
        self.board.click(ctx, &self.frame.window, &path).map_or(Step::Nothing, Step::Did)
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame, plugin: &Cover) {
        if self.is_hidden {
            return;
        }
        let screen = ctx.state.screen.size();
        let is_stale = std::mem::take(&mut self.is_stale);
        if std::mem::replace(&mut self.screen, screen) != screen || is_stale {
            self.rebuild(ctx, plugin);
        }
        if let Some((width, height)) = self.frame.window.take_resize() {
            let before = if self.size.1 > 0 { self.size.1 } else { self.frame.window.root.rect.h - height };
            self.size = ((self.size.0 + width).max(LEAST.0), (before + height).max(LEAST.1));
            self.rebuild(ctx, plugin);
        }
        let anchor = self.anchor();
        let turns_field = self.board.turns_field(ctx);
        let turns_cursor = self.board.turns_cursor();
        let roots = [Some(&mut self.frame), self.popover.as_mut().map(|popover| &mut popover.frame)];
        for root in roots.into_iter().flatten().filter_map(|frame| frame.window.root.find_mut(markup::FRAME)) {
            if turns_field {
                self.board.write_fields(ctx, root);
            }
            self.board.paint_slots(root);
            self.board.paint_quiet_fields(ctx, root);
            if turns_cursor {
                self.board.point_at_canvases(root);
            }
        }
        let Painted { pictures, prints } = self.board.paint(ctx, plugin);
        self.frame.draw_printed(ctx, frame, &pictures, &prints);
        if let Some((popover, anchor)) = self.popover.as_mut().zip(anchor) {
            popover.follow(anchor, screen, ctx.time());
            popover.draw(ctx, frame, &pictures, &prints);
        }
        self.draw_above(ctx, frame);
        self.board.draw_popup(ctx, frame);
        let pulled = self.board.pulled(ctx.state.ui.mouse);
        if !pulled.is_empty() {
            let start = frame.overlay.quads.len();
            frame.overlay.quads.extend(pulled);
            ctx.state.ui.float(start..frame.overlay.quads.len());
        }
    }

    fn draw_above(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let ((left, top), (width, height)) = (self.frame.window.origin, self.size());
        let is_upright = self.is_upright();
        let ear = self.frame.window.root.find(strip::EAR).filter(|_| !is_upright).map(|ear| ear.rect.w);
        let after_the_ear = ear.map_or(0, |across| left + across + ABOVE_GAP);
        let (above_the_bar, below) = (self.above_the_bar(), top + height + ABOVE_GAP);
        let state = &mut *ctx.state;
        let (Some(above), Some(boot)) = (&mut self.above, state.boot.as_ref()) else { return };
        let size = above.root.rect;
        let is_beside_the_ear = !is_upright && after_the_ear + size.w <= left + width;
        let middle = left + (width - size.w) / 2;
        let over = top - size.h - ABOVE_GAP;
        above.origin = match is_beside_the_ear {
            true => (middle.max(after_the_ear), over + above_the_bar),
            false => (middle.max(0), if over < 0 { below } else { over }),
        };
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).passive(above, &mut state.ui);
    }
}
