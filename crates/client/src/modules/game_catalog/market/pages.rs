use proto::messages::{CatalogNode, CatalogPage};

const OFFERS_PAGE: &str = "marketplace_offers";
const SALES_PAGES: [&str; 2] = ["martketplace_my_sales", "marketplace_my_sales"];
pub const PRIVATE_LAYOUT: &str = "marketplace_private";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Received,
    Sent,
}

pub struct PrivatePage {
    pub page_id: i32,
    pub page_name: &'static str,
    pub direction: Direction,
    pub key: &'static str,
    pub title: &'static str,
}

pub const PRIVATE_PAGES: [PrivatePage; 2] = [
    PrivatePage {
        page_id: -2,
        page_name: "marketplace_private_for_me",
        direction: Direction::Received,
        key: "shop.marketplace.private.offers",
        title: "Private for me",
    },
    PrivatePage {
        page_id: -3,
        page_name: "marketplace_my_private_offers",
        direction: Direction::Sent,
        key: "shop.marketplace.my.private.offers",
        title: "My private offers",
    },
];

pub fn private_page(page_id: i32) -> Option<&'static PrivatePage> {
    PRIVATE_PAGES.iter().find(|p| p.page_id == page_id)
}

pub fn private_catalog_page(page_id: i32, catalog_type: &str) -> CatalogPage {
    CatalogPage {
        page_id,
        catalog_type: catalog_type.into(),
        layout: PRIVATE_LAYOUT.into(),
        images: Vec::new(),
        texts: Vec::new(),
        offers: Vec::new(),
        offer_id: -1,
        season_currency_as_credits: false,
        front_page: Vec::new(),
    }
}

pub fn has_layout(page_id: i32) -> bool {
    page_id >= 0 || private_page(page_id).is_some()
}

pub fn is_navigable(node: &CatalogNode) -> bool {
    node.visible && (node.page_id > 0 || private_page(node.page_id).is_some())
}

fn marketplace_parent(node: &mut CatalogNode) -> Option<&mut CatalogNode> {
    if node.visible && node.children.iter().any(|c| c.visible && c.page_name == OFFERS_PAGE) {
        return Some(node);
    }
    node.children.iter_mut().filter(|c| c.visible).find_map(marketplace_parent)
}

pub fn insert_private_pages(root: &mut CatalogNode, text: impl Fn(&str) -> Option<String>) {
    let Some(parent) = marketplace_parent(root) else { return };
    let Some(offers) = parent.children.iter().position(|c| c.visible && c.page_name == OFFERS_PAGE) else { return };
    let sales = parent.children.iter().position(|c| c.visible && SALES_PAGES.contains(&c.page_name.as_str()));
    let at = sales.map_or(offers, |s| s.min(offers));
    let offers_node = parent.children[offers].clone();
    let sales_node = sales.map(|s| parent.children[s].clone());
    let [received, sent] = PRIVATE_PAGES.each_ref().map(|p| CatalogNode {
        visible: true,
        icon: match p.direction {
            Direction::Sent => sales_node.as_ref().map_or(offers_node.icon, |s| s.icon),
            Direction::Received => offers_node.icon,
        },
        page_id: p.page_id,
        page_name: p.page_name.into(),
        localization: text(p.key).unwrap_or_else(|| p.title.to_string()),
        offer_ids: Vec::new(),
        children: Vec::new(),
    });
    let mut kept: Vec<CatalogNode> =
        parent.children.drain(..).enumerate().filter(|(i, _)| *i != offers && Some(*i) != sales).map(|(_, c)| c).collect();
    let inserted = [Some(offers_node), Some(received), sales_node, Some(sent)].into_iter().flatten();
    kept.splice(at..at, inserted);
    parent.children = kept;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(page_id: i32, name: &str, icon: i32, children: Vec<CatalogNode>) -> CatalogNode {
        CatalogNode { visible: true, icon, page_id, page_name: name.into(), localization: name.into(), offer_ids: vec![], children }
    }

    #[test]
    fn private_pages_follow_the_public_market_and_my_sales() {
        let mut root = node(
            -1,
            "root",
            0,
            vec![node(
                -1,
                "shop",
                0,
                vec![
                    node(5, "rares", 1, vec![]),
                    node(40, "marketplace_offers", 7, vec![]),
                    node(41, "marketplace_my_sales", 8, vec![]),
                    node(6, "extra", 2, vec![]),
                ],
            )],
        );
        insert_private_pages(&mut root, |k| (k == "shop.marketplace.private.offers").then(|| "For me".to_string()));
        let names: Vec<(&str, i32, i32, &str)> = root.children[0]
            .children
            .iter()
            .map(|c| (c.page_name.as_str(), c.page_id, c.icon, c.localization.as_str()))
            .collect();
        assert_eq!(
            names,
            vec![
                ("rares", 5, 1, "rares"),
                ("marketplace_offers", 40, 7, "marketplace_offers"),
                ("marketplace_private_for_me", -2, 7, "For me"),
                ("marketplace_my_sales", 41, 8, "marketplace_my_sales"),
                ("marketplace_my_private_offers", -3, 8, "My private offers"),
                ("extra", 6, 2, "extra"),
            ]
        );
        assert!(has_layout(-3) && !has_layout(-4));
    }

    #[test]
    fn without_a_public_market_nothing_is_added() {
        let mut root = node(-1, "root", 0, vec![node(5, "rares", 1, vec![])]);
        insert_private_pages(&mut root, |_| None);
        assert_eq!(root.children.len(), 1);
    }
}
