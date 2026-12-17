use super::users::{Outgoing, empty_message};
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateFigureData {
    pub figure: String,
    pub gender: String,
}

impl Outgoing for UpdateFigureData {
    const NAME: &'static str = "UpdateFigureData";
    fn write(&self, w: &mut Writer) {
        w.str(&self.gender).str(&self.figure);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveWardrobeOutfit {
    pub slot: i32,
    pub figure: String,
    pub gender: String,
}

impl Outgoing for SaveWardrobeOutfit {
    const NAME: &'static str = "SaveWardrobeOutfit";
    fn write(&self, w: &mut Writer) {
        w.int(self.slot).str(&self.figure).str(&self.gender);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetHotLooks(pub i8);

impl Outgoing for GetHotLooks {
    const NAME: &'static str = "GetHotLooks";
    fn write(&self, w: &mut Writer) {
        w.byte(self.0);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveUserNftWardrobe(pub String);

impl Outgoing for SaveUserNftWardrobe {
    const NAME: &'static str = "SaveUserNftWardrobe";
    fn write(&self, w: &mut Writer) {
        w.str(&self.0);
    }
}

empty_message!(GetWardrobe, GetUserNftWardrobe, GetSelectedNftWardrobeOutfit);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutfitData {
    pub slot: i32,
    pub figure: String,
    pub gender: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Wardrobe {
    pub state: i32,
    pub outfits: Vec<OutfitData>,
}

impl Wardrobe {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let state = r.int()?;
        let count = r.int()?.max(0) as usize;
        let mut outfits = Vec::with_capacity(count);
        for _ in 0..count {
            outfits.push(OutfitData { slot: r.int()?, figure: r.string()?, gender: r.string()? });
        }
        Ok(Self { state, outfits })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotLook {
    pub gender: String,
    pub figure: String,
}

pub fn parse_hot_looks(r: &mut Reader) -> WireResult<Vec<HotLook>> {
    let count = r.int()?.max(0) as usize;
    let mut looks = Vec::with_capacity(count);
    for _ in 0..count {
        looks.push(HotLook { gender: r.string()?, figure: r.string()? });
    }
    Ok(looks)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FigureUpdate {
    pub figure: String,
    pub gender: String,
}

impl FigureUpdate {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { figure: r.string()?, gender: r.string()?.to_uppercase() })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FigureSetIds {
    pub set_ids: Vec<i32>,
    pub bound_furniture: Vec<String>,
}

impl FigureSetIds {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let count = r.int()?.max(0) as usize;
        let mut set_ids = Vec::with_capacity(count);
        for _ in 0..count {
            set_ids.push(r.int()?);
        }
        let count = r.int()?.max(0) as usize;
        let mut bound_furniture = Vec::with_capacity(count);
        for _ in 0..count {
            bound_furniture.push(r.string()?);
        }
        Ok(Self { set_ids, bound_furniture })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NftWardrobeItem {
    pub id: String,
    pub figure: String,
    pub gender: String,
    pub token_id: String,
    pub contract_key: String,
}

pub fn parse_nft_wardrobe(r: &mut Reader) -> WireResult<Vec<NftWardrobeItem>> {
    let count = r.int()?.max(0) as usize;
    let mut items = Vec::with_capacity(count);
    for _ in 0..count {
        items.push(NftWardrobeItem {
            id: r.string()?,
            figure: r.string()?,
            gender: r.string()?,
            token_id: r.string()?,
            contract_key: r.string()?,
        });
    }
    Ok(items)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NftWardrobeSelection {
    pub token_id: String,
    pub fallback_figure: String,
    pub fallback_gender: String,
}

impl NftWardrobeSelection {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { token_id: r.string()?, fallback_figure: r.string()?, fallback_gender: r.string()? })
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

    fn written(m: &impl Outgoing) -> Vec<u8> {
        body(|w| m.write(w))
    }

    #[test]
    fn figure_updates_put_the_gender_first() {
        let sent = written(&UpdateFigureData { figure: "hd-1-2".into(), gender: "F".into() });
        assert_eq!(
            sent,
            body(|w| {
                w.str("F").str("hd-1-2");
            })
        );
        assert_eq!(written(&GetHotLooks(20)), vec![20]);
        let saved = written(&SaveWardrobeOutfit { slot: 3, figure: "hr-5-6".into(), gender: "M".into() });
        assert_eq!(
            saved,
            body(|w| {
                w.int(3).str("hr-5-6").str("M");
            })
        );
    }

    #[test]
    fn wardrobe_hot_looks_and_figure_updates_parse() {
        let data = body(|w| {
            w.int(1).int(2).int(1).str("hd-1-1").str("M").int(7).str("hd-2-2").str("F");
        });
        let wardrobe = Wardrobe::parse(&mut Reader::new(&data)).unwrap();
        assert_eq!(wardrobe.state, 1);
        assert_eq!(wardrobe.outfits[1], OutfitData { slot: 7, figure: "hd-2-2".into(), gender: "F".into() });
        let data = body(|w| {
            w.int(1).str("f").str("hd-3-3");
        });
        assert_eq!(parse_hot_looks(&mut Reader::new(&data)).unwrap(), vec![HotLook { gender: "f".into(), figure: "hd-3-3".into() }]);
        let data = body(|w| {
            w.str("hd-4-4").str("m");
        });
        assert_eq!(FigureUpdate::parse(&mut Reader::new(&data)).unwrap().gender, "M");
        let data = body(|w| {
            w.int(2).int(10).int(11).int(1).str("clothing_x");
        });
        let ids = FigureSetIds::parse(&mut Reader::new(&data)).unwrap();
        assert_eq!((ids.set_ids, ids.bound_furniture), (vec![10, 11], vec!["clothing_x".to_string()]));
    }

    #[test]
    fn nft_wardrobe_items_parse() {
        let data = body(|w| {
            w.int(1).str("9").str("hd-5-5").str("M").str("t1").str("habbo:avatar");
        });
        let items = parse_nft_wardrobe(&mut Reader::new(&data)).unwrap();
        assert_eq!((items[0].id.as_str(), items[0].contract_key.as_str()), ("9", "habbo:avatar"));
        let data = body(|w| {
            w.str("t1").str("hd-6-6").str("F");
        });
        assert_eq!(NftWardrobeSelection::parse(&mut Reader::new(&data)).unwrap().fallback_gender, "F");
    }
}
