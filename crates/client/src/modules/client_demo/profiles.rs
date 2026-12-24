use ahash::AHashSet;
use proto::messages::{BadgeRarityCount, BlockUpdate, ExtendedProfile, OnlineStatus};
use proto::wire::Reader;

use super::groups::DemoGroups;
use super::messenger::FRIENDS;
use super::room::Sink;

const OWN_ID: i32 = 1;
const OWN_FAVOURITE: i32 = 7;

pub const HANDLED: [&str; 7] = [
    "GetExtendedProfile",
    "GetExtendedProfileByName",
    "SelectFavouriteGroup",
    "DeselectFavouriteGroup",
    "BlockListInit",
    "BlockUser",
    "UnblockUser",
];

struct Person {
    id: i32,
    name: &'static str,
    motto: &'static str,
    figure: &'static str,
    created: &'static str,
    online: OnlineStatus,
    last_access: i32,
    hidden: bool,
}

const PEOPLE: [Person; 4] = [
    Person {
        id: OWN_ID,
        name: "Demo",
        motto: "Rust",
        figure: "hr-115-42.hd-195-19.ch-3030-82.lg-275-1408.sh-295-62",
        created: "01-03-2019",
        online: OnlineStatus::Online,
        last_access: 0,
        hidden: false,
    },
    Person {
        id: 2,
        name: "Alma",
        motto: "hola, example.com",
        figure: "hr-3090-45.hd-600-10.ch-665-92.lg-700-110.sh-725-62",
        created: "14-07-2020",
        online: OnlineStatus::Online,
        last_access: 5400,
        hidden: false,
    },
    Person {
        id: 3,
        name: "Ruth",
        motto: "robe",
        figure: "hr-515-33.hd-600-1.ch-635-70.lg-716-66.sh-735-68.cc-6573-73-90.ha-1003-88",
        created: "22-11-2021",
        online: OnlineStatus::Hidden,
        last_access: 3 * 86400,
        hidden: false,
    },
    Person {
        id: 4,
        name: "Vera",
        motto: "away",
        figure: "hr-545-40.hd-600-10.ch-665-73.lg-695-73.sh-725-62",
        created: "05-05-2022",
        online: OnlineStatus::Offline,
        last_access: 40 * 86400,
        hidden: true,
    },
];

const BLOCK_COMMAND: &str = ":block ";

#[derive(Default)]
pub struct DemoProfiles {
    favourite: Option<i32>,
    blocked: AHashSet<i32>,
}

impl DemoProfiles {
    pub fn command(&mut self, out: &mut impl Sink, text: &str) -> Result<bool, String> {
        let Some(id) = text.strip_prefix(BLOCK_COMMAND).and_then(|id| id.trim().parse().ok()) else { return Ok(false) };
        self.blocked.insert(id);
        out.send("BlockUserUpdate", |w| BlockUpdate::Blocked(id).write(w))?;
        Ok(true)
    }

    fn favourite(&self) -> i32 {
        self.favourite.unwrap_or(OWN_FAVOURITE)
    }

    fn profile(&self, person: &Person, groups: &DemoGroups) -> ExtendedProfile {
        let own = person.id == OWN_ID;
        let favourite = if own { self.favourite() } else { 0 };
        ExtendedProfile {
            user_id: person.id,
            name: person.name.into(),
            figure: person.figure.into(),
            motto: person.motto.into(),
            creation_date: person.created.into(),
            achievement_score: 120 + person.id * 15,
            friend_count: if own { FRIENDS.len() as i32 } else { person.id },
            is_friend: FRIENDS.iter().any(|f| f.0 == person.id),
            friend_request_sent: false,
            online: person.online,
            groups: groups.entries_for(person.id, favourite),
            last_access_seconds: if own { -1 } else { person.last_access },
            open_window: true,
            hidden: person.hidden,
            account_level: 10 + person.id,
            star_gems: person.id * 3,
            total_badges: 8 + person.id,
            achievement_level: person.id,
            rarity_counts: vec![BadgeRarityCount { rarity: 2, count: 1 }],
            total_badges_rank: if own { 42 } else { -1 },
            ..ExtendedProfile::default()
        }
    }

    fn send(&self, out: &mut impl Sink, person: Option<&Person>, groups: &DemoGroups, opens: bool) -> Result<(), String> {
        let Some(person) = person else { return Ok(()) };
        let profile = ExtendedProfile { open_window: opens, ..self.profile(person, groups) };
        out.send("ExtendedProfile", |w| profile.write(w))
    }

    pub fn handle(&mut self, out: &mut impl Sink, name: &str, r: &mut Reader, groups: &DemoGroups) -> Result<(), String> {
        match name {
            "GetExtendedProfile" => {
                let (id, opens) = (r.int().unwrap_or(0), r.bool().unwrap_or(true));
                self.send(out, PEOPLE.iter().find(|p| p.id == id), groups, opens)
            }
            "GetExtendedProfileByName" => {
                let name = r.string().unwrap_or_default();
                self.send(out, PEOPLE.iter().find(|p| p.name.eq_ignore_ascii_case(&name)), groups, true)
            }
            "SelectFavouriteGroup" | "DeselectFavouriteGroup" => {
                let id = r.int().unwrap_or(0);
                self.favourite = Some(if name == "SelectFavouriteGroup" { id } else { 0 });
                out.send("ExtendedProfileChanged", |w| {
                    w.int(OWN_ID);
                })
            }
            "BlockListInit" => {
                let blocked: Vec<i32> = self.blocked.iter().copied().collect();
                out.send("BlockList", |w| {
                    w.int(blocked.len() as i32);
                    for id in &blocked {
                        w.int(*id);
                    }
                })
            }
            "BlockUser" | "UnblockUser" => {
                let id = r.int().unwrap_or(0);
                let update = if name == "BlockUser" {
                    self.blocked.insert(id);
                    BlockUpdate::Blocked(id)
                } else {
                    self.blocked.remove(&id);
                    BlockUpdate::Unblocked(id)
                };
                out.send("BlockUserUpdate", |w| update.write(w))
            }
            _ => Ok(()),
        }
    }
}
