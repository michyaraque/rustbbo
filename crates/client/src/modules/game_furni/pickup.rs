use assets::gamedata::color_index;
use render::Quad;

use crate::host::{Ctx, Event, Flight, State, ToolbarIcon};
use crate::imaging::furni_image::{FurniImages, IconLook};
use crate::imaging::image_box::extent;

const FIRST_VIRTUAL_ID: i32 = i32::MAX - 65_535 - 16_384;
const STAYS: [&str; 2] = ["post_it", "external_image_wallitem"];

fn is_owned_item(id: i32) -> bool {
    id < FIRST_VIRTUAL_ID
}

fn top_left(quads: &mut [Quad]) {
    if let Some([left, top, ..]) = extent(quads) {
        for quad in quads {
            *quad = quad.translated(-left, -top);
        }
    }
}

fn picked_by_me(state: &State, id: i32, picker_id: i32) -> bool {
    is_owned_item(id) && state.me.as_ref().is_some_and(|me| me.id == picker_id)
}

fn fly(ctx: &mut Ctx, images: &mut FurniImages, class: &str, wrapping: Option<(i32, i32)>, (x, y): (f64, f64)) {
    let Some(boot) = ctx.state.boot.as_ref() else { return };
    let mut image = Vec::new();
    let look = IconLook { class, color: color_index(class), guild: None, wrapping };
    images.icon_of(&mut ctx.state.assets, &boot.gamedata, look, [0.0, 0.0], &mut image);
    top_left(&mut image);
    let (x, y) = ctx.state.screen.on_screen((x, y));
    let from = (x as i32, y as i32);
    ctx.emit(Event::FlyToIcon(Box::new(Flight { icon: ToolbarIcon::Inventory, from, image })));
}

pub fn floor_item(ctx: &mut Ctx, images: &mut FurniImages, id: i32, picker_id: i32) {
    if !picked_by_me(ctx.state, id, picker_id) {
        return;
    }
    let (Some(furni), Some(view)) = (ctx.state.furni.floor.get(&id), ctx.state.room.as_ref()) else { return };
    let Some((x, y, _)) = view.screen(furni.motion.position()) else { return };
    let (class, wrapping) = (furni.class.clone(), furni.visual.gift_wrapping());
    if wrapping.is_some() {
        ctx.state.present_cards.remember(id, &furni.object.data);
    }
    fly(ctx, images, &class, wrapping, (x, y));
}

pub fn wall_item(ctx: &mut Ctx, images: &mut FurniImages, id: i32, picker_id: i32) {
    if !picked_by_me(ctx.state, id, picker_id) {
        return;
    }
    let Some(item) = ctx.state.furni.wall.get(&id).filter(|item| !STAYS.iter().any(|class| item.class.contains(class))) else { return };
    let Some(anchor) = item.anchor else { return };
    let class = item.class.clone();
    fly(ctx, images, &class, None, (anchor.x, anchor.y));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temporary_and_builders_club_furni_never_reach_the_inventory() {
        assert!(is_owned_item(4100));
        assert!(!is_owned_item(i32::MAX));
        assert!(!is_owned_item(i32::MAX - 65_535));
        assert!(!is_owned_item(i32::MAX - 65_536 - 16_383));
        assert!(is_owned_item(i32::MAX - 65_536 - 16_384));
    }
}
