use crate::messages::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FurniRentOrBuyoutOffer {
    pub wall_item: bool,
    pub furni_type: String,
    pub buyout: bool,
    pub credits: i32,
    pub points: i32,
    pub points_type: i32,
}

impl FurniRentOrBuyoutOffer {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            wall_item: r.bool()?,
            furni_type: r.string()?,
            buyout: r.bool()?,
            credits: r.int()?,
            points: r.int()?,
            points_type: r.int()?,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.bool(self.wall_item).str(&self.furni_type).bool(self.buyout).int(self.credits).int(self.points).int(self.points_type);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetRentOrBuyoutOffer {
    pub wall_item: bool,
    pub furni_type: String,
    pub buyout: bool,
}

impl GetRentOrBuyoutOffer {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { wall_item: r.bool()?, furni_type: r.string()?, buyout: r.bool()? })
    }
}

impl Outgoing for GetRentOrBuyoutOffer {
    const NAME: &'static str = "GetRentOrBuyoutOffer";
    fn write(&self, w: &mut Writer) {
        w.bool(self.wall_item).str(&self.furni_type).bool(self.buyout);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtendRentOrBuyoutFurni {
    pub wall_item: bool,
    pub furni_id: i32,
    pub buyout: bool,
}

impl Outgoing for ExtendRentOrBuyoutFurni {
    const NAME: &'static str = "ExtendRentOrBuyoutFurni";
    fn write(&self, w: &mut Writer) {
        w.bool(self.wall_item).int(self.furni_id).bool(self.buyout);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtendRentOrBuyoutStripItem {
    pub item_id: i32,
    pub buyout: bool,
}

impl Outgoing for ExtendRentOrBuyoutStripItem {
    const NAME: &'static str = "ExtendRentOrBuyoutStripItem";
    fn write(&self, w: &mut Writer) {
        w.int(self.item_id).bool(self.buyout);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetClothingChangeData {
    pub furni_id: i32,
    pub gender: String,
    pub figure: String,
}

impl Outgoing for SetClothingChangeData {
    const NAME: &'static str = "SetClothingChangeData";
    fn write(&self, w: &mut Writer) {
        w.int(self.furni_id).str(&self.gender).str(&self.figure);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offers_and_their_requests_name_the_furni() {
        let offer = FurniRentOrBuyoutOffer {
            wall_item: false,
            furni_type: "chair_plasto*2".into(),
            buyout: true,
            credits: 3,
            points: 0,
            points_type: 0,
        };
        let asked = GetRentOrBuyoutOffer { wall_item: false, furni_type: "chair_plasto*2".into(), buyout: true };
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        offer.write(&mut w);
        asked.write(&mut w);
        w.finish();
        let mut r = Reader::new(&out[6..]);
        assert_eq!(FurniRentOrBuyoutOffer::parse(&mut r).unwrap(), offer);
        assert_eq!(GetRentOrBuyoutOffer::parse(&mut r).unwrap(), asked);
    }
}
