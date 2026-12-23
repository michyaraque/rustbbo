mod click;
mod gallery;
pub mod handed;
mod icons;
mod input;
mod keys;
mod notices;
mod order;
mod pages;
mod parts;
mod question;
pub mod record;
pub mod shelf;
pub mod shop;
mod summary;
mod texts;
pub mod views;
mod window;

use plugin_host::{About, Category};
use render::Quad;
use ui::layout::Node;
use ui::skin::Rect;
use ui::window::Window;

use self::gallery::Gallery;
use self::icons::Icons;
pub use self::keys::Bound;
pub use self::notices::{announce, tell_stopped, tell_useless};
pub use self::order::{Order, Shown};
use self::pages::{Content, Page, Sight};
pub use self::question::Answer;
use self::question::Question;
use self::shelf::Shelf;
use self::shop::{List, Offer, Problem, Shop};
pub use self::summary::Summary;
use self::texts::Texts;
use self::window::{DISCOVER_ICON, Heading, ManagerWindow};
use crate::additions::{Bitmap, touched};
use crate::host::{Ctx, Event, Frame, State};
use crate::modules::game_chat::translate::engine::Language;
use crate::windows::{WindowPainter, panel};

const NAME: &str = "client_plugins_manager";
const SEARCH: &str = "search";
const REDRAW: f64 = 0.25;

/// The list a plugin was opened from, as the player left it.
#[derive(Default)]
struct Origin {
    page: Page,
    scroll: i32,
}

impl Origin {
    /// The list that is open, or the one the open plugin came from.
    fn list<'a>(&'a self, page: &'a Page) -> &'a Page {
        if matches!(page, Page::Plugin(_)) { &self.page } else { page }
    }
}

struct Binding {
    id: String,
    slot: String,
}

/// The window where the player finds, installs, turns on, configures and removes plugins.
#[derive(Default)]
pub struct Manager {
    view: Option<ManagerWindow>,
    page: Page,
    origin: Origin,
    /// Where the list has to be once it is written.
    scroll: Option<i32>,
    search: String,
    category: Option<Category>,
    categories: Option<Window>,
    gallery: Gallery,
    starting: Option<String>,
    /// The plugin whose newer file is already in its place, until it is read.
    renewing: Option<String>,
    question: Option<Question>,
    binding: Option<Binding>,
    problem: Option<(String, Problem)>,
    icons: Icons,
    written: Content,
    drag: panel::Drag,
    is_outdated: bool,
    drawn: f64,
}

pub fn language(state: &State) -> Language {
    Language::for_hotel(state.net.hotel.as_deref())
}

/// How the plugins are called in the language of the player.
pub fn title(state: &State) -> &'static str {
    texts::for_language(language(state)).title
}

/// How a plugin is called in the language of the player.
pub fn name_of(state: &State, about: &About) -> String {
    about.name_in(language(state).tag()).to_owned()
}

fn texts(state: &State) -> &'static Texts {
    texts::for_language(language(state))
}

/// Asks for the list the first time it is seen, and again when it could not arrive.
fn look(shop: &Shop) -> Option<Order> {
    matches!(shop.list(), List::Unknown | List::Failed(_)).then_some(Order::Look)
}

impl Manager {
    pub fn is_open(&self) -> bool {
        self.view.is_some()
    }

    /// Puts it over the other windows, so that no plugin covers what the player reads in it.
    pub fn stay_on_top(&self, ctx: &mut Ctx) {
        let windows = self.view.iter().map(|view| view.window.id()).chain(self.question.iter().map(|question| question.window.id()));
        windows.for_each(|id| ctx.state.ui.activate(id));
    }

    pub fn is_binding(&self) -> bool {
        self.binding.is_some()
    }

