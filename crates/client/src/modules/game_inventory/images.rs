use proto::messages::{InventoryItem, StuffData};
use render::TexRect;
use room::furni::GuildData;

use super::icons::{IconKey, Progress};
use super::model::Group;
use super::view::{Category, PREVIEW_SLOT};
use super::{FLOOR_ITEM, GRID, Inventory, LANDSCAPE, PHOTO_CLASS, WALL_PAPER};
use crate::host::{Ctx, Event};
use crate::imaging::badge_display::shown_badge;
use crate::imaging::furni_image::FurniLook;
use crate::imaging::photos::data::{PhotoData, PhotoSource};
use crate::modules::game_furni::present::has_card;
use crate::modules::game_furni::widget::FurniWidget;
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

    pub(super) fn stored_present<'a>(&'a self, ctx: &'a Ctx, class: &str) -> Option<&'a StuffData> {
        let group = self.groups.get(self.selected).filter(|group| !group.wall)?;
        let library = &ctx.state.assets.peek(assets::gamedata::base_class(class))?.library;
        let logic = &library.furni.as_ref()?.logic_type;
        if FurniWidget::of_logic(logic) != Some(FurniWidget::Present) {
            return None;
        }
        let item = self.chosen_item(group);
        Some(&item.data).filter(|data| has_card(data)).or_else(|| ctx.state.present_cards.of(item))
    }

    fn chosen_item<'a>(&self, group: &'a Group) -> &'a InventoryItem {
        self.item_index.and_then(|index| group.items.get(index)).unwrap_or_else(|| group.first())
    }

    pub(super) fn view_item(&self, ctx: &mut Ctx) {
        let class = self.describe(ctx).map(|(_, _, class, _)| class);
        if let Some(card) = class.and_then(|class| self.stored_present(ctx, &class).cloned()) {
            return ctx.emit(Event::OpenInventoryPresent(Box::new(card)));
        }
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
            if self.icons.load(ctx, gamedata, &mut self.images, &IconKey::of(group.first())) == Progress::Drawn {
                budget -= 1;
            }
            if budget == 0 {
                break;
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
            let subject = Subject { look, values, direction: PREVIEW_DIRECTION, placement, extra: self.chosen_item(group).extra };
            let badge = shown_badge(&mut ctx.state.assets, &boot.content.ui, &class, &group.first().data.values);
            let guild = selected_guild.as_ref();
            let badge = badge.or(photo).or_else(|| {
                guild.and_then(|guild| crate::imaging::group_badge::image_for(&ctx.state.assets, &ctx.state.social, &guild.badge, false))
            });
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
        self.pet_thumbs.clear();
        self.pet_assets.clear();
        self.bot_icons.clear();
    }
}
