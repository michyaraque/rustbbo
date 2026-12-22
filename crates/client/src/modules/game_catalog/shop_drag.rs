use proto::messages::{InventoryItem, parse_inventory_items};
use proto::wire::Reader;

use super::Catalog;
use super::mode::CatalogType;
use super::pictures::Pictures;
use super::product::{WALL, furni_of, main_product};
use crate::host::{Ctx, Frame, Placement};
use crate::imaging::furni_image::item_class;
use crate::imaging::product_icon::centred_image;
use crate::modules::game_room::RoomView;
use crate::scene::placement::{PlacementSession, PurchaseGhost, PurchaseSpot, wire_direction};

const GUILD_MEMBER: i32 = 2;
pub const ITEM_ADDED: &str = "FurniListAddOrUpdate";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grabbed {
    Offer(usize),
    Preview,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Surface {
    Floor,
    Wall,
    Landscape,
}

impl Surface {
    fn of_class(class: &str) -> Option<Self> {
        match class {
            "floor" => Some(Self::Floor),
            "wallpaper" => Some(Self::Wall),
            "landscape" => Some(Self::Landscape),
            _ => None,
        }
    }

    fn pattern(self, room: &mut RoomView) -> &mut String {
        match self {
            Self::Floor => &mut room.floor_type,
            Self::Wall => &mut room.wall_type,
            Self::Landscape => &mut room.landscape_type,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Pattern {
    surface: Surface,
    shown: String,
    before: String,
}

impl Pattern {
    fn show(room: &mut RoomView, surface: Surface, shown: String) -> Self {
        let before = std::mem::replace(surface.pattern(room), shown.clone());
        Self { surface, shown, before }
    }

    fn restore(self, room: &mut RoomView) {
        let current = self.surface.pattern(room);
        if *current == self.shown {
            *current = self.before;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Progress {
    Asking,
    Bought,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShopWindow {
    Returns,
    Stays,
}

#[derive(Debug, Clone, PartialEq)]
struct PlacedPurchase {
    room_id: i32,
    offer_id: i32,
    type_id: i32,
    wall: bool,
    spot: PurchaseSpot,
    pattern: Option<Pattern>,
    progress: Progress,
    shop: ShopWindow,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Order {
    Place(String),
    Decorate(i32),
    Nothing,
}

impl PlacedPurchase {
    fn delivered<'a>(&self, items: &'a [InventoryItem]) -> Option<&'a InventoryItem> {
        items.iter().find(|item| self.progress == Progress::Bought && item.type_id == self.type_id && item.wall == self.wall)
    }

    fn order(&self, item: i32) -> Order {
        match self.spot {
            PurchaseSpot::Floor { location, direction } => {
                Order::Place(format!("{item} {} {} {}", location.x as i32, location.y as i32, wire_direction(direction)))
            }
            PurchaseSpot::Wall(spot) => Order::Place(format!("{item} {}", spot.to_location_string())),
            PurchaseSpot::Surface if self.pattern.as_ref().is_some_and(|pattern| pattern.shown != pattern.before) => Order::Decorate(item),
            PurchaseSpot::Surface => Order::Nothing,
        }
    }
}

#[derive(Default)]
pub struct ShopDrag {
    session: PlacementSession,
    icon: Option<String>,
    placed: Option<PlacedPurchase>,
}

impl ShopDrag {
    pub fn is_placing(&self) -> bool {
        self.placed.is_some()
    }

    pub fn bought(&mut self) {
        if let Some(placed) = self.placed.as_mut() {
            placed.progress = Progress::Bought;
        }
    }
}

pub fn may_place(ctx: &Ctx) -> bool {
    let state = &*ctx.state;
    let Some(room) = state.room.as_ref() else { return false };
    let guild_room = state.builders_club.guild_room.is_some_and(|(id, guild)| id == room.room_id && guild);
    room.rights.owner || (guild_room && state.controller_level() >= GUILD_MEMBER)
}

fn carried(placing: Option<Placement>) -> Option<i32> {
    match placing {
        Some(Placement::Purchase { offer_id, .. } | Placement::PurchaseSurface(offer_id)) => Some(offer_id),
        _ => None,
    }
}

impl Catalog {
    pub(super) fn carry_purchase(&mut self, ctx: &mut Ctx) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let Some(offer) = self.selected_offer() else { return };
        let Some(product) = main_product(offer) else { return };
        let wall = product.kind == WALL;
        let Some(class) = item_class(&boot.gamedata.furnidata, wall, product.class_id, &product.extra) else { return };
        let surface = Surface::of_class(&class).filter(|_| wall);
        let placement = match surface {
            Some(_) => Placement::PurchaseSurface(offer.id),
            None => Placement::Purchase { offer_id: offer.id, type_id: product.class_id, wall },
        };
        let icon = surface.and_then(|_| Pictures::new(&boot, &ctx.state.assets.aliases).offer(offer).asset().map(str::to_string));
        self.release_purchase(ctx);
        self.shop_drag.icon = icon;
        ctx.state.purchase_class = class;
        ctx.state.placing = Some(placement);
        self.visible = false;
        self.shop_drag.session.begin();
    }

    pub(super) fn purchase_placed(&mut self, ctx: &mut Ctx, spot: PurchaseSpot) {
        let Some(offer_id) = carried(ctx.state.placing.take()) else { return };
        self.shop_drag.session.forget();
        self.in_mode(ctx, CatalogType::Normal, |c, ctx| c.ask_for_placed(ctx, offer_id, spot));
    }

    fn ask_for_placed(&mut self, ctx: &mut Ctx, offer_id: i32, spot: PurchaseSpot) {
        let boot = ctx.state.boot.clone();
        let offer = self.selected_offer().filter(|offer| offer.id == offer_id);
        let product = offer.and_then(main_product);
        let (Some(boot), Some(offer), Some(product), Some(room)) = (boot, offer, product, ctx.state.room.as_mut()) else {
            self.show_shop(ctx);
            return;
        };
        let surface =
            furni_of(&boot.gamedata, offer).filter(|_| spot == PurchaseSpot::Surface).and_then(|kind| Surface::of_class(&kind.classname));
        let placed = PlacedPurchase {
            room_id: room.room_id,
            offer_id,
            type_id: product.class_id,
            wall: product.kind == WALL,
            spot,
            pattern: surface.map(|surface| Pattern::show(room, surface, product.extra.clone())),
            progress: Progress::Asking,
            shop: ShopWindow::Returns,
        };
        self.shop_drag.placed = Some(placed);
        ctx.state.purchase_ghost = Some(PurchaseGhost { class: std::mem::take(&mut ctx.state.purchase_class), spot });
        if self.can_buy() {
            self.close_confirmation(ctx);
            self.buy(ctx, false);
        }
        if self.confirmation.is_none() {
            self.release_purchase(ctx);
        }
    }

    pub(super) fn release_purchase(&mut self, ctx: &mut Ctx) {
        ctx.state.purchase_ghost = None;
        let Some(placed) = self.shop_drag.placed.take() else { return };
        let room = ctx.state.room.as_mut().filter(|room| room.room_id == placed.room_id);
        if let (Some(pattern), Some(room)) = (placed.pattern, room) {
            pattern.restore(room);
        }
        if placed.shop == ShopWindow::Returns {
            self.show_shop(ctx);
        }
    }

    pub(super) fn release_other_purchase(&mut self, ctx: &mut Ctx, offer_id: i32) {
        if self.shop_drag.placed.as_ref().is_some_and(|placed| placed.offer_id != offer_id) {
            self.release_purchase(ctx);
        }
    }

    pub(super) fn cancel_carried_purchase(&mut self, ctx: &mut Ctx) {
        if carried(ctx.state.placing).is_some() {
            ctx.state.placing = None;
        }
        self.shop_drag.session.forget();
        if let Some(placed) = self.shop_drag.placed.as_mut() {
            placed.shop = ShopWindow::Stays;
        }
    }

    pub(super) fn purchase_carry_ended(&mut self, ctx: &mut Ctx) {
        if self.shop_drag.session.finished(carried(ctx.state.placing).is_some()) {
            self.show_shop(ctx);
        }
    }

    fn show_shop(&mut self, ctx: &mut Ctx) {
        self.in_mode(ctx, CatalogType::Normal, |c, ctx| {
            c.visible = true;
            if let Some(view) = c.view.as_ref() {
                ctx.state.ui.activate(view.window.id());
            }
        });
    }

    pub(super) fn purchase_delivered(&mut self, ctx: &mut Ctx, r: &mut Reader) {
        let Some(placed) = self.shop_drag.placed.as_ref().filter(|placed| placed.progress == Progress::Bought) else { return };
        let items = parse_inventory_items(r).unwrap_or_default();
        let Some(item) = placed.delivered(&items) else { return };
        match placed.order(item.id) {
            Order::Place(target) => ctx.send("PlaceObject", |w| {
                w.str(&target);
            }),
            Order::Decorate(id) => ctx.send("RequestRoomPropertySet", |w| {
                w.int(id);
            }),
            Order::Nothing => {}
        }
        self.release_purchase(ctx);
    }

    pub(super) fn draw_carried_surface(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if !matches!(ctx.state.placing, Some(Placement::PurchaseSurface(_))) {
            return;
        }
        let Some(icon) = self.shop_drag.icon.as_deref() else { return };
        let Some(image) = ctx.state.assets.image(icon, || Some(icon.to_string())) else { return };
        let (x, y) = ctx.state.ui.mouse;
        let start = frame.overlay.quads.len();
        frame.overlay.quads.push(centred_image(image, [x as f32, y as f32]));
        ctx.state.ui.float(start..frame.overlay.quads.len());
    }
}

#[cfg(test)]
mod tests {
    use glam::DVec3;
    use room::scene::WallSpot;

    use super::*;

    fn placed(spot: PurchaseSpot, wall: bool) -> PlacedPurchase {
        PlacedPurchase {
            room_id: 1,
            offer_id: 7,
            type_id: 30,
            wall,
            spot,
            pattern: None,
            progress: Progress::Bought,
            shop: ShopWindow::Returns,
        }
    }

    fn item(id: i32, type_id: i32, wall: bool) -> InventoryItem {
        InventoryItem { id, type_id, wall, ..InventoryItem::default() }
    }

    #[test]
    fn only_a_bought_item_of_the_same_type_is_placed() {
        let spot = PurchaseSpot::Floor { location: DVec3::new(4.0, 6.0, 0.5), direction: 90 };
        let mut purchase = placed(spot, false);
        let items = [item(1, 31, false), item(2, 30, true), item(3, 30, false)];
        assert_eq!(purchase.delivered(&items).map(|item| item.id), Some(3));
        assert_eq!(purchase.order(3), Order::Place("3 4 6 2".into()));
        purchase.progress = Progress::Asking;
        assert_eq!(purchase.delivered(&items), None);
    }

    #[test]
    fn wall_items_and_patterns_have_their_own_orders() {
        let spot = WallSpot { wall_x: 2, wall_y: 0, local_x: 5, local_y: 30, right: false };
        assert_eq!(placed(PurchaseSpot::Wall(spot), true).order(9), Order::Place(format!("9 {}", spot.to_location_string())));
        let mut surface = placed(PurchaseSpot::Surface, true);
        assert_eq!(surface.order(9), Order::Nothing);
        surface.pattern = Some(Pattern { surface: Surface::Wall, shown: "301".into(), before: "201".into() });
        assert_eq!(surface.order(9), Order::Decorate(9));
    }
}
