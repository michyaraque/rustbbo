use std::cmp::Ordering;

use proto::messages::NftCollection;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Order {
    #[default]
    Claimable,
    Progress,
    Score,
}

impl Order {
    pub fn of(selection: usize) -> Self {
        match selection {
            1 => Self::Progress,
            2 => Self::Score,
            _ => Self::Claimable,
        }
    }
}

fn by_value(mut order: Vec<usize>, value: impl Fn(usize) -> f64) -> Vec<usize> {
    let ranked = |index: usize| value(index) > 0.0;
    order.sort_by(|&a, &b| match (ranked(a), ranked(b)) {
        (true, true) => value(b).total_cmp(&value(a)),
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        (false, false) => Ordering::Equal,
    });
    order
}

pub fn arrange(collections: &[NftCollection], order: Order, now_ms: i64) -> Vec<usize> {
    let all: Vec<usize> = (0..collections.len()).collect();
    match order {
        Order::Progress => by_value(all, |index| collections[index].progress()),
        Order::Score => by_value(all, |index| f64::from(collections[index].score)),
        Order::Claimable => {
            let rank = |index: usize| {
                let collection = &collections[index];
                match () {
                    () if collection.bonus_claimable() => 0,
                    () if collection.bonus.is_some() && !collection.snapshot_passed(now_ms) => 1,
                    () => 2,
                }
            };
            let mut all = all;
            all.sort_by_key(|&index| rank(index));
            all
        }
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::{CollectibleItem, ItemClaim, Prize};

    use super::*;

    fn collection(score: i32, amounts: &[i32], bonus: Option<Prize>, snapshot_ms: i64) -> NftCollection {
        let items = amounts.iter().map(|&amount| CollectibleItem { amount, ..CollectibleItem::default() }).collect();
        NftCollection { items, score, bonus, snapshot_ms, ..NftCollection::default() }
    }

    #[test]
    fn claimable_collections_lead_and_the_rest_keep_their_order() {
        let claimable = Prize { claim: ItemClaim { limit: 1, ..ItemClaim::default() }, ..Prize::default() };
        let waiting = Prize { claim: ItemClaim { limit: 1, status: 1, ..ItemClaim::default() }, ..Prize::default() };
        let collections = [
            collection(0, &[0, 0], None, 0),
            collection(4, &[1, 0], Some(waiting.clone()), 500),
            collection(9, &[1, 1], Some(waiting), 50),
            collection(0, &[0], Some(claimable), 0),
        ];
        assert_eq!(arrange(&collections, Order::Claimable, 100), [3, 1, 0, 2]);
        assert_eq!(arrange(&collections, Order::Score, 100), [2, 1, 0, 3]);
        assert_eq!(arrange(&collections, Order::Progress, 100), [2, 1, 0, 3]);
        assert_eq!((Order::of(0), Order::of(1), Order::of(2)), (Order::Claimable, Order::Progress, Order::Score));
    }
}
