mod badge_filter;
pub(crate) mod badges;
mod badges_ui;
pub(crate) mod badges_view;
mod bots;
mod bots_ui;
mod by_room;
mod collectibles;
mod events;
mod filter;
mod furni_info;
mod furni_ui;
mod groups;
mod holiday;
mod icons;
mod images;
mod input;
mod model;
mod opening;
mod owned;
mod packets;
mod pages;
mod pets;
mod pets_ui;
mod placing;
mod recycling;
mod rent;
mod selling;
mod songs;
mod trading;
mod unseen;
mod view;
mod views;
mod wired_trading;

use ahash::AHashMap;
use avatar::compose::Composer;
use badges::Badges;
use bots::Bots;
use filter::FurniFilter;
use framework::{Manifest, Module, ModuleDef};
use icons::IconKey;
use model::{Group, GroupKey};
use pets::Pets;
use proto::messages::{InventoryItem, PetRoom};
use proto::wire::Reader;
use render::Quad;
use ui::window::Window;
use view::{Category, InventoryView, Menu, PREVIEW_SLOT};

use crate::engine::pick::Target;
use crate::host::{Client, Ctx, Event, Frame};
use crate::imaging::furni_image::FurniImages;
use crate::imaging::photos::thumbnails::Thumbnails;
use crate::scene::placement::PlacementSession;
use crate::scene::preview::RoomPreview;
use crate::windows::WindowPainter;

const NAME: &str = "game_inventory";
const ICON_CENTER: [f32; 2] = [20.0, 20.0];
const PHOTO_CLASS: &str = "external_image_wallitem";
const GRID: &str = "item_grid";
const BOTS_ENABLED: &str = "inventory.bots.enabled";
const WALL_PAPER: i32 = 2;
const FLOOR_ITEM: i32 = 3;
const LANDSCAPE: i32 = 4;

#[derive(Default)]
pub struct Inventory {
    view: Option<InventoryView>,
    visible_thumbs: Vec<usize>,
    category: Option<Category>,
    badges: Badges,
    visible: bool,
    requested: bool,
    loaded: bool,
    outdated: bool,
    fragments: Vec<Option<Vec<InventoryItem>>>,
    items: Vec<InventoryItem>,
    groups: Vec<Group>,
    shown: Vec<usize>,
    pages: pages::Pages,
    hovered_page: Option<pages::PageClick>,
    selected: usize,
    selected_key: Option<GroupKey>,
    item_index: Option<usize>,
    photos: Thumbnails,
    placement: PlacementSession,
    single_placement: bool,
    filter: FurniFilter,
    type_ids: Vec<String>,
    furni_text: String,
    images: FurniImages,
    room: RoomPreview,
    icons: icons::ItemIcons,
    slot_names: Vec<String>,
    preview: Vec<Quad>,
    drag: Option<(i32, i32)>,
    pressed: Option<usize>,
    mover: Vec<Quad>,
    popup: Option<(Menu, Window)>,
    unnamed_songs: bool,
    pets: Pets,
    holiday: holiday::Holiday,
    pets_allowed: Option<(i32, bool)>,
    pet_rooms: AHashMap<i32, PetRoom>,
    bots: Bots,
    composer: Composer,
    bot_icons: AHashMap<i32, Vec<Quad>>,
    bot_preview: Vec<Quad>,
    placeholders: Vec<(String, Vec<Quad>)>,
    pet_thumbs: AHashMap<i32, Vec<Quad>>,
    pet_assets: AHashMap<i32, Vec<String>>,
    pet_images: crate::imaging::pet_image::PetImages,
    trading: trading::Trading,
    wired: wired_trading::WiredTrading,
    selling: selling::Selling,
    info: furni_info::FurniInfo,
    unseen: unseen::UnseenFurni,
    tokens: collectibles::Tokens,
    by_room: by_room::ByRoom,
    awaited: Option<Target>,
    image_evictions: Option<u64>,
    recycled: Vec<i32>,
    recycler_runs: bool,
    recycler_seen: Option<u32>,
}

