use assets::gamedata::color_index;

use super::confirm::IMAGE_SLOT;
use super::product::{WALL, furni_of, main_product, product_furni};
use super::view::{Preview, TEASER};
use super::{Catalog, FLOOR_PATTERN, LANDSCAPE, PREVIEW_DIRECTION, WALLPAPER, spaces};
use crate::host::{Boot, Ctx};
use crate::imaging::furni_image::{FurniLook, Posed, is_loaded, item_class_name};
use crate::imaging::still::{Outcome, subject};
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
        if self.draw_spaces(ctx, &boot).is_none() {
            self.spaces_image.clear();
        }
        let shown = match self.preview {
            Some(Preview::Surface) => self.draw_surface(ctx, &boot),
            Some(Preview::Item) => self.draw_item(ctx, &boot),
            Some(Preview::Avatar(outfit)) => self.draw_avatar(ctx, &boot, outfit),
            _ => None,
        };
        if shown.is_none() {
            self.canvas.clear();
        }
        if self.draw_teaser(ctx, &boot).is_none() {
            self.trophy_image.clear();
        }
        if self.draw_confirmed_product(ctx, &boot).is_none() {
            self.product_image.clear();
        }
    }

    fn draw_spaces(&mut self, ctx: &mut Ctx, boot: &Boot) -> Option<()> {
        let [wall, floor, landscape] = self.shelf.surface_picks()?;
        let rect = self.view.as_ref()?.window.rect_of(spaces::CANVAS)?;
        let page = self.page.as_ref()?;
        let pattern = |offer: usize| page.offers.get(offer).and_then(main_product).map(|product| product.extra.as_str());
        let surfaces = spaces::Surfaces { floor: pattern(floor)?, wall: pattern(wall)?, landscape: pattern(landscape)? };
        let state = &mut *ctx.state;
        let subject = subject((surfaces, rect.w, rect.h));
        if self.spaces_image.shows(subject, &state.assets) && self.spaces.keeps_landscape(&mut state.compositions) {
            return Some(());
        }
        let images = LandscapeImages { assets: &mut state.assets, compositions: &mut state.compositions };
        let outcome = self.spaces.paint(boot, images, state.screen.white, surfaces, (rect.w, rect.h), self.spaces_image.begin());
        self.spaces_image.finish(subject, outcome, &state.assets);
        Some(())
    }

    fn draw_surface(&mut self, ctx: &mut Ctx, boot: &Boot) -> Option<()> {
        let product = self.selected.and_then(|i| self.page.as_ref()?.offers.get(i)).and_then(main_product)?;
        let kind = product_furni(&boot.gamedata.furnidata, product)?;
        let rect = self.view.as_ref()?.canvas_rect()?;
        let state = &mut *ctx.state;
        let white = state.screen.white;
        let room = state.room.as_ref().map(|room| (room.floor_type.as_str(), room.wall_type.as_str()));
        let (floor, wall) = room.unwrap_or((DEFAULT_SURFACE, DEFAULT_SURFACE));
        let landscape = kind.special_type == LANDSCAPE;
        let subject = subject((Preview::Surface, kind.special_type, &product.extra, floor, wall, rect.w, rect.h));
        if self.canvas.shows(subject, &state.assets) && (!landscape || self.room.keeps_landscape(&mut state.compositions)) {
            return Some(());
        }
        match kind.special_type {
            WALLPAPER => self.room.set_surfaces(Some(floor), Some(&product.extra)),
            FLOOR_PATTERN => self.room.set_surfaces(Some(&product.extra), Some(wall)),
            _ => self.room.set_surfaces(Some(floor), Some(wall)),
        }
        let quads = self.canvas.begin();
        let outcome = if landscape {
            self.room.set_landscape(Some(&product.extra));
            let images = LandscapeImages { assets: &mut state.assets, compositions: &mut state.compositions };
            spaces::paint_view(&mut self.room, boot, images, white, (rect.w, rect.h), quads)
        } else {
            self.room.paint_room(boot, &mut state.assets, white, (rect.w, rect.h), quads)
        };
        self.canvas.finish(subject, outcome, &state.assets);
        Some(())
    }

    fn draw_item(&mut self, ctx: &mut Ctx, boot: &Boot) -> Option<()> {
        let gamedata = &boot.gamedata;
        let product = self.selected.and_then(|i| self.page.as_ref()?.offers.get(i)).and_then(main_product)?;
        let wall = product.kind == WALL;
        let rect = self.view.as_ref()?.canvas_rect()?;
        let values = self.recolor.as_ref().and_then(|recolor| recolor.preview.as_ref()).or_else(|| self.widgets.values());
        let badge = self.widgets.badge(ctx.state);
        let subject = subject((
            (Preview::Item, wall, product.class_id, &product.extra),
            (values, badge, self.direction, self.rotatable),
            (rect.w, rect.h),
        ));
        if self.canvas.shows(subject, &ctx.state.assets) {
            return Some(());
        }
        let class = item_class_name(&gamedata.furnidata, wall, product.class_id, &product.extra)?;
        self.room.set_surfaces(None, None);
        let placement = if wall { Placement::Wall } else { Placement::Floor };
        let shown = Subject { look: plain(&class), values, direction: self.direction, placement, extra: 0 };
        let shown = BadgedSubject { subject: shown, badge };
        let white = ctx.state.screen.white;
        let assets = &mut ctx.state.assets;
        let outcome = self.room.paint_badged(boot, assets, white, (rect.w, rect.h), shown, self.canvas.begin());
        self.canvas.finish(subject, outcome, assets);
        if self.rotatable.is_none() && placement == Placement::Floor {
            let allowed = RoomPreview::allowed_directions(assets, gamedata, &class);
            if !allowed.is_empty() {
                self.rotatable = Some(allowed.len() > 1);
            }
        }
        Some(())
    }

    fn draw_teaser(&mut self, ctx: &mut Ctx, boot: &Boot) -> Option<()> {
        let trophy = self.trophies.is_some().then_some(TROPHY_DIRECTION);
        let song = (self.songs.is_some() && self.preview == Some(Preview::Item)).then_some(PREVIEW_DIRECTION);
        trophy.or(song)?;
        let kind = furni_of(&boot.gamedata, self.selected_offer()?)?;
        let rect = self.view.as_ref()?.window.rect_of(TEASER)?;
        let subject = subject((&*kind.classname, trophy, song, rect.w, rect.h));
        let assets = &mut ctx.state.assets;
        if self.trophy_image.shows(subject, assets) {
            return Some(());
        }
        let center = [(rect.w / 2) as f32, (rect.h / 2) as f32];
        let quads = self.trophy_image.begin();
        for direction in trophy.into_iter().chain(song) {
            self.images.oriented(assets, &boot.gamedata, plain(&kind.classname), direction, center, quads);
        }
        self.trophy_image.finish(subject, Outcome::when_loaded(is_loaded(assets, &kind.classname)), assets);
        Some(())
    }

    fn draw_confirmed_product(&mut self, ctx: &mut Ctx, boot: &Boot) -> Option<()> {
        let confirmation = self.confirmation.as_ref().filter(|c| !c.purchase.class.is_empty())?;
        let rect = confirmation.window.rect_of(IMAGE_SLOT)?;
        let look = FurniLook { class: &confirmation.purchase.class, state: 0, color: confirmation.purchase.color };
        let values = self.widgets.values();
        let badge = values.and_then(|_| self.widgets.badge(ctx.state));
        let subject = subject((look.class, look.color, values, badge, rect.w, rect.h));
        let assets = &mut ctx.state.assets;
        if self.product_image.shows(subject, assets) {
            return Some(());
        }
        let center = [(rect.w / 2) as f32, (rect.h / 2) as f32];
        let quads = self.product_image.begin();
        match values {
            Some(_) => {
                self.images.posed(assets, &boot.gamedata, Posed { look, direction: PREVIEW_DIRECTION, values, badge }, center, quads)
            }
            None => self.images.preview(assets, &boot.gamedata, look, center, quads),
        }
        self.product_image.finish(subject, Outcome::when_loaded(is_loaded(assets, look.class)), assets);
        Some(())
    }
}
