//! How avatars look.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::color::Color;

choices! {
    /// The gender of an avatar, which decides the clothes it can wear.
    Gender {
        /// Clothes for boys.
        Male,
        /// Clothes for girls.
        Female,
    }
}

choices! {
    /// A part of a look.
    LookPart {
        /// The face and the body, with the colour of the skin.
        Body,
        /// The hair.
        Hair,
        /// The hat.
        Hat,
        /// What goes on the head: crowns, ears, helmets.
        HeadAccessory,
        /// The glasses.
        Glasses,
        /// What goes on the face: masks, beards.
        FaceAccessory,
        /// The shirt.
        Shirt,
        /// The print of the shirt.
        Print,
        /// The jacket.
        Jacket,
        /// What goes on the chest: necklaces, scarves.
        ChestAccessory,
        /// The trousers or the skirt.
        Trousers,
        /// The shoes.
        Shoes,
        /// The belt.
        Belt,
    }
}

impl LookPart {
    #[doc(hidden)]
    pub fn code(self) -> &'static str {
        match self {
            Self::Body => "hd",
            Self::Hair => "hr",
            Self::Hat => "ha",
            Self::HeadAccessory => "he",
            Self::Glasses => "ea",
            Self::FaceAccessory => "fa",
            Self::Shirt => "ch",
            Self::Print => "cp",
            Self::Jacket => "cc",
            Self::ChestAccessory => "ca",
            Self::Trousers => "lg",
            Self::Shoes => "sh",
            Self::Belt => "wa",
        }
    }

    fn of(code: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|part| part.code() == code)
    }
}

/// What an avatar wears in a part of the body.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Garment {
    /// Where it goes.
    pub part: LookPart,
    /// The number of the garment among those of its part.
    pub number: u32,
    /// The numbers of its colours, one for each area that can be coloured. `Looks.colors(part)` lists them.
    pub colors: Vec<u32>,
}

impl fmt::Display for Garment {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}-{}", self.part.code(), self.number)?;
        self.colors.iter().try_for_each(|color| write!(f, "-{color}"))
    }
}

/// A garment that can be chosen for a part of the look.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GarmentChoice {
    /// The number of the garment.
    pub number: u32,
    /// How many areas can be coloured.
    pub colors: u32,
    /// Whether it needs the club.
    pub needs_club: bool,
    /// Whether it has to be bought, or earned, before it is worn.
    pub is_sold: bool,
}

/// A colour that can be chosen for a part of the look.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GarmentColor {
    /// The number of the colour, the one that goes in `Garment::colors`.
    pub number: u32,
    /// How it looks.
    pub color: Color,
    /// Whether it needs the club.
    pub needs_club: bool,
}

/// How an avatar looks.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Look {
    /// The code of its parts and colours, to save it or to share it.
    pub figure: String,
    /// The gender of its clothes.
    pub gender: Gender,
}

impl Default for Look {
    fn default() -> Self {
        Self { figure: String::new(), gender: Gender::Male }
    }
}

impl Look {
    /// The look with this code: `Look::new("hd-180-1.ch-210-66", Gender::Male)`.
    pub fn new(figure: &str, gender: Gender) -> Self {
        Self { figure: figure.trim().to_owned(), gender }
    }

    /// Everything it wears.
    pub fn garments(&self) -> Vec<Garment> {
        self.figure.split('.').filter_map(read).collect()
    }

    /// What it wears in a part.
    pub fn garment(&self, part: LookPart) -> Option<Garment> {
        self.figure.split('.').filter_map(read).find(|garment| garment.part == part)
    }

    /// Puts a garment on, in the place of the one that was there.
    pub fn put_on(&mut self, garment: Garment) {
        self.take_off(garment.part);
        let separator = if self.figure.is_empty() { "" } else { "." };
        self.figure = format!("{}{separator}{garment}", self.figure);
    }

    /// Takes off what it wears in a part.
    pub fn take_off(&mut self, part: LookPart) {
        let kept: Vec<&str> = self.figure.split('.').filter(|code| code.split('-').next() != Some(part.code())).collect();
        self.figure = kept.join(".");
    }

    /// Changes the colours of what it wears in a part, by their numbers.
    pub fn recolor(&mut self, part: LookPart, colors: &[u32]) {
        if let Some(garment) = self.garment(part) {
            self.put_on(Garment { colors: colors.to_vec(), ..garment });
        }
    }

    /// Takes some parts of another look: `look.take_from(&user.look, &[LookPart::Hair])`.
    pub fn take_from(&mut self, other: &Look, parts: &[LookPart]) {
        for &part in parts {
            match other.garment(part) {
                Some(garment) => self.put_on(garment),
                None => self.take_off(part),
            }
        }
    }
}

fn read(code: &str) -> Option<Garment> {
    let mut pieces = code.split('-');
    let part = LookPart::of(pieces.next()?)?;
    let number = pieces.next()?.parse().ok()?;
    Some(Garment { part, number, colors: pieces.filter_map(|color| color.parse().ok()).collect() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look() -> Look {
        Look::new("hd-180-1.hr-100-61.ch-210-66-92.zz-1", Gender::Male)
    }

    #[test]
    fn a_look_is_read_by_parts() {
        assert_eq!(look().garments().len(), 3);
        let shirt = Garment { part: LookPart::Shirt, number: 210, colors: vec![66, 92] };
        assert_eq!((look().garment(LookPart::Shirt), look().garment(LookPart::Hat)), (Some(shirt), None));
    }

    #[test]
    fn changing_a_part_leaves_the_others_as_they_were() {
        let mut look = look();
        look.recolor(LookPart::Shirt, &[80]);
        look.recolor(LookPart::Hat, &[80]);
        assert_eq!(look.figure, "hd-180-1.hr-100-61.zz-1.ch-210-80");
        look.take_off(LookPart::Hair);
        assert_eq!(look.figure, "hd-180-1.zz-1.ch-210-80");
    }

    #[test]
    fn two_looks_are_mixed_by_parts() {
        let mut look = look();
        let other = Look::new("hd-190-10.ha-1002-70", Gender::Female);
        look.take_from(&other, &[LookPart::Hat, LookPart::Hair]);
        assert_eq!(look.figure, "hd-180-1.ch-210-66-92.zz-1.ha-1002-70");
        let mut empty = Look::default();
        empty.take_from(&other, &[LookPart::Hat]);
        assert_eq!(empty.figure, "ha-1002-70");
    }
}
