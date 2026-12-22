use proto::messages::InventoryItem;
use room::furni::gift;

use super::view::{Category, InventoryView, thumb_name};
use super::{FLOOR_ITEM, Inventory, LANDSCAPE, WALL_PAPER, bots_ui, pets_ui, rent};
use crate::host::{Ctx, Frame, Placement};
use crate::imaging::furni_image::{IconLook, item_class};

pub(super) fn carry(ctx: &mut Ctx, item: &InventoryItem) {
    let Some(boot) = ctx.state.boot.as_ref() else { return };
    let Some(class) = item_class(&boot.gamedata.furnidata, item.wall, item.type_id, &item.data.state) else { return };
    ctx.state.placing_class = class;
    ctx.state.placing = Some(Placement::Inventory { item: item.id, type_id: item.type_id, wall: item.wall, extra: item.extra });
}

impl Inventory {
    pub(super) fn place(&mut self, ctx: &mut Ctx) {
        self.request_placement(ctx, false, true);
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
        carry(ctx, item);
        self.placement.begin();
        self.single_placement = false;
        self.visible = self.recycler_runs;
        true
    }

    pub(super) fn placed(&mut self, ctx: &mut Ctx) {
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

    pub(super) fn placement_ended(&mut self, ctx: &Ctx) {
        if self.placement.finished(matches!(ctx.state.placing, Some(Placement::Inventory { .. }))) {
            self.visible = true;
        }
    }

    pub(super) fn drag_out(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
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

    pub(super) fn draw_mover(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.mover.clear();
        let Some(crate::host::Insert { wall, extra, .. }) = ctx.state.placing.and_then(Placement::insert) else { return };
        let Some(boot) = ctx.state.boot.clone() else { return };
        let gamedata = &boot.gamedata;
        let valid = if wall { ctx.state.hover_wall.is_some() } else { crate::scene::placement::floor_ghost(ctx.state).is_some() };
        let (Some(class), false) = (crate::scene::placement::insert_class(ctx.state).map(str::to_string), valid) else { return };
        let (mx, my) = ctx.state.ui.mouse;
        let color = assets::gamedata::color_index(&class);
        let look = IconLook { class: &class, color, guild: None, wrapping: Some(gift::wrapping(extra)) };
        self.images.icon_of(&mut ctx.state.assets, gamedata, look, [mx as f32, my as f32], &mut self.mover);
        let start = frame.overlay.quads.len();
        frame.overlay.quads.extend_from_slice(&self.mover);
        ctx.state.ui.float(start..frame.overlay.quads.len());
    }

    pub(super) fn place_on_wall(&mut self, ctx: &mut Ctx, x: f32, y: f32) {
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

    pub(super) fn place_on_tile(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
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
}
