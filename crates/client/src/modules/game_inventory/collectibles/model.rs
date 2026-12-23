use ahash::AHashSet;
use proto::messages::{CollectibleItem, NftAsset};

use crate::collectibles::names::{AVATAR_EFFECT, BADGE, CHAT_STYLE, CLOTHING, FLOOR_ITEM, PET, WALL_ITEM};
use crate::modules::game_inventory::pages::Pages;

pub const KINDS: [i16; 7] = [FLOOR_ITEM, WALL_ITEM, CLOTHING, CHAT_STYLE, BADGE, AVATAR_EFFECT, PET];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Asset {
    id: i64,
    locked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenGroup {
    pub item: CollectibleItem,
    pub name: String,
    assets: Vec<Asset>,
}

impl TokenGroup {
    pub fn free(&self) -> usize {
        self.assets.iter().filter(|asset| !asset.locked).count()
    }

    pub fn offer(&self, count: usize) -> Vec<i64> {
        self.assets.iter().filter(|asset| !asset.locked).take(count).map(|asset| asset.id).collect()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TokenFilter {
    pub text: String,
    pub kind: Option<i16>,
}

impl TokenFilter {
    fn passes(&self, group: &TokenGroup) -> bool {
        self.kind.is_none_or(|kind| kind == group.item.product_type) && group.name.to_lowercase().contains(&self.text.to_lowercase())
    }
}

#[derive(Debug, Default)]
pub struct TokenStock {
    pub loaded: bool,
    requested: bool,
    groups: Vec<TokenGroup>,
    shown: Vec<usize>,
    pub pages: Pages,
    filter: TokenFilter,
    selected: Option<String>,
}

impl TokenStock {
    pub fn request(&mut self) -> bool {
        !std::mem::replace(&mut self.requested, true)
    }

    pub fn was_requested(&self) -> bool {
        self.requested
    }

    pub fn trade_started(&mut self) {
        self.requested = false;
    }

    pub fn trade_completed(&mut self) {
        self.loaded = false;
    }

    pub fn is_empty(&self) -> bool {
        self.groups.is_empty()
    }

    pub fn groups(&self) -> &[TokenGroup] {
        &self.groups
    }

    pub fn page(&self) -> &[usize] {
        self.shown.get(self.pages.range()).unwrap_or_default()
    }

    pub fn receive(&mut self, assets: Vec<NftAsset>, name: impl Fn(&CollectibleItem) -> String) {
        let kept: AHashSet<i64> = assets.iter().map(|asset| asset.asset_id).collect();
        let owned: AHashSet<i64> = self.groups.iter().flat_map(|group| group.assets.iter().map(|asset| asset.id)).collect();
        for NftAsset { asset_id, item } in assets.into_iter().filter(|asset| !owned.contains(&asset.asset_id)) {
            let asset = Asset { id: asset_id, locked: false };
            match self.groups.iter_mut().find(|group| group.item.product_code == item.product_code) {
                Some(group) => group.assets.push(asset),
                None => self.groups.push(TokenGroup { name: name(&item), item, assets: vec![asset] }),
            }
        }
        for group in &mut self.groups {
            group.assets.retain(|asset| kept.contains(&asset.id));
        }
        self.groups.retain(|group| !group.assets.is_empty());
        if self.selected_group().is_none() {
            self.selected = None;
        }
        self.loaded = true;
        self.refilter();
    }

    pub fn set_filter(&mut self, filter: TokenFilter) {
        if self.filter != filter {
            self.pages.rewind();
        }
        self.filter = filter;
        self.refilter();
    }

    fn refilter(&mut self) {
        self.shown = (0..self.groups.len()).filter(|index| self.filter.passes(&self.groups[*index])).collect();
        self.pages.set_total(self.shown.len());
        self.select_first();
    }

    pub fn select_first(&mut self) {
        if self.selected.is_none() {
            self.selected = self.page().first().map(|index| self.groups[*index].item.product_code.clone());
        }
    }

    pub fn lock(&mut self, assets: impl Iterator<Item = i64>) {
        let locked: AHashSet<i64> = assets.collect();
        for asset in self.groups.iter_mut().flat_map(|group| &mut group.assets) {
            asset.locked = locked.contains(&asset.id);
        }
    }

    pub fn select(&mut self, index: usize) -> bool {
        let Some(group) = self.groups.get(index).filter(|group| self.selected.as_ref() != Some(&group.item.product_code)) else {
            return false;
        };
        self.selected = Some(group.item.product_code.clone());
        true
    }

    pub fn is_selected(&self, group: &TokenGroup) -> bool {
        self.selected.as_ref() == Some(&group.item.product_code)
    }

    pub fn selected_group(&self) -> Option<&TokenGroup> {
        self.groups.iter().find(|group| self.is_selected(group))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(asset_id: i64, code: &str, product_type: i16) -> NftAsset {
        NftAsset { asset_id, item: CollectibleItem { product_type, product_code: code.into(), ..CollectibleItem::default() } }
    }

    fn stock(assets: Vec<NftAsset>) -> TokenStock {
        let mut stock = TokenStock::default();
        stock.receive(assets, |item| format!("Demo {}", item.product_code));
        stock
    }

    #[test]
    fn a_new_list_only_changes_what_is_different() {
        let mut stock = stock(vec![asset(1, "lamp", 1), asset(2, "sofa", 1), asset(3, "lamp", 1)]);
        assert_eq!(stock.selected_group().map(|group| group.item.product_code.as_str()), Some("lamp"));
        stock.receive(vec![asset(4, "lamp", 1), asset(5, "bird", 10)], |item| item.product_code.clone());
        assert_eq!(
            stock.groups().iter().map(|group| (group.item.product_code.as_str(), group.free())).collect::<Vec<_>>(),
            [("lamp", 1), ("bird", 1)]
        );
        stock.receive(vec![asset(5, "bird", 10)], |item| item.product_code.clone());
        assert_eq!(stock.selected_group().map(|group| group.item.product_code.as_str()), Some("bird"));
    }

    #[test]
    fn offered_tokens_are_locked() {
        let mut stock = stock(vec![asset(1, "lamp", 1), asset(2, "lamp", 1), asset(3, "lamp", 1)]);
        stock.lock([1].into_iter());
        assert_eq!((stock.groups()[0].free(), stock.groups()[0].offer(1), stock.groups()[0].offer(9)), (2, vec![2], vec![2, 3]));
        stock.lock(std::iter::empty());
        assert_eq!(stock.groups()[0].free(), 3);
    }

    #[test]
    fn tokens_are_filtered_by_name_and_kind() {
        let mut stock = stock(vec![asset(1, "lamp", 1), asset(2, "sofa", 1), asset(3, "lamprey", 10)]);
        stock.set_filter(TokenFilter { text: "LAMP".into(), kind: None });
        assert_eq!(stock.page(), [0, 2]);
        stock.set_filter(TokenFilter { text: "lamp".into(), kind: Some(PET) });
        assert_eq!(stock.page(), [2]);
        assert_eq!(stock.selected_group().map(|group| group.item.product_code.as_str()), Some("lamp"));
    }

    #[test]
    fn tokens_are_asked_for_once_per_trade() {
        let mut stock = TokenStock::default();
        assert!(stock.request() && !stock.request());
        stock.trade_completed();
        assert!(!stock.request());
        stock.trade_started();
        assert!(stock.request());
    }
}
