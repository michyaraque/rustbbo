use ui::window::Window;

use super::confirm::{self, Answer, ConfirmKind, Purpose};
use super::own::{self, OwnWidget};
use super::private;
use super::public;
use super::{
    MAX_FIELD, MIN_FIELD, Market, OWN_SEARCH_FIELD, PRIVATE_SEARCH_FIELD, SEARCH_FIELD, Widget, emit_confirm, env, focus,
};
use crate::windows::dropdown::DropPopup;
use crate::host::{ConfirmAction, Ctx, Focus};

const PRICE_LENGTH: usize = 10;
const SEARCH_LENGTH: usize = 40;

fn input_of(field: &str) -> Option<&'static str> {
    match field {
        SEARCH_FIELD | OWN_SEARCH_FIELD | PRIVATE_SEARCH_FIELD => Some("search_input"),
        MIN_FIELD => Some("min_price_input"),
        MAX_FIELD => Some("max_price_input"),
        _ => None,
    }
}

fn limit(field: &str) -> usize {
    match field {
        MIN_FIELD | MAX_FIELD => PRICE_LENGTH,
        _ => SEARCH_LENGTH,
    }
}

impl Market {
    fn start_focus(&self, ctx: &mut Ctx, window: &Window, field: &'static str) {
        let Some(input) = input_of(field) else { return };
        let text = window.root.find(input).map(|n| n.caption.clone()).unwrap_or_default();
        ctx.state.focus = Some(focus(field, &text));
    }

    pub fn press(&mut self, ctx: &Ctx, x: i32, y: i32) -> bool {
        self.confirm.as_ref().is_some_and(|c| c.window.accepts(&ctx.state.ui, x, y))
            || self.popup.as_ref().is_some_and(|p| p.window.contains(x, y))
    }

    pub fn click_overlay(&mut self, ctx: &mut Ctx, x: i32, y: i32, window: &mut Window) -> bool {
        if let Some(popup) = self.popup.take() {
            if let Some(index) = popup.picked(x, y) {
                self.menu_picked(ctx, window, popup.menu, index);
                return true;
            }
            if popup.window.contains(x, y) {
                return true;
            }
        }
        let Some(c) = self.confirm.as_mut() else { return false };
        if !c.window.accepts(&ctx.state.ui, x, y) {
            return false;
        }
        match c.window.hit(x, y).and_then(|p| confirm::classify(&p)) {
            Some(Answer::Disclaimer) => c.toggle_disclaimer(),
            Some(Answer::Buy) if c.can_buy() => self.confirm_buy(ctx, window),
            Some(Answer::Cancel) => self.confirm = None,
            _ => {}
        }
        true
    }

