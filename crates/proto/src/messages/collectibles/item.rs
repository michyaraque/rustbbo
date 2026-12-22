use super::{list, write_list};
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CollectibleItem {
    pub product_type: i16,
    pub item_type_id: String,
    pub score: i32,
    pub amount: i32,
    pub pet_figure: String,
    pub figure_set_ids: Vec<i32>,
    pub product_code: String,
    pub rarity: String,
}

impl CollectibleItem {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Self::read(r, |_| Ok(0))
    }

    pub fn parse_owned(r: &mut Reader) -> WireResult<Self> {
        Self::read(r, Reader::int)
    }

    fn read<'a>(r: &mut Reader<'a>, amount: impl Fn(&mut Reader<'a>) -> WireResult<i32>) -> WireResult<Self> {
        Ok(Self {
            product_type: r.short()?,
            item_type_id: r.string()?,
            score: r.int()?,
            amount: amount(r)?,
            pet_figure: r.string()?,
            figure_set_ids: list(r, Reader::int)?,
            product_code: r.string()?,
            rarity: r.string()?,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.short(self.product_type).str(&self.item_type_id).int(self.score);
        self.write_tail(w);
    }

    pub fn write_owned(&self, w: &mut Writer) {
        w.short(self.product_type).str(&self.item_type_id).int(self.score).int(self.amount);
        self.write_tail(w);
    }

    fn write_tail(&self, w: &mut Writer) {
        w.str(&self.pet_figure);
        write_list(w, &self.figure_set_ids, |id, w| {
            w.int(*id);
        });
        w.str(&self.product_code).str(&self.rarity);
    }
}

#[cfg(test)]
mod tests {
    use super::super::body;
    use super::*;

    #[test]
    fn only_owned_items_carry_their_amount() {
        let item = CollectibleItem {
            product_type: 9,
            item_type_id: "41".into(),
            score: 5,
            amount: 3,
            pet_figure: "1 2 ffffff".into(),
            figure_set_ids: vec![7, 8],
            product_code: "nft_demo".into(),
            rarity: "rare".into(),
        };
        let owned = body(|w| item.write_owned(w));
        assert_eq!(CollectibleItem::parse_owned(&mut Reader::new(&owned)).unwrap(), item);
        let plain = body(|w| item.write(w));
        assert_eq!(CollectibleItem::parse(&mut Reader::new(&plain)).unwrap(), CollectibleItem { amount: 0, ..item });
    }
}
