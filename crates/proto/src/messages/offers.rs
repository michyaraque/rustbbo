use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TargetedOfferData {
    pub tracking_state: i32,
    pub id: i32,
    pub identifier: String,
    pub product_code: String,
    pub price_in_credits: i32,
    pub price_in_activity_points: i32,
    pub activity_point_type: i32,
    pub purchase_limit: i32,
    pub seconds_to_expiration: i32,
    pub title: String,
    pub description: String,
    pub image_url: String,
    pub icon_image_url: String,
    pub kind: i32,
    pub sub_product_codes: Vec<String>,
}

impl TargetedOfferData {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (tracking_state, id, identifier, product_code) = (r.int()?, r.int()?, r.string()?, r.string()?);
        let (price_in_credits, price_in_activity_points, activity_point_type, purchase_limit) = (r.int()?, r.int()?, r.int()?, r.int()?);
        let seconds_to_expiration = r.int()?;
        let (title, description, image_url, icon_image_url) = (r.string()?, r.string()?, r.string()?, r.string()?);
        let kind = r.int()?;
        let sub_product_codes = (0..r.int()?.max(0)).map(|_| r.string()).collect::<WireResult<_>>()?;
        Ok(Self {
            tracking_state,
            id,
            identifier,
            product_code,
            price_in_credits,
            price_in_activity_points,
            activity_point_type,
            purchase_limit,
            seconds_to_expiration,
            title,
            description,
            image_url,
            icon_image_url,
            kind,
            sub_product_codes,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.tracking_state).int(self.id).str(&self.identifier).str(&self.product_code);
        w.int(self.price_in_credits).int(self.price_in_activity_points).int(self.activity_point_type).int(self.purchase_limit);
        w.int(self.seconds_to_expiration).str(&self.title).str(&self.description).str(&self.image_url).str(&self.icon_image_url);
        w.int(self.kind).int(self.sub_product_codes.len() as i32);
        for code in &self.sub_product_codes {
            w.str(code);
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OfferReward {
    pub content_type: String,
    pub class_id: i32,
    pub name: String,
    pub description: String,
}

impl OfferReward {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { content_type: r.string()?, class_id: r.int()?, name: r.string()?, description: r.string()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.str(&self.content_type).int(self.class_id).str(&self.name).str(&self.description);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewards_name_their_product_before_their_texts() {
        let reward = OfferReward { content_type: "s".into(), class_id: 17, name: "Lamp".into(), description: "Bright".into() };
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        reward.write(&mut w);
        w.finish();
        assert_eq!(OfferReward::parse(&mut Reader::new(&out[6..])).unwrap(), reward);
    }

    #[test]
    fn targeted_offers_round_trip() {
        let offer = TargetedOfferData {
            tracking_state: 4,
            id: 9,
            identifier: "demo_offer".into(),
            product_code: "demo_bundle".into(),
            price_in_credits: 25,
            price_in_activity_points: 10,
            activity_point_type: 5,
            purchase_limit: 3,
            seconds_to_expiration: 3600,
            title: "Demo offer".into(),
            description: "Invented".into(),
            image_url: "img.png".into(),
            icon_image_url: "icon.png".into(),
            kind: 1,
            sub_product_codes: vec!["chair".into()],
        };
        let mut buf = Vec::new();
        let mut w = Writer::begin(&mut buf, 1);
        offer.write(&mut w);
        w.finish();
        let mut r = Reader::new(&buf[6..]);
        assert_eq!(TargetedOfferData::parse(&mut r).unwrap(), offer);
    }
}
