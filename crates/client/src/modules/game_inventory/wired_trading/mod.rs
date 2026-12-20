pub(super) mod model;
mod view;

use proto::messages::{WiredTradeInitiate, WiredTradeItemsUpdate, write_trade_add_delete_items};
use proto::wire::Reader;
use ui::layout::Node;

use self::model::{Candidate, Output, WiredTradingModel};
use self::view::Texts;
use super::trading::view::{Side, TradeClick};
use super::{Group, Inventory};
use crate::host::{Alert, AlertKind, Ctx, Event};

pub const PACKETS: [&str; 4] = ["WiredTradeInitiate", "WiredTradeItemsUpdate", "WiredTradeCancelled", "WiredTradeCompleted"];
const EXTERNAL_IMAGE: &str = "external_image";
const SUB_CONTENT: &str = "subContentArea";

#[derive(Default)]
pub struct WiredTrading {
    pub model: WiredTradingModel,
    node: Option<Node>,
    pub sub_view: bool,
    shown_seconds: Option<i32>,
}

impl WiredTrading {
    pub fn filters(&self) -> bool {
        self.sub_view && self.model.running() && self.model.requirement.is_some()
    }

    pub fn can_offer(&self, group: &Group, classname: &str, tradeable: usize) -> bool {
        let item = group.items.first();
        let candidate = Candidate {
            tradeable,
            classname,
            wall: group.wall,
            type_id: group.type_id,
            category: group.category,
            legacy_poster: item.map_or("", |i| i.data.state.as_str()),
        };
        self.model.can_offer(&candidate)
    }
}

impl Inventory {
    pub(super) fn wired_trade_packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        let now = ctx.time() * 1000.0;
        match name {
            "WiredTradeInitiate" => {
                let Ok(initiate) = WiredTradeInitiate::parse(r) else { return };
                if initiate.requirement.rules.as_ref().is_some_and(|rules| rules.definition.you_give.is_none()) {
                    return;
                }
                self.wired.model.initiate(initiate, now);
            }
            "WiredTradeItemsUpdate" => {
                let Ok(update) = WiredTradeItemsUpdate::parse(r) else { return };
                let Some(boot) = ctx.state.boot.clone() else { return };
                let furnidata = &boot.gamedata.furnidata;
                let external = |type_id: i32| furnidata.wall(type_id).is_some_and(|k| k.classname.contains(EXTERNAL_IMAGE));
                self.wired.model.update_items(update, |items| super::trading::offer::populate(items, external));
            }
            "WiredTradeCancelled" => {
                let Ok(reason) = r.int() else { return };
                self.wired.model.cancelled(reason);
            }
            "WiredTradeCompleted" => self.wired.model.completed(),
            _ => return,
        }
        self.apply_wired_outputs(ctx);
    }

    pub(super) fn apply_wired_outputs(&mut self, ctx: &mut Ctx) {
        loop {
            let outputs = self.wired.model.drain();
            if outputs.is_empty() {
                break;
            }
            for output in outputs {
                match output {
                    Output::AddItems(ids) => ctx.send("WiredTradeAddDeleteItems", |w| write_trade_add_delete_items(w, false, &ids)),
                    Output::RemoveItem(id) => ctx.send("WiredTradeAddDeleteItems", |w| write_trade_add_delete_items(w, true, &[id])),
                    Output::Confirm(confirm) => ctx.send("WiredTradeConfirm", |w| {
                        w.bool(confirm);
                    }),
                    Output::Cancel => ctx.send("WiredTradeCancel", |_| {}),
                    Output::OpenSubPage => self.toggle_wired_sub_view(ctx, true),
                    Output::CloseSubPage => self.toggle_wired_sub_view(ctx, false),
                    Output::ActiveChanged => {}
                    Output::Cancelled(reason) => Self::wired_cancel_alert(ctx, reason),
                    Output::Highlight => {}
                }
            }
        }
        self.refresh_wired(ctx);
    }

    fn wired_cancel_alert(ctx: &mut Ctx, reason: i32) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let texts = Texts(|k: &str| boot.gamedata.texts.get(k));
        let title = texts.text("wired_transactions.notification.fail.popup.title");
        let reason = texts.text(&format!("wired_transactions.notification.fail.{reason}"));
        let summary = texts.with("wired_transactions.notification.fail", &[("reason", &reason)]);
        ctx.emit(Event::Alert(Alert { kind: AlertKind::Alert, title, summary }));
    }

    fn ensure_wired_view(&mut self, ctx: &Ctx) {
        if self.wired.node.is_some() {
            return;
        }
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let mut node = boot.content.ui.inventory_trading[2].root.clone();
        view::setup(&mut node);
        self.wired.node = Some(node);
    }

    pub(super) fn toggle_wired_sub_view(&mut self, ctx: &mut Ctx, wired: bool) {
        self.ensure_view(ctx);
        self.ensure_wired_view(ctx);
        if !self.visible {
            self.visible = true;
            if !self.loaded && !self.requested {
                self.request(ctx);
            }
        }
        if wired && self.current() != super::view::Category::Furni {
            self.show_category(ctx, super::view::Category::Furni);
        }
        if wired && matches!(ctx.state.placing, Some(crate::host::Placement::Inventory { .. })) {
            ctx.state.placing = None;
        }
        if self.wired.sub_view != wired {
            self.wired.sub_view = wired;
            let node = if wired { self.wired.node.clone() } else { None };
            if let Some(view) = self.view.as_mut() {
                super::trading::frame::set_sub_view(&mut view.window, node);
            }
        }
        self.wired.model.sub_page_shown(wired);
        self.apply_furni_filter(ctx);
    }

    pub(super) fn refresh_wired(&mut self, ctx: &Ctx) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let texts = Texts(|k: &str| boot.gamedata.texts.get(k));
        let seconds = self.wired.model.seconds_left(ctx.time() * 1000.0);
        let (Some(node), Some(inventory)) = (self.wired.node.as_mut(), self.view.as_ref()) else { return };
        super::trading::view::update_grid(node, inventory, Side::Own, &self.wired.model.own);
        super::trading::view::update_grid(node, inventory, Side::Other, &self.wired.model.wired);
        view::update(node, &self.wired.model, &texts, seconds);
        if self.wired.sub_view {
            self.trading.show_parties(&self.wired.model.own, &self.wired.model.wired);
            if let (Some(node), Some(view)) = (self.wired.node.clone(), self.view.as_mut()) {
                super::trading::frame::replace_sub_view(&mut view.window, node);
            }
        }
        self.rebuild_thumbs();
    }

    pub(super) fn wired_trade_click(&mut self, path: &[String]) -> bool {
        if !self.wired.sub_view || !path.iter().any(|p| p == SUB_CONTENT) {
            return false;
        }
        match super::trading::view::classify(path) {
            Some(TradeClick::Accept) => self.wired.model.press_accept(),
            Some(TradeClick::Cancel) => self.wired.model.request_cancel(),
            Some(TradeClick::Item(Side::Own, index)) => self.wired.model.remove_item(index),
            _ => {}
        }
        true
    }

    pub(super) fn tick_wired(&mut self, ctx: &mut Ctx, dt: f32) {
        let ticked = self.wired.model.tick(dt);
        let seconds = self.wired.model.seconds_left(ctx.time() * 1000.0).filter(|_| self.wired.sub_view);
        let changed = std::mem::replace(&mut self.wired.shown_seconds, seconds) != seconds;
        if ticked || changed {
            self.refresh_wired(ctx);
        }
    }
}
