use plugins::actions::{Action, Place};
use plugins::keys::Shortcut;
use ui::layout::Node;
use ui::skin::Rect;

use super::click::{Click, Tab};
use super::pages::{Page, Sort};
use super::question::{Answer, Asked, Question, Words};
use super::record::Wants;
use super::shelf::Condition;
use super::texts::Texts;
use super::{Binding, Extra, Manager, MenuOf, NAME, Order, Origin, SEARCH, Shown, Summary, look, texts};
use crate::additions::CATALOGUE_LINK;
use crate::assistant::LINK;
use crate::host::{Ctx, Event, Focus};
use crate::windows::{drop_list, dropdown, panel};

fn opener_of(summary: &Summary) -> Option<usize> {
    let has_window = |action: &Action| action.places.iter().any(|place| matches!(place, Place::Window { .. }));
    summary.actions.iter().position(|action| action.parameters.is_empty() && has_window(action))
}

fn extras(shown: Shown, id: &str) -> Vec<Extra> {
    let Some((installed, summary)) = shown.shelf.find(id).and_then(|installed| Some((installed, installed.summary.as_ref()?))) else {
        return Vec::new();
    };
    let is_on = shown.shelf.condition(installed) == Condition::On;
    let open = opener_of(summary).filter(|_| is_on).map(Extra::Open);
    let in_shop = shown.shop.offer(id).map(|_| Extra::InShop);
    let remove = (!installed.is_folder()).then_some(Extra::Remove);
    open.into_iter().chain([Extra::Settings]).chain(in_shop).chain(remove).collect()
}

fn label(texts: &Texts, extra: Extra) -> &'static str {
    match extra {
        Extra::Open(_) => texts.open,
        Extra::Settings => texts.settings,
        Extra::InShop => texts.in_shop,
        Extra::Remove => texts.remove,
    }
}

