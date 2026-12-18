use super::users::{Outgoing, empty_message};
use crate::wire::{Reader, WireResult, Writer};

const PLACEMENT_FLOOR: i32 = 0;
const PLACEMENT_WALL: i32 = 1;

empty_message!(BuildersClubQueryFurniCount);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BuildersClubFurniCount {
    pub furni_count: i32,
}

impl BuildersClubFurniCount {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { furni_count: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.furni_count);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuilderSpot {
    Floor { x: i32, y: i32, direction: i32 },
    Wall(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuilderPlacement {
    pub page_id: i32,
    pub offer_id: i32,
    pub extra: String,
    pub spot: BuilderSpot,
}

impl BuilderPlacement {
    fn write_head(&self, w: &mut Writer) {
        w.int(self.page_id).int(self.offer_id).str(&self.extra);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildersClubPlacementWarning(pub BuilderPlacement);

impl BuildersClubPlacementWarning {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let kind = r.int()?;
        let (page_id, offer_id, extra) = (r.int()?, r.int()?, r.string()?);
        let spot = if kind == PLACEMENT_FLOOR {
            BuilderSpot::Floor { x: r.int()?, y: r.int()?, direction: r.int()? }
        } else {
            BuilderSpot::Wall(r.string()?)
        };
        Ok(Self(BuilderPlacement { page_id, offer_id, extra, spot }))
    }

    pub fn write(&self, w: &mut Writer) {
        let p = &self.0;
        match &p.spot {
            BuilderSpot::Floor { x, y, direction } => {
                w.int(PLACEMENT_FLOOR);
                p.write_head(w);
                w.int(*x).int(*y).int(*direction);
            }
            BuilderSpot::Wall(location) => {
                w.int(PLACEMENT_WALL);
                p.write_head(w);
                w.str(location);
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildersClubPlaceRoomItem {
    pub placement: BuilderPlacement,
    pub confirmed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildersClubPlaceWallItem {
    pub placement: BuilderPlacement,
    pub confirmed: bool,
}

impl Outgoing for BuildersClubPlaceRoomItem {
    const NAME: &'static str = "BuildersClubPlaceRoomItem";
    fn write(&self, w: &mut Writer) {
        self.placement.write_head(w);
        if let BuilderSpot::Floor { x, y, direction } = self.placement.spot {
            w.int(x).int(y).int(direction);
        }
        w.bool(self.confirmed);
    }
}

impl Outgoing for BuildersClubPlaceWallItem {
    const NAME: &'static str = "BuildersClubPlaceWallItem";
    fn write(&self, w: &mut Writer) {
        self.placement.write_head(w);
        if let BuilderSpot::Wall(location) = &self.placement.spot {
            w.str(location);
        }
        w.bool(self.confirmed);
    }
}

pub fn parse_builder_place_room_item(r: &mut Reader) -> WireResult<BuildersClubPlaceRoomItem> {
    let (page_id, offer_id, extra) = (r.int()?, r.int()?, r.string()?);
    let spot = BuilderSpot::Floor { x: r.int()?, y: r.int()?, direction: r.int()? };
    Ok(BuildersClubPlaceRoomItem { placement: BuilderPlacement { page_id, offer_id, extra, spot }, confirmed: r.bool()? })
}

pub fn parse_builder_place_wall_item(r: &mut Reader) -> WireResult<BuildersClubPlaceWallItem> {
    let (page_id, offer_id, extra) = (r.int()?, r.int()?, r.string()?);
    let spot = BuilderSpot::Wall(r.string()?);
    Ok(BuildersClubPlaceWallItem { placement: BuilderPlacement { page_id, offer_id, extra, spot }, confirmed: r.bool()? })
}

impl BuilderPlacement {
    pub fn place_message(self, confirmed: bool) -> BuilderPlaceMessage {
        match self.spot {
            BuilderSpot::Floor { .. } => BuilderPlaceMessage::Floor(BuildersClubPlaceRoomItem { placement: self, confirmed }),
            BuilderSpot::Wall(_) => BuilderPlaceMessage::Wall(BuildersClubPlaceWallItem { placement: self, confirmed }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuilderPlaceMessage {
    Floor(BuildersClubPlaceRoomItem),
    Wall(BuildersClubPlaceWallItem),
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

    fn placement(spot: BuilderSpot) -> BuilderPlacement {
        BuilderPlacement { page_id: 7, offer_id: 42, extra: "x".into(), spot }
    }

    #[test]
    fn placement_warnings_round_trip_for_floor_and_wall() {
        for spot in [BuilderSpot::Floor { x: 3, y: 4, direction: 2 }, BuilderSpot::Wall(":w=1,2 l=3,4 r".into())] {
            let warning = BuildersClubPlacementWarning(placement(spot));
            let data = body(|w| warning.write(w));
            assert_eq!(BuildersClubPlacementWarning::parse(&mut Reader::new(&data)).unwrap(), warning);
        }
    }

    #[test]
    fn place_messages_carry_the_confirmation_flag_last() {
        let BuilderPlaceMessage::Floor(floor) = placement(BuilderSpot::Floor { x: 3, y: 4, direction: 2 }).place_message(true) else {
            panic!("floor expected")
        };
        let data = body(|w| floor.write(w));
        assert_eq!(parse_builder_place_room_item(&mut Reader::new(&data)).unwrap(), floor);
        let BuilderPlaceMessage::Wall(wall) = placement(BuilderSpot::Wall("l".into())).place_message(false) else {
            panic!("wall expected")
        };
        let data = body(|w| wall.write(w));
        assert_eq!(parse_builder_place_wall_item(&mut Reader::new(&data)).unwrap(), wall);
        let count = BuildersClubFurniCount { furni_count: 5 };
        let data = body(|w| count.write(w));
        assert_eq!(BuildersClubFurniCount::parse(&mut Reader::new(&data)).unwrap(), count);
    }
}
