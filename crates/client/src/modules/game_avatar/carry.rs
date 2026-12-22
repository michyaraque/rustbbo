const LAST_CONSUMABLE: u32 = 999;
const EMPTY_HAND: u32 = 999_999_999;
const DELAY_BEFORE_USE_MS: f64 = 5000.0;
const EMPTY_HAND_MS: f64 = 1500.0;
const USE_PERIOD_MS: f64 = 10_000.0;
const USE_MS: f64 = 1000.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CarriedItem {
    pub item: u32,
    since_ms: f64,
    used: bool,
}

impl CarriedItem {
    pub fn received(item: i32, now_ms: f64) -> Option<Self> {
        u32::try_from(item).ok().filter(|&item| item > 0).map(|item| Self { item, since_ms: now_ms, used: false })
    }

    pub fn set_used(&mut self, item: i32) {
        self.used = item > 0;
    }

    pub fn in_use(&self, now_ms: f64) -> bool {
        let held = now_ms - self.since_ms;
        if self.item <= LAST_CONSUMABLE && held > DELAY_BEFORE_USE_MS { held % USE_PERIOD_MS < USE_MS } else { self.used }
    }

    pub fn is_over(&self, now_ms: f64) -> bool {
        self.item >= EMPTY_HAND && now_ms > self.since_ms + EMPTY_HAND_MS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn consumables_are_used_for_a_second_every_ten_after_a_pause() {
        let drink = CarriedItem::received(5, 0.0).unwrap();
        let used: Vec<bool> = [0.0, 500.0, 5500.0, 10_000.0, 10_900.0, 11_000.0, 20_500.0].iter().map(|&t| drink.in_use(t)).collect();
        assert_eq!(used, [false, false, false, true, true, false, true]);
        assert!(!CarriedItem::received(1000, 0.0).unwrap().in_use(10_500.0));
    }

    #[test]
    fn the_server_can_use_the_item_before_the_automatic_turn() {
        let mut item = CarriedItem::received(1000, 0.0).unwrap();
        item.set_used(1);
        assert!(item.in_use(100.0));
        item.set_used(0);
        assert!(!item.in_use(100.0));
    }

    #[test]
    fn an_empty_hand_only_shows_for_a_moment() {
        assert_eq!(CarriedItem::received(0, 0.0), None);
        let empty = CarriedItem::received(999_999_999, 0.0).unwrap();
        assert!(!empty.is_over(1500.0));
        assert!(empty.is_over(1501.0));
        assert!(!CarriedItem::received(5, 0.0).unwrap().is_over(1e9));
    }
}