impl Manager {
    fn open_menu(&mut self, ctx: &mut Ctx, of: MenuOf, menu: &Node, at: Rect) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let chosen = if of == MenuOf::Sort { ui::dropmenu::selection(menu) } else { None };
        self.menu = Some((of, drop_list(&boot.content.ui, &mut ctx.state.text, menu, at, chosen, ctx.state.ui.desktop)));
    }

    fn open_sorts(&mut self, ctx: &mut Ctx) {
        let name = Click::Sort.name();
        let Some(window) = self.view.as_ref().map(|view| &view.window) else { return };
        let (Some(node), Some(at)) = (window.root.find(&name).cloned(), window.rect_of(&name)) else { return };
        self.open_menu(ctx, MenuOf::Sort, &node, at);
    }

    fn open_extras(&mut self, ctx: &mut Ctx, shown: Shown, id: String) {
        let options = extras(shown, &id);
        let labels = options.iter().map(|&extra| label(texts(ctx.state), extra).to_owned()).collect();
        let opener = Click::More(id.clone()).name();
        let Some((menu, at)) = self.view.as_ref().and_then(|view| view.more_menu(&opener, labels)) else { return };
        self.open_menu(ctx, MenuOf::Plugin { id, options }, &menu, at);
    }

    fn picked(&mut self, ctx: &mut Ctx, shown: Shown, of: MenuOf, option: usize) -> Option<Order> {
        self.outdate();
        match of {
            MenuOf::Sort => self.sort = Sort::ALL.get(option).copied().unwrap_or_default(),
            MenuOf::Plugin { id, options } => match *options.get(option)? {
                Extra::Open(action) => return Some(Order::Run { id, action }),
                Extra::Settings => self.visit_at(ctx, id, Tab::Settings),
                Extra::InShop => self.visit_at(ctx, id, Tab::About),
                Extra::Remove => return self.click(ctx, shown, Click::Remove(id)),
            },
        }
        None
    }

    fn visit_at(&mut self, ctx: &mut Ctx, id: String, tab: Tab) {
        self.visit(ctx, id);
        self.tab = Some(tab);
    }

    fn updates(shown: Shown) -> Vec<(String, Wants)> {
        let news = shown.shelf.installed().iter().filter_map(|installed| shown.shop.news(installed));
        let wanted = news.map(|offer| (offer.about.id.clone(), offer.wants()));
        wanted.filter(|(id, wants)| shown.shelf.has_accepted(id, wants) && !shown.shop.is_busy_with(id)).collect()
    }

    fn clear_filters(&mut self, ctx: &mut Ctx) {
        self.search.clear();
        self.category = None;
        self.leave_search(ctx);
    }

    fn ask(&mut self, ctx: &mut Ctx, shown: Shown, asked: Asked) {
        let Some(words) = asked.words(&self.sight(ctx.state, shown)) else { return };
        let texts = texts(ctx.state);
        self.question = Question::open(ctx, asked, words, texts.title, texts.cancel);
    }

    pub fn offer(&mut self, ctx: &mut Ctx, shown: Shown, summary: &Summary) -> Option<Order> {
        let order = self.open(ctx, shown);
        let words = Words::handed(&self.sight(ctx.state, shown), summary);
        let texts = texts(ctx.state);
        self.question = Question::open(ctx, Asked::Add, words, texts.title, texts.cancel);
        order
    }

    fn click(&mut self, ctx: &mut Ctx, shown: Shown, click: Click) -> Option<Order> {
        self.outdate();
        let was_binding = self.binding.take();
        match click {
            Click::Close => self.close(ctx),
            Click::Back => self.back(ctx),
            Click::Installed => {
                self.clear_filters(ctx);
                self.turn(ctx, Page::Installed);
            }
            Click::Settings => self.turn(ctx, Page::Settings),
            Click::Discover => {
                self.clear_filters(ctx);
                self.turn(ctx, Page::Discover);
                return look(shown.shop);
            }
            Click::Category(category) => {
                self.category = category;
                self.origin = Origin::default();
                self.turn(ctx, Page::Discover);
            }
            Click::ClearFilters => self.clear_filters(ctx),
            Click::UpdateAll => return Some(Order::InstallAll(Self::updates(shown))),
            Click::Feature(at) => self.showcase.show(at),
            Click::Picture(at) => self.gallery.show(at),
            Click::Tab(tab) => {
                self.scroll = self.view.as_mut().map(|view| view.scroll());
                self.tab = Some(tab);
            }
            Click::More(id) => self.open_extras(ctx, shown, id),
            Click::Catalogue => ctx.emit(Event::ClientLink(CATALOGUE_LINK.into())),
            Click::ChooseAssistant => ctx.emit(Event::ClientLink(LINK.into())),
            Click::ChooseModel(id) => {
                let name = self.sight(ctx.state, shown).name(&id).to_owned();
                ctx.emit(Event::ClientLink(format!("{LINK}/{id}/{name}")));
            }
            Click::StopAssistant(id) => return Some(Order::StopAssistant(id)),
            Click::ForgetTalks(id) => return Some(Order::ForgetTalks(id)),
            Click::OpenFolder => return Some(Order::OpenFolder),
            Click::AddFile => return Some(Order::AddFile),
            Click::LookAgain => return Some(Order::Look),
            Click::LookDaily => return Some(Order::LookDaily),
            Click::Develop => return Some(Order::Develop),
            Click::Workbench => return Some(Order::Workbench),
            Click::Search => ctx.state.focus = Some(Focus::new(NAME, SEARCH, self.search.clone())),
            Click::Sort => self.open_sorts(ctx),
            Click::Enlarge => {
                if let Page::Plugin(id) = &self.page {
                    let title = self.sight(ctx.state, shown).name(id).to_owned();
                    self.gallery.enlarge(ctx, shown.shop, &title);
                }
            }
            Click::Visit(id) => {
                let sight = self.sight(ctx.state, shown);
                let address = sight.about(&id)?.page.clone()?;
                return Some(Order::Visit { name: sight.name(&id).to_owned(), address });
            }
            Click::Card(id) => self.visit(ctx, id),
            Click::Switch(id) => {
                let is_on = shown.shelf.record(&id).is_none_or(|record| record.on);
                return Some(if is_on { Order::TurnOff(id) } else { Order::TurnOn(id) });
            }
            Click::Bar(id) => return Some(Order::MoveToBar(id)),
            Click::Install(id) if shown.shop.is_busy_with(&id) => {}
            Click::Install(id) => {
                let wants = shown.shop.offer(&id)?.wants();
                if shown.shelf.has_accepted(&id, &wants) {
                    return Some(Order::Install { id, wants });
                }
                self.ask(ctx, shown, Asked::Install { id, wants });
            }
            Click::Accept(id) => {
                let wants = shown.shelf.find(&id)?.summary.as_ref()?.wants();
                self.ask(ctx, shown, Asked::Accept { id, wants });
            }
            Click::Remove(id) if shown.shelf.find(&id).is_some_and(|installed| installed.saved == 0) => return Some(Order::Remove(id)),
            Click::Remove(id) => self.ask(ctx, shown, Asked::Remove(id)),
            Click::Discard(file) => {
                let mut useless = shown.shelf.installed().iter().filter(|installed| installed.is_useless());
                let found = useless.find(|installed| installed.path.file_name().is_some_and(|name| name.to_string_lossy() == file))?;
                return Some(Order::Discard(found.path.clone()));
            }
            Click::StartAgain(id) => return Some(Order::StartAgain(id)),
            Click::Run { id, action } => return Some(Order::Run { id, action }),
            Click::Key { id, slot } => {
                let is_same = was_binding.is_some_and(|binding| binding.id == id && binding.slot == slot);
                self.binding = (!is_same).then_some(Binding { id, slot });
            }
            Click::FirstKey { id, slot } => return Some(Order::Rebind { id, slot, shortcut: None }),
        }
        None
    }

    fn answer(&mut self, answer: Answer) -> Option<Order> {
        let question = self.question.take()?;
        self.outdate();
        if question.asked == Asked::Add {
            return Some(Order::Add(answer));
        }
        (answer == Answer::Yes).then_some(match question.asked {
            Asked::Install { id, wants } => Order::Install { id, wants },
            Asked::Accept { id, wants } => Order::Accept { id, wants },
            Asked::Remove(id) => Order::Remove(id),
            Asked::Add => Order::Add(answer),
        })
    }

    pub fn take_key(&mut self, shortcut: Option<Shortcut>) -> Option<Order> {
        let Binding { id, slot } = self.binding.take()?;
        self.outdate();
        shortcut.map(|shortcut| Order::Rebind { id, slot, shortcut: Some(shortcut) })
    }

    pub fn event(&mut self, ctx: &mut Ctx, shown: Shown, event: &Event) -> Option<Order> {
        if let Some(answer) = self.question.as_mut().and_then(|question| question.event(ctx, event)) {
            return self.answer(answer);
        }
        if let Event::Click { x, y } = *event
            && let Some((of, menu)) = self.menu.take()
        {
            let option = dropdown::picked(&menu, x as i32, y as i32)?;
            return self.picked(ctx, shown, of, option);
        }
        if self.gallery.takes(ctx, event) {
            return None;
        }
        let view = self.view.as_mut()?;
        match *event {
            Event::Wheel { .. } => self.menu = None,
            Event::Click { x, y } => {
                let click = panel::clicked(&view.window, &ctx.state.ui, x as i32, y as i32).and_then(|path| Click::of(&path));
                match click {
                    Some(click) => return self.click(ctx, shown, click),
                    None => self.binding = None,
                }
            }
            _ => {}
        }
        None
    }
}
