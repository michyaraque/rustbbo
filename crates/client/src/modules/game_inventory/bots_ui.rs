use avatar::compose::{Portrait, Scale};
use render::Quad;

use super::Inventory;
use super::view::{BOT_PREFIX, Category, Phase, Thumb};
use crate::host::{Ctx, Placement};
use crate::imaging::portrait::Faces;
use crate::session::unseen::UnseenCategory;

const GRID: &str = "grid";
const PREVIEW_IMAGE: &str = "preview_image";
const CONTENT: [&str; 2] = ["grid", "preview_container"];
const THUMB_CENTER: [f32; 2] = [20.0, 20.0];
const GRID_PORTRAIT: Portrait = Portrait { scale: Scale::Large, dir: 3, head_only: true };
const PREVIEW_PORTRAIT: Portrait = Portrait { scale: Scale::Large, dir: 4, head_only: false };

#[derive(Debug, Default)]
pub(super) struct BotIcon {
    quads: Vec<Quad>,
    is_whole: bool,
}

pub fn thumb(id: i32) -> String {
    format!("{BOT_PREFIX}{id}")
}

impl Inventory {
    pub(super) fn place_bot(&mut self, ctx: &mut Ctx, id: i32) {
        let Some(bot) = self.bots.get(id).filter(|_| Self::room_owner(ctx)) else { return };
        ctx.state.placing_unit =
            Some(crate::host::PlacingUnit { kind: proto::messages::UnitKind::RentableBot, figure: bot.data.figure.clone(), posture: None });
        ctx.state.placing = Some(Placement::Bot(id));
        self.visible = false;
    }

    pub(super) fn refresh_bots(&mut self, ctx: &Ctx) {
        let phase = self.phase();
        let current = self.current() == Category::Bots;
        let owner = Self::room_owner(ctx);
        let bots = &self.bots;
        let Some(view) = self.view.as_mut() else { return };
        let thumbs: Vec<Thumb> = bots
            .bots
            .iter()
            .map(|b| Thumb { name: thumb(b.data.id), slot: b.slot.clone(), count: None, selected: bots.selected == Some(b.data.id), recyclable: false, unseen: ctx.state.unseen.is_unseen(UnseenCategory::Bot, b.data.id), overlay: None, rent: None })
            .collect();
        view.set_grid(Category::Bots, GRID, &thumbs);
        let bot = bots.selected_bot();
        if let Some(n) = view.tab_node_mut(Category::Bots, "bot_name") {
            n.caption = bot.map(|b| b.data.name.clone()).unwrap_or_default();
        }
        if let Some(n) = view.tab_node_mut(Category::Bots, "bot_description") {
            n.caption = bot.map(|b| b.data.motto.clone()).unwrap_or_default();
        }
        if let Some(button) = view.tab_node_mut(Category::Bots, "place_button") {
            let enabled = bot.is_some() && owner;
            button.state = if enabled { ui::skin::State::Default } else { ui::skin::State::Disabled };
        }
        view.set_content(Category::Bots, &CONTENT, phase == Phase::Content);
        if current {
            view.set_phase(phase);
        }
        view.window.arrange();
    }

    pub(super) fn draw_bot_images(&mut self, ctx: &mut Ctx) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut ctx.state.assets };
        self.bot_icons.retain(|id, _| self.bots.get(*id).is_some());
        let mut visible: Vec<i32> = Vec::new();
        if let Some(view) = self.view.as_ref() {
            view.visible_ids(Category::Bots, GRID, BOT_PREFIX, &mut visible);
        }
        for id in visible {
            let Some(bot) = self.bots.get(id) else { continue };
            let icon = self.bot_icons.entry(id).or_default();
            if icon.is_whole && faces.pin(&mut self.composer, &bot.figure) {
                continue;
            }
            faces.cropped(&mut self.composer, &bot.figure, GRID_PORTRAIT, THUMB_CENTER, &mut icon.quads);
            icon.is_whole = faces.pin(&mut self.composer, &bot.figure);
        }
        self.bot_preview.clear();
        let image = self.view.as_ref().and_then(|v| v.tab_rect(Category::Bots, PREVIEW_IMAGE));
        if let (Some(bot), Some(image)) = (self.bots.selected_bot(), image) {
            let center = [(image.w as f32 / 2.0).floor(), (image.h as f32 / 2.0).floor()];
            faces.cropped(&mut self.composer, &bot.figure, PREVIEW_PORTRAIT, center, &mut self.bot_preview);
        }
    }

    pub(super) fn bot_slots(&self) -> Vec<(&str, &[Quad])> {
        let mut slots: Vec<(&str, &[Quad])> = Vec::new();
        for (id, icon) in &self.bot_icons {
            if let Some(b) = self.bots.get(*id) {
                slots.push((b.slot.as_str(), icon.quads.as_slice()));
            }
        }
        slots.push((PREVIEW_IMAGE, self.bot_preview.as_slice()));
        slots
    }
}
