mod amount;
mod browse;
mod builder;
pub mod builders_club;
mod bundle;
mod club;
mod confirm;
pub mod earnings;
mod gift;
mod gifting;
mod input;
mod market;
mod mode;
pub(crate) mod price;
mod product;
mod recolor;
mod room_ad;
mod search;
mod suggestions;
mod tree;
mod trophy;
mod view;
mod views;

use assets::gamedata::{FurniType, color_index};
use avatar::compose::Composer;
use avatar::figure::FigureEntry;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    BundleDiscountRuleset, CatalogOffer, CatalogPage, FrontPageItem, GiftWrappingConfiguration, RoomAdPurchaseInfo, parse_catalog_index,
    parse_catalog_page, parse_event_categories, parse_not_enough_balance,
};
use proto::wire::Reader;
use render::Quad;

use self::bundle::Quantity;
use self::confirm::{Confirmation, IMAGE_SLOT};
use self::gift::GiftDialog;
use self::mode::{CatalogType, Requested};
use self::product::{alert, furni_of, is_badge, is_wall, product_furni};
use self::search::{SEARCH_PAGE, SearchBox, SearchStep};
use self::tree::{Navigation, Row};
use self::trophy::TrophyPicker;
use self::view::{CANVAS, CatalogView, TEASER, bundle_slot, offer_slot};
use crate::session::activity_points::CurrencyIcons;
use crate::session::wallet::Shortage;
use crate::imaging::furni_image::{FurniImages, FurniLook};
use crate::host::{AlertKind, Client, Ctx, Event, Flight, Frame, ToolbarIcon};
use crate::scene::preview::{Placement, RoomPreview, Subject};
use crate::windows::WindowPainter;

const NAME: &str = "game_catalog";
const SEARCH_HEADER: &str = "${catalog.search.header}";
const SEARCH_FIELD: &str = "search";
const VOUCHER_FIELD: &str = "voucher";
const QUANTITY_FIELD: &str = "quantity";
const INSCRIPTION_FIELD: &str = "inscription";
const TROPHY_DIRECTION: i32 = 2;
const MULTIPLE_PURCHASE: &str = "catalog.multiple.purchase.enabled";
const BONUS_ITEMS: &str = "shop.bonus.items.count";
const VOUCHER_FURNI: &str = "catalog.alert.voucherredeem.ok.description.furni";
const BUILDER_TITLE: &str = "builder.catalog.title";
const DEEP_HIERARCHY: &str = "catalog.deep.hierarchy";
const WHEEL_STEP: i32 = 21;
const PREVIEW_DIRECTION: i32 = 90;
const FRONT_LAYOUTS: [&str; 2] = ["frontpage4", "frontpage_featured"];
const IMAGE_LIBRARY: &str = "${image.library.url}";
const WALL_MIRRORED: i32 = 180;
const BUNDLE_GRID: &str = "bundleGrid";

#[derive(Default)]
pub struct Catalog {
    view: Option<CatalogView>,
    visible: bool,
    requested: bool,
    navigation: Option<Navigation>,
    rows: Vec<Row>,
    hovered: Option<usize>,
    page: Option<CatalogPage>,
    front_items: Vec<FrontPageItem>,
    loading: Option<i32>,
    search: SearchBox,
    voucher: String,
    selected: Option<usize>,
    extra: String,
    confirmation: Option<Confirmation>,
    images: FurniImages,
    icons: Vec<(String, Vec<Quad>)>,
    room: RoomPreview,
    canvas: Vec<Quad>,
    direction: i32,
    rotatable: Option<bool>,
    product_image: Vec<Quad>,
    drag: Option<(i32, i32)>,
    dirty: bool,
    requested_page: Option<Requested>,
    quantity: Quantity,
    quantity_text: String,
    bundle: bool,
    ruleset: Option<BundleDiscountRuleset>,
    wrapping: Option<GiftWrappingConfiguration>,
    gift: Option<GiftDialog>,
    gift_receiver: Option<String>,
    gift_box: Vec<Quad>,
    gift_head: Vec<Quad>,
    composer: Composer,
    figure: (String, Vec<FigureEntry>),
    trophies: Option<TrophyPicker>,
    recolor: Option<recolor::Recolor>,
    trophy_image: Vec<Quad>,
    market: market::Market,
    room_ads: room_ad::RoomAds,
    club: club::ClubPages,
    mode: CatalogType,
    parked: Box<mode::Pane>,
    placement: crate::scene::placement::PlacementSession,
    grabbed: Option<usize>,
    builder_seen: Option<(u32, i64)>,
    position: Option<(i32, i32)>,
}