    fn menu_picked(&mut self, ctx: &mut Ctx, window: &mut Window, menu: &'static str, index: usize) {
        if let Some(node) = window.node_mut(menu) {
            ui::dropmenu::select(node, index);
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let texts = &boot.gamedata.texts;
        match self.widget.as_mut() {
            Some(Widget::Public(w)) => {
                if let Some(request) = w.menu_selected(window, texts, menu, index) {
                    self.search_offers(ctx, window, request);
                }
            }
            Some(Widget::Own(w)) => {
                if let Some(category) = w.menu_selected(window, texts, index) {
                    self.request_own(ctx, category);
                }
            }
            Some(Widget::Private(w)) => w.menu_selected(ctx, window),
            None => {}
        }
        self.changed = true;
    }

    fn open_menu(&mut self, ctx: &mut Ctx, window: &Window, menu: &'static str) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let desktop = ctx.state.ui.desktop;
        self.popup = DropPopup::open(&boot.content.ui, &mut ctx.state.text, window, menu, desktop);
    }

    pub fn click(&mut self, ctx: &mut Ctx, window: &mut Window, path: &[String]) -> bool {
        let Some(boot) = ctx.state.boot.clone() else { return false };
        let texts = &boot.gamedata.texts;
        let layouts = &boot.content.ui.catalog.market;
        match self.widget.as_mut() {
            Some(Widget::Public(w)) => {
                if let Some(offer) = self.offers.as_deref().and_then(|offers| w.more(path, offers)) {
                    if let Some(env) = env(ctx) {
                        w.show_details(window, &env, offer.clone(), self.average_period);
                    }
                    self.stats = None;
                    self.request_stats(ctx, &offer, &boot.gamedata);
                    self.changed = true;
                    return true;
                }
                match w.click(window, layouts, texts, path) {
                    public::Action::Search(request) => self.search_offers(ctx, window, request),
                    public::Action::Buy(id) => self.buy_offer(ctx, id),
                    public::Action::Stats => self.update_stats(ctx, window),
                    public::Action::Menu(menu) => self.open_menu(ctx, window, menu),
                    public::Action::Field(field) => self.start_focus(ctx, window, field),
                    public::Action::None => {}
                }
            }
            Some(Widget::Own(w)) => {
                let Some(env) = env(ctx) else { return false };
                let own = self.own.as_deref().unwrap_or_default();
                if OwnWidget::wants_search(path) {
                    w.perform_search(window, &env, own);
                } else if OwnWidget::wants_clear(path) {
                    w.clear_search(window, &env, own);
                } else {
                    match w.click(window, path) {
                        own::Action::Cancel(id) => ctx.post(&proto::messages::CancelMarketplaceOffer(id)),
                        own::Action::RecallAll => emit_confirm(
                            ctx,
                            "${shop.marketplace.recall.all.button}".into(),
                            "${shop.marketplace.recall.all.items}".into(),
                            ConfirmAction::MarketplaceRecallAll,
                        ),
                        own::Action::MarkAsSeen(category) => emit_confirm(
                            ctx,
                            "${shop.marketplace.mark.as.seen.button}".into(),
                            "${shop.marketplace.mark.as.seen.items}".into(),
                            ConfirmAction::MarketplaceMarkAsSeen(category),
                        ),
                        own::Action::Menu(menu) => self.open_menu(ctx, window, menu),
                        own::Action::Field => self.start_focus(ctx, window, OWN_SEARCH_FIELD),
                        own::Action::None => {}
                    }
                }
            }
            Some(Widget::Private(w)) => match w.click(window, path) {
                private::Action::Menu(menu) => self.open_menu(ctx, window, menu),
                private::Action::Field => self.start_focus(ctx, window, PRIVATE_SEARCH_FIELD),
                private::Action::None => {
                    if let Some(offer) = w.clicked(ctx, window, path) {
                        self.show_confirmation(ctx, ConfirmKind::Buy, offer, Purpose::Private);
                    }
                }
            },
            None => return false,
        }
        self.changed = true;
        true
    }

    pub fn observe(&mut self, ctx: &mut Ctx, window: &mut Window) {
        if let Some(Widget::Private(w)) = self.widget.as_mut()
            && w.tick(ctx, window)
        {
            self.changed = true;
        }
        let Some(focus) = ctx.state.focus.as_mut().filter(|f| f.owner == super::super::NAME) else {
            self.mark_carets(window, None);
            return;
        };
        let Some(input) = input_of(focus.field) else { return };
        let max = limit(focus.field);
        if focus.text.chars().count() > max {
            focus.text = focus.text.chars().take(max).collect();
            let end = focus.text.chars().count();
            focus.selection = ui::edit::Selection::at(end);
        }
        let (field, text) = (focus.field, focus.text.clone());
        let changed = window.root.find(input).is_some_and(|n| n.caption != text);
        if let Some(n) = window.node_mut(input) {
            n.caption = text;
        }
        self.mark_carets(window, Some(input));
        if !changed {
            return;
        }
        self.changed = true;
        match self.widget.as_mut() {
            Some(Widget::Own(_)) if field == OWN_SEARCH_FIELD => OwnWidget::update_search_ui(window),
            Some(Widget::Private(w)) if field == PRIVATE_SEARCH_FIELD => w.search_changed(ctx, window),
            _ => {}
        }
    }

    fn mark_carets(&self, window: &mut Window, focused: Option<&str>) {
        for input in ["search_input", "min_price_input", "max_price_input"] {
            if let Some(n) = window.node_mut(input) {
                let caret = if focused == Some(input) { "true" } else { "false" };
                if n.var("caret") != Some(caret) {
                    n.vars.insert("caret".into(), caret.into());
                }
            }
        }
    }

    pub fn submit(&mut self, ctx: &mut Ctx, window: &mut Window, focus: &Focus) -> bool {
        if focus.owner != super::super::NAME || input_of(focus.field).is_none() {
            return false;
        }
        match self.widget.as_mut() {
            Some(Widget::Own(w)) if focus.field == OWN_SEARCH_FIELD => {
                if let Some(env) = env(ctx) {
                    w.perform_search(window, &env, self.own.as_deref().unwrap_or_default());
                }
            }
            Some(Widget::Private(w)) if focus.field == PRIVATE_SEARCH_FIELD => w.apply_search(ctx, window),
            _ => {}
        }
        self.changed = true;
        true
    }
}
