pub(crate) mod badges;
pub(crate) mod badges_view;
mod badge_filter;
mod badges_ui;
mod bots;
mod bots_ui;
mod by_room;
mod collectibles;
mod filter;
mod furni_info;
mod furni_ui;
mod holiday;
mod model;
mod owned;
mod pages;
mod pets;
mod pets_ui;
mod recycling;
mod rent;
mod selling;
mod songs;
mod trading;
mod wired_trading;
mod unseen;
mod view;
mod views;

use ahash::{AHashMap, AHashSet};
use avatar::compose::Composer;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    Badge, BotAdded, InventoryItem, PetAdded, PetInventoryFragment, PetRequestResult, PetRoom, PostItPlaced, RequestSpamWallPostIt, parse_achievement_level_up, parse_badges, parse_bot_inventory,
    parse_furni_list, parse_furni_list_removed, parse_guest_room_result, parse_inventory_items, parse_user_badges,
};
use proto::wire::Reader;
use render::{Quad, TexRect};
use ui::window::Window;

use self::badges::Badges;
use self::bots::Bots;
use self::filter::FurniFilter;
use self::model::{Group, GroupKey, group};
use self::pets::Pets;
use self::view::{Category, Click, InventoryView, Menu, PREVIEW_SLOT, Phase, classify, icon_slot, thumb_name};
use crate::engine::pick::Target;
use crate::imaging::photos::data::{PhotoData, PhotoSource};
use crate::imaging::photos::thumbnails::Thumbnails;
use crate::imaging::furni_image::{FurniImages, FurniLook};
use crate::scene::placement::PlacementSession;
use crate::scene::preview::{Placement as PreviewPlacement, RoomPreview, Subject};
use room::furni::GuildData;
use crate::host::{Client, ConfirmAction, Ctx, Event, Focus, Frame, Placement, ToolbarIcon};
use crate::modules::game_sound::MusicEvent;
use crate::windows::{WindowPainter, drop_list};

