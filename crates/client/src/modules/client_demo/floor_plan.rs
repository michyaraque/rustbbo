use proto::messages::{RoomOccupiedTiles, UNSET};
use proto::wire::Reader;
use room::heightmap::FloorMap;

use super::room::{DOOR, DemoRoom, MODEL, Sink};

pub const HANDLED: [&str; 3] = ["GetRoomEntryTile", "GetOccupiedTiles", "UpdateFloorProperties"];
const BUILDERS_CLUB_SECONDS: i32 = 30 * 24 * 60 * 60;
const BUILDERS_CLUB_FURNI: i32 = 0;
const BUILDERS_CLUB_MAX_FURNI: i32 = 100;
const DOOR_DIRECTION: i32 = 2;

pub struct DemoFloorPlan {
    map: String,
    door: (i32, i32, i32),
    wall_height: i32,
    wall_thickness: i32,
    floor_thickness: i32,
}

impl Default for DemoFloorPlan {
    fn default() -> Self {
        Self { map: MODEL.into(), door: (DOOR.0, DOOR.1, DOOR_DIRECTION), wall_height: UNSET, wall_thickness: 0, floor_thickness: 0 }
    }
}

impl DemoFloorPlan {
    pub fn send_login(out: &mut impl Sink) -> Result<(), String> {
        out.send("BuildersClubSubscriptionStatus", |w| {
            w.int(BUILDERS_CLUB_SECONDS).int(BUILDERS_CLUB_FURNI).int(BUILDERS_CLUB_MAX_FURNI).int(BUILDERS_CLUB_SECONDS);
        })
    }

    pub fn enter_room(&self, out: &mut impl Sink) -> Result<(), String> {
        out.send("RoomVisualizationSettings", |w| {
            w.bool(false).int(self.wall_thickness).int(self.floor_thickness);
        })
    }

    pub fn handle(&mut self, out: &mut impl Sink, room: &mut DemoRoom, name: &str, r: &mut Reader) -> Result<(), String> {
        match name {
            "GetRoomEntryTile" => {
                let (x, y, dir) = self.door;
                out.send("RoomEntryTile", |w| {
                    w.int(x).int(y).int(dir);
                })
            }
            "GetOccupiedTiles" => {
                let mut tiles = Vec::new();
                for y in 0..room.map.height as i32 {
                    for x in 0..room.map.width as i32 {
                        if room.furni.iter().any(|f| f.covers(x, y)) {
                            tiles.push((x, y));
                        }
                    }
                }
                out.send("RoomOccupiedTiles", |w| RoomOccupiedTiles { tiles }.write(w))
            }
            "UpdateFloorProperties" => {
                self.map = r.string().unwrap_or_default();
                if r.remaining() > 0 {
                    let door = (r.int().unwrap_or(0), r.int().unwrap_or(0), r.int().unwrap_or(0));
                    self.door = door;
                    self.wall_thickness = r.int().unwrap_or(0);
                    self.floor_thickness = r.int().unwrap_or(0);
                    self.wall_height = if r.remaining() > 0 { r.int().unwrap_or(UNSET) } else { UNSET };
                }
                room.map = FloorMap::parse(&self.map, false, self.wall_height);
                self.send_floor(out, room)
            }
            _ => Ok(()),
        }
    }

    fn send_floor(&self, out: &mut impl Sink, room: &DemoRoom) -> Result<(), String> {
        let (width, height) = (room.map.width as i32, room.map.height as i32);
        out.send("HeightMap", |w| {
            w.int(width).int(width * height);
            for y in 0..height {
                for x in 0..width {
                    let h = room.map.get(x, y);
                    w.short(if h < 0 { -1 } else { (h * 256) as i16 });
                }
            }
        })?;
        out.send("FloorHeightMap", |w| {
            w.bool(false).int(self.wall_height).str(&self.map).int(0).int(-1).int(-1).float(0.0);
        })?;
        self.enter_room(out)
    }
}
