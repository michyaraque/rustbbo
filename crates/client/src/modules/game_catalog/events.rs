use super::mode::CatalogType;
use super::search::SearchStep;
use super::warehouse::Sought;
use super::{Catalog, NAME, SEARCH_FIELD, VOUCHER_FIELD, gift, market, room_ad, widgets};
use crate::host::{Ctx, Event, ToolbarIcon};
use crate::modules::game_sound::MusicEvent;

const WHEEL_STEP: i32 = 21;

impl Catalog {
    pub(super) fn event_received(&mut self, ctx: &mut Ctx, event: &Event) {
        if let Event::Recycler(_) | Event::Release { .. } = event {
            self.in_mode(ctx, CatalogType::Normal, |c, ctx| {
                if let Some(view) = c.view.as_mut().filter(|_| c.visible) {
                    c.special.event(ctx, view, event);
                }
            });
        }
        match *event {
            Event::FocusNext { owner, field, backward } if owner == NAME => self.gift_tab(ctx, field, backward),
            Event::Authenticated { .. } => {
                ctx.send("GetGiftWrappingConfiguration", |_| {});
                ctx.send("GetBundleDiscountRuleset", |_| {});
                ctx.send("GetUserEventCats", |_| {});
            }
            Event::Toolbar(ToolbarIcon::Catalogue) => self.toggle_catalog(ctx, CatalogType::Normal, false, true),
            Event::Toolbar(ToolbarIcon::Builder) => self.toggle_catalog(ctx, CatalogType::Builder, false, true),
            Event::LanguageChanged => self.show_currency(ctx),
            Event::PurchasePlaced(spot) => self.purchase_placed(ctx, spot),
            Event::RoomLeft | Event::RoomSessionStarted { .. } => self.release_purchase(ctx),
            Event::GiveGift { ref receiver } => self.give_gift_to(ctx, receiver.as_deref()),
            Event::KeyUp { code } if ctx.state.focus.as_ref().is_some_and(|f| f.is(NAME, gift::NAME_FIELD)) => {
                self.gift_name_key(ctx, code)
            }
            Event::OpenCatalogPage(ref name) => self.open_catalog_page(ctx, name, CatalogType::Normal),
            Event::ConfirmPurchase { page_id, offer_id } => {
                self.asked_purchase = Some(offer_id);
                self.open_catalog_page_by_id(ctx, page_id, offer_id);
            }
            Event::OpenCatalogPageById { page_id, offer_id } => self.open_catalog_page_by_id(ctx, page_id, offer_id),
            Event::ExtendRoomAd(ref extension) => {
                self.room_ads.extend(ctx, extension);
                self.open_catalog_page(ctx, room_ad::PAGE, CatalogType::Normal);
                if self.view.as_ref().is_some_and(|v| v.has(room_ad::WIDGET)) {
                    ctx.send("GetRoomAdPurchaseInfo", |_| {});
                }
            }
            Event::RoomEntered { room_id } => self.in_mode(ctx, CatalogType::Normal, |c, ctx| {
                c.release_purchase(ctx);
                if let Some(view) = c.view.as_mut().filter(|v| v.has(room_ad::WIDGET)) {
                    c.room_ads.set_default_room(ctx, &mut view.window, room_id, false);
                }
            }),
            Event::Music(MusicEvent::SongInfoReceived { song_id }) => self.in_mode(ctx, CatalogType::Normal, |c, _| {
                if let Some(songs) = c.songs.as_mut() {
                    songs.received(song_id);
                }
            }),
            Event::OpenCatalogOffer { offer_id } => self.open_offer(ctx, offer_id, CatalogType::Normal),
            Event::OpenWarehouseFurni { type_id, wall } => self.open_warehouse_furni(ctx, Sought { type_id, wall }),
            Event::ClientLink(ref link) => self.link(ctx, link),
            Event::Submit { ref focus } if focus.is(NAME, VOUCHER_FIELD) => {
                ctx.state.focus = None;
                self.voucher.clear();
                self.redeem(ctx, &focus.text.clone());
            }
            Event::Cancel { ref focus } if focus.is(NAME, widgets::BADGE_SEARCH_FIELD) => self.clear_badge_search(ctx),
            Event::Submit { ref focus } if focus.is(NAME, gift::NAME_FIELD) => self.submit_gift_name(ctx),
            Event::Submit { ref focus } if focus.owner == NAME && focus.field.starts_with(market::FIELD_PREFIX) => {
                if let Some(view) = self.view.as_mut() {
                    self.market.submit(ctx, &mut view.window, focus);
                }
                self.dirty |= std::mem::take(&mut self.market.changed);
            }
            Event::Confirmed(action) => {
                if let Some(view) = self.view.as_mut() {
                    self.market.confirmed(ctx, action, &mut view.window);
                }
                self.dirty |= std::mem::take(&mut self.market.changed);
            }
            Event::Submit { ref focus } if focus.is(NAME, SEARCH_FIELD) => {
                if let SearchStep::Search(text) = self.search.submit(&focus.text) {
                    self.run_search(ctx, &text);
                }
            }
            Event::Press { x, y } => {
                if self.other_window_at(&ctx.state.ui, x as i32, y as i32) {
                    let other = self.other();
                    self.activate(other);
                    if ctx.state.focus.as_ref().is_some_and(|f| f.owner == NAME) {
                        ctx.state.focus = None;
                    }
                }
                self.press(ctx, x as i32, y as i32);
            }
            Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            Event::Release { .. } => {
                self.club.release();
                self.drag = None;
                self.grabbed = None;
            }
            Event::Hover { x, y } => {
                self.hover(ctx, x as i32, y as i32);
                if self.other_visible() && self.drag.is_none() && self.grabbed.is_none() {
                    let other = self.other();
                    self.in_mode(ctx, other, |c, ctx| c.hover(ctx, x as i32, y as i32));
                }
            }
            Event::Wheel { steps, x, y } => {
                let mode = if self.other_window_at(&ctx.state.ui, x as i32, y as i32) { self.other() } else { self.mode };
                self.in_mode(ctx, mode, |c, _| {
                    if let Some(view) = c.view.as_mut().filter(|_| c.visible) {
                        view.window.scroll_at(x as i32, y as i32, -steps * WHEEL_STEP);
                    }
                });
            }
            _ => {}
        }
    }
}