const NAME: &str = "game_inventory";
const LINK_ID: &str = "inventory";
const LINK_OPEN: &str = "open";
const SHOP_LINK: &str = "catalog/open";
const ICON_CENTER: [f32; 2] = [20.0, 20.0];
const START: (i32, i32) = (120, 150);
const WHEEL_STEP: i32 = 21;
const PREVIEW_PHOTO: i32 = 0;
const PREVIEW_SCALE: i32 = 64;
const PHOTO_CLASS: &str = "external_image_wallitem";
const GRID: &str = "item_grid";
const ICONS_PER_FRAME: usize = 6;
const BOTS_ENABLED: &str = "inventory.bots.enabled";
const BOTS_MAX: &str = "inventory.bots.max";
const POST_IT_TYPE: &str = "post_it";
const POST_IT_TYPE_PREFIX: &str = "post_it_";
const WALL_PAPER: i32 = 2;
const FLOOR_ITEM: i32 = 3;
const LANDSCAPE: i32 = 4;
const DEFAULT_SURFACE: &str = "101";
const PREVIEW_DIRECTION: i32 = 90;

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
    hovered_page: Option<usize>,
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
    icons: AHashMap<(i32, bool, GuildData), Vec<Quad>>,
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
    const MANIFEST: Manifest =
        Manifest::new(NAME).views(views::VIEWS).describe("Furni, pet, bot and badge inventory window and placement").autoload(39).layer(111).packets(&[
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
    fn request(&mut self, ctx: &mut Ctx) {
        let composer = if ctx.state.room.is_some() { "RequestFurniInventory" } else { "RequestFurniInventoryWhenNotInRoom" };
        ctx.send(composer, |_| {});
        self.requested = true;
        self.outdated = false;
    }

    fn request_missing(&mut self, ctx: &mut Ctx) {
        if (!self.loaded || self.outdated) && !self.requested {
            self.request(ctx);
        }
    }

    fn reset_unseen(&mut self, ctx: &mut Ctx, category: Category) {
        let Some(unseen) = unseen::category(category) else { return };
        match category {
            Category::Furni => self.unseen.reset(&self.items),
            Category::Badges => self.badges.reset_unseen(),
            _ => {}
        }
        if ctx.state.unseen.reset_category(unseen) {
            ctx.send("ResetUnseenItems", |w| {
                w.int(unseen.id());
            });
        }
    }

    fn hide(&mut self, ctx: &mut Ctx) {
        if self.visible && self.view.is_some() {
            self.reset_unseen(ctx, self.current());
        }
        self.visible = false;
    }

    fn toggle(&mut self, ctx: &mut Ctx) {
        if self.visible {
            self.hide(ctx);
            return;
        }
        self.visible = true;
        self.request_missing(ctx);
        if self.current() == Category::Rooms {
            self.request_rooms(ctx);
        }
    }

    fn link(&mut self, ctx: &mut Ctx, link: &str) {
        let Some(category) = linked_category(link) else { return };
        if category == Category::Rooms && !by_room::enabled(ctx) {
            return;
        }
        let opening = !self.visible;
        if opening {
            self.toggle(ctx);
            self.ensure_view(ctx);
            self.popup = None;
        }
        if opening || self.current() != category {
            self.show_category(ctx, category);
        }
    }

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

    fn remove_furni(&mut self, ctx: &mut Ctx, ids: &[i32]) {
        let before = self.items.len();
        self.items.retain(|i| !ids.contains(&i.id));
        if self.items.len() != before {
            self.refresh(ctx);
        }
    }

    fn refresh(&mut self, ctx: &mut Ctx) {
        self.groups = group(&self.items);
        self.unseen.mark(&mut self.groups, &ctx.state.unseen);
        self.info.invalidate(&self.items);
        if let Some(boot) = ctx.state.boot.clone() {
            let lookup = |k: &str| boot.gamedata.texts.get(k);
            for g in &mut self.groups {
                let kind = if g.wall { boot.gamedata.furnidata.wall(g.type_id) } else { boot.gamedata.furnidata.floor(g.type_id) };
                (g.name, g.description) = model::label(g, kind, lookup);
            }
            self.unnamed_songs = self.groups.iter().any(Group::is_song);
        }
        self.slot_names = (0..self.groups.len()).map(icon_slot).collect();
        let kinds: AHashSet<(i32, bool, GuildData)> =
            self.groups.iter().map(|g| (g.type_id, g.wall, GuildData::from_values(&g.first().data.values))).collect();
        self.icons.retain(|k, _| kinds.contains(k));
        let kept = self.selected_key.as_ref().and_then(|key| self.groups.iter().position(|g| g.key() == *key));
        match kept {
            Some(index) => self.selected = index,
            None => {
                self.selected = self.selected.min(self.groups.len().saturating_sub(1));
                self.item_index = None;
            }
        }
        self.selected_key = self.groups.get(self.selected).map(Group::key);
        self.apply_furni_filter(ctx);
        if ctx.state.owned_furni.is_listed() {
            ctx.state.owned_furni.list(owned::list(&self.groups));
        }
    }

    fn phase(&self) -> Phase {
        match self.current() {
            Category::Furni if !self.loaded => Phase::Loading,
            Category::Furni if self.groups.is_empty() => Phase::Empty,
            Category::Collectibles => self.tokens.phase(),
            Category::Pets if !self.pets.loaded => Phase::Loading,
            Category::Pets if self.pets.pets.is_empty() => Phase::Empty,
            Category::Bots if !self.bots.loaded => Phase::Loading,
            Category::Bots if self.bots.bots.is_empty() => Phase::Empty,
            Category::Badges if !self.badges.loaded => Phase::Loading,
            Category::Badges if self.badges.is_empty() => Phase::Empty,
            _ => Phase::Content,
        }
    }

    fn rebuild_thumbs(&mut self) {
        let phase = self.phase();
        let thumbs: Vec<view::Thumb> = self
            .shown
            .get(self.pages.range())
            .unwrap_or_default()
            .iter()
            .map(|&i| view::Thumb { name: thumb_name(i), slot: icon_slot(i), count: Some(self.unlocked_count(i)), selected: i == self.selected, recyclable: self.recycler_runs && self.recyclable_count(i) > 0, unseen: self.groups[i].unseen, overlay: self.groups[i].overlay(), rent: self.info.rent_period(&self.groups[i].items) })
            .collect();
        let Some(view) = self.view.as_mut() else { return };
        view.set_content(
            Category::Furni,
            &["grid_container", "preview_container", "options_container"],
            self.loaded && !self.groups.is_empty(),
        );
        view.set_phase(phase);
        if !self.loaded {
            return;
        }
        view.set_pages(Category::Furni, self.pages, self.hovered_page);
        view.set_grid(Category::Furni, GRID, &thumbs);
    }

    fn describe(&self, ctx: &Ctx) -> Option<(String, String, String, u16)> {
        let group = self.groups.get(self.selected)?;
        let gamedata = &ctx.state.boot.as_ref()?.gamedata;
        let kind = if group.wall { gamedata.furnidata.wall(group.type_id) } else { gamedata.furnidata.floor(group.type_id) }?;
        let (name, description) = match group.is_song() {
            true => (group.name.as_str(), group.description.as_str()),
            false => (&*kind.name, &*kind.description),
        };
        Some((
            name.to_string(),
            description.to_string(),
            kind.classname.to_string(),
            assets::gamedata::color_index(&kind.classname),
        ))
    }

    fn shown_item(&self) -> Option<&InventoryItem> {
        let group = self.groups.get(self.selected)?;
        self.item_index.and_then(|index| group.items.get(index)).or_else(|| group.items.last())
    }

    fn photo_caption(&self, class: &str) -> Option<String> {
        let item = self.shown_item().filter(|item| item.wall && class.contains(PHOTO_CLASS))?;
        Some(PhotoData::parse(&item.data.state).map(|photo| photo.text("m", None)).unwrap_or_default())
    }

    fn photo_thumbnail(&mut self, ctx: &mut Ctx, class: &str) -> Option<TexRect> {
        let data = self.shown_item().filter(|item| item.wall && class.contains(PHOTO_CLASS))?.data.state.clone();
        let boot = ctx.state.boot.as_ref()?;
        let source = PhotoSource::configured(&boot.gamedata.variables);
        let now_ms = ctx.time() * 1000.0;
        let content = ctx.state.assets.furni(class, &boot.gamedata)?;
        let slot = room::furni::thumbnail_slot(content.kind, &content.loaded.library, PREVIEW_SCALE, PREVIEW_DIRECTION);
        let assets = &mut ctx.state.assets;
        self.photos.update(&assets.http, &source, now_ms, |_| Some(class.into()));
        let shown = self.photos.show(PREVIEW_PHOTO, (class, &data), slot, &source, assets);
        self.photos.retain(assets, |id| id == PREVIEW_PHOTO);
        shown.tex
    }

    fn show_next_item(&mut self) {
        let count = self.groups.get(self.selected).map_or(0, |group| group.items.len());
        let next = self.item_index.map_or(0, |index| index + 1);
        self.item_index = next.checked_rem(count);
    }

    fn view_photo(&self, ctx: &mut Ctx) {
        if let Some(item) = self.shown_item() {
            ctx.emit(Event::OpenInventoryPhoto { type_id: item.type_id, data: item.data.state.clone() });
        }
    }

    fn place(&mut self, ctx: &mut Ctx) {
        self.request_placement(ctx, false, true);
    }

    fn select_group(&mut self, index: usize) {
        if index != self.selected {
            self.item_index = None;
        }
        self.selected = index;
        self.selected_key = self.groups.get(index).map(Group::key);
    }

    fn request_placement(&mut self, ctx: &mut Ctx, dragged: bool, from_last: bool) -> bool {
        if self.groups.get(self.selected).is_none() || self.unlocked_count(self.selected) == 0 {
            return false;
        }
        let group = &self.groups[self.selected];
        if self.item_index.is_none() && from_last {
            self.item_index = Some(group.count().max(1) as usize - 1);
        }
        let Some(index) = self.item_index.map(|i| i.min(group.items.len() - 1)) else { return false };
        self.item_index = Some(index);
        let item = &group.items[index];
        if item.rented() && rent::is_placed(item) {
            return false;
        }
        if matches!(item.category, WALL_PAPER | FLOOR_ITEM | LANDSCAPE) {
            if dragged {
                return false;
            }
            let id = item.id;
            ctx.send("RequestRoomPropertySet", |w| {
                w.int(id);
            });
            return true;
        }
        if ctx.state.room.is_none() {
            return false;
        }
        ctx.state.placing = Some(Placement::Inventory { item: item.id, type_id: item.type_id, wall: item.wall, extra: item.extra });
        self.placement.begin();
        self.single_placement = false;
        self.visible = self.recycler_runs;
        true
    }

    fn placed(&mut self, ctx: &mut Ctx) {
        if std::mem::take(&mut self.single_placement) {
            return;
        }
        let Some(group) = self.groups.get(self.selected) else { return };
        let next = group.next_to_place(self.item_index.unwrap_or(0), |item| self.is_locked(item.ref_id));
        let failed = match next {
            Some(index) => {
                self.item_index = Some(index);
                !self.request_placement(ctx, false, false)
            }
            None => true,
        };
        if failed {
            self.item_index = None;
            ctx.state.placing = None;
        }
    }

    fn placement_ended(&mut self, ctx: &Ctx) {
        if self.placement.finished(matches!(ctx.state.placing, Some(Placement::Inventory { .. }))) {
            self.visible = true;
        }
    }

    fn press(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if self.selling_press(ctx, x, y) || self.popup.as_ref().is_some_and(|(_, p)| p.contains(x, y)) {
            return;
        }
        let Some(view) = self.view.as_ref().filter(|_| self.visible) else { return };
        if !view.window.accepts(&ctx.state.ui, x, y) {
            return;
        }
        if view.window.drag_handle(x, y) {
            self.drag = Some((x - view.window.origin.0, y - view.window.origin.1));
            return;
        }
        match view.window.hit(x, y).and_then(|p| classify(&p)) {
            Some(Click::Select(i)) => {
                self.select_group(i);
                self.pressed = Some(i);
                self.rebuild_thumbs();
            }
            Some(Click::Preview) if !self.groups.get(self.selected).is_some_and(|g| matches!(g.category, WALL_PAPER | FLOOR_ITEM | LANDSCAPE)) => self.place(ctx),
            Some(Click::Pet(id)) => {
                self.pets.selected = Some(id);
                self.pets.pressed = Some(id);
                self.refresh_pets(ctx);
            }
            Some(Click::PetPreview) => {
                if let Some(id) = self.pets.selected {
                    self.place_pet(ctx, id, false);
                }
            }
            Some(Click::Bot(id)) => {
                self.bots.selected = Some(id);
                self.bots.pressed = Some(id);
                self.refresh_bots(ctx);
            }
            Some(Click::BotPreview) => {
                if let Some(id) = self.bots.selected {
                    self.place_bot(ctx, id);
                }
            }
            _ => {}
        }
    }

    fn drag_out(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let outside = |view: &Option<InventoryView>, category: Category, name: &str| {
            !view.as_ref().and_then(|v| v.tab_rect(category, name)).is_some_and(|r| r.contains(x, y))
        };
        if let Some(index) = self.pressed
            && !self.trade_dragging_blocked()
            && outside(&self.view, Category::Furni, &thumb_name(index))
            && self.request_placement(ctx, true, true)
        {
            self.pressed = None;
        }
        if let Some(id) = self.pets.pressed
            && outside(&self.view, Category::Pets, &pets_ui::thumb(id))
        {
            self.pets.pressed = None;
            self.place_pet(ctx, id, true);
        }
        if let Some(id) = self.bots.pressed
            && outside(&self.view, Category::Bots, &bots_ui::thumb(id))
        {
            self.bots.pressed = None;
            self.place_bot(ctx, id);
        }
    }

    fn draw_mover(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.mover.clear();
        let Some(crate::host::Insert { type_id, wall, .. }) = ctx.state.placing.and_then(Placement::insert) else { return };
        let Some(boot) = ctx.state.boot.clone() else { return };
        let gamedata = &boot.gamedata;
        let valid =
            if wall { ctx.state.hover_wall.is_some() } else { crate::scene::placement::floor_ghost(ctx.state).is_some() };
        let kind = if wall { gamedata.furnidata.wall(type_id) } else { gamedata.furnidata.floor(type_id) };
        let (Some(kind), false) = (kind, valid) else { return };
        let class = match ctx.state.placing {
            Some(Placement::Purchase { .. }) => ctx.state.purchase_class.as_str(),
            _ => &*kind.classname,
        };
        let (mx, my) = ctx.state.ui.mouse;
        let color = assets::gamedata::color_index(class);
        self.images.icon(&mut ctx.state.assets, gamedata, class, color, [mx as f32, my as f32], &mut self.mover);
        let start = frame.overlay.quads.len();
        frame.overlay.quads.extend_from_slice(&self.mover);
        ctx.state.ui.float(start..frame.overlay.quads.len());
    }

    fn pick_popup(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> bool {
        let Some((menu, popup)) = self.popup.take() else { return false };
        let picked = crate::windows::dropdown::picked(&popup, x, y);
        if let Some(index) = picked
            && self.view.as_mut().is_some_and(|v| v.select(menu, index))
        {
            self.menu_selected(ctx, menu);
        }
        popup.contains(x, y)
    }

    fn open_menu(&mut self, ctx: &mut Ctx, menu: Menu) {
        let (Some(view), Some(boot)) = (self.view.as_ref(), ctx.state.boot.clone()) else { return };
        if !view.menu_enabled(menu) {
            return;
        }
        let (Some(node), Some(rect)) = (view.menu(menu), view.menu_rect(menu)) else { return };
        let popup = drop_list(&boot.content.ui, &mut ctx.state.text, node, rect, ui::dropmenu::selection(node), ctx.state.ui.desktop);
        self.popup = Some((menu, popup));
    }

    fn menu_selected(&mut self, ctx: &mut Ctx, menu: Menu) {
        match menu.category() {
            Category::Pets => self.pet_menu_selected(ctx, menu),
            Category::Rooms => self.filter_rooms(ctx),
            Category::Badges => self.badge_menu_selected(ctx),
            Category::Collectibles => self.filter_tokens(ctx),
            _ => self.furni_menu_selected(ctx, menu),
        }
    }

    fn focus_filter(&mut self, ctx: &mut Ctx, category: Category) {
        let (field, text) = match category {
            Category::Pets => (pets_ui::FILTER_FIELD, self.pets.text.clone()),
            Category::Badges => (badges_ui::FILTER_FIELD, self.badges.filter.text.clone()),
            Category::Rooms => (by_room::FILTER_FIELD, self.by_room.typed().to_string()),
            Category::Collectibles => (collectibles::FILTER_FIELD, self.tokens.typed().to_string()),
            _ => (furni_ui::FILTER_FIELD, self.furni_text.clone()),
        };
        ctx.state.focus = Some(Focus::new(NAME, field, text));
    }

    fn clear_filter(&mut self, ctx: &mut Ctx, category: Category) {
        ctx.state.focus = None;
        match category {
            Category::Pets => {
                self.pets.text.clear();
                self.refresh_pets(ctx);
            }
            Category::Rooms => self.type_room_filter(ctx, ""),
            Category::Badges => {
                self.badges.filter.text.clear();
                self.refresh_badges(ctx);
            }
            Category::Collectibles => {
                self.type_token_filter("");
                self.filter_tokens(ctx);
            }
            _ => {
                self.furni_text.clear();
                self.apply_furni_filter(ctx);
            }
        }
    }

    fn filter_key(&mut self, ctx: &mut Ctx, focus: &Focus, submitted: bool) {
        let text = if submitted { focus.text.clone() } else { String::new() };
        match focus.field {
            pets_ui::FILTER_FIELD => {
                self.pets.text = text;
                self.refresh_pets(ctx);
            }
            furni_ui::FILTER_FIELD => {
                self.furni_text = text;
                self.apply_furni_filter(ctx);
            }
            badges_ui::FILTER_FIELD => {
                self.badges.filter.text = text;
                self.refresh_badges(ctx);
            }
            by_room::FILTER_FIELD => self.type_room_filter(ctx, &text),
            trading::COUNT_FIELD => self.trade_count_typed(focus, submitted),
            collectibles::FILTER_FIELD => {
                self.type_token_filter(&focus.text);
                if submitted {
                    self.filter_tokens(ctx);
                }
            }
            collectibles::COUNT_FIELD => self.type_token_count(&focus.text),
            _ => {}
        }
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if self.holiday_click(ctx, x, y) || self.selling_click(ctx, x, y) || self.pick_popup(ctx, x, y) || self.trade_click(ctx, x, y) {
            return;
        }
        let Some(view) = self.view.as_mut().filter(|_| self.visible) else { return };
        if !view.window.accepts(&ctx.state.ui, x, y) {
            return;
        }
        match view.window.hit(x, y).and_then(|p| classify(&p)) {
            Some(Click::Close) => self.hide(ctx),
            Some(Click::OpenShop) => ctx.emit(Event::ClientLink(SHOP_LINK.into())),
            Some(Click::Select(i)) => {
                self.select_group(i);
                self.rebuild_thumbs();
            }
            Some(Click::Page(page)) => self.show_page(page),
            Some(Click::BadgePage(page)) => self.show_badge_page(ctx, page),
            Some(Click::Room(click)) => self.click_room(ctx, click),
            Some(Click::Token(index)) => self.select_token(ctx, index),
            Some(Click::TokenPage(page)) => self.show_token_page(ctx, page),
            Some(Click::OfferTokens) => self.offer_tokens(ctx),
            Some(Click::TokenCount) => self.focus_token_count(ctx),
            Some(Click::Place) if ctx.state.room.is_none() => {}
            Some(Click::Place | Click::Preview) => self.place(ctx),
            Some(Click::NextItem) => self.show_next_item(),
            Some(Click::ViewItem) => self.view_photo(ctx),
            Some(Click::Use) => self.use_selected(ctx),
            Some(Click::GoToItem) => self.go_to_item(ctx),
            Some(Click::Rent(request)) => self.rent_selected(ctx, request),
            Some(Click::Sell) => {
                if self.sell_allowed(ctx) {
                    self.sell_selected(ctx);
                }
            }
            Some(Click::Tab(category)) => {
                if category != self.current() {
                    self.reset_unseen(ctx, self.current());
                }
                self.show_category(ctx, category);
            }
            Some(Click::Menu(menu)) => self.open_menu(ctx, menu),
            Some(Click::Filter(category)) => self.focus_filter(ctx, category),
            Some(Click::ClearFilter(category)) => self.clear_filter(ctx, category),
            Some(Click::Badge(code)) => {
                self.badges.select(&code);
                self.refresh_badges(ctx);
            }
            Some(Click::WearBadge) => self.toggle_badge(ctx),
            Some(Click::PetPlace) => self.pet_button(ctx),
            Some(Click::PetHoliday) => self.ask_holiday(ctx),
            Some(Click::BotPlace) => {
                if let Some(id) = self.bots.selected {
                    self.place_bot(ctx, id);
                }
            }
            Some(Click::TitleBar | Click::Pet(_) | Click::PetPreview | Click::Bot(_) | Click::BotPreview) | None => {}
        }
    }

    fn show_category(&mut self, ctx: &mut Ctx, category: Category) {
        if category == Category::Bots && !Self::bots_enabled(ctx) {
            return;
        }
        if category == Category::Rooms && !by_room::enabled(ctx) {
            return;
        }
        self.category = Some(category);
        self.popup = None;
        if let Some(view) = self.view.as_mut() {
            view.show_category(category);
        }
        match category {
            Category::Rooms => self.show_rooms(ctx),
            Category::Collectibles => {
                self.request_tokens(ctx);
                self.refresh_tokens(ctx);
            }
            Category::Badges if !self.badges.loaded && !self.badges.requested => {
                self.badges.requested = true;
                ctx.send("GetBadges", |_| {});
            }
            Category::Pets if !self.pets.loaded => {
                if self.pets.request() {
                    ctx.send("GetPetInventory", |_| {});
                }
                ctx.send("GetPetHolidayCreditValue", |_| {});
            }
            Category::Bots if !self.bots.loaded => ctx.send("GetBotInventory", |_| {}),
            _ => {}
        }
        self.rebuild_thumbs();
        self.refresh_pets(ctx);
        self.refresh_bots(ctx);
        self.refresh_badges(ctx);
    }

    fn place_on_wall(&mut self, ctx: &mut Ctx, x: f32, y: f32) {
        let Some(Placement::Inventory { item, type_id, wall: true, .. }) = ctx.state.placing else { return };
        if ctx.state.over_ui(x, y) {
            return;
        }
        let Some(spot) = ctx.state.hover_wall else { return };
        ctx.state.placing = None;
        let location = spot.to_location_string();
        if Self::is_stickie(ctx, type_id) {
            ctx.send("PlacePostIt", |w| {
                w.int(item).str(&location);
            });
        } else {
            ctx.send("PlaceObject", |w| {
                w.str(&format!("{item} {location}"));
            });
        }
        self.placed(ctx);
    }

    fn place_on_tile(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        match ctx.state.placing {
            Some(Placement::Pet(id)) => {
                ctx.state.placing = None;
                ctx.send("PlacePet", |w| {
                    w.int(id).int(x).int(y);
                });
                self.visible = true;
                return;
            }
            Some(Placement::Bot(id)) => {
                ctx.state.placing = None;
                ctx.send("PlaceBot", |w| {
                    w.int(id).int(x).int(y);
                });
                self.visible = true;
                return;
            }
            _ => {}
        }
        let Some(Placement::Inventory { item, wall: false, .. }) = ctx.state.placing else { return };
        let Some(ghost) = crate::scene::placement::floor_ghost(ctx.state).filter(|g| (g.x, g.y) == (x, y)) else {
            return;
        };
        ctx.state.placing = None;
        ctx.send("PlaceObject", |w| {
            w.str(&format!("{item} {x} {y} {}", ghost.wire_direction()));
        });
        self.placed(ctx);
    }

    fn draw_images(&mut self, ctx: &mut Ctx) {
        let selected_guild = self.groups.get(self.selected).map(|group| GuildData::from_values(&group.first().data.values));
        if let Some(guild) = selected_guild.as_ref() {
            crate::imaging::group_badge::ensure(ctx, &guild.badge);
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let gamedata = &boot.gamedata;
        let mut visible = std::mem::take(&mut self.visible_thumbs);
        if let Some(view) = self.view.as_ref() {
            view.visible_thumbs(Category::Furni, GRID, &mut visible);
        }
        let mut budget = ICONS_PER_FRAME;
        for &i in &visible {
            let Some(group) = self.groups.get(i) else { continue };
            let guild = GuildData::from_values(&group.first().data.values);
            crate::imaging::group_badge::ensure(ctx, &guild.badge);
            let key = (group.type_id, group.wall, guild.clone());
            let kind = if group.wall { gamedata.furnidata.wall(group.type_id) } else { gamedata.furnidata.floor(group.type_id) };
            if self.icons.contains_key(&key) {
                let loaded =
                    kind.is_some_and(|kind| ctx.state.assets.pin(assets::gamedata::base_class(&kind.classname)));
                if loaded {
                    continue;
                }
                self.icons.remove(&key);
            }
            if budget == 0 {
                break;
            }
            let Some(kind) = kind else { continue };
            budget -= 1;
            let mut quads = Vec::new();
            let color = assets::gamedata::color_index(&kind.classname);
            self.images.icon_with(&mut ctx.state.assets, gamedata, &kind.classname, color, Some(&guild), ICON_CENTER, &mut quads);
            if !quads.is_empty() {
                self.icons.insert(key, quads);
            }
        }
        self.visible_thumbs = visible;
        self.preview.clear();
        let Some((_, _, class, color)) = self.describe(ctx) else { return };
        let photo = self.photo_thumbnail(ctx, &class);
        let Some(rect) = self.view.as_ref().and_then(|v| v.window.rect_of(PREVIEW_SLOT)) else { return };
        let Some(group) = self.groups.get(self.selected) else { return };
        let state = group.first().data.state.parse().unwrap_or(0);
        let special = matches!(group.category, WALL_PAPER | FLOOR_ITEM | LANDSCAPE);
        self.room.set_walls_hidden(!group.wall && !special);
        let white = ctx.state.screen.white;
        if special {
            let (floor, wall) = match ctx.state.room.as_ref() {
                Some(room) => (room.floor_type.clone(), room.wall_type.clone()),
                None => (DEFAULT_SURFACE.to_string(), DEFAULT_SURFACE.to_string()),
            };
            let state_text = &group.first().data.state;
            match group.category {
                WALL_PAPER => self.room.set_surfaces(Some(&floor), Some(state_text)),
                FLOOR_ITEM => self.room.set_surfaces(Some(state_text), Some(&wall)),
                _ => self.room.set_surfaces(Some(&floor), Some(&wall)),
            }
            self.room.paint_room(&boot, &mut ctx.state.assets, white, (rect.w, rect.h), &mut self.preview);
        } else {
            self.room.set_surfaces(None, None);
            let placement = if group.wall { PreviewPlacement::Wall } else { PreviewPlacement::Floor };
            let look = FurniLook { class: &class, state, color };
            let values = (!group.wall).then_some(&group.first().data.values);
            let subject = Subject { look, values, direction: PREVIEW_DIRECTION, placement, extra: group.first().extra };
            let badge = selected_guild
                .as_ref()
                .and_then(|guild| crate::imaging::group_badge::image_for(&ctx.state.assets, &ctx.state.social, &guild.badge, false))
                .or(photo);
            self.room.paint_with_badge(&boot, &mut ctx.state.assets, white, (rect.w, rect.h), subject, badge, &mut self.preview);
        }
    }

    fn refresh_image_caches(&mut self, ctx: &Ctx) {
        let evictions = ctx.state.assets.evictions();
        if self.image_evictions == Some(evictions) {
            return;
        }
        self.image_evictions = Some(evictions);
        self.icons.clear();
        self.pet_thumbs.clear();
        self.pet_assets.clear();
        self.bot_icons.clear();
        self.trading.clear_icons();
    }

    fn ensure_view(&mut self, ctx: &mut Ctx) {
        if self.view.is_some() {
            return;
        }
        let (Some(boot), Some(overlays)) = (ctx.state.boot.clone(), ctx.state.overlays()) else { return };
        let ui = &boot.content.ui;
        let mut view = InventoryView::new(
            ui.inventory.root.clone(),
            ui.inventory_thumb.root.clone(),
            ui.chests.overlay.root.clone(),
            overlays,
            Self::bots_enabled(ctx),
        );
        view.window.origin = START;
        self.view = Some(view);
        self.populate_furni_filters(ctx);
        self.prepare_rooms(ctx);
        self.populate_badge_filters(ctx);
        self.rebuild_thumbs();
        self.refresh_pets(ctx);
        self.refresh_bots(ctx);
    }

    fn sync_filter_inputs(&mut self, ctx: &Ctx) {
        let focus = ctx.state.focus.as_ref().filter(|f| f.owner == NAME);
        let typed = |field: &str, stored: &str| match focus.filter(|f| f.field == field) {
            Some(f) => (f.text.clone(), true),
            None => (stored.to_string(), false),
        };
        let (furni, furni_focused) = typed(furni_ui::FILTER_FIELD, &self.furni_text);
        let (pets, pets_focused) = typed(pets_ui::FILTER_FIELD, &self.pets.text);
        if furni_focused && self.furni_text != furni {
            self.furni_text.clone_from(&furni);
            self.apply_furni_filter(ctx);
        }
        if pets_focused && self.pets.text != pets {
            self.pets.text.clone_from(&pets);
            self.refresh_pets(ctx);
        }
        let (tokens, tokens_focused) = typed(collectibles::FILTER_FIELD, self.tokens.typed());
        let (count, count_focused) = typed(collectibles::COUNT_FIELD, self.tokens.count());
        self.type_token_filter(&tokens);
        self.type_token_count(&count);
        self.sync_room_filter(ctx);
        self.sync_badge_filter(ctx);
        let Some(view) = self.view.as_mut() else { return };
        view.set_filter_text(Category::Collectibles, &tokens, tokens_focused);
        view.set_token_count(&count, count_focused);
        view.set_filter_text(Category::Furni, &furni, furni_focused);
        view.set_filter_text(Category::Pets, &pets, pets_focused);
    }
}

fn linked_category(link: &str) -> Option<Category> {
    let mut parts = link.split('/');
    if parts.next() != Some(LINK_ID) || parts.next() != Some(LINK_OPEN) {
        return None;
    }
    Category::from_name(parts.next().unwrap_or(Category::Furni.name()))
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
        match name {
            name if selling::PACKETS.contains(&name) => self.selling_packet(ctx, name, r),
            "UnseenItems" => ctx.state.unseen.parse(r),
            "FurniList" => {
                let Ok(fragment) = parse_furni_list(r) else { return };
                if let Some(boot) = ctx.state.boot.as_ref() {
                    self.info.warn_from(&boot.gamedata.variables);
                }
                self.info.stamp(&fragment.items);
                let total = fragment.total.max(1) as usize;
                if self.fragments.len() != total {
                    self.fragments = vec![None; total];
                }
                if let Some(slot) = self.fragments.get_mut(fragment.index.max(0) as usize) {
                    *slot = Some(fragment.items);
                }
                if self.fragments.iter().all(Option::is_some) {
                    self.items = std::mem::take(&mut self.fragments).into_iter().flatten().flatten().collect();
                    self.loaded = true;
                    self.requested = false;
                    self.outdated = false;
                    self.refresh(ctx);
                }
            }
            "FurniListAddOrUpdate" if self.loaded => {
                let items = parse_inventory_items(r).unwrap_or_default();
                self.info.stamp(&items);
                self.unseen.updated(&items);
                for item in items {
                    match self.items.iter_mut().find(|i| i.id == item.id) {
                        Some(existing) => *existing = item,
                        None => self.items.push(item),
                    }
                }
                self.refresh(ctx);
            }
            "FurniListRemove" => {
                if let Ok(id) = r.int() {
                    self.remove_furni(ctx, &[id]);
                }
            }
            "FurniListRemoveMultiple" => match parse_furni_list_removed(r) {
                Ok(ids) => self.remove_furni(ctx, &ids),
                Err(e) => log::warn!("removed furni: {e}"),
            },
            "PostItPlaced" => {
                let Ok(placed) = PostItPlaced::parse(r) else { return };
                let Some(index) = self.items.iter().position(|i| i.id == placed.id) else { return };
                let item = self.items.remove(index);
                if placed.items_left > 0 {
                    self.items.insert(0, item);
                }
                self.refresh(ctx);
            }
            "RequestSpamWallPostIt" => {
                let Ok(request) = RequestSpamWallPostIt::parse(r) else { return };
                let wall_type = self.items.iter().find(|i| i.id == request.item_id && i.wall).and_then(|i| {
                    ctx.state.boot.as_ref()?.gamedata.furnidata.wall(i.type_id).map(|k| k.classname.to_string())
                });
                let object_type = wall_type.filter(|t| t.contains(POST_IT_TYPE_PREFIX)).unwrap_or_else(|| POST_IT_TYPE.to_string());
                ctx.emit(Event::SpamWallPostItRequested { item_id: request.item_id, location: request.location, object_type });
            }
            "Badges" => {
                if let Ok(fragment) = parse_badges(r) {
                    self.badges.add_fragment(fragment, &ctx.state.unseen);
                    self.refresh_badges(ctx);
                }
            }
            "UserBadges" => {
                let Ok(user) = parse_user_badges(r) else { return };
                if ctx.state.me.as_ref().is_none_or(|me| me.id != user.user_id) {
                    return;
                }
                for b in user.badges {
                    self.badges.update(Badge { id: 0, code: b.code, owner_count: b.owner_count, rarity: b.rarity }, true, false);
                }
                self.refresh_badges(ctx);
            }
            "AchievementNotification" => {
                if let Ok(up) = parse_achievement_level_up(r) {
                    self.receive_badge(ctx, up.badge);
                    self.badges.remove(&up.removed_badge);
                    self.refresh_badges(ctx);
                }
            }
            "BadgeReceived" => {
                if let Ok(badge) = Badge::parse(r) {
                    self.receive_badge(ctx, badge);
                    self.refresh_badges(ctx);
                }
            }
            "FurniListInvalidate" => {
                self.outdated = true;
                if self.visible {
                    self.request(ctx);
                }
            }
            "PetInventory" => {
                if let Ok(fragment) = PetInventoryFragment::parse(r)
                    && let Some(list) = self.pets.add_fragment(fragment)
                {
                    self.pets_received(ctx, list);
                }
            }
            "PetAddedToInventory" => {
                if let Ok(added) = PetAdded::parse(r) {
                    self.pet_rooms.remove(&added.pet.id);
                    self.pets.add(added.pet);
                    self.refresh_pets(ctx);
                }
            }
            "PetRemovedFromInventory" => {
                if let Ok(id) = r.int() {
                    self.pet_removed(ctx, id);
                }
            }
            "PetHolidayCreditValue" => {
                if let Ok(credits) = r.int() {
                    self.holiday_credits(ctx, credits);
                }
            }
            "SendPetToHolidayResult" => {
                if let Ok(result) = PetRequestResult::parse(r) {
                    self.holiday_answered(ctx, result);
                }
            }
            "BotInventory" => {
                if let Ok(list) = parse_bot_inventory(r) {
                    self.bots.set(list);
                    self.refresh_bots(ctx);
                }
            }
            "BotAddedToInventory" => {
                if let Ok(added) = BotAdded::parse(r) {
                    let max = variable(ctx, BOTS_MAX).and_then(|v| v.trim().parse().ok()).unwrap_or(bots::MAX_DEFAULT);
                    self.bots.add(added.bot, max);
                    self.refresh_bots(ctx);
                }
            }
            "BotRemovedFromInventory" => {
                if let Ok(id) = r.int() {
                    self.bots.remove(id);
                    self.refresh_bots(ctx);
                }
            }
            "RoomEntryInfo" => self.show_awaited_item(ctx),
            by_room::ROOMS => self.rooms_received(ctx, r),
            by_room::PICKED_UP => self.room_emptied(ctx, r),
            collectibles::PACKET => self.tokens_packet(ctx, r),
            name if trading::PACKETS.contains(&name) => self.trade_packet(ctx, name, r),
            name if wired_trading::PACKETS.contains(&name) => self.wired_trade_packet(ctx, name, r),
            "GetGuestRoomResult" => {
                let Ok(result) = parse_guest_room_result(r) else { return };
                self.room_described(&result);
                if !result.forward
                    && Self::room_id(ctx) == Some(result.room.id)
                {
                    self.pets_allowed = Some((result.room.id, result.room.allow_pets));
                    self.refresh_pets(ctx);
                }
            }
            _ => {}
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        self.trading.scam.event(ctx, event);
        match event {
            Event::ClientLink(link) => self.link(ctx, link),
            Event::Recycler(event) => self.recycler_event(ctx, event),
            Event::BadgeGranted(badge) => {
                self.receive_badge(ctx, badge.clone());
                self.refresh_badges(ctx);
            }
            &Event::PlaceOwnedItem(item) => self.place_owned(ctx, item),
            &Event::ShowOwnedItem(item) => self.show_owned(ctx, item),
            Event::Toolbar(ToolbarIcon::Inventory) => {
                match self.view.as_ref().filter(|_| self.visible).map(|v| v.window.id()) {
                    Some(id) if ctx.state.ui.hidden_by_others(id) => ctx.state.ui.activate(id),
                    _ => self.toggle(ctx),
                }
                self.popup = None;
            }
            &Event::Click { x, y } => {
                self.place_on_wall(ctx, x, y);
                self.click(ctx, x as i32, y as i32);
            }
            Event::Release { .. } => {
                self.drag = None;
                self.pressed = None;
                self.pets.pressed = None;
                self.bots.pressed = None;
            }
            &Event::Press { x, y } => self.press(ctx, x as i32, y as i32),
            &Event::Music(MusicEvent::SongInfoReceived { song_id }) => self.song_received(ctx, song_id),
            &Event::DoubleClick { x, y } => {
                let hit = self.view.as_ref().filter(|_| self.visible).and_then(|v| v.window.hit(x as i32, y as i32));
                match hit.and_then(|p| classify(&p)) {
                    Some(Click::Select(_)) => self.current_action(ctx),
                    Some(Click::Token(_)) => self.offer_token(ctx),
                    Some(Click::TitleBar) => self.view.iter_mut().for_each(InventoryView::shrink),
                    _ => {}
                }
            }
            &Event::Hover { x, y } => {
                self.selling_hover(x as i32, y as i32);
                self.hover_trade_cell(ctx, x as i32, y as i32);
                self.holiday_hover(x as i32, y as i32);
                self.drag_out(ctx, x as i32, y as i32);
                if let Some((_, popup)) = self.popup.as_mut() {
                    popup.hover(x as i32, y as i32, false);
                }
                let Some(view) = self.view.as_mut().filter(|_| self.visible) else { return };
                if let Some((dx, dy)) = self.drag {
                    view.window.origin = (x as i32 - dx, y as i32 - dy);
                    self.popup = None;
                }
                view.window.hover(x as i32, y as i32, false);
                self.hover_room(x as i32, y as i32);
                self.hover_page(x as i32, y as i32);
            }
            &Event::Wheel { steps, x, y } => {
                if let Some(view) = self.view.as_mut().filter(|_| self.visible) {
                    view.window.scroll_at(x as i32, y as i32, -steps * WHEEL_STEP);
                }
            }
            Event::FurnidataUpdated if self.loaded => self.refresh(ctx),
            &Event::TileClicked { x, y } => self.place_on_tile(ctx, x, y),
            Event::Submit { focus } if focus.owner == NAME && Self::selling_field(focus.field) => ctx.state.focus = None,
            Event::Confirmed(ConfirmAction::PickUpRoomFurni(room_id)) => self.pick_up_room(ctx, *room_id),
            Event::Dismissed(ConfirmAction::PickUpRoomFurni(_)) => self.by_room.dismiss(),
            Event::Confirmed(action) => self.selling_confirmed(ctx, *action, true),
            Event::Dismissed(action) => self.selling_confirmed(ctx, *action, false),
            Event::Submit { focus } if focus.owner == NAME => self.filter_key(ctx, focus, true),
            Event::Cancel { focus } if focus.owner == NAME => self.filter_key(ctx, focus, false),
            Event::RoomEntered { .. } | Event::RoomLeft => {
                self.refresh_pets(ctx);
                self.refresh_bots(ctx);
            }
            _ => {}
        }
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
            && let Some(view) = self.view.as_mut()
        {
            let subject = if photo.is_some() { view::PreviewSubject::Photo } else { view::PreviewSubject::Furni };
            view.set_preview(name, photo.unwrap_or(description), subject);
        }
        self.sync_furni_info(ctx);
        self.refresh_room_rows();
        if let Some(view) = self.view.as_mut() {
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
                        let g = self.groups.get(i)?;
                        let guild = GuildData::from_values(&g.first().data.values);
                        self.icons.get(&(g.type_id, g.wall, guild)).map(|q| (self.slot_names[i].as_str(), q.as_slice()))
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
