use assets::gamedata::color_index;

use super::confirm::IMAGE_SLOT;
use super::product::{WALL, furni_of, main_product, product_furni};
use super::view::{Preview, TEASER};
use super::{Catalog, FLOOR_PATTERN, LANDSCAPE, PREVIEW_DIRECTION, WALLPAPER, spaces};
use crate::host::{Boot, Ctx};
use crate::imaging::furni_image::{FurniLook, Posed, item_class};
use crate::scene::preview::{BadgedSubject, LandscapeImages, Placement, RoomPreview, Subject};

const TROPHY_DIRECTION: i32 = 2;
const DEFAULT_SURFACE: &str = "101";

fn plain(class: &str) -> FurniLook<'_> {
    FurniLook { class, state: 0, color: color_index(class) }
}

impl Catalog {
    pub(super) fn draw_images(&mut self, ctx: &mut Ctx) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        if self.page.is_none() {
            return;
        }
        let Some(view) = self.view.as_ref() else { return };
        self.drawings.draw(&boot, ctx.state, &view.window);
        self.draw_spaces(ctx, &boot);
        self.canvas.clear();
        match self.preview {
            Some(Preview::Surface) => self.draw_surface(ctx, &boot),
            Some(Preview::Item) => self.draw_item(ctx, &boot),
            _ => {}
        }
        self.trophy_image.clear();
        if self.trophies.is_some() {
            self.draw_teaser(ctx, &boot, TROPHY_DIRECTION);
        }
        if self.songs.is_some() && self.preview == Some(Preview::Item) {
            self.draw_teaser(ctx, &boot, PREVIEW_DIRECTION);
        }
        self.draw_confirmed_product(ctx, &boot);
    }

    fn draw_spaces(&mut self, ctx: &mut Ctx, boot: &Boot) {
        self.spaces_image.clear();
        let Some([wall, floor, landscape]) = self.shelf.surface_picks() else { return };
        let Some(rect) = self.view.as_ref().and_then(|view| view.window.rect_of(spaces::CANVAS)) else { return };
        let Some(page) = self.page.as_ref() else { return };
        let pattern = |offer: usize| page.offers.get(offer).and_then(main_product).map(|product| product.extra.as_str());
        let (Some(floor), Some(wall), Some(landscape)) = (pattern(floor), pattern(wall), pattern(landscape)) else { return };
        let surfaces = spaces::Surfaces { floor, wall, landscape };
        let state = &mut *ctx.state;
        let images = LandscapeImages { assets: &mut state.assets, compositions: &mut state.compositions };
        self.spaces.paint(boot, images, state.screen.white, surfaces, (rect.w, rect.h), &mut self.spaces_image);
    }

    fn draw_surface(&mut self, ctx: &mut Ctx, boot: &Boot) {
        let Some(product) = self.selected.and_then(|i| self.page.as_ref()?.offers.get(i)).and_then(main_product) else { return };
        let Some(kind) = product_furni(&boot.gamedata.furnidata, product) else { return };
        let Some(rect) = self.view.as_ref().and_then(|view| view.canvas_rect()) else { return };
        let state = &mut *ctx.state;
        let white = state.screen.white;
        let room = state.room.as_ref().map(|room| (room.floor_type.as_str(), room.wall_type.as_str()));
        let (floor, wall) = room.unwrap_or((DEFAULT_SURFACE, DEFAULT_SURFACE));
        match kind.special_type {
            WALLPAPER => self.room.set_surfaces(Some(floor), Some(&product.extra)),
            FLOOR_PATTERN => self.room.set_surfaces(Some(&product.extra), Some(wall)),
            _ => self.room.set_surfaces(Some(floor), Some(wall)),
        }
        if kind.special_type == LANDSCAPE {
            self.room.set_landscape(Some(&product.extra));
            let images = LandscapeImages { assets: &mut state.assets, compositions: &mut state.compositions };
            spaces::paint_view(&mut self.room, boot, images, white, (rect.w, rect.h), &mut self.canvas);
        } else {
            self.room.paint_room(boot, &mut state.assets, white, (rect.w, rect.h), &mut self.canvas);
        }
    }

    fn draw_item(&mut self, ctx: &mut Ctx, boot: &Boot) {
        let gamedata = &boot.gamedata;
        let Some(product) = self.selected.and_then(|i| self.page.as_ref()?.offers.get(i)).and_then(main_product) else { return };
        let wall = product.kind == WALL;
        let Some(class) = item_class(&gamedata.furnidata, wall, product.class_id, &product.extra) else { return };
        let Some(rect) = self.view.as_ref().and_then(|view| view.canvas_rect()) else { return };
        self.room.set_surfaces(None, None);
        let placement = if wall { Placement::Wall } else { Placement::Floor };
        let values = self.recolor.as_ref().and_then(|recolor| recolor.preview.as_ref()).or_else(|| self.widgets.values());
        let badge = self.widgets.badge(ctx.state);
        let subject = Subject { look: plain(&class), values, direction: self.direction, placement, extra: 0 };
        let subject = BadgedSubject { subject, badge };
        let white = ctx.state.screen.white;
        self.room.paint_badged(boot, &mut ctx.state.assets, white, (rect.w, rect.h), subject, &mut self.canvas);
        if self.rotatable.is_none() && placement == Placement::Floor {
            let allowed = RoomPreview::allowed_directions(&mut ctx.state.assets, gamedata, &class);
            if !allowed.is_empty() {
                self.rotatable = Some(allowed.len() > 1);
            }
        }
    }

    fn draw_teaser(&mut self, ctx: &mut Ctx, boot: &Boot, direction: i32) {
        let Some(kind) = self.selected_offer().and_then(|offer| furni_of(&boot.gamedata, offer)) else { return };
        let Some(rect) = self.view.as_ref().and_then(|view| view.window.rect_of(TEASER)) else { return };
        let center = [(rect.w / 2) as f32, (rect.h / 2) as f32];
        self.images.oriented(&mut ctx.state.assets, &boot.gamedata, plain(&kind.classname), direction, center, &mut self.trophy_image);
    }

    fn draw_confirmed_product(&mut self, ctx: &mut Ctx, boot: &Boot) {
        self.product_image.clear();
        let Some(confirmation) = self.confirmation.as_ref().filter(|c| !c.purchase.class.is_empty()) else { return };
        let Some(rect) = confirmation.window.rect_of(IMAGE_SLOT) else { return };
        let look = FurniLook { class: &confirmation.purchase.class, state: 0, color: confirmation.purchase.color };
        let center = [(rect.w / 2) as f32, (rect.h / 2) as f32];
        match self.widgets.values() {
            Some(values) => {
                let badge = self.widgets.badge(ctx.state);
                let furni = Posed { look, direction: PREVIEW_DIRECTION, values: Some(values), badge };
                self.images.posed(&mut ctx.state.assets, &boot.gamedata, furni, center, &mut self.product_image);
            }
            None => self.images.preview(&mut ctx.state.assets, &boot.gamedata, look, center, &mut self.product_image),
        }
    }
}
