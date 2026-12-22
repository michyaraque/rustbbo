use std::collections::VecDeque;

use crate::session::owned_furni::FurniKind;

const MAX_MIXED: usize = 10;
const MAX_SHOWN: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    None,
    Secret,
    Public,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stock {
    pub kind: FurniKind,
    items: VecDeque<i32>,
}

impl Stock {
    pub fn new(kind: FurniKind, items: &[i32]) -> Self {
        Self { kind, items: items.iter().copied().collect() }
    }

    pub fn count(&self) -> usize {
        self.items.len()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mixed {
    pub kind: FurniKind,
    pub item: Option<i32>,
    stock: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MixerClick {
    Missing(FurniKind),
    Removed,
    Nothing,
}

#[derive(Debug, Default)]
pub struct Bench {
    mode: Mode,
    stock: Vec<Stock>,
    mixer: Vec<Mixed>,
}

impl Bench {
    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn stock(&self) -> &[Stock] {
        &self.stock
    }

    pub fn mixer(&self) -> &[Mixed] {
        &self.mixer
    }

    pub fn fill(&mut self, stock: Vec<Stock>) {
        for mixed in &mut self.mixer {
            mixed.stock = None;
        }
        self.stock = stock;
    }

    pub fn clear_mixer(&mut self) {
        for mixed in self.mixer.drain(..) {
            give_back(&mut self.stock, mixed);
        }
    }

    pub fn enter(&mut self, mode: Mode) {
        if self.mode != mode {
            self.clear_mixer();
        }
        self.mode = mode;
    }

    pub fn mix_stock(&mut self, index: usize) -> bool {
        if self.mixer.len() >= MAX_MIXED || self.stock.get(index).is_none_or(|stock| stock.items.is_empty()) {
            return false;
        }
        let Some(item) = self.stock[index].items.pop_front() else { return false };
        self.enter(Mode::Secret);
        self.mixer.push(Mixed { kind: self.stock[index].kind, item: Some(item), stock: Some(index) });
        true
    }

    pub fn show_ingredient(&mut self, kind: FurniKind, count: usize, owned: &[i32]) -> bool {
        self.mixer.extend((0..count.min(MAX_SHOWN)).map(|index| Mixed { kind, item: owned.get(index).copied(), stock: None }));
        owned.len() >= count
    }

    pub fn click_mixed(&mut self, index: usize) -> MixerClick {
        let Some(mixed) = self.mixer.get(index) else { return MixerClick::Nothing };
        if mixed.item.is_none() {
            return MixerClick::Missing(mixed.kind);
        }
        if self.mode != Mode::Secret {
            return MixerClick::Nothing;
        }
        let mixed = self.mixer.remove(index);
        give_back(&mut self.stock, mixed);
        MixerClick::Removed
    }

    pub fn mixed_items(&self) -> Vec<i32> {
        self.mixer.iter().map(|mixed| mixed.item.unwrap_or(0)).collect()
    }
}

fn give_back(stock: &mut [Stock], mixed: Mixed) {
    if let (Some(item), Some(stock)) = (mixed.item, mixed.stock.and_then(|index| stock.get_mut(index))) {
        stock.items.push_back(item);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WOOD: FurniKind = FurniKind { type_id: 1, wall: false };
    const NAIL: FurniKind = FurniKind { type_id: 2, wall: true };

    fn bench() -> Bench {
        let mut bench = Bench::default();
        bench.fill(vec![Stock::new(WOOD, &[10, 11]), Stock::new(NAIL, &[])]);
        bench
    }

    #[test]
    fn secret_mixtures_take_and_give_back_the_items_of_the_stock() {
        let mut bench = bench();
        assert!(bench.mix_stock(0) && !bench.mix_stock(1) && !bench.mix_stock(7));
        assert_eq!((bench.mode(), bench.mixed_items(), bench.stock()[0].count()), (Mode::Secret, vec![10], 1));
        assert_eq!(bench.click_mixed(0), MixerClick::Removed);
        assert_eq!((bench.mixer().len(), bench.stock()[0].count()), (0, 2));
        assert!(bench.mix_stock(0));
        assert_eq!(bench.mixed_items(), [11], "a returned item goes to the end");
    }

    #[test]
    fn recipes_mark_the_ingredients_that_are_missing() {
        let mut bench = bench();
        bench.mix_stock(0);
        bench.enter(Mode::Public);
        assert!(bench.mixer().is_empty() && bench.stock()[0].count() == 2);
        assert!(bench.show_ingredient(WOOD, 2, &[10, 11]));
        assert!(!bench.show_ingredient(NAIL, 1, &[]));
        assert_eq!(bench.mixed_items(), [10, 11, 0]);
        assert_eq!(bench.click_mixed(2), MixerClick::Missing(NAIL));
        assert_eq!(bench.click_mixed(0), MixerClick::Nothing);
    }

    #[test]
    fn absurd_counts_never_fill_the_memory() {
        let mut bench = Bench::default();
        assert!(!bench.show_ingredient(WOOD, usize::MAX, &[10]));
        assert_eq!(bench.mixer().len(), MAX_SHOWN);
    }

    #[test]
    fn the_mixer_holds_ten_items() {
        let mut bench = Bench::default();
        bench.fill(vec![Stock::new(WOOD, &(1..=12).collect::<Vec<_>>())]);
        assert_eq!((0..12).filter(|_| bench.mix_stock(0)).count(), MAX_MIXED);
    }

    #[test]
    fn a_new_stock_forgets_the_items_already_mixed() {
        let mut bench = bench();
        bench.mix_stock(0);
        bench.fill(vec![Stock::new(WOOD, &[10, 11])]);
        bench.clear_mixer();
        assert_eq!(bench.stock()[0].count(), 2);
    }
}
