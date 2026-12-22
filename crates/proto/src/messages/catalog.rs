use crate::wire::{Reader, WireResult, Writer};

const BADGE: &str = "b";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogNode {
    pub visible: bool,
    pub icon: i32,
    pub page_id: i32,
    pub page_name: String,
    pub localization: String,
    pub offer_ids: Vec<i32>,
    pub children: Vec<CatalogNode>,
}

impl CatalogNode {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (visible, icon, page_id, page_name, localization) = (r.bool()?, r.int()?, r.int()?, r.string()?, r.string()?);
        let offer_ids = (0..r.int()?.max(0)).map(|_| r.int()).collect::<WireResult<_>>()?;
        let children = (0..r.int()?.max(0)).map(|_| CatalogNode::parse(r)).collect::<WireResult<_>>()?;
        Ok(Self { visible, icon, page_id, page_name, localization, offer_ids, children })
    }

    pub fn write(&self, w: &mut Writer) {
        w.bool(self.visible).int(self.icon).int(self.page_id).str(&self.page_name).str(&self.localization);
        w.int(self.offer_ids.len() as i32);
        for id in &self.offer_ids {
            w.int(*id);
        }
        w.int(self.children.len() as i32);
        for child in &self.children {
            child.write(w);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogIndex {
    pub root: CatalogNode,
    pub new_additions: bool,
    pub catalog_type: String,
}

pub fn parse_catalog_index(r: &mut Reader) -> WireResult<CatalogIndex> {
    Ok(CatalogIndex { root: CatalogNode::parse(r)?, new_additions: r.bool()?, catalog_type: r.string()? })
}

impl CatalogIndex {
    pub fn write(&self, w: &mut Writer) {
        self.root.write(w);
        w.bool(self.new_additions).str(&self.catalog_type);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LimitedEdition {
    pub series_size: i32,
    pub items_left: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CatalogProduct {
    pub kind: String,
    pub class_id: i32,
    pub extra: String,
    pub count: i32,
    pub limited: Option<LimitedEdition>,
}

impl CatalogProduct {
    pub(crate) fn parse(r: &mut Reader) -> WireResult<Self> {
        let kind = r.string()?;
        if kind == BADGE {
            return Ok(Self { kind, class_id: 0, extra: r.string()?, count: 1, limited: None });
        }
        let (class_id, extra, count) = (r.int()?, r.string()?, r.int()?);
        let limited = if r.bool()? { Some(LimitedEdition { series_size: r.int()?, items_left: r.int()? }) } else { None };
        Ok(Self { kind, class_id, extra, count, limited })
    }

    pub(crate) fn write(&self, w: &mut Writer) {
        w.str(&self.kind);
        if self.kind == BADGE {
            w.str(&self.extra);
            return;
        }
        w.int(self.class_id).str(&self.extra).int(self.count).bool(self.limited.is_some());
        if let Some(l) = &self.limited {
            w.int(l.series_size).int(l.items_left);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CatalogOffer {
    pub id: i32,
    pub localization: String,
    pub rent: bool,
    pub credits: i32,
    pub points: i32,
    pub points_type: i32,
    pub silver: i32,
    pub giftable: bool,
    pub products: Vec<CatalogProduct>,
    pub club_level: i32,
    pub bundle_allowed: bool,
    pub preview_image: String,
}

impl CatalogOffer {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (id, localization, rent) = (r.int()?, r.string()?, r.bool()?);
        let (credits, points, points_type, silver, giftable) = (r.int()?, r.int()?, r.int()?, r.int()?, r.bool()?);
        let products = (0..r.int()?.max(0)).map(|_| CatalogProduct::parse(r)).collect::<WireResult<_>>()?;
        let (club_level, bundle_allowed) = (r.int()?, r.bool()?);
        r.bool()?;
        let preview_image = r.string()?;
        Ok(Self {
            id,
            localization,
            rent,
            credits,
            points,
            points_type,
            silver,
            giftable,
            products,
            club_level,
            bundle_allowed,
            preview_image,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.id).str(&self.localization).bool(self.rent);
        w.int(self.credits).int(self.points).int(self.points_type).int(self.silver).bool(self.giftable);
        w.int(self.products.len() as i32);
        for p in &self.products {
            p.write(w);
        }
        w.int(self.club_level).bool(self.bundle_allowed).bool(false).str(&self.preview_image);
    }

    pub fn write_purchased(&self, w: &mut Writer) {
        w.int(self.id).str(&self.localization).bool(self.rent);
        w.int(self.credits).int(self.points).int(self.points_type).bool(self.giftable);
        w.int(self.products.len() as i32);
        for p in &self.products {
            p.write(w);
        }
        w.int(self.club_level).bool(self.bundle_allowed);
    }
}

pub fn parse_purchased_offer(r: &mut Reader) -> WireResult<CatalogOffer> {
    let (id, localization, rent) = (r.int()?, r.string()?, r.bool()?);
    let (credits, points, points_type, giftable) = (r.int()?, r.int()?, r.int()?, r.bool()?);
    let products = (0..r.int()?.max(0)).map(|_| CatalogProduct::parse(r)).collect::<WireResult<_>>()?;
    let (club_level, bundle_allowed) = (r.int()?, r.bool()?);
    Ok(CatalogOffer {
        id,
        localization,
        rent,
        credits,
        points,
        points_type,
        silver: 0,
        giftable,
        products,
        club_level,
        bundle_allowed,
        preview_image: String::new(),
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrontPageTarget {
    Page(String),
    Offer(i32),
    Product(String),
    Unknown(i32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrontPageItem {
    pub position: i32,
    pub name: String,
    pub image: String,
    pub target: FrontPageTarget,
    pub expires_in: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogPage {
    pub page_id: i32,
    pub catalog_type: String,
    pub layout: String,
    pub images: Vec<String>,
    pub texts: Vec<String>,
    pub offers: Vec<CatalogOffer>,
    pub offer_id: i32,
    pub season_currency_as_credits: bool,
    pub front_page: Vec<FrontPageItem>,
}

fn strings(r: &mut Reader) -> WireResult<Vec<String>> {
    (0..r.int()?.max(0)).map(|_| r.string()).collect()
}

pub fn parse_catalog_page(r: &mut Reader) -> WireResult<CatalogPage> {
    let (page_id, catalog_type, layout) = (r.int()?, r.string()?, r.string()?);
    let (images, texts) = (strings(r)?, strings(r)?);
    let offers = (0..r.int()?.max(0)).map(|_| CatalogOffer::parse(r)).collect::<WireResult<_>>()?;
    let (offer_id, season_currency_as_credits) = (r.int()?, r.bool()?);
    let mut front_page = Vec::new();
    if r.remaining() > 0 {
        for _ in 0..r.int()?.max(0) {
            let (position, name, image, kind) = (r.int()?, r.string()?, r.string()?, r.int()?);
            let target = match kind {
                0 => FrontPageTarget::Page(r.string()?),
                1 => FrontPageTarget::Offer(r.int()?),
                2 => FrontPageTarget::Product(r.string()?),
                other => FrontPageTarget::Unknown(other),
            };
            front_page.push(FrontPageItem { position, name, image, target, expires_in: r.int()? });
        }
    }
    Ok(CatalogPage { page_id, catalog_type, layout, images, texts, offers, offer_id, season_currency_as_credits, front_page })
}

impl CatalogPage {
    pub fn write(&self, w: &mut Writer) {
        w.int(self.page_id).str(&self.catalog_type).str(&self.layout);
        for list in [&self.images, &self.texts] {
            w.int(list.len() as i32);
            for s in list {
                w.str(s);
            }
        }
        w.int(self.offers.len() as i32);
        for o in &self.offers {
            o.write(w);
        }
        w.int(self.offer_id).bool(self.season_currency_as_credits).int(self.front_page.len() as i32);
        for item in &self.front_page {
            w.int(item.position).str(&item.name).str(&item.image);
            match &item.target {
                FrontPageTarget::Page(name) => w.int(0).str(name),
                FrontPageTarget::Offer(id) => w.int(1).int(*id),
                FrontPageTarget::Product(code) => w.int(2).str(code),
                FrontPageTarget::Unknown(kind) => w.int(*kind),
            };
            w.int(item.expires_in);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotEnoughBalance {
    pub credits: bool,
    pub points: bool,
    pub points_type: Option<i32>,
}

impl NotEnoughBalance {
    pub fn write(&self, w: &mut Writer) {
        w.bool(self.credits).bool(self.points);
        if let Some(kind) = self.points_type {
            w.int(kind);
        }
    }
}

pub fn parse_not_enough_balance(r: &mut Reader) -> WireResult<NotEnoughBalance> {
    let (credits, points) = (r.bool()?, r.bool()?);
    let points_type = if r.remaining() > 0 { Some(r.int()?) } else { None };
    Ok(NotEnoughBalance { credits, points, points_type })
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CatalogPublished {
    pub refresh_now: bool,
    pub furnidata_hash: String,
}

impl CatalogPublished {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let refresh_now = r.bool()?;
        let furnidata_hash = if r.remaining() > 0 { r.string()? } else { String::new() };
        Ok(Self { refresh_now, furnidata_hash })
    }

    pub fn write(&self, w: &mut Writer) {
        w.bool(self.refresh_now).str(&self.furnidata_hash);
    }
}

fn ints(r: &mut Reader) -> WireResult<Vec<i32>> {
    (0..r.int()?.max(0)).map(|_| r.int()).collect()
}

fn write_ints(w: &mut Writer, values: &[i32]) {
    w.int(values.len() as i32);
    for v in values {
        w.int(*v);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BundleDiscountRuleset {
    pub max_purchase_size: i32,
    pub bundle_size: i32,
    pub bundle_discount_size: i32,
    pub bonus_threshold: i32,
    pub threshold_quantities: Vec<i32>,
}

impl BundleDiscountRuleset {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (max_purchase_size, bundle_size, bundle_discount_size, bonus_threshold) = (r.int()?, r.int()?, r.int()?, r.int()?);
        Ok(Self { max_purchase_size, bundle_size, bundle_discount_size, bonus_threshold, threshold_quantities: ints(r)? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.max_purchase_size).int(self.bundle_size).int(self.bundle_discount_size).int(self.bonus_threshold);
        write_ints(w, &self.threshold_quantities);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GiftWrappingConfiguration {
    pub enabled: bool,
    pub price: i32,
    pub stuff_types: Vec<i32>,
    pub box_types: Vec<i32>,
    pub ribbon_types: Vec<i32>,
    pub default_stuff_types: Vec<i32>,
}

impl GiftWrappingConfiguration {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (enabled, price) = (r.bool()?, r.int()?);
        Ok(Self { enabled, price, stuff_types: ints(r)?, box_types: ints(r)?, ribbon_types: ints(r)?, default_stuff_types: ints(r)? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.bool(self.enabled).int(self.price);
        for list in [&self.stuff_types, &self.box_types, &self.ribbon_types, &self.default_stuff_types] {
            write_ints(w, list);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GiftPurchase {
    pub page_id: i32,
    pub offer_id: i32,
    pub extra: String,
    pub receiver: String,
    pub message: String,
    pub stuff_type: i32,
    pub box_type: i32,
    pub ribbon_type: i32,
    pub show_purchaser: bool,
}

impl GiftPurchase {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (page_id, offer_id, extra, receiver, message) = (r.int()?, r.int()?, r.string()?, r.string()?, r.string()?);
        let (stuff_type, box_type, ribbon_type, show_purchaser) = (r.int()?, r.int()?, r.int()?, r.bool()?);
        Ok(Self { page_id, offer_id, extra, receiver, message, stuff_type, box_type, ribbon_type, show_purchaser })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.page_id).int(self.offer_id).str(&self.extra).str(&self.receiver).str(&self.message);
        w.int(self.stuff_type).int(self.box_type).int(self.ribbon_type).bool(self.show_purchaser);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        f(&mut w);
        w.finish();
        out[6..].to_vec()
    }

    #[test]
    fn the_published_catalogue_may_come_without_a_furnidata_hash() {
        let published = CatalogPublished { refresh_now: true, furnidata_hash: "abc".into() };
        assert_eq!(CatalogPublished::parse(&mut Reader::new(&body(|w| published.write(w)))), Ok(published));
        let short = body(|w| {
            w.bool(false);
        });
        assert_eq!(CatalogPublished::parse(&mut Reader::new(&short)), Ok(CatalogPublished::default()));
    }

    #[test]
    fn bundle_ruleset_round_trips() {
        let ruleset = BundleDiscountRuleset {
            max_purchase_size: 100,
            bundle_size: 6,
            bundle_discount_size: 1,
            bonus_threshold: 2,
            threshold_quantities: vec![40, 99],
        };
        let data = body(|w| ruleset.write(w));
        assert_eq!(BundleDiscountRuleset::parse(&mut Reader::new(&data)).unwrap(), ruleset);
    }

    #[test]
    fn gift_wrapping_round_trips() {
        let config = GiftWrappingConfiguration {
            enabled: true,
            price: 1,
            stuff_types: vec![3372, 3373],
            box_types: vec![0, 1, 2],
            ribbon_types: vec![0, 1],
            default_stuff_types: vec![187],
        };
        let data = body(|w| config.write(w));
        assert_eq!(GiftWrappingConfiguration::parse(&mut Reader::new(&data)).unwrap(), config);
    }

    #[test]
    fn gift_purchase_round_trips() {
        let gift = GiftPurchase {
            page_id: 4,
            offer_id: 9,
            extra: String::new(),
            receiver: "someone".into(),
            message: "hi".into(),
            stuff_type: 3372,
            box_type: 2,
            ribbon_type: 1,
            show_purchaser: true,
        };
        let data = body(|w| gift.write(w));
        assert_eq!(GiftPurchase::parse(&mut Reader::new(&data)).unwrap(), gift);
    }
}
