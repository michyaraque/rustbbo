mod additions;
mod amount;
mod avatar_preview;
mod awaited;
mod browse;
mod builder;
pub mod builders_club;
mod bundle;
mod club;
pub mod collectible_order;
mod confirm;
pub mod dragon_adoption;
pub mod earnings;
mod events;
mod furnidata;
mod gift;
mod gifting;
mod input;
mod market;
mod mode;
mod packets;
mod page_images;
mod pictures;
pub(crate) mod price;
pub mod product;
mod product_images;
mod publication;
mod purchase_replies;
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
mod views;
mod warehouse;
mod widgets;
mod window;

use avatar::compose::Composer;
use avatar::figure::FigureEntry;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{BundleDiscountRuleset, CatalogPage, FrontPageItem, GiftWrappingConfiguration};
use proto::wire::Reader;
use render::Quad;

use self::awaited::Awaited;
use self::bundle::Quantity;
use self::confirm::Confirmation;
use self::gift::GiftDialog;
use self::mode::{CatalogType, Requested};
use self::pictures::Drawings;
use self::search::{SearchBox, SearchStep};
use self::shelf::Shelf;
use self::shop_drag::Grabbed;
use self::tree::{Navigation, Row};
use self::trophy::TrophyPicker;
use self::view::{CatalogView, Preview};
use crate::host::{Client, Ctx, Event, Frame};
use crate::imaging::furni_image::FurniImages;
use crate::imaging::still::StillImage;
use crate::scene::preview::RoomPreview;

const NAME: &str = "game_catalog";
const SEARCH_HEADER: &str = "${catalog.search.header}";
const SEARCH_FIELD: &str = "search";
const VOUCHER_FIELD: &str = "voucher";
const QUANTITY_FIELD: &str = "quantity";
const INSCRIPTION_FIELD: &str = "inscription";
const MULTIPLE_PURCHASE: &str = "catalog.multiple.purchase.enabled";
const BONUS_ITEMS: &str = "shop.bonus.items.count";
const DEEP_HIERARCHY: &str = "catalog.deep.hierarchy";
const PREVIEW_DIRECTION: i32 = 90;
const FRONT_LAYOUTS: [&str; 2] = ["frontpage4", "frontpage_featured"];
const IMAGE_LIBRARY: &str = "${image.library.url}";
const WALL_MIRRORED: i32 = 180;
const BUNDLE_SCROLL: &str = "bundleGridScrollWidget";
const WALLPAPER: i32 = 2;
const FLOOR_PATTERN: i32 = 3;
const LANDSCAPE: i32 = 4;

#[derive(Default)]
pub struct Catalog {
    view: Option<CatalogView>,
    visible: bool,
    index_awaited: Awaited,
    page_awaited: Awaited<i32>,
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
    spaces_image: StillImage,
    drawings: Drawings,
    preview: Option<Preview>,
    room: RoomPreview,
    fitting_room: avatar_preview::FittingRoom,
    canvas: StillImage,
    direction: i32,
    rotatable: Option<bool>,
    product_image: StillImage,
    drag: Option<(i32, i32)>,
    dirty: bool,
    requested_page: Option<Requested>,
    asked_purchase: Option<i32>,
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
    trophy_image: StillImage,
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
    sought: Option<warehouse::Sought>,
}

impl ModuleDef<Client> for Catalog {
    const MANIFEST: Manifest = Manifest::new("game_catalog")
        .views(views::VIEWS)
        .describe("Catalogue window, pages and purchases")
        .autoload(40)
        .layer(112)
        .packets(&[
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

impl Module<Client> for Catalog {
    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        if let Some(gamedata) = self.furnidata.arrived() {
            self.use_gamedata(ctx, gamedata);
        }
        let typed = ctx.state.focus.as_ref().filter(|f| f.is(NAME, SEARCH_FIELD)).map(|f| f.text.as_str());
        match self.search.observe(typed) {
            SearchStep::Search(text) => self.run_search(ctx, &text),
            SearchStep::Clear => self.clear_search(ctx),
            SearchStep::Idle => {}
        }
        if !self.visible {
            self.widgets.avatar.reset();
        }
        self.insist(ctx);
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
        self.packet_received(ctx, name, r);
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        self.event_received(ctx, event);
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.draw_carried_surface(ctx, frame);
        let open = self.visible || self.other_visible();
        if !open && self.confirmation.is_none() && self.gift.is_none() && !self.market.has_overlays() && !self.club.has_overlays() {
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        if self.other_visible() {
            let other = self.other();
            self.in_mode(ctx, other, |c, ctx| c.draw_window(ctx, frame));
        }
        self.draw_window(ctx, frame);
        self.draw_dialogs(ctx, &boot, frame);
    }
}
