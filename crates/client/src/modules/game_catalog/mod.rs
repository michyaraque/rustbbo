mod additions;
mod amount;
mod browse;
mod builder;
pub mod builders_club;
mod bundle;
mod club;
pub mod collectible_order;
pub mod dragon_adoption;
mod confirm;
pub mod earnings;
mod furnidata;
mod gift;
mod gifting;
mod input;
mod market;
mod mode;
mod pictures;
pub(crate) mod price;
mod product;
mod product_images;
mod raffle;
mod recolor;
mod room_ad;
mod search;
mod shelf;
mod shop_drag;
mod song_preview;
mod spaces;
pub mod special;
pub mod special_items;
mod suggestions;
mod tree;
mod trophy;
mod view;
mod widgets;
mod views;

use std::sync::Arc;

use assets::gamedata::{Gamedata, color_index};
use avatar::compose::Composer;
use avatar::figure::FigureEntry;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    BundleDiscountRuleset, CatalogOffer, CatalogPage, CatalogPublished, FrontPageItem, GiftWrappingConfiguration, OfficialSongId, RoomAdPurchaseInfo, parse_catalog_index,
    parse_catalog_page, parse_event_categories, parse_not_enough_balance,
};
use proto::wire::Reader;
use render::Quad;

use self::bundle::Quantity;
use self::confirm::{Confirmation, IMAGE_SLOT};
use self::gift::GiftDialog;
use self::mode::{CatalogType, Requested};
use self::pictures::Drawings;
use self::product::{WALL, alert, count_storage_sets, furni_of, is_listed, main_product, product_furni};
use self::search::{SEARCH_PAGE, SearchBox, SearchStep};
use self::tree::{Navigation, Row};
use self::trophy::TrophyPicker;
use self::shelf::Shelf;
use self::shop_drag::Grabbed;
use self::view::{CANVAS, CatalogView, Preview, TEASER};
use crate::content::localization::Params;
use crate::modules::game_sound::MusicEvent;
use crate::session::activity_points::CurrencyIcons;
use crate::session::wallet::Shortage;
use crate::imaging::furni_image::{FurniImages, FurniLook, item_class};
use crate::host::{AlertKind, Client, Ctx, Event, Flight, Frame, ToolbarIcon};
use crate::session::notification::{Notification, NotificationIcon, NotificationStyle};
use crate::scene::preview::{LandscapeImages, Placement, RoomPreview, Subject};
use crate::windows::WindowPainter;

const NAME: &str = "game_catalog";
const CLUB_ONLY: i32 = 1;
const SEARCH_HEADER: &str = "${catalog.search.header}";
const SEARCH_FIELD: &str = "search";
const VOUCHER_FIELD: &str = "voucher";
const QUANTITY_FIELD: &str = "quantity";
const INSCRIPTION_FIELD: &str = "inscription";
const TROPHY_DIRECTION: i32 = 2;
const MULTIPLE_PURCHASE: &str = "catalog.multiple.purchase.enabled";
const BONUS_ITEMS: &str = "shop.bonus.items.count";
const PUBLISHED: &str = "${catalog.alert.published.description}";
const PUBLISHED_ICON: &str = "if_icon_temp_png";
const VOUCHER_FURNI: &str = "catalog.alert.voucherredeem.ok.description.furni";
const BUILDER_TITLE: &str = "builder.catalog.title";
const DEEP_HIERARCHY: &str = "catalog.deep.hierarchy";
const WHEEL_STEP: i32 = 21;
const PREVIEW_DIRECTION: i32 = 90;
const FRONT_LAYOUTS: [&str; 2] = ["frontpage4", "frontpage_featured"];
const IMAGE_LIBRARY: &str = "${image.library.url}";
const WALL_MIRRORED: i32 = 180;
const BUNDLE_SCROLL: &str = "bundleGridScrollWidget";
const DEFAULT_SURFACE: &str = "101";
const WALLPAPER: i32 = 2;
const FLOOR_PATTERN: i32 = 3;
const LANDSCAPE: i32 = 4;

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
    shelf: Shelf,
    spaces: spaces::SpacesPreview,
    confirmation_drawing: Drawings,
    spaces_image: Vec<Quad>,
    drawings: Drawings,
    preview: Option<Preview>,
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
    songs: Option<song_preview::SongPreview>,
    trophy_image: Vec<Quad>,
    market: market::Market,
    room_ads: room_ad::RoomAds,
    club: club::ClubPages,
    special: special::Special,
    widgets: widgets::PageWidgets,
    mode: CatalogType,
    parked: Box<mode::Pane>,
    placement: crate::scene::placement::PlacementSession,
    grabbed: Option<Grabbed>,
    shop_drag: shop_drag::ShopDrag,
    furnidata: furnidata::FurnidataReload,
    builder_seen: Option<(u32, i64)>,
    position: Option<(i32, i32)>,
    additions: additions::NewAdditions,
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
            "OfficialSongId",
            "RecyclerStatus",
            "RecyclerFinished",
            "RecyclerPrizes",
            "GuildMemberships",
            "Badges",
            "BadgeReceived",
            "SellablePetPalettes",
            "ApproveName",
            "LimitedEditionSoldOut",
            "PurchaseNotAllowed",
            shop_drag::ITEM_ADDED,
            raffle::ENTERED,
            raffle::RESULT,
        ]);
}

