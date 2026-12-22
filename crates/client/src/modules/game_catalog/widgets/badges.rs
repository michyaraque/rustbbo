use proto::messages::{BadgesFragment, StuffValues};
use ui::layout::Node;
use ui::window::Window;

use super::{BADGE_SEARCH_FIELD, field};
use crate::host::{Ctx, Focus};
use crate::modules::game_catalog::{Catalog, NAME};
use crate::modules::game_inventory::badges_view::badge_url;
use crate::session::badges::{badge_description, badge_name};
use crate::windows::lazy_grid::LazyGrid;

const WIDGET: &str = "userBadgeSelectorWidget";
const GRID: &str = "badgeGrid";
const CELLS: &str = "_ITEMGRID";
const ITEM_VIEW: &str = "badge_grid_item";
const ITEM_PREFIX: &str = "shop_badge_";
const ITEM_BADGE: &str = "badgeWidget";
const ITEM_BACKGROUND: &str = "bg";
const SEARCH: &str = "search_input";
const PLACEHOLDER: &str = "search_placeholder";
const CLEAR: &str = "cancel_search_btn";
const EXCLUDED: &str = "badge.display.excluded.badgeCodes";
const MAX_SEARCH: usize = 40;
const PLAIN: i32 = 2;
const CHOSEN: i32 = 0;

#[derive(Debug, Default)]
pub struct OwnedBadges {
    fragments: Vec<Option<Vec<String>>>,
    codes: Vec<String>,
    requested: bool,
}

impl OwnedBadges {
    pub fn receive(&mut self, fragment: BadgesFragment) -> bool {
        let total = usize::try_from(fragment.total).unwrap_or(0).max(1);
        if self.fragments.len() != total {
            self.fragments = vec![None; total];
        }
        if let Some(slot) = usize::try_from(fragment.index).ok().and_then(|index| self.fragments.get_mut(index)) {
            *slot = Some(fragment.badges.into_iter().map(|badge| badge.code).collect());
        }
        let complete = self.fragments.iter().all(Option::is_some);
        if complete {
            self.codes = std::mem::take(&mut self.fragments).into_iter().flatten().flatten().collect();
        }
        complete
    }

    pub fn add(&mut self, code: String) {
        if !self.codes.contains(&code) {
            self.codes.insert(0, code);
        }
    }
}

struct Entry {
    code: String,
    text: String,
}

pub struct BadgeSelector {
    item: Node,
    entries: Vec<Entry>,
    shown: Vec<usize>,
    grid: LazyGrid,
    search: String,
    selected: Option<String>,
}

impl BadgeSelector {
    pub fn open(ctx: &mut Ctx, page: &mut Node, owned: &mut OwnedBadges) -> Option<Self> {
        page.find(WIDGET)?;
        if owned.codes.is_empty() && !std::mem::replace(&mut owned.requested, true) {
            ctx.send("GetBadges", |_| {});
        }
        let item = ctx.state.instantiate(ITEM_VIEW)?;
        let mut selector =
            Self { item, entries: Vec::new(), shown: Vec::new(), grid: LazyGrid::default(), search: String::new(), selected: None };
        selector.load(ctx, owned);
        Some(selector)
    }

    pub fn selected(&self) -> Option<&str> {
        self.selected.as_deref()
    }

    fn load(&mut self, ctx: &Ctx, owned: &OwnedBadges) {
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let excluded = boot.gamedata.variables.get(EXCLUDED).unwrap_or_default();
        let texts = |key: &str| boot.gamedata.texts.get(key);
        let codes = owned.codes.iter().filter(|code| !excluded.split(',').any(|other| other == code.as_str()));
        self.entries = codes
            .map(|code| Entry {
                text: format!("{code} {} {}", badge_name(texts, code), badge_description(texts, &ctx.state.badge_limits, code)).to_lowercase(),
                code: code.clone(),
            })
            .collect();
        self.filter();
    }

    fn filter(&mut self) {
        let wanted = self.search.to_lowercase();
        self.shown = (0..self.entries.len()).filter(|index| self.entries[*index].text.contains(&wanted)).collect();
        self.grid.set_cells(self.shown.len());
    }

    fn lost_selection(&mut self) -> bool {
        let kept = self.selected.as_ref().is_none_or(|code| self.shown.iter().any(|index| self.entries[*index].code == *code));
        if !kept {
            self.selected = None;
        }
        !kept
    }

    pub fn refresh(&mut self, window: &mut Window) {
        let Some(cells) = window.root.find_mut(GRID).and_then(|grid| grid.find_tag_mut(CELLS)) else { return };
        let Self { item, entries, shown, grid, selected, .. } = self;
        let changed = grid.refresh(cells, (item.rect.w, item.rect.h), |cell| {
            let code = &entries[shown[cell]].code;
            let mut node = item.clone();
            node.name = format!("{ITEM_PREFIX}{cell}").into();
            if let Some(background) = node.find_mut(ITEM_BACKGROUND) {
                background.style = if selected.as_ref() == Some(code) { CHOSEN } else { PLAIN };
            }
            if let Some(badge) = node.find_mut(ITEM_BADGE) {
                badge.kind = "static_bitmap".into();
                badge.vars.insert("asset_uri".into(), badge_url(code).into());
                badge.vars.insert("pivot_point".into(), "center".into());
            }
            node
        });
        if changed {
            window.arrange();
        }
    }
}

