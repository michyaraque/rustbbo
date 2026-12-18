use super::users::{Outgoing, empty_message};
use crate::wire::{Reader, WireResult, Writer};

empty_message!(GetRoomEntryTile, GetOccupiedTiles);

pub const UNSET: i32 = -1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateFloorProperties {
    pub map: String,
    pub door_x: i32,
    pub door_y: i32,
    pub door_direction: i32,
    pub wall_thickness: i32,
    pub floor_thickness: i32,
    pub wall_height: i32,
}

impl UpdateFloorProperties {
    pub fn map_only(map: String) -> Self {
        Self { map, door_x: UNSET, door_y: UNSET, door_direction: UNSET, wall_thickness: UNSET, floor_thickness: UNSET, wall_height: UNSET }
    }
}

impl Outgoing for UpdateFloorProperties {
    const NAME: &'static str = "UpdateFloorProperties";
    fn write(&self, w: &mut Writer) {
        w.str(&self.map);
        let door = [self.door_x, self.door_y, self.door_direction, self.wall_thickness, self.floor_thickness];
        if door.iter().all(|&v| v == UNSET) {
            return;
        }
        for v in door {
            w.int(v);
        }
        if self.wall_height != UNSET {
            w.int(self.wall_height);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RoomOccupiedTiles {
    pub tiles: Vec<(i32, i32)>,
}

impl RoomOccupiedTiles {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let count = r.int()?.max(0) as usize;
        let mut tiles = Vec::with_capacity(count.min(r.remaining() / 8));
        for _ in 0..count {
            tiles.push((r.int()?, r.int()?));
        }
        Ok(Self { tiles })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.tiles.len() as i32);
        for &(x, y) in &self.tiles {
            w.int(x).int(y);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BuildersClubSubscriptionStatus {
    pub seconds_left: i32,
    pub furni_limit: i32,
    pub max_furni_limit: i32,
    pub seconds_left_with_grace: i32,
}

impl BuildersClubSubscriptionStatus {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (seconds_left, furni_limit, max_furni_limit) = (r.int()?, r.int()?, r.int()?);
        let seconds_left_with_grace = if r.remaining() > 0 { r.int()? } else { seconds_left };
        Ok(Self { seconds_left, furni_limit, max_furni_limit, seconds_left_with_grace })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.seconds_left).int(self.furni_limit).int(self.max_furni_limit).int(self.seconds_left_with_grace);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Perk {
    pub code: String,
    pub error_message: String,
    pub allowed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PerkAllowances {
    pub perks: Vec<Perk>,
}

pub const PERK_BUILDER_AT_WORK: &str = "BUILDER_AT_WORK";

impl PerkAllowances {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let count = r.int()?.max(0) as usize;
        let mut perks = Vec::with_capacity(count.min(r.remaining() / 9));
        for _ in 0..count {
            perks.push(Perk { code: r.string()?, error_message: r.string()?, allowed: r.bool()? });
        }
        Ok(Self { perks })
    }

    pub fn is_allowed(&self, code: &str) -> bool {
        self.perks.iter().find(|p| p.code == code).is_some_and(|p| p.allowed)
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
    fn floor_properties_send_only_the_fields_that_are_set() {
        let full = UpdateFloorProperties {
            map: "x00\r000\r".into(),
            door_x: 0,
            door_y: 1,
            door_direction: 2,
            wall_thickness: -2,
            floor_thickness: 1,
            wall_height: 5,
        };
        assert_eq!(
            written(&full),
            body(|w| {
                w.str("x00\r000\r").int(0).int(1).int(2).int(-2).int(1).int(5);
            })
        );
        let no_height = UpdateFloorProperties { wall_height: UNSET, ..full.clone() };
        assert_eq!(
            written(&no_height),
            body(|w| {
                w.str("x00\r000\r").int(0).int(1).int(2).int(-2).int(1);
            })
        );
        assert_eq!(
            written(&UpdateFloorProperties::map_only("0\r".into())),
            body(|w| {
                w.str("0\r");
            })
        );
        assert!(written(&GetRoomEntryTile).is_empty());
        assert!(written(&GetOccupiedTiles).is_empty());
    }

    #[test]
    fn occupied_tiles_round_trip() {
        let tiles = RoomOccupiedTiles { tiles: vec![(3, 4), (5, 6)] };
        let data = body(|w| tiles.write(w));
        assert_eq!(RoomOccupiedTiles::parse(&mut Reader::new(&data)).unwrap(), tiles);
    }

    #[test]
    fn builders_club_status_defaults_the_grace_to_the_seconds_left() {
        let short = body(|w| {
            w.int(120).int(50).int(100);
        });
        let status = BuildersClubSubscriptionStatus::parse(&mut Reader::new(&short)).unwrap();
        assert_eq!((status.seconds_left, status.seconds_left_with_grace), (120, 120));
        let long = body(|w| {
            w.int(120).int(50).int(100).int(300);
        });
        assert_eq!(BuildersClubSubscriptionStatus::parse(&mut Reader::new(&long)).unwrap().seconds_left_with_grace, 300);
    }

    #[test]
    fn perks_answer_whether_a_code_is_allowed() {
        let data = body(|w| {
            w.int(2).str(PERK_BUILDER_AT_WORK).str("").bool(true).str("TRADE").str("requirement.unfulfilled").bool(false);
        });
        let perks = PerkAllowances::parse(&mut Reader::new(&data)).unwrap();
        assert!(perks.is_allowed(PERK_BUILDER_AT_WORK));
        assert!(!perks.is_allowed("TRADE"));
        assert!(!perks.is_allowed("MISSING"));
    }
}
