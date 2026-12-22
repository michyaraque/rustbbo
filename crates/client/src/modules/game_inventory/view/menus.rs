use std::hash::{BuildHasher, RandomState};

use ui::layout::Node;

use super::category::{Category, Menu};
use super::{CLEAR_FILTER, CONTENT, FILTER_INPUT, InventoryView};

const ROW_END: i32 = 465;
const GAP: i32 = 4;
const LEAST_SEARCH: i32 = 64;
const SEARCH_BOX: &str = "options_container";
const TITLE: &str = "_DROPLIST_TITLETEXT";

#[derive(Debug, Default)]
pub(super) struct MenuRow {
    fitted: Option<(Category, u64)>,
    natural: Vec<(Category, Natural)>,
    hasher: RandomState,
}

#[derive(Debug, Clone, Default)]
struct Natural {
    left: i32,
    widths: Vec<i32>,
}

fn shares(natural: &[i32], needed: &[i32], room: i32) -> Vec<i32> {
    let gaps = GAP * natural.len().saturating_sub(1) as i32;
    let roomy: Vec<i32> = natural.iter().zip(needed).map(|(natural, needed)| *natural.max(needed)).collect();
    if roomy.iter().sum::<i32>() + gaps <= room {
        return roomy;
    }
    let mut widths = needed.to_vec();
    let excess = (widths.iter().sum::<i32>() + gaps - room).max(0);
    if let Some(last) = widths.last_mut() {
        *last -= excess;
    }
    widths
}

fn widen_search(search: &mut Node, change: i32) {
    search.rect.w += change;
    if let Some(input) = search.find_mut(FILTER_INPUT) {
        input.width_limits.0 = input.width_limits.0.min(input.rect.w + change);
        input.rect.w += change;
    }
    if let Some(clear) = search.find_mut(CLEAR_FILTER) {
        clear.rect.x += change;
    }
}

impl InventoryView {
    pub fn fit_menus(&mut self, category: Category, fonts: u64, mut fitting: impl FnMut(&Node) -> i32) {
        let menus: Vec<Menu> = Menu::ALL.into_iter().filter(|menu| menu.category() == category && category != Category::Rooms).collect();
        let captions = menus.iter().map(|menu| self.menu(*menu).and_then(|menu| menu.find(TITLE)).map(|title| title.caption.as_str()));
        let shown = self.row.hasher.hash_one((fonts, captions.collect::<Vec<_>>()));
        if self.row.fitted == Some((category, shown)) {
            return;
        }
        let mut row: Vec<(i32, Menu)> = menus.into_iter().filter_map(|menu| Some((self.menu(menu)?.rect.x, menu))).collect();
        row.sort_unstable_by_key(|(x, _)| *x);
        let natural = self.natural(category, &row);
        let needed: Vec<i32> = row
            .iter()
            .filter_map(|(_, menu)| {
                let menu = self.menu(*menu)?;
                let title = menu.find(TITLE)?;
                Some(menu.rect.w - title.rect.w + fitting(title))
            })
            .collect();
        self.row.fitted = Some((category, shown));
        let Some(search) = self.search_box(category).map(|search| search.rect) else { return };
        if needed.len() != row.len() || row.is_empty() {
            return;
        }
        let widths = shares(&natural.widths, &needed, ROW_END - search.x - LEAST_SEARCH - GAP);
        let total = widths.iter().sum::<i32>() + GAP * (widths.len() as i32 - 1);
        let mut x = (ROW_END - total).min(natural.left);
        let change = x - GAP - (search.x + search.w);
        if let Some(search) = self.search_box(category) {
            widen_search(search, change);
        }
        for ((_, menu), width) in row.into_iter().zip(widths) {
            if let Some(node) = self.window.node_at_mut(&menu.path()) {
                let height = node.rect.h;
                node.resize(width, height);
                node.rect.x = x;
                ui::dropmenu::fit_title(node);
            }
            x += width + GAP;
        }
        self.window.arrange();
    }

    fn natural(&mut self, category: Category, row: &[(i32, Menu)]) -> Natural {
        if let Some((_, natural)) = self.row.natural.iter().find(|(known, _)| *known == category) {
            return natural.clone();
        }
        let widths = row.iter().filter_map(|(_, menu)| Some(self.menu(*menu)?.rect.w)).collect();
        let natural = Natural { left: row.first().map_or(0, |(x, _)| *x), widths };
        self.row.natural.push((category, natural.clone()));
        natural
    }

    fn search_box(&mut self, category: Category) -> Option<&mut Node> {
        let options = self.window.node_at_mut(&[CONTENT, category.name(), SEARCH_BOX])?;
        options.children.iter_mut().find(|child| child.find(FILTER_INPUT).is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menus_keep_their_width_until_a_text_needs_more() {
        assert_eq!(shares(&[102, 112, 93], &[80, 110, 90], 400), [102, 112, 93]);
        assert_eq!(shares(&[102, 112, 93], &[122, 110, 142], 390), [122, 112, 142]);
        assert_eq!(shares(&[102, 112, 93], &[122, 110, 142], 383), [122, 110, 142]);
        assert_eq!(shares(&[119, 119], &[90, 140], 390), [119, 140]);
    }

    #[test]
    fn only_the_last_menu_gives_way_when_nothing_else_fits() {
        assert_eq!(shares(&[102, 112, 93], &[122, 142, 142], 390), [122, 142, 118]);
    }
}
