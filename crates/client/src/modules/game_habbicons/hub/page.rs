use ui::layout::{Node, localize};

use super::super::model::{Entry, SetModel};
use super::targets::{Tab, TileRef};
use super::{BITMAP_SUFFIX, HubView, ITEMLIST, find_list};
use crate::content::localization::Params;
use crate::host::Boot;
use crate::session::activity_points::CurrencyIcons;
use crate::windows::disable_section;

const ITEMGRID: &str = "_ITEMGRID";
const VISIBLE_SLOTS: usize = 20;
const TRAY_BOTTOM_PADDING: i32 = 8;

pub(super) fn rename_bitmap(node: &mut Node, child: &str, name: String) {
    if let Some(bitmap) = node.find_mut(child) {
        bitmap.name = name.into();
    }
}

impl HubView {
    pub(super) fn tile_refs(&self) -> Vec<TileRef> {
        match self.tab {
            Tab::AllSets => (0..self.selected_set().map_or(0, |s| s.habbicons.len())).map(TileRef::Set).collect(),
            _ => self.groups().iter().enumerate().flat_map(|(g, s)| (0..s.habbicons.len()).map(move |i| TileRef::Tray(g, i))).collect(),
        }
    }

    pub(super) fn build_page(
        &mut self,
        boot: &Boot,
        texts: &impl Fn(&str) -> Option<String>,
        lookup: &impl Fn(&str) -> Option<String>,
        animate: bool,
    ) {
        let set = self.selected_set().cloned();
        let root = &mut self.window.root;
        let Some(page) = root.find_mut("set_page_container") else { return };
        page.visible = set.is_some();
        let caption = |page: &mut Node, name: &str, text: String| {
            if let Some(n) = page.find_mut(name) {
                n.caption = text;
            }
        };
        let Some(set) = set else {
            caption(page, "set_title", String::new());
            caption(page, "set_description", String::new());
            caption(page, "set_progress_text", String::new());
            self.page_bar.set_ratio(0.0, false);
            if let Some(n) = page.find_mut("set_progress_bar") {
                self.page_bar.apply(n);
            }
            self.refresh_reward(None, boot, lookup);
            return;
        };
        caption(page, "set_title", set.title.clone());
        caption(page, "set_description", set.description.clone());
        let progress = texts("habbicon_book.set_progress.count")
            .unwrap_or_default()
            .fill_param("collected", &set.completed.to_string())
            .fill_param("total", &set.total.to_string());
        caption(page, "set_progress_text", progress);
        self.page_bar.set_ratio(set.progress(), animate);
        if let Some(n) = page.find_mut("set_progress_bar") {
            self.page_bar.apply(n);
        }
        let mut tiles: Vec<Node> =
            set.habbicons.iter().enumerate().map(|(i, e)| self.tile(&self.templates.tile, TileRef::Set(i), e)).collect();
        for j in 0..VISIBLE_SLOTS.saturating_sub(tiles.len()) {
            let mut empty = self.templates.empty.clone();
            empty.visible = true;
            empty.name = format!("empty_{j}").into();
            tiles.push(empty);
        }
        if let Some(grid) = find_list(&mut self.window.root, "set_grid", ITEMGRID) {
            grid.children = tiles;
        }
        self.refresh_reward(Some(&set), boot, lookup);
    }

    fn tile(&self, template: &Node, tile: TileRef, entry: &Entry) -> Node {
        let mut node = template.clone();
        node.visible = true;
        let name = tile.name();
        rename_bitmap(&mut node, "bitmap", format!("{name}{BITMAP_SUFFIX}"));
        node.name = name.into();
        let show = |node: &mut Node, child: &str, visible: bool| {
            if let Some(n) = node.find_mut(child) {
                n.visible = visible;
            }
        };
        show(&mut node, "favorite_icon", entry.owned && entry.favorite);
        show(&mut node, "claimable_icon", entry.claimable && !entry.owned);
        show(&mut node, "locked_overlay", !entry.owned && !entry.claimable);
        node
    }

