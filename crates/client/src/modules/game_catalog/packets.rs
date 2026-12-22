use proto::messages::{
    BundleDiscountRuleset, CatalogOffer, GiftWrappingConfiguration, OfficialSongId, RoomAdPurchaseInfo, parse_catalog_index,
    parse_catalog_page, parse_event_categories,
};
use proto::wire::Reader;

use super::mode::CatalogType;
use super::product::{count_storage_sets, is_listed};
use super::purchase_replies::{voucher_redeemed, voucher_refused};
use super::search::SEARCH_PAGE;
use super::{Catalog, additions, club, market, raffle, shop_drag, special, widgets};
use crate::host::Ctx;

impl Catalog {
    pub(super) fn packet_received(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "CatalogIndex" => {
                let Ok(index) = parse_catalog_index(r).inspect_err(|e| ctx.state.net.remarks.push(format!("{name}: {e}"))) else { return };
                let Some(mode) = CatalogType::parse(&index.catalog_type) else { return };
                self.in_mode(ctx, mode, |c, ctx| c.receive_index(ctx, index));
                if self.additions.take_page() {
                    self.open_catalog_page(ctx, additions::PAGE, CatalogType::Normal);
                }
            }
            "CatalogPage" => {
                let Ok(page) = parse_catalog_page(r).inspect_err(|e| ctx.state.net.remarks.push(format!("{name}: {e}"))) else { return };
                let Some(mode) = CatalogType::parse(&page.catalog_type) else { return };
                self.in_mode(ctx, mode, |c, ctx| c.receive_page(ctx, page));
            }
            "ProductOffer" => self.offer_received(ctx, r),
            "VoucherRedeemOk" => voucher_redeemed(ctx, r),
            "VoucherRedeemError" => voucher_refused(ctx, r),
            "PurchaseOK" => self.purchase_completed(ctx),
            "PurchaseError" => self.purchase_failed(ctx, r),
            "PurchaseNotAllowed" => self.purchase_refused(ctx, r),
            "LimitedEditionSoldOut" => self.limited_sold_out(ctx),
            raffle::ENTERED => self.enter_raffle(ctx),
            raffle::RESULT => self.raffle_drawn(ctx, r),
            "NotEnoughBalance" => self.balance_short(ctx, r),
            shop_drag::ITEM_ADDED => self.purchase_delivered(ctx, r),
            "OfficialSongId" => {
                let Ok(answer) = OfficialSongId::parse(r) else { return };
                self.in_mode(ctx, CatalogType::Normal, |c, _| {
                    if let Some(songs) = c.songs.as_mut() {
                        songs.official(&answer);
                    }
                });
            }
            "BundleDiscountRuleset" => self.ruleset = BundleDiscountRuleset::parse(r).ok(),
            "GiftWrappingConfiguration" => self.wrapping = GiftWrappingConfiguration::parse(r).ok(),
            "GiftReceiverNotFound" => self.gift_receiver_not_found(ctx),
            "UserEventCats" => {
                if let Ok(categories) = parse_event_categories(r) {
                    self.room_ads.set_categories(categories);
                }
            }
            "RoomAdPurchaseInfo" => {
                if let Ok(info) = RoomAdPurchaseInfo::parse(r) {
                    self.in_mode(ctx, CatalogType::Normal, |c, ctx| c.room_ad_info(ctx, info));
                }
            }
            name if market::packets().contains(&name) => {
                if let Some(view) = self.view.as_mut() {
                    self.market.packet(ctx, name, r, &mut view.window);
                }
                self.dirty |= std::mem::take(&mut self.market.changed);
            }
            name if special::PACKETS.contains(&name) => {
                self.in_mode(ctx, CatalogType::Normal, |c, ctx| {
                    if let Err(e) = c.special.packet(ctx, name, r, c.view.as_mut()) {
                        log::warn!("{name}: {e}");
                    }
                    c.dirty = true;
                });
            }
            name if widgets::PACKETS.contains(&name) => {
                self.in_mode(ctx, CatalogType::Normal, |c, ctx| {
                    if let Err(e) = c.widgets_packet(ctx, name, r) {
                        log::warn!("{name}: {e}");
                    }
                });
            }
            name if club::PACKETS.contains(&name) => {
                self.club.packet(ctx, name, r);
                self.in_mode(ctx, CatalogType::Normal, |c, ctx| {
                    if let Some(view) = c.view.as_mut() {
                        c.dirty |= c.club.received(ctx, name, &mut view.window);
                    }
                });
            }
            "CatalogPublished" => self.published(ctx, r),
            _ => {}
        }
    }

    fn offer_received(&mut self, ctx: &mut Ctx, r: &mut Reader) {
        let Ok(mut offer) = CatalogOffer::parse(r) else { return };
        if offer.products.is_empty() || !is_listed(&offer, self.mode) {
            return;
        }
        if let Some(boot) = ctx.state.boot.as_ref() {
            count_storage_sets(&mut offer, &boot.gamedata.furnidata);
        }
        self.search.resolve(offer.id);
        self.supply_received(ctx, &offer);
        let Some(page) = self.page.as_mut().filter(|p| p.page_id == SEARCH_PAGE) else { return };
        let Some(index) = page.offers.iter().position(|o| o.id == offer.id) else { return };
        page.offers[index] = offer;
        if self.selected == Some(index) {
            self.select(ctx, Some(index));
        }
    }
}
