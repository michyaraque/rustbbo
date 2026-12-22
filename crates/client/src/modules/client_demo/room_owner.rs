use proto::messages::{
    RAID_SETTINGS_SAVED, RaidProtectionRules, RaidProtectionSettings, RaidProtectionSettingsResult, SaveRaidProtectionSettings,
};
use proto::wire::Reader;

use super::groups::int;
use super::room::Sink;

pub const HANDLED: [&str; 6] = [
    "GetRaidProtectionSettings",
    "SaveRaidProtectionSettings",
    "GetCustomRoomFilter",
    "UpdateRoomFilter",
    "EditEvent",
    "UpdateRoomCategoryAndTradeSettings",
];
pub const PASSWORD: &str = "demo";

const LIMIT_COMMAND: &str = ":roomlimit";
const CATEGORY_COMMAND: &str = ":roomcategory";
const EVENT_COMMAND: &str = ":roomevent";
const ROOM_LIMIT: i32 = 25;
const WRONG_PASSWORD: i32 = -100_002;
const FILTERED_WORD: &str = "bobba";
const NAME_FILTERED: i32 = 0;
const EVENT_MINUTES: (i32, i32) = (10, 110);

pub struct DemoRoomOwner {
    room_id: i32,
    raid: RaidProtectionRules,
    last_raid_at: i32,
    words: Vec<String>,
}

impl Default for DemoRoomOwner {
    fn default() -> Self {
        Self {
            room_id: 0,
            raid: RaidProtectionRules {
                enabled: false,
                detection_sensitivity: 1,
                action: 1,
                ban_seconds: 3600,
                guard_enabled: true,
                guard_seconds: 900,
                guard_sensitivity: 2,
            },
            last_raid_at: 1_765_036_000,
            words: ["plum", "turnip", "marmalade", "gherkin", "porridge", "trombone"].map(String::from).to_vec(),
        }
    }
}

pub fn send_event(out: &mut impl Sink, room_id: i32, name: &str, description: &str) -> Result<(), String> {
    out.send("RoomEvent", |w| {
        w.int(1).int(1).str("Demo").int(room_id).int(1).str(name).str(description).int(EVENT_MINUTES.0).int(EVENT_MINUTES.1).int(1);
    })
}

pub fn wrong_password(out: &mut impl Sink) -> Result<(), String> {
    out.send("GenericError", |w| {
        w.int(WRONG_PASSWORD);
    })?;
    out.send("CloseConnection", |_| {})
}

impl DemoRoomOwner {
    pub fn enter(&mut self, out: &mut impl Sink, room_id: i32, owned: bool) -> Result<(), String> {
        self.room_id = room_id;
        out.send("RaidProtectionCapability", |w| {
            w.int(room_id).bool(owned);
        })
    }

    fn raid_settings(&self) -> RaidProtectionSettings {
        RaidProtectionSettings { room_id: self.room_id, rules: self.raid, incident_active: false, last_raid_at: self.last_raid_at }
    }

    pub fn handle(&mut self, out: &mut impl Sink, name: &str, r: &mut Reader) -> Result<(), String> {
        match name {
            "GetRaidProtectionSettings" => out.send("RaidProtectionSettings", |w| self.raid_settings().write(w)),
            "SaveRaidProtectionSettings" => {
                let Ok(save) = SaveRaidProtectionSettings::parse(r) else { return Ok(()) };
                self.raid = save.rules;
                let result = RaidProtectionSettingsResult { code: RAID_SETTINGS_SAVED, settings: self.raid_settings() };
                out.send("RaidProtectionSettingsResult", |w| result.write(w))
            }
            "GetCustomRoomFilter" => out.send("RoomFilterSettings", |w| {
                w.int(self.words.len() as i32);
                for word in &self.words {
                    w.str(word);
                }
            }),
            "UpdateRoomFilter" => {
                let (_room, add, word) = (int(r), r.bool().unwrap_or(false), r.string().unwrap_or_default());
                self.words.retain(|known| *known != word);
                if add {
                    self.words.push(word);
                }
                Ok(())
            }
            "EditEvent" => {
                let (_ad, name, description) = (int(r), r.string().unwrap_or_default(), r.string().unwrap_or_default());
                if name.contains(FILTERED_WORD) {
                    return out.send("RoomAdError", |w| {
                        w.int(NAME_FILTERED).str(&name.replace(FILTERED_WORD, "*****"));
                    });
                }
                send_event(out, self.room_id, &name, &description)
            }
            _ => Ok(()),
        }
    }

    pub fn command(&self, out: &mut impl Sink, text: &str) -> Result<bool, String> {
        match text {
            LIMIT_COMMAND => out.send("CanCreateRoom", |w| {
                w.int(1).int(ROOM_LIMIT);
            })?,
            CATEGORY_COMMAND => out.send("ShowEnforceRoomCategoryDialog", |w| {
                w.int(0);
            })?,
            EVENT_COMMAND => out.send("CanCreateRoomEvent", |w| {
                w.bool(false).int(4);
            })?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}
