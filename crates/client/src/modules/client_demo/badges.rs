use proto::messages::{Badge, BadgesFragment, RelationshipStatus, RelationshipStatusInfo, UserBadges, WornBadge};

use super::room::Sink;

const OWNED: [(&str, i32); 9] = [
    ("ADM", 6),
    ("ACH_Login5", 0),
    ("ACH_RoomEntry3", 0),
    ("ACH_Motto1", 0),
    ("ACH_AvatarLooks1", 0),
    ("ACH_RespectGiven2", 2),
    ("FAN", 3),
    ("UK183", 4),
    ("ACH_VipHC3", 0),
];
const USER_ID: i32 = 1;
const PEER_WORN: [&str; 3] = ["ACH_Login5", "FAN", "UK183"];
const LONG_HAIR: &str = "hr-3847-45.hd-600-1.ch-635-70.lg-716-66.sh-735-68";
const SIDE_HAIR: &str = "hr-5579-42.hd-600-10.ch-665-73.lg-695-73.sh-725-62";
const OWNER_COUNT: i32 = 250;
const RARITY_CYCLE: [i32; 8] = [0, 0, 0, 1, 0, 2, 3, 6];
pub const TOTAL: &str = "demo.badges";

#[derive(Clone)]
pub struct DemoBadges {
    worn: Vec<String>,
    owned: Vec<(String, i32)>,
}

impl Default for DemoBadges {
    fn default() -> Self {
        let owned = OWNED.map(|(code, rarity)| (code.to_string(), rarity)).into();
        Self { worn: vec!["ADM".into(), "ACH_Login5".into()], owned }
    }
}

fn rarity(code: &str) -> i32 {
    OWNED.iter().find(|(c, _)| *c == code).map_or(0, |(_, r)| *r)
}

impl DemoBadges {
    pub fn collecting(mut self, total: usize) -> Self {
        let numbered = (self.owned.len()..total).map(|i| (format!("DEMO{i}"), RARITY_CYCLE[i % RARITY_CYCLE.len()]));
        self.owned.extend(numbered);
        self
    }

    pub fn send_owned(&self, out: &mut impl Sink) -> Result<(), String> {
        let badges = self
            .owned
            .iter()
            .enumerate()
            .map(|(i, (code, rarity))| Badge { id: i as i32 + 1, code: code.clone(), owner_count: OWNER_COUNT, rarity: *rarity })
            .collect();
        out.send("Badges", |w| BadgesFragment { total: 1, index: 0, badges }.write(w))?;
        self.send_worn(out)
    }

    pub fn wear(&mut self, out: &mut impl Sink, worn: Vec<String>) -> Result<(), String> {
        self.worn = worn;
        self.send_worn(out)
    }

    pub fn send_selected(&self, out: &mut impl Sink, user_id: i32) -> Result<(), String> {
        if user_id == USER_ID {
            return self.send_worn(out);
        }
        let badges = PEER_WORN
            .iter()
            .enumerate()
            .map(|(i, code)| WornBadge { slot: i as i32 + 1, code: code.to_string(), owner_count: OWNER_COUNT, rarity: rarity(code) })
            .collect();
        out.send("UserBadges", |w| UserBadges { user_id, badges }.write(w))
    }

    pub fn send_relationships(&self, out: &mut impl Sink, user_id: i32) -> Result<(), String> {
        let relation = |status: i32, friend_count: i32, id: i32, name: &str, figure: &str| RelationshipStatus {
            status,
            friend_count,
            random_friend_id: id,
            random_friend_name: name.into(),
            random_friend_figure: figure.into(),
        };
        let statuses = if user_id == USER_ID {
            Vec::new()
        } else {
            vec![
                relation(1, 3, USER_ID, "Demo", "hr-115-42.hd-195-19.ch-3030-82.lg-275-1408.sh-295-62"),
                relation(2, 1, 3, "Ruth", LONG_HAIR),
                relation(3, 2, 4, "Vera", SIDE_HAIR),
            ]
        };
        out.send("RelationshipStatusInfo", |w| RelationshipStatusInfo { user_id, statuses }.write(w))
    }

    fn send_worn(&self, out: &mut impl Sink) -> Result<(), String> {
        let badges = self
            .worn
            .iter()
            .enumerate()
            .map(|(i, code)| WornBadge { slot: i as i32 + 1, code: code.clone(), owner_count: OWNER_COUNT, rarity: rarity(code) })
            .collect();
        out.send("UserBadges", |w| UserBadges { user_id: USER_ID, badges }.write(w))
    }
}
