use proto::messages::CatalogOffer;
use ui::layout::Node;

const CREDITS: i32 = -1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Price {
    pub credits: i32,
    pub points: i32,
    pub points_type: i32,
}

impl Price {
    pub fn of(offer: &CatalogOffer) -> Self {
        Self { credits: offer.credits, points: offer.points, points_type: offer.points_type }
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
        entries
    }
}

pub fn icon_style(kind: i32, big: bool) -> i32 {
    let (large, small) = match kind {
        -1 | 7 => (34, 35),
        0 => (32, 33),
        3 => (36, 37),
        5 => (53, 54),
        1000 => (56, 57),
        1001 => (70, 71),
        _ => (32, 33),
    };
    if big { large } else { small }
}

pub fn fill_price(template: &Node, price: &Price) -> Node {
    let mut node = template.clone();
    let entries = price.entries();
    for (i, &(amount, kind)) in entries.iter().enumerate() {
        if let Some(text) = node.find_mut(&format!("amount_{i}")) {
            text.caption = if i > 0 { format!("+ {amount}") } else { amount.to_string() };
        }
        if let Some(icon) = node.find_mut(&format!("unit_{i}")) {
            icon.style = icon_style(kind, true);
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
    fn icon_styles_follow_the_currency() {
        assert_eq!((icon_style(-1, true), icon_style(-1, false)), (34, 35));
        assert_eq!(icon_style(0, true), 32);
        assert_eq!(icon_style(1000, false), 57);
    }

    #[test]
    fn price_lists_credits_before_points() {
        let price = Price { credits: 3, points: 5, points_type: 0 }.times(2);
        assert_eq!(price.entries(), vec![(6, -1), (10, 0)]);
        assert_eq!(Price { credits: 0, points: 4, points_type: 5 }.entries(), vec![(4, 5)]);
    }
}
