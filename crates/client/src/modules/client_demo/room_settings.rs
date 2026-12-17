use proto::messages::{
    DoorMode, FlatCategory, FloodFilter, ModerationLevel, RoomModerationSettings, RoomSettingsData, RoomUser, RoomUsers, SaveRoomSettings,
};
use proto::wire::Reader;

use super::room::Sink;

pub const HANDLED: [&str; 9] = [
    "GetUserFlatCats",
    "GetRoomSettings",
    "SaveRoomSettings",
    "GetFlatControllers",
    "AssignRights",
    "RemoveRights",
    "RemoveAllRights",
    "GetBannedUsersFromRoom",
    "UnbanUserFromRoom",
];

const CATEGORIES: [(i32, &str, bool); 4] =
    [(1, "Chat and discussion", true), (2, "Games", true), (3, "Building", true), (4, "Staff", false)];
const BANNED: [(i32, &str); 2] = [(40, "Quentin"), (41, "Rosa")];
const CONTROLLERS: [(i32, &str); 1] = [(3, "Nico")];

fn user((id, name): (i32, &str)) -> RoomUser {
    RoomUser { id, name: name.into() }
}

pub struct DemoRoomSettings {
    data: RoomSettingsData,
    controllers: Vec<RoomUser>,
    banned: Vec<RoomUser>,
}

impl Default for DemoRoomSettings {
    fn default() -> Self {
        Self {
            data: RoomSettingsData {
                room_id: 1,
                name: "Demo room".into(),
                description: "Demo room by Demo".into(),
                door: DoorMode::Open,
                category_id: 1,
                maximum_visitors: 25,
                maximum_visitors_limit: 50,
                tags: vec!["rust".into(), "demo".into()],
                trade_mode: 2,
                allow_pets: true,
                allow_food_consume: false,
                allow_walk_through: true,
                hide_walls: false,
                wall_thickness: 0,
                floor_thickness: 0,
                flood_filter: FloodFilter::Normal,
                leave_on_door_tile: true,
                idle_sleep: false,
                idle_sleep_timeout: 0,
                idle_autokick: false,
                idle_autokick_timeout: 0,
                mute_all_pets: false,
                moderation: RoomModerationSettings {
                    who_can_mute: ModerationLevel::None,
                    who_can_kick: ModerationLevel::All,
                    who_can_ban: ModerationLevel::None,
                },
                hidden_by_builders_club: false,
            },
            controllers: CONTROLLERS.into_iter().map(user).collect(),
            banned: BANNED.into_iter().map(user).collect(),
        }
    }
}

impl DemoRoomSettings {
    fn apply(&mut self, save: SaveRoomSettings) {
        let d = &mut self.data;
        d.name = save.name;
        d.description = save.description;
        d.door = DoorMode::from_wire(save.door);
        d.category_id = save.category_id;
        d.maximum_visitors = save.maximum_visitors;
        d.tags = save.tags;
        d.trade_mode = save.trade_mode;
        (d.allow_pets, d.allow_food_consume, d.allow_walk_through, d.hide_walls) =
            (save.allow_pets, save.allow_food_consume, save.allow_walk_through, save.hide_walls);
        (d.wall_thickness, d.floor_thickness, d.flood_filter) =
            (save.wall_thickness, save.floor_thickness, FloodFilter::from_wire(save.flood_filter));
        d.moderation = save.moderation;
        (d.leave_on_door_tile, d.idle_sleep, d.idle_sleep_timeout) = (save.leave_on_door_tile, save.idle_sleep, save.idle_sleep_timeout);
        (d.idle_autokick, d.idle_autokick_timeout, d.mute_all_pets) = (save.idle_autokick, save.idle_autokick_timeout, save.mute_all_pets);
    }

    fn removed(&mut self, out: &mut impl Sink, ids: &[i32]) -> Result<(), String> {
        for &id in ids {
            self.controllers.retain(|u| u.id != id);
            out.send("FlatControllerRemoved", |w| {
                w.int(self.data.room_id).int(id);
            })?;
        }
        Ok(())
    }

    pub fn handle(&mut self, out: &mut impl Sink, name: &str, r: &mut Reader, friends: &[(i32, &str, bool, &str)]) -> Result<(), String> {
        let room = self.data.room_id;
        match name {
            "GetUserFlatCats" => out.send("UserFlatCats", |w| {
                w.int(CATEGORIES.len() as i32);
                for (id, name, visible) in CATEGORIES {
                    let category = FlatCategory {
                        id,
                        name: name.into(),
                        visible,
                        automatic: false,
                        automatic_key: String::new(),
                        global_key: String::new(),
                        staff_only: !visible,
                    };
                    category.write(w);
                }
            }),
            "GetRoomSettings" if r.int().unwrap_or(0) == room => out.send("RoomSettingsData", |w| self.data.write(w)),
            "SaveRoomSettings" => {
                let Ok(save) = SaveRoomSettings::parse(r) else { return Ok(()) };
                if save.room_id != room {
                    return Ok(());
                }
                self.apply(save);
                out.send("RoomSettingsSaved", |w| {
                    w.int(room);
                })?;
                out.send("RoomInfoUpdated", |w| {
                    w.int(room);
                })
            }
            "GetFlatControllers" => out.send("FlatControllers", |w| RoomUsers { room_id: room, users: self.controllers.clone() }.write(w)),
            "AssignRights" => {
                let id = r.int().unwrap_or(0);
                let Some(&(id, name, _, _)) = friends.iter().find(|f| f.0 == id) else { return Ok(()) };
                let added = user((id, name));
                self.controllers.push(added.clone());
                out.send("FlatControllerAdded", |w| {
                    w.int(room);
                    added.write(w);
                })
            }
            "RemoveRights" => {
                let count = r.int().unwrap_or(0).max(0);
                let ids: Vec<i32> = (0..count).filter_map(|_| r.int().ok()).collect();
                self.removed(out, &ids)
            }
            "RemoveAllRights" => {
                let ids: Vec<i32> = self.controllers.iter().map(|u| u.id).collect();
                self.removed(out, &ids)
            }
            "GetBannedUsersFromRoom" => {
                out.send("BannedUsersFromRoom", |w| RoomUsers { room_id: room, users: self.banned.clone() }.write(w))
            }
            "UnbanUserFromRoom" => {
                let id = r.int().unwrap_or(0);
                self.banned.retain(|u| u.id != id);
                out.send("UserUnbannedFromRoom", |w| {
                    w.int(room).int(id);
                })
            }
            _ => Ok(()),
        }
    }
}
