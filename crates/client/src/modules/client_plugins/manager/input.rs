//! What the player does with the window of the plugins.

use plugins::keys::Shortcut;

use super::click::Click;
use super::pages::{Page, categories};
use super::question::{Answer, Asked, Question, Words};
use super::shop::Shop;
use super::{Binding, Manager, NAME, Order, SEARCH, Shown, Summary, look, texts};
use crate::additions::CATALOGUE_LINK;
use crate::host::{Ctx, Event, Focus};
use crate::windows::{drop_list, dropdown, panel};

impl Manager {
    /// Opens the menu of categories, or closes the one that is open.
    fn open_categories(&mut self, ctx: &mut Ctx) {
        let menu = Click::Categories.name();
        let Some(window) = self.view.as_ref().map(|view| &view.window) else { return };
        let (Some(node), Some(at), Some(boot)) = (window.root.find(&menu), window.rect_of(&menu), ctx.state.boot.clone()) else { return };
        let chosen = ui::dropmenu::selection(node);
        self.categories = Some(drop_list(&boot.content.ui, &mut ctx.state.text, node, at, chosen, ctx.state.ui.desktop));
    }

    fn choose_category(&mut self, shop: &Shop, option: usize) {
        self.category = option.checked_sub(1).and_then(|at| categories(shop.offers()).get(at).copied());
        self.outdate();
    }

    fn ask(&mut self, ctx: &mut Ctx, shown: Shown, asked: Asked) {
        let Some(words) = asked.words(&self.sight(ctx.state, shown)) else { return };
        let texts = texts(ctx.state);
        self.question = Question::open(ctx, asked, words, texts.title, texts.cancel);
    }

    /// Asks whether to add the plugin of a file that was dropped on the client, as the list does with its own.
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
            Click::Installed => self.turn(ctx, Page::Installed),
            Click::Discover => {
                self.search.clear();
                self.category = None;
                self.turn(ctx, Page::Discover);
                return look(shown.shop);
            }
            Click::Catalogue => ctx.emit(Event::ClientLink(CATALOGUE_LINK.into())),
            Click::OpenFolder => return Some(Order::OpenFolder),
            Click::LookAgain => return Some(Order::Look),
            Click::LookDaily => return Some(Order::LookDaily),
            Click::Develop => return Some(Order::Develop),
            Click::Workbench => return Some(Order::Workbench),
            Click::Search => ctx.state.focus = Some(Focus::new(NAME, SEARCH, self.search.clone())),
            Click::Categories => self.open_categories(ctx),
            Click::PreviousPicture => self.gallery.previous(),
            Click::NextPicture => self.gallery.next(),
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

    /// Takes the key the player pressed for a plugin. `None` keeps the one it had.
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
            && let Some(menu) = self.categories.take()
        {
            if let Some(option) = dropdown::picked(&menu, x as i32, y as i32) {
                self.choose_category(shown.shop, option);
            }
            return None;
        }
        if self.gallery.takes(ctx, event) {
            return None;
        }
        let view = self.view.as_mut()?;
        match *event {
            Event::Press { x, y } => {
                self.drag.press(&view.window, &ctx.state.ui, x as i32, y as i32);
            }
            Event::Hover { x, y } => self.drag.hover(&mut view.window, x as i32, y as i32),
            Event::Release { .. } => self.drag.release(),
            Event::Wheel { steps, x, y } => {
                self.categories = None;
                if view.window.accepts(&ctx.state.ui, x as i32, y as i32) {
                    panel::wheel(&mut view.window, steps, x as i32, y as i32);
                }
            }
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