impl ModuleDef<Client> for Inventory {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Furni, pet, bot and badge inventory window and placement")
        .autoload(39)
        .layer(111)
        .packets(&[
            "FurniList",
            "FurniListAddOrUpdate",
            "FurniListRemove",
            "FurniListRemoveMultiple",
            "FurniListInvalidate",
            "PostItPlaced",
            "RequestSpamWallPostIt",
            "Badges",
            "UserBadges",
            "BadgeReceived",
            "AchievementNotification",
            "PetInventory",
            "PetAddedToInventory",
            "PetRemovedFromInventory",
            "PetHolidayCreditValue",
            "SendPetToHolidayResult",
            "BotInventory",
            "BotAddedToInventory",
            "BotRemovedFromInventory",
            "GetGuestRoomResult",
            "TradingOpen",
            "TradeOpenFailed",
            "TradingNotOpen",
            "TradingNoSuchItem",
            "TradingItemList",
            "TradingAccept",
            "TradingClose",
            "TradingConfirmation",
            "TradingCompleted",
            "TradingOtherNotAllowed",
            "TradingYouAreNotAllowed",
            "TradeNftAssetInventory",
            "TradeNftAssets",
            "TradeSilverFee",
            "TradeSilverSet",
            "WiredTradeInitiate",
            "WiredTradeItemsUpdate",
            "WiredTradeCancelled",
            "WiredTradeCompleted",
            "UnseenItems",
            "MarketplaceConfiguration",
            "MarketplaceCanMakeOfferResult",
            "MarketplaceMakeOfferResult",
            "MarketplaceMakePrivateOfferResult",
            "NftMarketplaceMakeOfferResult",
            "MarketplaceItemStats",
            "NftMarketplaceItemStats",
            "NotEnoughBalance",
            "UserRights",
            "FurniByRoomInventory",
            "RoomEntryInfo",
            "PickUpAllItemsFromRoomResult",
        ]);
}

fn variable(ctx: &Ctx, key: &str) -> Option<String> {
    ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(key))
}

impl Inventory {
    fn bots_enabled(ctx: &Ctx) -> bool {
        variable(ctx, BOTS_ENABLED).is_some_and(|v| matches!(v.to_lowercase().as_str(), "1" | "true"))
    }

    fn current(&self) -> Category {
        self.category.unwrap_or(Category::Furni)
    }

    fn is_stickie(ctx: &Ctx, type_id: i32) -> bool {
        let Some(kind) = ctx.state.boot.as_ref().and_then(|b| b.gamedata.furnidata.wall(type_id)) else { return false };
        let model = ctx.state.assets.peek(assets::gamedata::base_class(&kind.classname)).and_then(|l| l.library.furni.as_ref());
        model.is_some_and(|m| &*m.logic_type == crate::modules::game_furni::actions::STICKIE_LOGIC)
    }

    fn room_owner(ctx: &Ctx) -> bool {
        ctx.state.room.as_ref().is_some_and(|r| r.rights.owner)
    }

    fn room_id(ctx: &Ctx) -> Option<i32> {
        ctx.state.room.as_ref().map(|r| r.room_id)
    }
}

