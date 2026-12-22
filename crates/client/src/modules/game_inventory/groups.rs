use ahash::AHashSet;
use proto::messages::InventoryItem;

use super::icons::IconKey;
use super::model::{Group, group};
use super::view::{Category, Phase, icon_slot, thumb_name};
use super::{GRID, Inventory, model, owned, view};
use crate::host::Ctx;
use crate::imaging::furni_image::item_class;

impl Inventory {
    pub(super) fn remove_furni(&mut self, ctx: &mut Ctx, ids: &[i32]) {
        let before = self.items.len();
        self.items.retain(|i| !ids.contains(&i.id));
        if self.items.len() != before {
            self.refresh(ctx);
        }
    }

    pub(super) fn refresh(&mut self, ctx: &mut Ctx) {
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
        let kinds: AHashSet<IconKey> = self.groups.iter().map(|g| IconKey::of(g.first())).collect();
        self.icons.retain(|key| kinds.contains(key));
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

    pub(super) fn phase(&self) -> Phase {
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

    pub(super) fn rebuild_thumbs(&mut self) {
        let phase = self.phase();
        let thumbs: Vec<view::Thumb> = self
            .shown
            .get(self.pages.range())
            .unwrap_or_default()
            .iter()
            .map(|&i| view::Thumb {
                name: thumb_name(i),
                slot: icon_slot(i),
                count: Some(self.unlocked_count(i)),
                selected: i == self.selected,
                recyclable: self.recycler_runs && self.recyclable_count(i) > 0,
                unseen: self.groups[i].unseen,
                overlay: self.groups[i].overlay(),
                rent: self.info.rent_period(&self.groups[i].items),
            })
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

    pub(super) fn describe(&self, ctx: &Ctx) -> Option<(String, String, String, u16)> {
        let group = self.groups.get(self.selected)?;
        let gamedata = &ctx.state.boot.as_ref()?.gamedata;
        let kind = if group.wall { gamedata.furnidata.wall(group.type_id) } else { gamedata.furnidata.floor(group.type_id) }?;
        let (name, description) = match group.names_itself() {
            true => (group.name.as_str(), group.description.as_str()),
            false => (&*kind.name, &*kind.description),
        };
        let class = item_class(&gamedata.furnidata, group.wall, group.type_id, &group.peek().data.state)?;
        let color = assets::gamedata::color_index(&class);
        Some((name.to_string(), description.to_string(), class, color))
    }

    pub(super) fn shown_item(&self) -> Option<&InventoryItem> {
        let group = self.groups.get(self.selected)?;
        self.item_index.and_then(|index| group.items.get(index)).or_else(|| group.items.last())
    }

    pub(super) fn show_next_item(&mut self) {
        let count = self.groups.get(self.selected).map_or(0, |group| group.items.len());
        let next = self.item_index.map_or(0, |index| index + 1);
        self.item_index = next.checked_rem(count);
    }

    pub(super) fn select_group(&mut self, index: usize) {
        if index != self.selected {
            self.item_index = None;
        }
        self.selected = index;
        self.selected_key = self.groups.get(index).map(Group::key);
    }
}
