use render::TexRect;
use room::furni::GuildData;

use super::view::{Category, PREVIEW_SLOT};
use super::{FLOOR_ITEM, GRID, ICON_CENTER, Inventory, LANDSCAPE, PHOTO_CLASS, WALL_PAPER};
use crate::host::{Ctx, Event};
use crate::imaging::furni_image::{FurniLook, IconLook};
use crate::imaging::photos::data::{PhotoData, PhotoSource};
use crate::scene::preview::{BadgedSubject, Placement as PreviewPlacement, Subject};

const PREVIEW_PHOTO: i32 = 0;
const PREVIEW_SCALE: i32 = 64;
const ICONS_PER_FRAME: usize = 6;
const DEFAULT_SURFACE: &str = "101";
const PREVIEW_DIRECTION: i32 = 90;

impl Inventory {
    pub(super) fn photo_caption(&self, class: &str) -> Option<String> {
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

    pub(super) fn view_photo(&self, ctx: &mut Ctx) {
        if let Some(item) = self.shown_item() {
            ctx.emit(Event::OpenInventoryPhoto { type_id: item.type_id, data: item.data.state.clone() });
        }
    }

    pub(super) fn draw_images(&mut self, ctx: &mut Ctx) {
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
                let loaded = kind.is_some_and(|kind| ctx.state.assets.pin(assets::gamedata::base_class(&kind.classname)));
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
            let furni = IconLook { class: &kind.classname, color, guild: Some(&guild) };
            self.images.icon_of(&mut ctx.state.assets, gamedata, furni, ICON_CENTER, &mut quads);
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
            let subject = BadgedSubject { subject, badge };
            self.room.paint_badged(&boot, &mut ctx.state.assets, white, (rect.w, rect.h), subject, &mut self.preview);
        }
    }

    pub(super) fn refresh_image_caches(&mut self, ctx: &Ctx) {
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
}