    fn sight<'a>(&'a self, state: &'a State, shown: Shown<'a>) -> Sight<'a> {
        Sight {
            shelf: shown.shelf,
            shop: shown.shop,
            icons: &self.icons,
            running: shown.running,
            shortcuts: &state.options.shortcuts,
            texts: texts(state),
            language: language(state).tag(),
            search: &self.search,
            category: self.category,
            stage: self.gallery.stage(),
            starting: self.starting.as_deref(),
            binding: self.binding.as_ref().map(|binding| (binding.id.as_str(), binding.slot.as_str())),
            problem: self.problem.as_ref().map(|(id, problem)| (id.as_str(), *problem)),
        }
    }

    /// Opens the window with the plugins the player has or, when there are none, with the ones to choose from. Both need the list: the
    /// first ones to know if there is something newer.
    pub fn open(&mut self, ctx: &mut Ctx, shown: Shown) -> Option<Order> {
        if let Some(view) = &self.view {
            ctx.state.ui.activate(view.window.id());
            return None;
        }
        self.view = ManagerWindow::open(ctx.state, texts(ctx.state), shown.shelf.is_for_developers());
        self.written = Content::default();
        self.page = if shown.shelf.installed().is_empty() { Page::Discover } else { Page::Installed };
        if let Some(view) = &mut self.view {
            view.turn(&self.page, &self.page);
        }
        self.outdate();
        look(shown.shop)
    }

    /// Writes the window again where it is, with the pages it has now.
    pub fn rebuild(&mut self, ctx: &mut Ctx, shelf: &Shelf) {
        let Some(origin) = self.view.as_ref().map(|view| view.window.origin) else { return };
        self.view = ManagerWindow::open(ctx.state, texts(ctx.state), shelf.is_for_developers());
        self.written = Content::default();
        if let Some(view) = &mut self.view {
            view.window.origin = origin;
            view.turn(&self.page, self.origin.list(&self.page));
        }
        self.outdate();
    }

    pub fn close(&mut self, ctx: &mut Ctx) {
        self.view = None;
        self.question = None;
        self.binding = None;
        self.problem = None;
        self.categories = None;
        self.category = None;
        self.origin = Origin::default();
        self.gallery.clear(&mut ctx.state.assets);
        self.search.clear();
        self.leave_search(ctx);
    }

    fn leave_search(&mut self, ctx: &mut Ctx) {
        if ctx.state.focus.as_ref().is_some_and(|focus| focus.owner == NAME) {
            ctx.state.focus = None;
        }
    }

    /// Something of what it shows has changed.
    pub fn outdate(&mut self) {
        self.is_outdated = true;
    }

    pub fn show_icon(&mut self, state: &mut State, id: &str, png: Option<&[u8]>) {
        self.icons.show(&mut state.assets, id, png);
    }

    /// Shows the pictures of the list, except those of the plugins that are here already.
    pub fn show_offers(&mut self, state: &mut State, shelf: &Shelf, offers: &[Offer]) {
        for offer in offers.iter().filter(|offer| shelf.find(&offer.about.id).is_none()) {
            self.icons.show(&mut state.assets, &offer.about.id, offer.icon.as_deref());
        }
    }

    pub fn forget(&mut self, ctx: &mut Ctx, id: &str) {
        self.icons.forget(&mut ctx.state.assets, id);
        if self.page == Page::Plugin(id.into()) {
            self.back(ctx);
        }
        self.outdate();
    }

    /// A new plugin is in its place and starts in a moment.
    pub fn expect(&mut self, id: &str) {
        self.starting = Some(id.to_owned());
        self.outdate();
    }

    /// A plugin that was here has another version in its place, and the player is told when it runs.
    pub fn renew(&mut self, id: &str) {
        self.renewing = Some(id.to_owned());
    }

    /// The folder has been read whole, so nothing is on its way any more.
    pub fn stop_expecting(&mut self) {
        self.renewing = None;
        if self.starting.take().is_some() {
            self.outdate();
        }
    }

    /// A plugin has been read. The page of a new one opens, unless the player has gone somewhere else: it says how it is used.
    pub fn arrived(&mut self, ctx: &mut Ctx, about: &About) {
        let id = about.id.as_str();
        if self.renewing.take_if(|renewing| renewing == id).is_some() {
            notices::tell_updated(ctx, about);
            if self.view.is_some() {
                self.turn(ctx, Page::Plugin(id.to_owned()));
            }
            return;
        }
        if self.starting.take_if(|starting| starting == id).is_none() || self.view.is_none() {
            return;
        }
        if !matches!(self.page, Page::Plugin(_)) {
            self.visit(ctx, id.to_owned());
        } else if self.page == Page::Plugin(id.to_owned()) {
            self.turn(ctx, Page::Plugin(id.to_owned()));
        }
    }

    pub fn tell_problem(&mut self, id: &str, problem: Option<Problem>) {
        self.problem = problem.map(|problem| (id.to_owned(), problem));
        self.outdate();
    }

    fn turn(&mut self, ctx: &mut Ctx, page: Page) {
        self.page = page;
        self.binding = None;
        self.problem = None;
        self.categories = None;
        self.leave_search(ctx);
        if let Some(view) = &mut self.view {
            view.turn(&self.page, self.origin.list(&self.page));
        }
        self.outdate();
    }

    /// Opens the page of a plugin, remembering the list to go back to.
    fn visit(&mut self, ctx: &mut Ctx, id: String) {
        let scroll = self.view.as_mut().map(|view| view.scroll()).unwrap_or_default();
        self.origin = Origin { page: self.page.clone(), scroll };
        self.turn(ctx, Page::Plugin(id));
    }

    fn back(&mut self, ctx: &mut Ctx) {
        let Origin { page, scroll } = std::mem::take(&mut self.origin);
        self.turn(ctx, page);
        self.scroll = Some(scroll);
    }

    /// Writes the page again when something has changed.
    pub fn update(&mut self, ctx: &mut Ctx, shown: Shown) {
        if self.view.is_none() {
            return;
        }
        if self.is_outdated {
            let plugin = if let Page::Plugin(id) = &self.page { Some(id.as_str()) } else { None };
            self.gallery.turn_to(&mut ctx.state.assets, (shown.shop, shown.shelf), plugin);
        }
        if self.gallery.follow(&mut ctx.state.assets, shown.shop) {
            self.outdate();
        }
        if let Some(focus) = ctx.state.focus.as_ref().filter(|focus| focus.is(NAME, SEARCH))
            && focus.text != self.search
        {
            self.search.clone_from(&focus.text);
            self.outdate();
        }
        let now = ctx.time();
        let is_measured = shown.shelf.is_for_developers() && now - self.drawn >= REDRAW;
        if !std::mem::take(&mut self.is_outdated) && !is_measured {
            return;
        }
        self.drawn = now;
        let sight = self.sight(ctx.state, shown);
        let content = sight.content(&self.page);
        let summary = sight.summary(&self.page);
        let (icon, title) = match &self.page {
            Page::Installed => (self.icons.of("").to_owned(), sight.texts.installed.to_owned()),
            Page::Discover => (DISCOVER_ICON.to_owned(), sight.texts.discover.to_owned()),
            Page::Plugin(id) => (self.icons.of(id).to_owned(), sight.name(id).to_owned()),
        };
        let status = if sight.shelf.is_for_developers() { sight.texts.folder_detail } else { sight.texts.drop_file };
        let heading = Heading { icon: &icon, title: &title, summary: &summary, status };
        let Some(view) = &mut self.view else { return };
        view.head(&heading);
        if content != self.written {
            view.fill(ctx, &content);
            self.written = content;
        }
        if let Some(scroll) = self.scroll.take() {
            view.scroll_to(scroll);
        }
    }

    /// The plugin whose page is open.
    pub fn open_plugin(&self) -> Option<&str> {
        match (&self.view, &self.page) {
            (Some(_), Page::Plugin(id)) => Some(id),
            _ => None,
        }
    }

    /// The part of the settings of a plugin that is pressed or clicked, and where it is.
    pub fn touched_settings(&self, ctx: &Ctx, event: &Event) -> Option<(String, Rect)> {
        let (&Event::Press { x, y } | &Event::Click { x, y }) = event else { return None };
        let window = &self.view.as_ref()?.window;
        let path = panel::clicked(window, &ctx.state.ui, x as i32, y as i32)?;
        let at = path.iter().position(|name| name == parts::OWN_SETTINGS)?;
        touched(window, &path[at..])
    }

    /// Puts what a plugin draws in its place inside its page.
    pub fn show_settings(&mut self, ctx: &Ctx, body: &Node, revision: u32) {
        if let Some(view) = &mut self.view {
            view.show_settings(ctx, body, revision);
        }
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame, bitmaps: &[Bitmap]) {
        if self.view.is_none() {
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let state = &mut *ctx.state;
        if let Some(view) = &mut self.view {
            view.fit(state.screen.size());
            view.write_search(state, &self.search);
        }
        let bitmaps: Vec<(&str, &[Quad])> = bitmaps.iter().map(|(name, quads)| (name.as_str(), quads.as_slice())).collect();
        let mut painter =
            WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).with_bitmaps(&bitmaps);
        if let Some(view) = &mut self.view {
            painter.window(&mut view.window, &mut state.ui);
        }
        for window in self.categories.as_mut().into_iter().chain(self.gallery.viewer_mut()) {
            painter.window(window, &mut state.ui);
        }
        if let Some(question) = &mut self.question {
            painter.window(&mut question.window, &mut state.ui);
        }
    }
}
