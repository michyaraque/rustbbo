use crate::kind;
use crate::kind::PartKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BodyPart {
    Top,
    Bottom,
    Behind,
    Torso,
    LeftItem,
    RightItem,
    LeftArm,
    PetL,
    RightArm,
    PetR,
    Head,
}

impl BodyPart {
    pub const ALL: [BodyPart; 11] = [
        BodyPart::Top,
        BodyPart::Bottom,
        BodyPart::Behind,
        BodyPart::Torso,
        BodyPart::LeftItem,
        BodyPart::RightItem,
        BodyPart::LeftArm,
        BodyPart::PetL,
        BodyPart::RightArm,
        BodyPart::PetR,
        BodyPart::Head,
    ];

    pub fn parse(id: &str) -> Option<Self> {
        Some(match id {
            "top" => BodyPart::Top,
            "bottom" => BodyPart::Bottom,
            "behind" => BodyPart::Behind,
            "torso" => BodyPart::Torso,
            "leftitem" => BodyPart::LeftItem,
            "rightitem" => BodyPart::RightItem,
            "leftarm" => BodyPart::LeftArm,
            "petl" => BodyPart::PetL,
            "rightarm" => BodyPart::RightArm,
            "petr" => BodyPart::PetR,
            "head" => BodyPart::Head,
            _ => return None,
        })
    }

    pub fn index(self) -> usize {
        self as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Geometry {
    #[default]
    Vertical,
    Sitting,
    Horizontal,
    SwimHorizontal,
    Swim,
}

impl Geometry {
    pub fn parse(id: &str) -> Option<Self> {
        Some(match id {
            "vertical" => Geometry::Vertical,
            "sitting" => Geometry::Sitting,
            "horizontal" => Geometry::Horizontal,
            "swhorizontal" => Geometry::SwimHorizontal,
            "swim" => Geometry::Swim,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Scale {
    #[default]
    Large,
    Small,
}

impl Scale {
    pub fn prefix(self) -> &'static str {
        match self {
            Scale::Large => "h",
            Scale::Small => "sh",
        }
    }

    pub fn parse(id: &str) -> Option<Self> {
        match id {
            "h" => Some(Scale::Large),
            "sh" => Some(Scale::Small),
            _ => None,
        }
    }

    pub fn size(self) -> i32 {
        match self {
            Scale::Large => 64,
            Scale::Small => 32,
        }
    }

    pub fn flip_shift(self) -> i32 {
        match self {
            Scale::Large => 67,
            Scale::Small => 31,
        }
    }

    pub fn exception_shift(self) -> i32 {
        match self {
            Scale::Large => 65,
            Scale::Small => 31,
        }
    }

    pub fn floor_margin(self) -> i32 {
        match self {
            Scale::Large => 16,
            Scale::Small => 8,
        }
    }
}

pub const DIRECTION_TO_ANGLE: [f64; 8] = [45.0, 90.0, 135.0, 180.0, 225.0, 270.0, 315.0, 0.0];

pub fn is_flipped(direction: u8) -> bool {
    (4..=6).contains(&direction)
}

pub fn keeps_direction_when_flipped(kind: PartKind, apd: &str) -> bool {
    let left = [kind!("lh"), kind!("ls"), kind!("lc"), kind!("mcl")].contains(&kind);
    let right = [kind!("rh"), kind!("rs"), kind!("rc"), kind!("mcr")].contains(&kind);
    (apd == "wav" && left)
        || (apd == "drk" && right)
        || (apd == "blw" && kind == kind!("rh"))
        || (apd == "sig" && kind == kind!("lh"))
        || (apd == "respect" && kind == kind!("lh"))
        || kind == kind!("ri")
        || kind == kind!("li")
        || kind == kind!("cp")
}
