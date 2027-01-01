mod click;
mod gallery;
pub mod handed;
mod icons;
mod in_bar;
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
mod showcase;
mod summary;
mod texts;
pub mod views;
mod window;

use plugin_host::{About, Category};
use render::Quad;
use ui::layout::Node;
use ui::skin::Rect;
use ui::window::Window;

use self::click::{Click, Tab};
use self::gallery::Gallery;
use self::icons::Icons;
pub use self::in_bar::InBar;
pub use self::keys::{Bound, Claim, is_of_the_client, shown};
pub use self::notices::{announce, tell_lost_keys, tell_stopped, tell_useless};
pub use self::order::{Order, Shown};
use self::pages::{Content, Helper, Page, Sight, Sort, categories};
pub use self::question::Answer;
use self::question::Question;
use self::shelf::Shelf;
use self::shop::{List, Offer, Problem, Shop};
use self::showcase::Showcase;
pub use self::summary::Summary;
use self::texts::Texts;
use self::window::{ManagerWindow, Navigation};
use crate::additions::{Bitmap, touched};
use crate::assistant::texts as assistant;
use crate::host::{Ctx, Event, Frame, State};
use crate::modules::game_chat::translate::engine::Language;
use crate::windows::{WindowPainter, panel};

const NAME: &str = "client_plugins_manager";
const SEARCH: &str = "search";
const REDRAW: f64 = 0.25;

#[derive(Default)]
struct Origin {
    page: Page,
    scroll: i32,
}

impl Origin {
    fn list<'a>(&'a self, page: &'a Page) -> &'a Page {
        if matches!(page, Page::Plugin(_)) { &self.page } else { page }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum MenuOf {
    Sort,
    Plugin { id: String, options: Vec<Extra> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Extra {
    Open(usize),
    Settings,
    InShop,
    Remove,
}

struct Binding {
    id: String,
    slot: String,
}

#[derive(Default)]
pub struct Manager {
    view: Option<ManagerWindow>,
    page: Page,
    origin: Origin,
    scroll: Option<i32>,
    search: String,
    category: Option<Category>,
    sort: Sort,
    tab: Option<Tab>,
    menu: Option<(MenuOf, Window)>,
    gallery: Gallery,
    showcase: Showcase,
    downloaded: usize,
    starting: Option<String>,
    renewing: Option<String>,
    question: Option<Question>,
    binding: Option<Binding>,
    problem: Option<(String, Problem)>,
    icons: Icons,
    written: Content,
    is_outdated: bool,
    drawn: f64,
}

pub fn language(state: &State) -> Language {
    Language::for_hotel(state.language_hotel())
}

pub fn title(state: &State) -> &'static str {
    texts::for_language(language(state)).title
}

pub fn name_of(state: &State, about: &About) -> String {
    about.name_in(language(state).tag()).to_owned()
}

pub fn texts(state: &State) -> &'static Texts {
    texts::for_language(language(state))
}

fn look(shop: &Shop) -> Option<Order> {
    matches!(shop.list(), List::Unknown | List::Failed(_)).then_some(Order::Look)
}

impl Manager {
    pub fn is_open(&self) -> bool {
        self.view.is_some()
    }

    pub fn stay_on_top(&self, ctx: &mut Ctx) {
        let windows = self.view.iter().map(|view| view.window.id()).chain(self.question.iter().map(|question| question.window.id()));
        windows.for_each(|id| ctx.state.ui.activate(id));
    }

    pub fn is_binding(&self) -> bool {
        self.binding.is_some()
    }

    fn sight<'a>(&'a self, state: &'a State, shown: Shown<'a>) -> Sight<'a> {
        Sight {
            assistant: Helper { texts: assistant::of(state), accounts: state.assistant.accounts() },
            shelf: shown.shelf,
            shop: shown.shop,
            icons: &self.icons,
            running: shown.running,
            shortcuts: &state.options.shortcuts,
            texts: texts(state),
            language: language(state).tag(),
            search: &self.search,
            category: self.category,
            sort: self.sort,
            tab: self.tab,
            feature: self.showcase.feature(),
            stage: self.gallery.stage(),
            starting: self.starting.as_deref(),
            binding: self.binding.as_ref().map(|binding| (binding.id.as_str(), binding.slot.as_str())),
            problem: self.problem.as_ref().map(|(id, problem)| (id.as_str(), *problem)),
            now: self.drawn,
            is_from_the_shop: self.origin.page == Page::Discover,
        }
    }

    pub fn open(&mut self, ctx: &mut Ctx, shown: Shown) -> Option<Order> {
        if let Some(view) = &self.view {
            ctx.state.ui.activate(view.window.id());
            return None;
        }
        self.view = ManagerWindow::open(ctx.state, texts(ctx.state), shown.shelf.is_for_developers());
        self.written = Content::default();
        self.page = if shown.shelf.installed().is_empty() { Page::Discover } else { Page::Installed };
        if let Some(view) = &mut self.view {
            view.turn(&self.page);
        }
        self.outdate();
        look(shown.shop)
    }

    pub fn open_at(&mut self, ctx: &mut Ctx, shown: Shown, id: &str) -> Option<Order> {
        let is_there = shown.shelf.find(id).is_some();
        let order = self.open(ctx, shown);
        if is_there {
            self.visit(ctx, id.to_owned());
        }
        order
    }

    pub fn rebuild(&mut self, ctx: &mut Ctx, shelf: &Shelf) {
        let Some(origin) = self.view.as_ref().map(|view| view.window.origin) else { return };
        self.view = ManagerWindow::open(ctx.state, texts(ctx.state), shelf.is_for_developers());
        self.written = Content::default();
        if let Some(view) = &mut self.view {
            view.window.origin = origin;
            view.turn(self.origin.list(&self.page));
        }
        self.outdate();
    }

