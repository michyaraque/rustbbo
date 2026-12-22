#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacingUnit {
    pub kind: proto::messages::UnitKind,
    pub figure: String,
    pub posture: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    Move(i32),
    MoveWall(i32),
    MoveUnit(i32),
    Inventory { item: i32, type_id: i32, wall: bool, extra: i32 },
    Pet(i32),
    Bot(i32),
    Builder { offer_id: i32, type_id: i32, wall: bool },
    Purchase { offer_id: i32, type_id: i32, wall: bool },
    PurchaseSurface(i32),
}

impl Placement {
    pub fn insert(self) -> Option<Insert> {
        match self {
            Self::Inventory { item, type_id, wall, extra } => Some(Insert { id: item, type_id, wall, extra }),
            Self::Builder { offer_id, type_id, wall } | Self::Purchase { offer_id, type_id, wall } => {
                Some(Insert { id: -offer_id, type_id, wall, extra: 0 })
            }
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Insert {
    pub id: i32,
    pub type_id: i32,
    pub wall: bool,
    pub extra: i32,
}
