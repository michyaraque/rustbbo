use proto::messages::BundleDiscountRuleset;

const DEFAULT_MAX: i32 = 100;
const MIN: i32 = 1;

pub fn discount_items(ruleset: Option<&BundleDiscountRuleset>, quantity: i32) -> i32 {
    let Some(r) = ruleset else { return 0 };
    let threshold = r.threshold_quantities.iter().filter(|&&q| quantity >= q).count() as i32;
    if r.bundle_size <= 0 {
        return threshold;
    }
    let bundles = quantity / r.bundle_size;
    let basic = bundles * r.bundle_discount_size;
    let mut bonus = 0;
    if bundles >= r.bonus_threshold {
        if quantity % r.bundle_size == r.bundle_size - 1 {
            bonus += 1;
        }
        bonus += bundles - r.bonus_threshold;
    }
    basic + bonus + threshold
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quantity {
    pub value: i32,
    max: i32,
}

impl Default for Quantity {
    fn default() -> Self {
        Self { value: MIN, max: DEFAULT_MAX }
    }
}

impl Quantity {
    pub fn reset(&mut self, ruleset: Option<&BundleDiscountRuleset>) {
        self.value = MIN;
        if let Some(r) = ruleset {
            self.max = r.max_purchase_size;
        }
    }

    pub fn set(&mut self, value: i32) {
        self.value = value.max(MIN).min(self.max);
    }

    pub fn typed(&mut self, text: &str) -> bool {
        match text.parse::<i32>() {
            Ok(value) => {
                self.set(value);
                true
            }
            Err(_) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ruleset() -> BundleDiscountRuleset {
        BundleDiscountRuleset {
            max_purchase_size: 100,
            bundle_size: 6,
            bundle_discount_size: 1,
            bonus_threshold: 2,
            threshold_quantities: vec![40, 99],
        }
    }

    #[test]
    fn discounts_follow_the_ruleset() {
        let r = ruleset();
        assert_eq!(discount_items(Some(&r), 5), 0);
        assert_eq!(discount_items(Some(&r), 6), 1);
        assert_eq!(discount_items(Some(&r), 12), 2);
        assert_eq!(discount_items(Some(&r), 17), 3);
        assert_eq!(discount_items(Some(&r), 18), 4);
        assert_eq!(discount_items(Some(&r), 40), 6 + 4 + 1);
        assert_eq!(discount_items(None, 50), 0);
    }

    #[test]
    fn quantity_is_clamped_to_the_ruleset() {
        let mut q = Quantity::default();
        q.set(500);
        assert_eq!(q.value, 100);
        q.reset(Some(&BundleDiscountRuleset { max_purchase_size: 20, ..ruleset() }));
        assert_eq!(q.value, 1);
        assert!(q.typed("25"));
        assert_eq!(q.value, 20);
        assert!(q.typed("0"));
        assert_eq!(q.value, 1);
        assert!(!q.typed(""));
    }
}
