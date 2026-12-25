use proto::messages::CatalogOffer;
use ui::layout::Node;

use crate::session::activity_points::{CurrencyIcons, SILVER};

const CREDITS: i32 = -1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Price {
    pub credits: i32,
    pub points: i32,
    pub points_type: i32,
}

impl Price {
    pub fn of(offer: &CatalogOffer) -> Self {
        let (points, points_type) = if offer.points == 0 && offer.silver > 0 { (offer.silver, SILVER) } else { (offer.points, offer.points_type) };
        Self { credits: offer.credits, points, points_type }
    }

    pub fn times(self, quantity: i32) -> Self {
        Self { credits: self.credits * quantity, points: self.points * quantity, ..self }
    }

    fn entries(&self) -> Vec<(i32, i32)> {
        let mut entries = Vec::with_capacity(2);
        if self.credits > 0 {
            entries.push((self.credits, CREDITS));
        }
        if self.points > 0 {
            entries.push((self.points, self.points_type));
        }
        if entries.is_empty() {
            entries.push((0, CREDITS));
        }
        entries
    }
}

pub fn fill_price(template: &Node, price: &Price, icons: &CurrencyIcons) -> Node {
    let mut node = template.clone();
    let entries = price.entries();
    for (i, &(amount, kind)) in entries.iter().enumerate() {
        if let Some(text) = node.find_mut(&format!("amount_{i}")) {
            text.caption = if i > 0 { format!("+ {amount}") } else { amount.to_string() };
        }
        if let Some(icon) = node.find_mut(&format!("unit_{i}")) {
            icon.style = icons.style(kind, true);
        }
    }
    let surplus = |name: &str| {
        name.strip_prefix("amount_")
            .or_else(|| name.strip_prefix("unit_"))
            .and_then(|i| i.parse::<usize>().ok())
            .is_some_and(|i| i >= entries.len())
    };
    fn prune(node: &mut Node, surplus: &impl Fn(&str) -> bool) {
        node.children.retain(|c| !surplus(&c.name));
        for c in &mut node.children {
            prune(c, surplus);
        }
    }
    prune(&mut node, &surplus);
    node
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn price_lists_credits_before_points() {
        let price = Price { credits: 3, points: 5, points_type: 0 }.times(2);
        assert_eq!(price.entries(), vec![(6, -1), (10, 0)]);
        assert_eq!(Price { credits: 0, points: 4, points_type: 5 }.entries(), vec![(4, 5)]);
        assert_eq!(Price { credits: 0, points: 0, points_type: 5 }.entries(), vec![(0, CREDITS)], "what is free costs no credits");
    }

    #[test]
    fn an_offer_in_silver_shows_its_silver() {
        let offer = CatalogOffer { silver: 25, ..CatalogOffer::default() };
        assert_eq!(Price::of(&offer).entries(), vec![(25, SILVER)]);
        let both = CatalogOffer { credits: 3, silver: 25, ..CatalogOffer::default() };
        assert_eq!(Price::of(&both).times(2).entries(), vec![(6, CREDITS), (50, SILVER)]);
        let points = CatalogOffer { points: 4, points_type: 5, ..CatalogOffer::default() };
        assert_eq!(Price::of(&points).entries(), vec![(4, 5)]);
    }
}