    fn refresh_reward(&mut self, set: Option<&SetModel>, boot: &Boot, lookup: &impl Fn(&str) -> Option<String>) {
        let root = &mut self.window.root;
        let reward = set.and_then(|s| s.reward.as_ref().map(|r| (s, r)));
        let Some((set, reward)) = reward else {
            for name in ["reward_panel", "reward_buy_container", "reward_action_button"] {
                if let Some(n) = root.find_mut(name) {
                    n.visible = false;
                }
            }
            if let Some(button) = root.find_mut("reward_action_button") {
                button.caption = localize("${habbicon_reward.claim}", lookup);
                disable_section(button, true);
            }
            return;
        };
        let owned = reward.owned || reward.favorite;
        let claimable = reward.claimable && !owned;
        let buyable = set.can_buy && !reward.owned && !reward.favorite && !reward.claimable;
        let description = if claimable {
            lookup("habbicon_book.reward.claimable").unwrap_or_else(|| "Reward ready to claim.".into())
        } else if owned {
            lookup("habbicon_book.reward.claimed").unwrap_or_else(|| "Reward claimed.".into())
        } else {
            lookup("habbicon_book.reward.locked").unwrap_or_else(|| "Complete this set to unlock the reward.".into())
        };
        let set_text = |root: &mut Node, name: &str, text: String| {
            if let Some(n) = root.find_mut(name) {
                n.caption = text;
            }
        };
        if let Some(n) = root.find_mut("reward_panel") {
            n.visible = true;
        }
        set_text(root, "reward_title", localize("${habbicon_book.reward.title}", lookup));
        set_text(root, "reward_description", description);
        if let Some(button) = root.find_mut("reward_action_button") {
            button.visible = true;
            button.caption = localize(if owned { "${habbicon_reward.claimed}" } else { "${habbicon_reward.claim}" }, lookup);
            disable_section(button, !claimable);
        }
        if let Some(n) = root.find_mut("reward_buy_container") {
            n.visible = buyable;
        }
        if buyable {
            let icons = CurrencyIcons::new(boot.gamedata.clone());
            if let Some(n) = root.find_mut("reward_buy_credits_row") {
                n.visible = set.price_credits > 0 || set.price_activity_points <= 0;
            }
            set_text(root, "reward_buy_price", set.price_credits.max(0).to_string());
            if let Some(n) = root.find_mut("reward_buy_activity_points_row") {
                n.visible = set.price_activity_points > 0;
            }
            set_text(root, "reward_buy_activity_points", set.price_activity_points.max(0).to_string());
            if let Some(icon) = root.find_mut("reward_buy_activity_points_icon") {
                icon.style = icons.style(set.activity_point_type, false);
            }
        }
    }

    pub(super) fn build_tray(&mut self, texts: &impl Fn(&str) -> Option<String>, lookup: &impl Fn(&str) -> Option<String>) {
        let favourites = self.tab == Tab::Favourites;
        let groups = self.groups().to_vec();
        let summary = if groups.is_empty() {
            localize(if favourites { "${habbicon_book.tray.empty.favourited}" } else { "${habbicon_book.tray.empty.owned}" }, lookup)
        } else {
            let key = if favourites { "habbicon_book.tray.favourited.summary" } else { "habbicon_book.tray.owned.summary" };
            let count: usize = groups.iter().map(|g| g.habbicons.len()).sum();
            texts(key).unwrap_or_default().fill_param("count", &count.to_string())
        };
        let title = localize(if favourites { "${habbicon_book.tab.favourited}" } else { "${habbicon_book.tab.owned}" }, lookup);
        let nodes: Vec<Node> = groups
            .iter()
            .enumerate()
            .map(|(g, group)| {
                let mut node = self.templates.group.clone();
                node.visible = true;
                node.name = format!("group_{g}").into();
                if let Some(t) = node.find_mut("tray_group_title") {
                    t.caption = localize(&group.title, lookup);
                }
                if let Some(grid) = node.find_mut("tray_group_grid") {
                    grid.children = group
                        .habbicons
                        .iter()
                        .enumerate()
                        .map(|(i, e)| self.tile(&self.templates.tray_tile, TileRef::Tray(g, i), e))
                        .collect();
                }
                node
            })
            .collect();
        let root = &mut self.window.root;
        if let Some(n) = root.find_mut("tray_title") {
            n.caption = title;
        }
        if let Some(n) = root.find_mut("tray_summary") {
            n.caption = summary;
        }
        if let Some(list) = find_list(root, "tray_group_list", ITEMLIST) {
            list.children = nodes;
            list.scroll = 0;
        }
    }

    pub(super) fn resize_groups(&mut self) {
        let (base_h, base_grid) = self.group_base;
        let Some(list) = find_list(&mut self.window.root, "tray_group_list", ITEMLIST) else { return };
        let mut changed = false;
        for group in &mut list.children {
            let Some(grid) = group.find_mut("tray_group_grid") else { continue };
            grid.rect.h = grid.rect.h.max(base_grid);
            let bottom = grid.rect.y + grid.rect.h + TRAY_BOTTOM_PADDING;
            let height = base_h.max(bottom);
            if group.rect.h != height {
                group.rect.h = height;
                changed = true;
            }
        }
        if changed {
            self.window.arrange();
        }
    }
}
