use super::{Outgoing, PetNameStatus};
use crate::wire::{Reader, WireResult, Writer};

const PET_NAME: i32 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetSellablePetPalettes(pub String);

impl Outgoing for GetSellablePetPalettes {
    const NAME: &'static str = "GetSellablePetPalettes";
    fn write(&self, w: &mut Writer) {
        w.str(&self.0);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApprovePetName(pub String);

impl Outgoing for ApprovePetName {
    const NAME: &'static str = "ApproveName";
    fn write(&self, w: &mut Writer) {
        w.str(&self.0).int(PET_NAME);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SellablePetPalette {
    pub type_id: i32,
    pub breed_id: i32,
    pub palette_id: i32,
    pub sellable: bool,
    pub rare: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SellablePetPalettes {
    pub product_code: String,
    pub palettes: Vec<SellablePetPalette>,
}

impl SellablePetPalettes {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let product_code = r.string()?;
        let palette = |r: &mut Reader| {
            Ok(SellablePetPalette { type_id: r.int()?, breed_id: r.int()?, palette_id: r.int()?, sellable: r.bool()?, rare: r.bool()? })
        };
        let palettes = (0..r.int()?.max(0)).map(|_| palette(r)).collect::<WireResult<_>>()?;
        Ok(Self { product_code, palettes })
    }

    pub fn write(&self, w: &mut Writer) {
        w.str(&self.product_code).int(self.palettes.len() as i32);
        for palette in &self.palettes {
            w.int(palette.type_id).int(palette.breed_id).int(palette.palette_id).bool(palette.sellable).bool(palette.rare);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PetNameApproval {
    pub status: PetNameStatus,
    pub info: String,
}

impl PetNameApproval {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { status: PetNameStatus::parse(r.int()?), info: r.string()? })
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
    fn sellable_palettes_round_trip() {
        let palette =
            |palette_id: i32, sellable: bool| SellablePetPalette { type_id: 9, breed_id: 2, palette_id, sellable, rare: !sellable };
        let sent = SellablePetPalettes { product_code: "a0 pet9".into(), palettes: vec![palette(3, true), palette(4, false)] };
        assert_eq!(SellablePetPalettes::parse(&mut Reader::new(&body(|w| sent.write(w)))).unwrap(), sent);
    }

    #[test]
    fn name_answers_carry_the_reason() {
        let answer = body(|w| {
            w.int(1).str("15");
        });
        let approval = PetNameApproval::parse(&mut Reader::new(&answer)).unwrap();
        assert_eq!((approval.status, approval.info.as_str()), (PetNameStatus::TooLong, "15"));
    }
}