impl ModuleDef<Client> for Catalog {
    const MANIFEST: Manifest =
        Manifest::new("game_catalog").views(views::VIEWS).describe("Catalogue window, pages and purchases").autoload(40).layer(112).packets(&[
            "CatalogIndex",
            "CatalogPage",
            "ProductOffer",
            "VoucherRedeemOk",
            "VoucherRedeemError",
            "PurchaseOK",
            "PurchaseError",
            "NotEnoughBalance",
            "CatalogPublished",
            "BundleDiscountRuleset",
            "GiftWrappingConfiguration",
            "GiftReceiverNotFound",
            "RoomAdPurchaseInfo",
            "UserEventCats",
            "MarketplaceConfiguration",
            "MarketPlaceOffers",
            "MarketPlaceOwnOffers",
            "MarketplaceBuyOfferResult",
            "MarketplaceCancelOfferResult",
            "MarketplaceCancelAllOffersResult",
            "MarketplaceClearOwnHistoryResult",
            "MarketplaceItemStats",
            "NftMarketplaceItemStats",
            "NftMarketplaceBuyOfferResult",
            "PrivateMarketplaceOffersReceived",
            "PrivateMarketplaceOffersSent",
            "PrivateMarketplaceBuyOfferResult",
            "PrivateMarketplaceCancelOffersResult",
            "ClubOffers",
            "ClubGiftInfo",
        ]);
}

impl Catalog {
    fn draw_images(&mut self, ctx: &mut Ctx) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let gamedata = &boot.gamedata;
        let (Some(page), Some(view)) = (self.page.as_ref(), self.view.as_ref()) else { return };
        let bundle = self.selected.and_then(|i| page.offers.get(i)).filter(|_| view.has(BUNDLE_GRID));
        let bundled = bundle.into_iter().flat_map(|o| o.products.iter().filter(|p| !is_badge(p)));
        let requests: Vec<(String, Option<&FurniType>)> = page
            .offers
            .iter()
            .enumerate()
            .map(|(i, o)| (offer_slot(i), furni_of(gamedata, o)))
            .chain(bundled.enumerate().map(|(i, p)| (bundle_slot(i), product_furni(gamedata, p))))
            .collect();
        self.icons.resize_with(requests.len(), Default::default);
        self.icons.truncate(requests.len());
        for (slot, (name, furni)) in self.icons.iter_mut().zip(requests) {
            slot.0 = name;
            slot.1.clear();
            let size = view.window.rect_of(&slot.0).map_or([36.0, 36.0], |r| [r.w as f32, r.h as f32]);
            if let Some(kind) = furni {
                let color = color_index(&kind.classname);
                self.images.icon(&mut ctx.state.assets, gamedata, &kind.classname, color, [size[0] / 2.0, size[1] / 2.0], &mut slot.1);
            }
        }
        self.canvas.clear();
        if let Some(offer) = self.selected.and_then(|i| page.offers.get(i))
            && let Some(kind) = furni_of(gamedata, offer)
            && let Some(rect) = view.canvas_rect()
        {
            let placement = if is_wall(offer) { Placement::Wall } else { Placement::Floor };
            let look = FurniLook { class: &kind.classname, state: 0, color: color_index(&kind.classname) };
            let values = self.recolor.as_ref().and_then(|r| r.preview.as_ref());
            let subject = Subject { look, values, direction: self.direction, placement, extra: 0 };
            let white = ctx.state.screen.white;
            self.room.paint(&boot, &mut ctx.state.assets, white, (rect.w, rect.h), subject, &mut self.canvas);
            if self.rotatable.is_none() && placement == Placement::Floor {
                let allowed = RoomPreview::allowed_directions(&mut ctx.state.assets, gamedata, &kind.classname);
                if !allowed.is_empty() {
                    self.rotatable = Some(allowed.len() > 1);
                }
            }
        }
        self.trophy_image.clear();
        if self.trophies.is_some()
            && let Some(offer) = self.selected.and_then(|i| page.offers.get(i))
            && let Some(kind) = furni_of(gamedata, offer)
            && let Some(rect) = view.window.rect_of(TEASER)
        {
            let look = FurniLook { class: &kind.classname, state: 0, color: color_index(&kind.classname) };
            let center = [(rect.w / 2) as f32, (rect.h / 2) as f32];
            self.images.oriented(&mut ctx.state.assets, gamedata, look, TROPHY_DIRECTION, center, &mut self.trophy_image);
        }
        self.product_image.clear();
        if let Some(c) = self.confirmation.as_ref().filter(|c| !c.purchase.class.is_empty())
            && let Some(rect) = c.window.rect_of(IMAGE_SLOT)
        {
            let p = &c.purchase;
            let look = FurniLook { class: &p.class, state: 0, color: p.color };
            let center = [(rect.w / 2) as f32, (rect.h / 2) as f32];
            self.images.preview(&mut ctx.state.assets, gamedata, look, center, &mut self.product_image);
        }
    }
}