    pub fn close(&mut self, ctx: &mut Ctx) {
        self.view = None;
        self.question = None;
        self.binding = None;
        self.problem = None;
        self.menu = None;
        self.category = None;
        self.tab = None;
        self.origin = Origin::default();
        self.gallery.clear(&mut ctx.state.assets);
        self.showcase.clear(&mut ctx.state.assets);
        self.search.clear();
        self.leave_search(ctx);
    }

    fn leave_search(&mut self, ctx: &mut Ctx) {
        if ctx.state.focus.as_ref().is_some_and(|focus| focus.owner == NAME) {
            ctx.state.focus = None;
        }
    }

    pub fn outdate(&mut self) {
        self.is_outdated = true;
    }

    pub fn show_icon(&mut self, state: &mut State, id: &str, png: Option<&[u8]>) {
        self.icons.show(&mut state.assets, id, png);
    }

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

    pub fn expect(&mut self, id: &str) {
        self.starting = Some(id.to_owned());
        self.outdate();
    }

    pub fn renew(&mut self, id: &str) {
        self.renewing = Some(id.to_owned());
    }

    pub fn stop_expecting(&mut self) {
        self.renewing = None;
        if self.starting.take().is_some() {
            self.outdate();
        }
    }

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
        self.menu = None;
        self.tab = None;
        self.leave_search(ctx);
        if let Some(view) = &mut self.view {
            view.turn(self.origin.list(&self.page));
        }
        self.outdate();
    }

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

    pub fn update(&mut self, ctx: &mut Ctx, shown: Shown) {
        if self.view.is_none() {
            return;
        }
        if self.is_outdated {
            let plugin = if let Page::Plugin(id) = &self.page { Some(id.as_str()) } else { None };
            self.gallery.turn_to(&mut ctx.state.assets, (shown.shop, shown.shelf), plugin);
            self.showcase.turn_to(&mut ctx.state.assets, shown.shop.offers());
        }
        if self.gallery.follow(&mut ctx.state.assets, shown.shop) {
            self.outdate();
        }
        if self.page == Page::Discover && self.showcase.follow(&mut ctx.state.assets, shown.shop) {
            self.outdate();
        }
        if std::mem::replace(&mut self.downloaded, shown.shop.downloaded()) != self.downloaded {
            self.outdate();
        }
        if let Some(focus) = ctx.state.focus.as_ref().filter(|focus| focus.is(NAME, SEARCH))
            && focus.text != self.search
        {
            self.search.clone_from(&focus.text);
            self.show_what_is_searched();
        }
        let now = ctx.time();
        let is_measured = shown.shelf.is_for_developers() && now - self.drawn >= REDRAW;
        if !std::mem::take(&mut self.is_outdated) && !is_measured {
            return;
        }
        self.drawn = now;
        let sight = self.sight(ctx.state, shown);
        let content = sight.content(&self.page);
        let navigation = self.navigation(texts(ctx.state), shown);
        let Some(view) = &mut self.view else { return };
        view.navigate(navigation);
        if content != self.written {
            let before = (self.page == Page::Installed).then(|| view.window.places(window::ROWS));
            view.fill(ctx, &content);
            if let Some(before) = before {
                let turned = content.turned_since(&self.written).map(|id| Click::Card(id).name());
                view.window.travel_from(window::ROWS, &before, turned.as_deref());
            }
            self.written = content;
        }
        if let Some(scroll) = self.scroll.take() {
            view.scroll_to(scroll);
        }
    }

    fn show_what_is_searched(&mut self) {
        if !matches!(self.page, Page::Discover | Page::Installed) {
            self.page = Page::Discover;
            self.origin = Origin::default();
            self.tab = None;
            if let Some(view) = &mut self.view {
                view.turn(&Page::Discover);
            }
        }
        self.scroll = Some(0);
        self.outdate();
    }

    fn navigation(&self, texts: &Texts, shown: Shown) -> Navigation {
        let offers = shown.shop.offers();
        let used = if *self.origin.list(&self.page) == Page::Discover { categories(offers) } else { Vec::new() };
        let every = (!used.is_empty()).then_some(window::Shelf { category: None, name: texts.all_categories, count: None });
        let own = used.into_iter().map(|(category, count)| window::Shelf { category: Some(category), name: texts.category(category), count: Some(count) });
        let updates = shown.shelf.installed().iter().filter(|installed| shown.shop.news(installed).is_some()).count();
        Navigation { shelves: every.into_iter().chain(own).collect(), chosen: self.category, updates }
    }

    pub fn open_plugin(&self) -> Option<&str> {
        match (&self.view, &self.page) {
            (Some(_), Page::Plugin(id)) => Some(id),
            _ => None,
        }
    }

    pub fn touched_settings(&self, ctx: &Ctx, event: &Event) -> Option<(String, Rect)> {
        let (&Event::Press { x, y } | &Event::Click { x, y }) = event else { return None };
        let window = &self.view.as_ref()?.window;
        let path = panel::clicked(window, &ctx.state.ui, x as i32, y as i32)?;
        let at = path.iter().position(|name| name == parts::OWN_SETTINGS)?;
        touched(window, &path[at..])
    }

    pub fn show_settings(&mut self, body: &Node, revision: u32) {
        if let Some(view) = &mut self.view {
            view.show_settings(body, revision);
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
        for window in self.menu.as_mut().map(|(_, window)| window).into_iter().chain(self.gallery.viewer_mut()) {
            painter.window(window, &mut state.ui);
        }
        if let Some(question) = &mut self.question {
            painter.window(&mut question.window, &mut state.ui);
        }
    }
}
