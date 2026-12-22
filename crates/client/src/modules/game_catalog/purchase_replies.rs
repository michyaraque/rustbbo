use proto::messages::parse_not_enough_balance;
use proto::wire::Reader;

use super::confirm::IMAGE_SLOT;
use super::product::alert;
use super::{Catalog, room_ad};
use crate::content::localization::Params;
use crate::host::{AlertKind, Ctx, Event, Flight, ToolbarIcon};
use crate::session::wallet::Shortage;

const CLUB_ONLY: i32 = 1;
const VOUCHER_FURNI: &str = "catalog.alert.voucherredeem.ok.description.furni";

pub(super) fn voucher_redeemed(ctx: &mut Ctx, r: &mut Reader) {
    let (description, name) = (r.string().unwrap_or_default(), r.string().unwrap_or_default());
    let template = ctx.state.boot.as_ref().and_then(|b| b.gamedata.texts.get(VOUCHER_FURNI)).filter(|_| !name.is_empty());
    let summary = match template {
        Some(t) => t.fill_param("productName", &name).fill_param("productDescription", &description),
        None => "${catalog.alert.voucherredeem.ok.description}".to_string(),
    };
    ctx.emit(alert(AlertKind::Alert, "${catalog.alert.voucherredeem.ok.title}", summary));
}

pub(super) fn voucher_refused(ctx: &mut Ctx, r: &mut Reader) {
    let code = r.string().unwrap_or_default();
    let summary = format!("${{catalog.alert.voucherredeem.error.description.{code}}}");
    ctx.emit(alert(AlertKind::Alert, "${catalog.alert.voucherredeem.error.title}", summary));
}

impl Catalog {
    pub(super) fn purchase_completed(&mut self, ctx: &mut Ctx) {
        if self.close_gift(ctx) {
            return;
        }
        if self.view.as_ref().is_some_and(|v| v.has(room_ad::WIDGET)) {
            self.room_ads.purchased(ctx);
        }
        if let Some(c) = self.confirmation.take()
            && !self.shop_drag.is_placing()
            && let Some(rect) = c.window.rect_of(IMAGE_SLOT)
            && let image = match self.confirmation_drawing.slots().next() {
                Some((_, quads)) => quads.to_vec(),
                None => std::mem::take(&mut self.product_image),
            }
            && !image.is_empty()
        {
            let flight = Flight { icon: ToolbarIcon::Inventory, from: (rect.x, rect.y), image };
            ctx.emit(Event::FlyToIcon(Box::new(flight)));
        }
    }

    pub(super) fn purchase_failed(&mut self, ctx: &mut Ctx, r: &mut Reader) {
        let code = r.int().unwrap_or(0);
        let summary = if code > 0 {
            format!("${{catalog.alert.purchaseerror.description.{code}}}")
        } else {
            "${catalog.alert.purchaseerror.description}".to_string()
        };
        ctx.emit(alert(AlertKind::Alert, "${catalog.alert.purchaseerror.title}", summary));
        self.release_purchase(ctx);
        self.close_confirmation(ctx);
        self.close_gift(ctx);
    }

    pub(super) fn purchase_refused(&mut self, ctx: &mut Ctx, r: &mut Reader) {
        let reason = if r.int() == Ok(CLUB_ONLY) { "hc" } else { "unknown" };
        let summary = format!("${{catalog.alert.purchasenotallowed.{reason}.description}}");
        ctx.emit(alert(AlertKind::Alert, "${catalog.alert.purchasenotallowed.title}", summary));
        self.release_purchase(ctx);
    }

    pub(super) fn limited_sold_out(&mut self, ctx: &mut Ctx) {
        let summary = "${catalog.alert.limited_edition_sold_out.message}".to_string();
        ctx.emit(alert(AlertKind::Alert, "${catalog.alert.limited_edition_sold_out.title}", summary));
        self.release_purchase(ctx);
        self.close_confirmation(ctx);
        self.close_gift(ctx);
    }

    pub(super) fn balance_short(&mut self, ctx: &mut Ctx, r: &mut Reader) {
        let (Ok(balance), Some(boot)) = (parse_not_enough_balance(r), ctx.state.boot.clone()) else { return };
        if let Some(shortage) = Shortage::reported(&balance) {
            ctx.emit(shortage.alert(&boot.gamedata));
        }
        self.release_purchase(ctx);
        if let Some(g) = self.gift.as_mut() {
            g.enable_give(true);
            g.window.enable("header_button_close", true);
        }
    }
}