impl Catalog {
    fn draw_window(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        if self.view.is_none() {
            let builder = self.mode == CatalogType::Builder;
            let Some(mut view) = CatalogView::new(&ui.catalog, builder) else {
                log::warn!("catalogue window layout is incomplete");
                self.visible = false;
                return;
            };
            let screen = ctx.state.screen.size();
            let size = (view.window.root.rect.w, view.window.root.rect.h);
            view.window.origin = self.position.unwrap_or(((screen.0 - size.0) / 2, (screen.1 - size.1) / 2));
            if builder {
                let title = boot.gamedata.texts.get(BUILDER_TITLE).unwrap_or_default();
                if let Some(label) = view.window.root.find_tag_mut("_TITLE") {
                    label.caption = title.clone();
                }
                view.window.root.caption = title;
            }
            self.builder_seen = None;
            view.currency = CurrencyIcons::new(boot.gamedata.clone());
            self.view = Some(view);
            self.rebuild_tabs(ctx);
            if self.page.is_some() {
                self.show_page(ctx);
            }
        }
        if self.dirty {
            self.dirty = false;
            if let Some(view) = self.view.as_mut() {
                crate::windows::autosize(&mut view.window, ui, &mut ctx.state.text);
            }
        }
        self.draw_images(ctx);
        self.draw_gift_images(ctx);
        if let Some(view) = self.view.as_ref().filter(|_| self.mode == CatalogType::Normal) {
            self.market.prepare(ctx, &view.window);
            self.club.prepare(ctx, &view.window);
        }
        let focused = ctx.state.focus.as_ref().filter(|f| f.is(NAME, SEARCH_FIELD)).map(|f| f.text.clone());
        if let Some(view) = self.view.as_mut() {
            view.set_loading(self.loading.is_some());
            self.market.mark_loading(&mut view.window);
            if let Some(rotatable) = self.rotatable {
                view.set_rotatable(rotatable);
            }
            view.set_search(focused.as_deref().unwrap_or(&self.search.query), focused.is_some());
            let voucher = ctx.state.focus.as_ref().filter(|f| f.is(NAME, VOUCHER_FIELD)).map(|f| f.text.as_str());
            if let Some(text) = voucher {
                self.voucher = text.to_string();
            }
            view.set_voucher(&self.voucher, voucher.is_some());
        }
        let state = &mut *ctx.state;
        if self.visible
            && let Some(view) = self.view.as_mut()
        {
            self.position = Some(view.window.origin);
            let mut slots: Vec<(&str, &[Quad])> = self.icons.iter().map(|(n, q)| (n.as_str(), q.as_slice())).collect();
            slots.push((CANVAS, &self.canvas));
            slots.push((TEASER, &self.trophy_image));
            slots.extend(self.market.slots());
            let club = &mut self.club;
            let texts: &[Quad] = if self.mode == CatalogType::Normal { club.html.quads(&view.window, &mut state.text) } else { &[] };
            slots.extend(club.icons.slots());
            WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay)
                .with_bitmaps(&slots)
                .with_content(texts)
                .window(&mut view.window, &mut state.ui);
            if let Some(popup) = self.room_ads.popup_mut() {
                WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(popup, &mut state.ui);
            }
        }
    }

    fn room_ad_info(&mut self, ctx: &mut Ctx, info: RoomAdPurchaseInfo) {
        let (Some(view), Some(page)) = (self.view.as_mut().filter(|v| v.has(room_ad::WIDGET)), self.page.as_ref()) else { return };
        self.room_ads.received(ctx, &mut view.window, info);
        let index = self.room_ads.offer(&page.offers);
        self.select(ctx, index);
        if let (Some(view), Some(offer)) = (self.view.as_mut(), index.and_then(|i| self.page.as_ref()?.offers.get(i))) {
            view.show_room_ad_price(&price::Price::of(offer));
        }
        self.dirty = true;
    }
}

