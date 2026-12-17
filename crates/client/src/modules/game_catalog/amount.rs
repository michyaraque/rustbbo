use assets::gamedata::Gamedata;

use super::bundle::discount_items;
use super::price::Price;
use super::trophy::COLOURS;
use super::view::BundleView;
use super::{BONUS_ITEMS, Catalog, INSCRIPTION_FIELD, NAME, QUANTITY_FIELD};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrophyStep {
    Model(bool),
    Grade(usize),
}
use crate::host::{Ctx, Focus};

pub fn flag(gamedata: &Gamedata, key: &str) -> bool {
    gamedata.variables.get(key).is_some_and(|v| v == "1" || v == "true")
}

impl Catalog {
    pub(super) fn focus_quantity(&mut self, ctx: &mut Ctx) {
        self.quantity_text = self.quantity.value.to_string();
        ctx.state.focus = Some(Focus::new(NAME, QUANTITY_FIELD, self.quantity_text.clone()));
        self.refresh_bundle(ctx);
    }

    pub(super) fn observe_quantity(&mut self, ctx: &mut Ctx) {
        let Some(focus) = ctx.state.focus.as_mut().filter(|f| f.is(NAME, QUANTITY_FIELD)) else { return };
        if focus.text == self.quantity_text {
            return;
        }
        let digits: String = focus.text.chars().filter(char::is_ascii_digit).collect();
        focus.text = if self.quantity.typed(&digits) { self.quantity.value.to_string() } else { digits };
        self.quantity_text = focus.text.clone();
        self.refresh_bundle(ctx);
    }

    pub(super) fn focus_inscription(&mut self, ctx: &mut Ctx) {
        ctx.state.focus = Some(Focus::new(NAME, INSCRIPTION_FIELD, self.extra.clone()));
        self.observe_inscription(ctx);
    }

    pub(super) fn observe_inscription(&mut self, ctx: &mut Ctx) {
        if self.trophies.is_none() {
            return;
        }
        let focused = ctx.state.focus.as_ref().filter(|f| f.is(NAME, INSCRIPTION_FIELD)).map(|f| f.text.clone());
        let Some(view) = self.view.as_mut() else { return };
        if let Some(text) = &focused
            && *text != self.extra
        {
            self.extra.clone_from(text);
        }
        view.set_inscription(&self.extra, focused.is_some());
    }

    pub(super) fn trophy_step(&mut self, ctx: &Ctx, step: TrophyStep) {
        let Some(picker) = self.trophies.as_mut() else { return };
        match step {
            TrophyStep::Model(next) => picker.step(next),
            TrophyStep::Grade(index) => picker.set_grade(index),
        }
        let (selected, grade) = (picker.selected(), picker.grade());
        if let (TrophyStep::Grade(_), Some(view)) = (step, self.view.as_mut()) {
            view.set_colours(&COLOURS, grade);
        }
        self.select(ctx, selected);
    }

    pub(super) fn quantity(&self) -> i32 {
        if self.bundle { self.quantity.value } else { 1 }
    }

    pub(super) fn discount(&self) -> i32 {
        discount_items(self.ruleset.as_ref(), self.quantity())
    }

    pub(super) fn bonus_text(&self, ctx: &Ctx) -> String {
        let text = ctx.state.boot.as_ref().and_then(|b| b.gamedata.texts.get(BONUS_ITEMS)).unwrap_or_default();
        text.replace("%amount%", &self.discount().to_string())
    }

    pub(super) fn refresh_bundle(&mut self, ctx: &Ctx) {
        let offer = self.selected.and_then(|i| self.page.as_ref()?.offers.get(i));
        let price = offer.map(Price::of);
        let giftable = offer.is_some_and(|o| o.giftable);
        let focused = ctx.state.focus.as_ref().is_some_and(|f| f.is(NAME, QUANTITY_FIELD));
        let text = ctx.state.boot.as_ref().and_then(|b| b.gamedata.texts.get(BONUS_ITEMS)).unwrap_or_default();
        let (quantity, discount, single) = (self.quantity.value, self.discount(), self.quantity() == 1);
        let Some(view) = self.view.as_mut() else { return };
        let bundle = price.filter(|_| self.bundle).map(|price| BundleView { quantity, discount, price, focused });
        view.set_bundle(bundle.as_ref(), &text);
        if offer.is_some() {
            view.window.enable("gift_button", giftable && single);
        }
        self.dirty = true;
    }
}