fn values(code: &str) -> StuffValues {
    StuffValues::Strings(["0", code, "", ""].map(str::to_owned).into())
}

impl Catalog {
    pub(super) fn show_owned_badges(&mut self, ctx: &Ctx) {
        let Some(badges) = self.widgets.badges.as_mut() else { return };
        badges.load(ctx, &self.widgets.owned);
        if badges.lost_selection() {
            self.choose(ctx, String::new(), Some(values("")));
        }
        self.dirty = true;
    }

    pub(super) fn click_badges(&mut self, ctx: &mut Ctx, path: &[String]) -> bool {
        let Some(badges) = self.widgets.badges.as_mut() else { return false };
        let named = |name: &str| path.iter().any(|part| part == name);
        if named(CLEAR) {
            ctx.state.focus = Some(Focus::new(NAME, BADGE_SEARCH_FIELD, ""));
            return true;
        }
        if named(SEARCH) || named(PLACEHOLDER) {
            ctx.state.focus = Some(Focus::tabbed(NAME, BADGE_SEARCH_FIELD, badges.search.clone()));
            return true;
        }
        let cell = path.iter().find_map(|name| name.strip_prefix(ITEM_PREFIX)?.parse::<usize>().ok());
        let Some(code) = cell.and_then(|cell| badges.shown.get(cell)).map(|index| badges.entries[*index].code.clone()) else {
            return false;
        };
        badges.selected = Some(code.clone());
        badges.grid.invalidate();
        let values = values(&code);
        self.choose(ctx, code, Some(values));
        true
    }

    pub(super) fn observe_badge_search(&mut self, ctx: &mut Ctx) {
        let (Some(badges), Some(view)) = (self.widgets.badges.as_mut(), self.view.as_mut()) else { return };
        let mut typed = field(ctx, BADGE_SEARCH_FIELD);
        if let Some(text) = typed.as_mut().filter(|text| text.chars().count() > MAX_SEARCH) {
            *text = text.chars().take(MAX_SEARCH).collect();
            ctx.state.focus = Some(Focus::new(NAME, BADGE_SEARCH_FIELD, text.clone()));
        }
        let focused = typed.is_some();
        let changed = typed.as_ref().is_some_and(|text| *text != badges.search);
        if let Some(text) = typed.filter(|_| changed) {
            badges.search = text;
            badges.filter();
        }
        if let Some(input) = view.window.node_mut(SEARCH) {
            input.caption.clone_from(&badges.search);
            input.vars.insert("caret".into(), if focused { "true" } else { "false" }.into());
        }
        view.window.show(PLACEHOLDER, badges.search.is_empty());
        view.window.show(CLEAR, !badges.search.is_empty());
        if changed && badges.lost_selection() {
            self.choose(ctx, String::new(), Some(values("")));
        }
    }

    pub(in crate::modules::game_catalog) fn clear_badge_search(&mut self, ctx: &mut Ctx) {
        if self.widgets.badges.as_ref().is_some_and(|badges| !badges.search.is_empty()) {
            ctx.state.focus = Some(Focus::new(NAME, BADGE_SEARCH_FIELD, ""));
        }
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::Badge;

    use super::*;

    fn fragment(total: i32, index: i32, codes: &[&str]) -> BadgesFragment {
        let badges = codes.iter().map(|code| Badge { id: 0, code: (*code).into(), owner_count: 0, rarity: 0 }).collect();
        BadgesFragment { total, index, badges }
    }

    #[test]
    fn badges_wait_for_every_fragment() {
        let mut owned = OwnedBadges::default();
        assert!(!owned.receive(fragment(2, 1, &["B"])));
        assert!(owned.receive(fragment(2, 0, &["A"])));
        assert_eq!(owned.codes, ["A", "B"]);
        owned.add("C".into());
        owned.add("A".into());
        assert_eq!(owned.codes, ["C", "A", "B"]);
    }

    #[test]
    fn a_search_that_hides_the_chosen_badge_drops_it() {
        let entry = |code: &str, text: &str| Entry { code: code.into(), text: text.into() };
        let entries = vec![entry("DEMO1", "demo1 first login"), entry("DEMO2", "demo2 builder")];
        let mut badges = BadgeSelector {
            item: Node::default(),
            entries,
            shown: vec![0, 1],
            grid: LazyGrid::default(),
            search: "BUILD".into(),
            selected: Some("DEMO1".into()),
        };
        badges.filter();
        assert_eq!(badges.shown, [1]);
        assert!(badges.lost_selection() && badges.selected().is_none());
        assert!(!badges.lost_selection());
    }
}