impl Catalog {
    fn use_gamedata(&mut self, ctx: &mut Ctx, gamedata: Arc<Gamedata>) {
        let Some(boot) = ctx.state.boot.as_mut() else { return };
        let replaced = std::mem::replace(&mut boot.gamedata, gamedata.clone());
        platform::task::spawn("furnidata", async move || drop(replaced));
        for mode in [CatalogType::Normal, CatalogType::Builder] {
            self.in_mode(ctx, mode, |c, _| {
                if let Some(view) = c.view.as_mut() {
                    view.currency = CurrencyIcons::new(gamedata.clone());
                }
            });
        }
        ctx.emit(Event::FurnidataUpdated);
    }

    fn draw_images(&mut self, ctx: &mut Ctx) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let gamedata = &boot.gamedata;
        let (Some(page), Some(view)) = (self.page.as_ref(), self.view.as_ref()) else { return };
        self.drawings.draw(&boot, ctx.state, &view.window);
        self.canvas.clear();
        self.spaces_image.clear();
        if let Some([wall, floor, landscape]) = self.shelf.surface_picks()
            && let Some(rect) = view.window.rect_of(spaces::CANVAS)
        {
            let pattern = |offer: usize| page.offers.get(offer).and_then(main_product).map(|p| p.extra.as_str());
            if let (Some(floor), Some(wall), Some(landscape)) = (pattern(floor), pattern(wall), pattern(landscape)) {
                let surfaces = spaces::Surfaces { floor, wall, landscape };
                let white = ctx.state.screen.white;
                let state = &mut *ctx.state;
                let images = LandscapeImages { assets: &mut state.assets, compositions: &mut state.compositions };
                self.spaces.paint(&boot, images, white, surfaces, (rect.w, rect.h), &mut self.spaces_image);
            }
        }
        let selected = self.selected.and_then(|i| page.offers.get(i));
        let white = ctx.state.screen.white;
        if self.preview == Some(Preview::Surface)
            && let Some(product) = selected.and_then(main_product)
            && let Some(kind) = product_furni(&gamedata.furnidata, product)
            && let Some(rect) = view.canvas_rect()
        {
            let room = ctx.state.room.as_ref().map(|room| (room.floor_type.as_str(), room.wall_type.as_str()));
            let (floor, wall) = room.unwrap_or((DEFAULT_SURFACE, DEFAULT_SURFACE));
            match kind.special_type {
                WALLPAPER => self.room.set_surfaces(Some(floor), Some(&product.extra)),
                FLOOR_PATTERN => self.room.set_surfaces(Some(&product.extra), Some(wall)),
                _ => self.room.set_surfaces(Some(floor), Some(wall)),
            }
            if kind.special_type == LANDSCAPE {
                self.room.set_landscape(Some(&product.extra));
                let state = &mut *ctx.state;
                let images = LandscapeImages { assets: &mut state.assets, compositions: &mut state.compositions };
                spaces::paint_view(&mut self.room, &boot, images, white, (rect.w, rect.h), &mut self.canvas);
            } else {
                self.room.paint_room(&boot, &mut ctx.state.assets, white, (rect.w, rect.h), &mut self.canvas);
            }
        }
        if self.preview == Some(Preview::Item)
            && let Some(product) = selected.and_then(main_product)
            && let Some(class) = item_class(&gamedata.furnidata, product.kind == WALL, product.class_id, &product.extra)
            && let Some(rect) = view.canvas_rect()
        {
            self.room.set_surfaces(None, None);
            let placement = if product.kind == WALL { Placement::Wall } else { Placement::Floor };
            let look = FurniLook { class: &class, state: 0, color: color_index(&class) };
            let values = self.recolor.as_ref().and_then(|r| r.preview.as_ref()).or_else(|| self.widgets.values());
            let badge = self.widgets.badge(ctx.state);
            let subject = Subject { look, values, direction: self.direction, placement, extra: 0 };
            self.room.paint_with_badge(&boot, &mut ctx.state.assets, white, (rect.w, rect.h), subject, badge, &mut self.canvas);
            if self.rotatable.is_none() && placement == Placement::Floor {
                let allowed = RoomPreview::allowed_directions(&mut ctx.state.assets, gamedata, &class);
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
        if self.songs.is_some()
            && self.preview == Some(Preview::Item)
            && let Some(kind) = selected.and_then(|offer| furni_of(gamedata, offer))
            && let Some(rect) = view.window.rect_of(TEASER)
        {
            let look = FurniLook { class: &kind.classname, state: 0, color: color_index(&kind.classname) };
            let center = [(rect.w / 2) as f32, (rect.h / 2) as f32];
            self.images.oriented(&mut ctx.state.assets, gamedata, look, PREVIEW_DIRECTION, center, &mut self.trophy_image);
        }
        self.product_image.clear();
        if let Some(c) = self.confirmation.as_ref().filter(|c| !c.purchase.class.is_empty())
            && let Some(rect) = c.window.rect_of(IMAGE_SLOT)
        {
            let p = &c.purchase;
            let look = FurniLook { class: &p.class, state: 0, color: p.color };
            let center = [(rect.w / 2) as f32, (rect.h / 2) as f32];
            match self.widgets.values() {
                Some(values) => {
                    let badge = self.widgets.badge(ctx.state);
                    self.images.oriented_guild(
                        &mut ctx.state.assets,
                        gamedata,
                        look,
                        PREVIEW_DIRECTION,
                        Some(values),
                        badge,
                        center,
                        &mut self.product_image,
                    );
                }
                None => self.images.preview(&mut ctx.state.assets, gamedata, look, center, &mut self.product_image),
            }
        }
    }
}

impl Catalog {
    fn draw_window(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        if self.view.is_none() {
            let builder = self.mode == CatalogType::Builder;
            let Some(mut view) = ctx.state.overlays().and_then(|overlays| CatalogView::new(&ui.catalog, overlays, builder)) else {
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
                view.page_texts.typeset(&mut view.window, ui, &mut ctx.state.text);
                crate::windows::autosize(&mut view.window, ui, &mut ctx.state.text);
                view.place_song_description();
            }
        }
        self.prepare_widgets(ctx);
        self.draw_images(ctx);
        self.draw_gift_images(ctx);
        if self.mode == CatalogType::Normal {
            self.special.draw(ctx);
        }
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
            let mut slots: Vec<(&str, &[Quad])> = self.drawings.slots().collect();
            slots.push((CANVAS, &self.canvas));
            slots.push((TEASER, &self.trophy_image));
            slots.push((spaces::CANVAS, &self.spaces_image));
            slots.extend(self.market.slots());
            if self.mode == CatalogType::Normal {
                self.special.slots(&mut slots);
            }
            let club = &mut self.club;
            let texts = match self.mode {
                CatalogType::Normal => club.html.quads(&view.window, &mut state.text),
                CatalogType::Builder => view.status.quads(&view.window, &mut state.text),
            };
            let texts = view.page_texts.quads_after(texts, &view.window, &mut state.text);
            slots.extend(club.icons.slots());
            WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay)
                .with_bitmaps(&slots)
                .with_content(texts)
                .window(&mut view.window, &mut state.ui);
            if let Some(popup) = self.room_ads.popup_mut() {
                WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(popup, &mut state.ui);
            }
            self.draw_widgets(ctx, frame);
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
        if let Some(gamedata) = self.furnidata.arrived() {
            self.use_gamedata(ctx, gamedata);
        }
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
        self.observe_song(ctx);
        if let Some(view) = self.view.as_mut().filter(|v| v.has(room_ad::WIDGET)) {
            self.room_ads.observe(ctx, &mut view.window);
        }
        self.in_mode(ctx, CatalogType::Normal, |c, ctx| {
            let shown = c.visible;
            if let Some(view) = c.view.as_mut() {
                c.special.update(ctx, view, shown);
            }
        });
        self.update_widgets(ctx);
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
                if self.additions.take_page() {
                    self.open_catalog_page(ctx, additions::PAGE, CatalogType::Normal);
                }
            }
            "CatalogPage" => {
                let Ok(page) = parse_catalog_page(r) else { return };
                let Some(mode) = CatalogType::parse(&page.catalog_type) else { return };
                self.in_mode(ctx, mode, |c, ctx| c.receive_page(ctx, page));
            }
            "ProductOffer" => {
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
            "VoucherRedeemOk" => {
                let (description, name) = (r.string().unwrap_or_default(), r.string().unwrap_or_default());
                let template = ctx.state.boot.as_ref().and_then(|b| b.gamedata.texts.get(VOUCHER_FURNI)).filter(|_| !name.is_empty());
                let summary = match template {
                    Some(t) => t.fill_param("productName", &name).fill_param("productDescription", &description),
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
            "PurchaseError" => {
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
            "PurchaseNotAllowed" => {
                let reason = if r.int() == Ok(CLUB_ONLY) { "hc" } else { "unknown" };
                let summary = format!("${{catalog.alert.purchasenotallowed.{reason}.description}}");
                ctx.emit(alert(AlertKind::Alert, "${catalog.alert.purchasenotallowed.title}", summary));
                self.release_purchase(ctx);
            }
            "LimitedEditionSoldOut" => {
                let summary = "${catalog.alert.limited_edition_sold_out.message}".to_string();
                ctx.emit(alert(AlertKind::Alert, "${catalog.alert.limited_edition_sold_out.title}", summary));
                self.release_purchase(ctx);
                self.close_confirmation(ctx);
                self.close_gift(ctx);
            }
            raffle::ENTERED => self.enter_raffle(ctx),
            raffle::RESULT => self.raffle_drawn(ctx, r),
            "NotEnoughBalance" => {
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
            "CatalogPublished" => {
                if let Ok(published) = CatalogPublished::parse(r) {
                    self.furnidata.request(ctx, &published.furnidata_hash);
                }
                let mut was_open = false;
                for mode in [CatalogType::Normal, CatalogType::Builder] {
                    let mut reopen = false;
                    self.in_mode(ctx, mode, |c, _| {
                        c.requested = false;
                        c.navigation = None;
                        c.page = None;
                        reopen = std::mem::take(&mut c.visible);
                    });
                    if reopen {
                        was_open = true;
                        self.toggle_catalog(ctx, mode, true, true);
                    }
                }
                if !was_open {
                    let icon = NotificationIcon::Asset(PUBLISHED_ICON.into());
                    ctx.emit(Event::Notify(Notification::new(PUBLISHED, NotificationStyle::Info).icon(icon)));
                }
            }
            _ => {}
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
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
            Event::PurchasePlaced(spot) => self.purchase_placed(ctx, spot),
            Event::RoomLeft => self.release_purchase(ctx),
            Event::GiveGift { ref receiver } => self.give_gift_to(ctx, receiver.as_deref()),
            Event::KeyUp { code } if ctx.state.focus.as_ref().is_some_and(|f| f.is(NAME, gift::NAME_FIELD)) => self.gift_name_key(ctx, code),
            Event::OpenCatalogPage(ref name) => self.open_catalog_page(ctx, name, CatalogType::Normal),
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
            Event::OpenBuilderCatalogOffer { offer_id } => self.open_offer(ctx, offer_id, CatalogType::Builder),
            Event::ToggleBuilderCatalog => self.toggle_catalog(ctx, CatalogType::Builder, false, true),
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

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.draw_carried_surface(ctx, frame);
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
        if let Some(c) = self.confirmation.as_ref() {
            self.confirmation_drawing.draw(&boot, ctx.state, &c.window);
        }
        self.market.draw_overlays(ctx, frame);
        self.club.draw_overlays(ctx, frame);
        let now = ctx.time();
        let state = &mut *ctx.state;
        if let Some(c) = self.confirmation.as_mut() {
            c.animate_raffle(now);
            crate::windows::autosize(&mut c.window, ui, &mut state.text);
            let drawn = self.confirmation_drawing.slots().next().map_or(self.product_image.as_slice(), |(_, quads)| quads);
            let slots: [(&str, &[Quad]); 1] = [(IMAGE_SLOT, drawn)];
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