impl Module<Client> for Inventory {
    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        self.tick_trading(ctx, dt);
        self.tick_wired(ctx, dt);
        self.share_owned(ctx);
        self.follow_recycler(ctx);
        self.name_songs(ctx);
        self.tick_rooms(ctx);
    }

    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        self.packet_received(ctx, name, r);
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        self.event_received(ctx, event);
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.placement_ended(ctx);
        self.draw_mover(ctx, frame);
        self.trade_close_check(ctx);
        self.observe_selling(ctx);
        self.draw_holiday(ctx, frame);
        if !self.visible {
            self.popup = None;
            self.draw_selling(ctx, frame);
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        self.ensure_view(ctx);
        self.refresh_image_caches(ctx);
        self.sync_unseen(ctx);
        self.sync_filter_inputs(ctx);
        self.sync_trading(ctx);
        if self.current() == Category::Furni {
            self.request_marketplace(ctx);
        }
        self.sync_sell_button(ctx);
        self.sync_rent_buttons(ctx);
        if let Some((name, description, class, _)) = self.describe(ctx)
            && let photo = self.photo_caption(&class)
            && let present = self.stored_present(ctx, &class).is_some()
            && let Some(view) = self.view.as_mut()
        {
            let several = self.groups.get(self.selected).is_some_and(|group| group.items.len() > 1);
            let subject = match (&photo, present) {
                (Some(_), _) => view::PreviewSubject::Photo,
                (None, true) if several => view::PreviewSubject::Presents,
                (None, true) => view::PreviewSubject::Present,
                (None, false) => view::PreviewSubject::Furni,
            };
            view.set_preview(name, photo.unwrap_or(description), subject);
        }
        self.sync_furni_info(ctx);
        self.refresh_room_rows();
        let shown = self.current();
        if let Some(view) = self.view.as_mut() {
            let fonts = ctx.state.text.epoch();
            view.fit_menus(shown, fonts, |title| crate::windows::fitting_width(ui, &mut ctx.state.text, title));
            crate::windows::autosize(&mut view.window, ui, &mut ctx.state.text);
            view.place_counters();
        }
        let category = self.current();
        match category {
            Category::Furni => self.draw_images(ctx),
            Category::Collectibles => self.draw_tokens(ctx),
            Category::Pets => self.layout_pet_preview(ctx),
            Category::Bots => self.draw_bot_images(ctx),
            Category::Rooms | Category::Badges => {}
        }
        let now_ms = ctx.time() * 1000.0;
        let state = &mut *ctx.state;
        let Some(mut view) = self.view.take() else { return };
        view.window.keep_inside(state.ui.desktop);
        view.animate(now_ms);
        self.wired.draw_text(&view.window, &mut state.text);
        self.trading.draw_progress(&view.window, &mut state.text);
        let mut slots: Vec<(&str, &[Quad])> = match category {
            Category::Furni => {
                let mut slots: Vec<(&str, &[Quad])> = self
                    .visible_thumbs
                    .iter()
                    .filter_map(|&i| {
                        let quads = self.icons.get(&IconKey::of(self.groups.get(i)?.first()))?;
                        Some((self.slot_names[i].as_str(), quads))
                    })
                    .collect();
                slots.push((PREVIEW_SLOT, self.preview.as_slice()));
                slots
            }
            Category::Collectibles => self.tokens.bitmaps(),
            Category::Pets => self.placeholders.iter().map(|(n, q)| (n.as_str(), q.as_slice())).collect(),
            Category::Bots => self.bot_slots(),
            Category::Rooms | Category::Badges => Vec::new(),
        };
        slots.extend(self.trading.slot_bitmaps());
        WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&slots)
            .with_content(self.wired.text_quads())
            .window(&mut view.window, &mut state.ui);
        self.view = Some(view);
        self.draw_trade_popup(ctx, frame);
        self.trading.scam.draw(ctx, frame, &mut self.composer);
        let state = &mut *ctx.state;
        if let Some((_, popup)) = self.popup.as_mut() {
            WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(popup, &mut state.ui);
        }
        self.draw_selling(ctx, frame);
    }
}

#[cfg(test)]
mod tests {
    use super::opening::linked_category;
    use super::*;

    #[test]
    fn open_links_name_the_page_or_default_to_furniture() {
        assert_eq!(linked_category("inventory/open/badges"), Some(Category::Badges));
        assert_eq!(linked_category("inventory/open"), Some(Category::Furni));
        assert_eq!(linked_category("inventory/open/pets/12"), Some(Category::Pets));
        assert_eq!(linked_category("inventory/close/badges"), None);
        assert_eq!(linked_category("catalog/open/badges"), None);
    }

    #[test]
    fn several_furni_can_leave_the_inventory_at_once() {
        let mut engine = crate::engine::Engine::new(crate::host::Settings::default(), |_| {});
        let item = |id: i32| InventoryItem { id, type_id: id, ..InventoryItem::default() };
        let mut inventory = Inventory { items: vec![item(1), item(2), item(3)], loaded: true, ..Inventory::default() };
        let mut bus = framework::Bus::default();
        let mut ctx = Ctx { state: &mut engine.state, bus: &mut bus, module: NAME };
        inventory.remove_furni(&mut ctx, &[1, 3, 9]);
        assert_eq!(inventory.items.iter().map(|i| i.id).collect::<Vec<_>>(), [2]);
        assert_eq!(inventory.groups.len(), 1);
    }
}
