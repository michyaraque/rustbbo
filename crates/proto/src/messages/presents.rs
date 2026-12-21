use super::{Outgoing, PetFigure};
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProductKind {
    Floor,
    Wall,
    Effect,
    Club,
    Pet,
    Currency,
    Other(String),
}

impl ProductKind {
    pub fn parse(code: &str) -> Self {
        match code {
            "s" => Self::Floor,
            "i" => Self::Wall,
            "e" => Self::Effect,
            "h" => Self::Club,
            "p" => Self::Pet,
            "c" => Self::Currency,
            other => Self::Other(other.to_string()),
        }
    }

    pub fn code(&self) -> &str {
        match self {
            Self::Floor => "s",
            Self::Wall => "i",
            Self::Effect => "e",
            Self::Club => "h",
            Self::Pet => "p",
            Self::Currency => "c",
            Self::Other(code) => code,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresentOpened {
    pub kind: ProductKind,
    pub class_id: i32,
    pub product_code: String,
    pub placed_item_id: i32,
    pub placed_kind: ProductKind,
    pub placed_in_room: bool,
    pub pet_figure: String,
}

impl PresentOpened {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            kind: ProductKind::parse(&r.str()?),
            class_id: r.int()?,
            product_code: r.string()?,
            placed_item_id: r.int()?,
            placed_kind: ProductKind::parse(&r.str()?),
            placed_in_room: r.bool()?,
            pet_figure: r.string()?,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.str(self.kind.code()).int(self.class_id).str(&self.product_code).int(self.placed_item_id);
        w.str(self.placed_kind.code()).bool(self.placed_in_room).str(&self.pet_figure);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresentOpen {
    pub object_id: i32,
}

impl PresentOpen {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { object_id: r.int()? })
    }
}

impl Outgoing for PresentOpen {
    const NAME: &'static str = "PresentOpen";

    fn write(&self, w: &mut Writer) {
        w.int(self.object_id);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenPetPackageRequested {
    pub object_id: i32,
    pub figure: Option<PetFigure>,
}

impl OpenPetPackageRequested {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let object_id = r.int()?;
        let figure = if r.remaining() > 0 { Some(PetFigure::parse(r)?) } else { None };
        Ok(Self { object_id, figure })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.object_id);
        if let Some(figure) = &self.figure {
            figure.write(w);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PetNameStatus {
    Accepted,
    TooLong,
    TooShort,
    ForbiddenCharacters,
    ForbiddenWords,
}

impl PetNameStatus {
    pub fn parse(code: i32) -> Self {
        match code {
            0 => Self::Accepted,
            1 => Self::TooLong,
            2 => Self::TooShort,
            3 => Self::ForbiddenCharacters,
            _ => Self::ForbiddenWords,
        }
    }

    pub fn code(self) -> i32 {
        match self {
            Self::Accepted => 0,
            Self::TooLong => 1,
            Self::TooShort => 2,
            Self::ForbiddenCharacters => 3,
            Self::ForbiddenWords => 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenPetPackageResult {
    pub object_id: i32,
    pub status: PetNameStatus,
    pub info: String,
}

impl OpenPetPackageResult {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { object_id: r.int()?, status: PetNameStatus::parse(r.int()?), info: r.string()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.object_id).int(self.status.code()).str(&self.info);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenPetPackage {
    pub object_id: i32,
    pub name: String,
}

impl OpenPetPackage {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { object_id: r.int()?, name: r.string()? })
    }
}

impl Outgoing for OpenPetPackage {
    const NAME: &'static str = "OpenPetPackage";

    fn write(&self, w: &mut Writer) {
        w.int(self.object_id).str(&self.name);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CreditFurniRedeem {
    pub object_id: i32,
}

impl CreditFurniRedeem {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { object_id: r.int()? })
    }
}

impl Outgoing for CreditFurniRedeem {
    const NAME: &'static str = "CreditFurniRedeem";

    fn write(&self, w: &mut Writer) {
        w.int(self.object_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::messages::PetCustomPart;

    fn round<T>(write: impl FnOnce(&mut Writer), parse: impl FnOnce(&mut Reader) -> WireResult<T>) -> T {
        let mut buf = Vec::new();
        let mut w = Writer::begin(&mut buf, 1);
        write(&mut w);
        w.finish();
        let mut r = Reader::new(&buf[6..]);
        let value = parse(&mut r).unwrap();
        assert_eq!(r.remaining(), 0, "the whole message is read");
        value
    }

    #[test]
    fn product_kinds_keep_their_code() {
        for code in ["s", "i", "e", "h", "p", "c", "chat_style"] {
            assert_eq!(ProductKind::parse(code).code(), code);
        }
        assert_eq!(ProductKind::parse("s"), ProductKind::Floor);
        assert_eq!(ProductKind::parse("b"), ProductKind::Other("b".into()));
    }

    #[test]
    fn opened_presents_round_trip() {
        let opened = PresentOpened {
            kind: ProductKind::Floor,
            class_id: 26,
            product_code: "a0 chair".into(),
            placed_item_id: 4100,
            placed_kind: ProductKind::Pet,
            placed_in_room: true,
            pet_figure: "0 3 FFFFFF 0".into(),
        };
        assert_eq!(round(|w| opened.write(w), PresentOpened::parse), opened);
        let open = PresentOpen { object_id: 12 };
        assert_eq!(round(|w| open.write(w), PresentOpen::parse), open);
    }

    #[test]
    fn pet_packages_may_hide_the_pet_inside() {
        let hidden = OpenPetPackageRequested { object_id: 9, figure: None };
        assert_eq!(round(|w| hidden.write(w), OpenPetPackageRequested::parse), hidden);
        let figure = PetFigure {
            type_id: 1,
            palette_id: 4,
            color: "FFAA00".into(),
            breed_id: 2,
            custom_parts: vec![PetCustomPart { layer_id: 1, part_id: 2, palette_id: 3 }],
        };
        let shown = OpenPetPackageRequested { object_id: 9, figure: Some(figure) };
        assert_eq!(round(|w| shown.write(w), OpenPetPackageRequested::parse), shown);
    }

    #[test]
    fn pet_package_names_and_their_answers_round_trip() {
        let open = OpenPetPackage { object_id: 9, name: "Biscuit".into() };
        assert_eq!(round(|w| open.write(w), OpenPetPackage::parse), open);
        for code in 0..5 {
            let result = OpenPetPackageResult { object_id: 9, status: PetNameStatus::parse(code), info: "3".into() };
            assert_eq!(result.status.code(), code);
            assert_eq!(round(|w| result.write(w), OpenPetPackageResult::parse), result);
        }
        assert_eq!(PetNameStatus::parse(77), PetNameStatus::ForbiddenWords);
    }

    #[test]
    fn credit_furni_are_redeemed_by_object() {
        let redeem = CreditFurniRedeem { object_id: 31 };
        assert_eq!(round(|w| redeem.write(w), CreditFurniRedeem::parse), redeem);
    }
}