impl Module<Client> for Catalog {
    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let typed = ctx.state.focus.as_ref().filter(|f| f.is(NAME, SEARCH_FIELD)).map(|f| f.text.clone());
        match self.search.observe(typed.as_deref()) {
            SearchStep::Search(text) => self.run_search(ctx, &text),
            SearchStep::Clear => self.clear_search(ctx),
            SearchStep::Idle => {}
        }
        self.builder_tick(ctx);
        self.observe_quantity(ctx);
        self.observe_inscription(ctx);
        self.observe_gift(ctx);
        if let Some(view) = self.view.as_mut().filter(|v| v.has(room_ad::WIDGET)) {
            self.room_ads.observe(ctx, &mut view.window);
        }
        if let Some(view) = self.view.as_mut() {
            self.market.observe(ctx, &mut view.window);
        }
        self.dirty |= std::mem::take(&mut self.market.changed);
    }

    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "CatalogIndex" => {
                let Ok(index) = parse_catalog_index(r) else { return };
                let Some(mode) = CatalogType::parse(&index.catalog_type) else { return };
                self.in_mode(ctx, mode, |c, ctx| c.receive_index(ctx, index));
            }
            "CatalogPage" => {
                let Ok(page) = parse_catalog_page(r) else { return };
                let Some(mode) = CatalogType::parse(&page.catalog_type) else { return };
                self.in_mode(ctx, mode, |c, ctx| c.receive_page(ctx, page));
            }
            "ProductOffer" => {
                let Ok(offer) = CatalogOffer::parse(r) else { return };
                self.search.resolve(offer.id);
                let Some(page) = self.page.as_mut().filter(|p| p.page_id == SEARCH_PAGE) else { return };
                let Some(index) = page.offers.iter().position(|o| o.id == offer.id) else { return };
                page.offers[index] = offer;
                if self.selected == Some(index) {
                    self.select(ctx, Some(index));
                }
            }
            "VoucherRedeemOk" => {
                let (description, name) = (r.string().unwrap_or_default(), r.string().unwrap_or_default());
                let template = ctx.state.boot.as_ref().and_then(|b| b.gamedata.texts.get(VOUCHER_FURNI)).filter(|_| !name.is_empty());
                let summary = match template {
                    Some(t) => t.replace("%productName%", &name).replace("%productDescription%", &description),
                    None => "${catalog.alert.voucherredeem.ok.description}".to_string(),
                };
                ctx.emit(alert(AlertKind::Alert, "${catalog.alert.voucherredeem.ok.title}", summary));
            }
            "VoucherRedeemError" => {
                let code = r.string().unwrap_or_default();
                let summary = format!("${{catalog.alert.voucherredeem.error.description.{code}}}");
                ctx.emit(alert(AlertKind::Alert, "${catalog.alert.voucherredeem.error.title}", summary));
            }
            "PurchaseOK" => {
                if self.close_gift(ctx) {
                    return;
                }
                if self.view.as_ref().is_some_and(|v| v.has(room_ad::WIDGET)) {
                    self.room_ads.purchased(ctx);
                }
                if let Some(c) = self.confirmation.take()
                    && let Some(rect) = c.window.rect_of(IMAGE_SLOT)
                    && !self.product_image.is_empty()
                {
                    let flight =
                        Flight { icon: ToolbarIcon::Inventory, from: (rect.x, rect.y), image: std::mem::take(&mut self.product_image) };
                    ctx.emit(Event::FlyToIcon(Box::new(flight)));
                }
            }
            "PurchaseError" => {
                let code = r.int().unwrap_or(0);
                let summary = if code > 0 {
                    format!("${{catalog.alert.purchaseerror.description.{code}}}")
                } else {
                    "${catalog.alert.purchaseerror.description}".to_string()
                };
                ctx.emit(alert(AlertKind::Alert, "${catalog.alert.purchaseerror.title}", summary));
                self.confirmation = None;
                self.close_gift(ctx);
            }
            "NotEnoughBalance" => {
                let (Ok(balance), Some(boot)) = (parse_not_enough_balance(r), ctx.state.boot.clone()) else { return };
                if let Some(shortage) = Shortage::reported(&balance) {
                    ctx.emit(shortage.alert(&boot.gamedata));
                }
                if let Some(g) = self.gift.as_mut() {
                    g.enable_give(true);
                    g.window.enable("header_button_close", true);
                }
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
            name if club::PACKETS.contains(&name) => {
                self.club.packet(ctx, name, r);
                self.in_mode(ctx, CatalogType::Normal, |c, ctx| {
                    if let Some(view) = c.view.as_mut() {
                        c.dirty |= c.club.received(ctx, name, &mut view.window);
                    }
                });
            }
            "CatalogPublished" => {
                for mode in [CatalogType::Normal, CatalogType::Builder] {
                    let mut reopen = false;
                    self.in_mode(ctx, mode, |c, _| {
                        c.requested = false;
                        c.navigation = None;
                        c.page = None;
                        reopen = std::mem::take(&mut c.visible);
                    });
                    if reopen {
                        self.toggle_catalog(ctx, mode, true, true);
                    }
                }
            }
            _ => {}
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::FocusNext { owner, field, backward } if owner == NAME => self.gift_tab(ctx, field, backward),
            Event::Authenticated { .. } => {
                ctx.send("GetGiftWrappingConfiguration", |_| {});
                ctx.send("GetBundleDiscountRuleset", |_| {});
                ctx.send("GetUserEventCats", |_| {});
            }
            Event::Toolbar(ToolbarIcon::Catalogue) => self.toggle_catalog(ctx, CatalogType::Normal, false, true),
            Event::Toolbar(ToolbarIcon::Builder) => self.toggle_catalog(ctx, CatalogType::Builder, false, true),
            Event::GiveGift { ref receiver } => self.give_gift_to(ctx, receiver.as_deref()),
            Event::KeyUp { code } if ctx.state.focus.as_ref().is_some_and(|f| f.is(NAME, gift::NAME_FIELD)) => self.gift_name_key(ctx, code),
            Event::OpenCatalogPage(ref name) => self.open_catalog_page(ctx, name, CatalogType::Normal),
            Event::ExtendRoomAd(ref extension) => {
                self.room_ads.extend(ctx, extension);
                self.open_catalog_page(ctx, room_ad::PAGE, CatalogType::Normal);
                if self.view.as_ref().is_some_and(|v| v.has(room_ad::WIDGET)) {
                    ctx.send("GetRoomAdPurchaseInfo", |_| {});
                }
            }
            Event::RoomEntered { room_id } => self.in_mode(ctx, CatalogType::Normal, |c, ctx| {
                if let Some(view) = c.view.as_mut().filter(|v| v.has(room_ad::WIDGET)) {
                    c.room_ads.set_default_room(ctx, &mut view.window, room_id, false);
                }
            }),
            Event::OpenCatalogOffer { offer_id } => self.open_offer(ctx, offer_id, CatalogType::Normal),
            Event::OpenBuilderCatalogOffer { offer_id } => self.open_offer(ctx, offer_id, CatalogType::Builder),
            Event::ToggleBuilderCatalog => self.toggle_catalog(ctx, CatalogType::Builder, false, true),
            Event::ClientLink(ref link) => self.link(ctx, link),
            Event::Submit { ref focus } if focus.is(NAME, VOUCHER_FIELD) => {
                ctx.state.focus = None;
                self.voucher.clear();
                self.redeem(ctx, &focus.text.clone());
            }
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

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let open = self.visible || self.other_visible();
        if !open && self.confirmation.is_none() && self.gift.is_none() && !self.market.has_overlays() && !self.club.has_overlays() {
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        if self.other_visible() {
            let other = self.other();
            self.in_mode(ctx, other, |c, ctx| c.draw_window(ctx, frame));
        }
        self.draw_window(ctx, frame);
        self.market.draw_overlays(ctx, frame);
        self.club.draw_overlays(ctx, frame);
        let state = &mut *ctx.state;
        if let Some(c) = self.confirmation.as_mut() {
            crate::windows::autosize(&mut c.window, ui, &mut state.text);
            let slots: [(&str, &[Quad]); 1] = [(IMAGE_SLOT, &self.product_image)];
            WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay)
                .with_bitmaps(&slots)
                .window(&mut c.window, &mut state.ui);
        }
        if let Some(g) = self.gift.as_mut() {
            crate::windows::autosize(&mut g.window, ui, &mut state.text);
        }
        if let Some(g) = self.gift.as_mut() {
            let slots = [(gift::BOX_IMAGE, self.gift_box.as_slice()), (gift::AVATAR_IMAGE, self.gift_head.as_slice())];
            WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay)
                .with_bitmaps(&slots)
                .window(&mut g.window, &mut state.ui);
        }
    }
}
