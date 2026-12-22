use assets::gamedata::{Furnidata, Gamedata, color_index};
use proto::messages::{InventoryItem, StuffData};
use render::TexRect;

use super::icons::Progress;
use super::model::Group;
use super::view::{Category, PREVIEW_SLOT, PreviewSubject};
use super::{FLOOR_ITEM, GRID, Inventory, LANDSCAPE, PHOTO_CLASS, WALL_PAPER};
use crate::host::{Boot, Ctx, Event};
use crate::imaging::badge_display::shown_badge;
use crate::imaging::furni_image::{FurniLook, item_class_name};
use crate::imaging::group_badge;
use crate::imaging::photos::data::{PhotoData, PhotoSource};
use crate::imaging::still::{Outcome, Settled, subject};
use crate::modules::game_furni::present::has_card;
use crate::modules::game_furni::widget::FurniWidget;
use crate::scene::preview::{BadgedSubject, Placement as PreviewPlacement, Subject};

const PREVIEW_PHOTO: i32 = 0;
const PREVIEW_SCALE: i32 = 64;
const ICONS_PER_FRAME: usize = 6;
const DEFAULT_SURFACE: &str = "101";
const PREVIEW_DIRECTION: i32 = 90;

impl Inventory {
    pub(super) fn sync_preview_texts(&mut self, ctx: &Ctx, furnidata: &Furnidata) {
        let Some(group) = self.groups.get(self.selected) else { return };
        let Some(shown) = group.describe(furnidata) else { return };
        let present = match (self.stored_present(ctx, &shown.class), group.items.len()) {
            (None, _) => PreviewSubject::Furni,
            (Some(_), 1) => PreviewSubject::Present,
            (Some(_), _) => PreviewSubject::Presents,
        };
        let photo = self.shown_item().filter(|item| item.wall && shown.class.contains(PHOTO_CLASS));
        if photo.map(|item| item.id) != self.photo_text.as_ref().map(|(id, _)| *id) {
            let caption = |state: &str| PhotoData::parse(state).map(|photo| photo.text("m", None)).unwrap_or_default();
            self.photo_text = photo.map(|item| (item.id, caption(&item.data.state)));
        }
        let Some(view) = self.view.as_mut() else { return };
        match &self.photo_text {
            Some((_, caption)) => view.set_preview(shown.name, caption, PreviewSubject::Photo),
            None => view.set_preview(shown.name, shown.text, present),
        }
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
        let furnidata = ctx.state.boot.as_ref().map(|boot| &boot.gamedata.furnidata);
        let shown = self.groups.get(self.selected).zip(furnidata).and_then(|(group, furnidata)| group.describe(furnidata));
        if let Some(card) = shown.and_then(|shown| self.stored_present(ctx, &shown.class).cloned()) {
            return ctx.emit(Event::OpenInventoryPresent(Box::new(card)));
        }
        if let Some(item) = self.shown_item() {
            ctx.emit(Event::OpenInventoryPhoto { type_id: item.type_id, data: item.data.state.clone() });
        }
    }

    pub(super) fn draw_images(&mut self, ctx: &mut Ctx) {
        if let Some(slot) = self.slots.get(self.selected) {
            group_badge::ensure(ctx, &slot.key.guild().badge);
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        self.load_icons(ctx, &boot.gamedata);
        if self.draw_preview(ctx, &boot).is_none() {
            self.preview.clear();
        }
    }

    fn load_icons(&mut self, ctx: &mut Ctx, gamedata: &Gamedata) {
        let Some(view) = self.view.as_ref() else { return };
        let print = view.window.root.print();
        if self.icons_settled.is_some_and(|(shown, settled)| shown == print && settled.holds(&ctx.state.assets)) {
            return;
        }
        view.visible_thumbs(Category::Furni, GRID, &mut self.visible_thumbs);
        let mut budget = ICONS_PER_FRAME;
        let mut outcome = Outcome::Complete;
        for slot in self.visible_thumbs.iter().filter_map(|&i| self.slots.get(i)) {
            let progress = self.icons.load(ctx, gamedata, &mut self.images, &slot.key);
            outcome = outcome.and(match progress {
                Progress::Kept => Outcome::Complete,
                Progress::Pending => Outcome::Loading,
                Progress::Drawn => Outcome::Composing,
            });
            if progress == Progress::Drawn {
                budget -= 1;
            }
            if budget == 0 {
                break;
            }
        }
        self.icons_settled = Settled::after(outcome, &ctx.state.assets).map(|settled| (print, settled));
    }

    fn draw_preview(&mut self, ctx: &mut Ctx, boot: &Boot) -> Option<()> {
        let furnidata = &boot.gamedata.furnidata;
        let group = self.groups.get(self.selected)?;
        let wall = group.wall;
        let class = item_class_name(furnidata, wall, group.type_id, &group.peek().data.state)?;
        let class = &*class;
        let photo = self.photo_thumbnail(ctx, class);
        let rect = self.view.as_ref()?.window.rect_of(PREVIEW_SLOT)?;
        let group = self.groups.get(self.selected)?;
        let item = group.first();
        let state = &mut *ctx.state;
        let special = matches!(group.category, WALL_PAPER | FLOOR_ITEM | LANDSCAPE);
        let guild = self.slots.get(self.selected).map(|slot| &*slot.key.guild().badge);
        let badge = shown_badge(&mut state.assets, &boot.content.ui, class, &item.data.values).or(photo);
        let badge = badge.or_else(|| guild.and_then(|code| group_badge::image_for(&state.assets, &state.social, code, false)));
        let extra = self.chosen_item(group).extra;
        let room = state.room.as_ref().map(|room| (room.floor_type.as_str(), room.wall_type.as_str()));
        let surfaces = special.then(|| room.unwrap_or((DEFAULT_SURFACE, DEFAULT_SURFACE)));
        let values = (!wall).then_some(&item.data.values);
        let subject = subject(((class, wall, group.category, extra), (&item.data.state, values, badge), (surfaces, rect.w, rect.h)));
        if self.preview.shows(subject, &state.assets) {
            return Some(());
        }
        self.room.set_walls_hidden(!wall && !special);
        match (surfaces, group.category) {
            (Some((_, wall)), FLOOR_ITEM) => self.room.set_surfaces(Some(&item.data.state), Some(wall)),
            (Some((floor, _)), WALL_PAPER) => self.room.set_surfaces(Some(floor), Some(&item.data.state)),
            (Some((floor, wall)), _) => self.room.set_surfaces(Some(floor), Some(wall)),
            (None, _) => self.room.set_surfaces(None, None),
        }
        let (white, canvas) = (state.screen.white, (rect.w, rect.h));
        let quads = self.preview.begin();
        let outcome = if special {
            self.room.paint_room(boot, &mut state.assets, white, canvas, quads)
        } else {
            let placement = if wall { PreviewPlacement::Wall } else { PreviewPlacement::Floor };
            let look = FurniLook { class, state: item.data.state.parse().unwrap_or(0), color: color_index(class) };
            let shown = Subject { look, values, direction: PREVIEW_DIRECTION, placement, extra };
            self.room.paint_badged(boot, &mut state.assets, white, canvas, BadgedSubject { subject: shown, badge }, quads)
        };
        self.preview.finish(subject, outcome, &state.assets);
        Some(())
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
