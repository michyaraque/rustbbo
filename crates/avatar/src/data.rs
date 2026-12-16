use crate::kind;
use crate::kind::PartKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Geometry {
    Vertical,
    Sitting,
    Horizontal,
}

#[derive(Debug, Clone, Copy)]
pub struct Canvas {
    pub width: i32,
    pub height: i32,
    pub dx: i32,
    pub dy: i32,
    pub reg_x: i32,
}

impl Geometry {
    pub fn canvas(self) -> Canvas {
        match self {
            Geometry::Vertical | Geometry::Sitting => Canvas { width: 90, height: 130, dx: 0, dy: 0, reg_x: 13 },
            Geometry::Horizontal => Canvas { width: 128, height: 80, dx: 30, dy: 0, reg_x: 32 },
        }
    }
}

use BodyPart::*;

const VERTICAL: [[BodyPart; 11]; 8] = [
    [LeftArm, PetL, Bottom, RightItem, LeftItem, Torso, Behind, Head, RightArm, PetR, Top],
    [LeftArm, PetL, Bottom, RightItem, LeftItem, Behind, Torso, Head, RightArm, PetR, Top],
    [Bottom, LeftArm, PetL, Behind, Torso, Head, RightItem, LeftItem, RightArm, PetR, Top],
    [Bottom, Behind, Torso, Head, RightItem, LeftItem, RightArm, PetR, LeftArm, PetL, Top],
    [Bottom, RightArm, PetR, Behind, Torso, Head, RightItem, LeftItem, LeftArm, PetL, Top],
    [RightArm, PetR, Bottom, RightItem, LeftItem, Behind, Torso, Head, LeftArm, PetL, Top],
    [RightArm, PetR, Bottom, RightItem, LeftItem, Torso, Behind, Head, LeftArm, PetL, Top],
    [RightArm, PetR, LeftArm, PetL, Bottom, RightItem, LeftItem, Torso, Head, Behind, Top],
];

const HORIZONTAL_2: [BodyPart; 10] = [LeftArm, PetL, Bottom, Torso, Head, RightItem, LeftItem, RightArm, PetR, Top];
const HORIZONTAL_4: [BodyPart; 10] = [RightArm, PetR, Bottom, Torso, Head, RightItem, LeftItem, LeftArm, PetL, Top];

pub fn paint_order(geometry: Geometry, direction: u8) -> &'static [BodyPart] {
    match geometry {
        Geometry::Horizontal if direction == 4 => &HORIZONTAL_4,
        Geometry::Horizontal => &HORIZONTAL_2,
        _ => &VERTICAL[(direction % 8) as usize],
    }
}

const TORSO_VERTICAL: [PartKind; 12] = [
    kind!("bds"),
    kind!("bd"),
    kind!("sh"),
    kind!("lg"),
    kind!("ss"),
    kind!("ch"),
    kind!("cp"),
    kind!("wa"),
    kind!("cc"),
    kind!("mc"),
    kind!("pt"),
    kind!("ca"),
];
const TORSO_SITTING: [PartKind; 12] = [
    kind!("bds"),
    kind!("bd"),
    kind!("lg"),
    kind!("ch"),
    kind!("ss"),
    kind!("sh"),
    kind!("cp"),
    kind!("wa"),
    kind!("cc"),
    kind!("mc"),
    kind!("pt"),
    kind!("ca"),
];
const TORSO_HORIZONTAL: [PartKind; 12] = [
    kind!("bds"),
    kind!("bd"),
    kind!("ch"),
    kind!("cp"),
    kind!("ss"),
    kind!("lg"),
    kind!("sh"),
    kind!("wa"),
    kind!("cc"),
    kind!("mc"),
    kind!("pt"),
    kind!("ca"),
];
const HEAD: [PartKind; 9] =
    [kind!("hd"), kind!("fc"), kind!("ey"), kind!("hr"), kind!("hrb"), kind!("fa"), kind!("ea"), kind!("ha"), kind!("he")];
const LEFT_ARM: [PartKind; 5] = [kind!("lhs"), kind!("lh"), kind!("ls"), kind!("lc"), kind!("mcl")];
const RIGHT_ARM: [PartKind; 5] = [kind!("rhs"), kind!("rh"), kind!("rs"), kind!("rc"), kind!("mcr")];
const TOP: [PartKind; 1] = [kind!("mco")];
const BOTTOM: [PartKind; 1] = [kind!("mcu")];
const LEFT_ITEM: [PartKind; 1] = [kind!("li")];
const RIGHT_ITEM: [PartKind; 1] = [kind!("ri")];
const PET_L: [PartKind; 1] = [kind!("ptl")];
const PET_R: [PartKind; 1] = [kind!("ptr")];

pub fn items(part: BodyPart, geometry: Geometry) -> &'static [PartKind] {
    match part {
        Torso => match geometry {
            Geometry::Vertical => &TORSO_VERTICAL,
            Geometry::Sitting => &TORSO_SITTING,
            Geometry::Horizontal => &TORSO_HORIZONTAL,
        },
        Head => &HEAD,
        LeftArm => &LEFT_ARM,
        RightArm => &RIGHT_ARM,
        Top => &TOP,
        Bottom => &BOTTOM,
        LeftItem => &LEFT_ITEM,
        RightItem => &RIGHT_ITEM,
        PetL => &PET_L,
        PetR => &PET_R,
        Behind => &[],
    }
}

pub fn flipped_kind(kind: PartKind) -> PartKind {
    const PAIRS: [(PartKind, PartKind); 6] = [
        (kind!("rh"), kind!("lh")),
        (kind!("rhs"), kind!("lhs")),
        (kind!("rs"), kind!("ls")),
        (kind!("rc"), kind!("lc")),
        (kind!("mcr"), kind!("mcl")),
        (kind!("ptr"), kind!("ptl")),
    ];
    PAIRS
        .iter()
        .find_map(|&(a, b)| {
            if kind == a {
                Some(b)
            } else if kind == b {
                Some(a)
            } else {
                None
            }
        })
        .unwrap_or(kind)
}

pub fn keeps_direction_when_flipped(kind: PartKind) -> bool {
    kind == kind!("ri") || kind == kind!("li") || kind == kind!("cp")
}
