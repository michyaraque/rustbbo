use proto::messages::{Badge, BadgesFragment, RelationshipStatus, RelationshipStatusInfo, UserBadges, WornBadge};

use super::room::Sink;

const OWNED: [(&str, i32); 8] = [
    ("ADM", 6),
    ("ACH_Login5", 0),
    ("ACH_RoomEntry3", 0),
    ("ACH_Motto1", 0),
    ("ACH_AvatarLooks1", 0),
    ("ACH_RespectGiven2", 2),
    ("FAN", 3),
    ("UK183", 4),
];
const USER_ID: i32 = 1;
const PEER_WORN: [&str; 3] = ["ACH_Login5", "FAN", "UK183"];
const OWNER_COUNT: i32 = 250;

#[derive(Clone)]
pub struct DemoBadges {
    worn: Vec<String>,
}

impl Default for DemoBadges {
    fn default() -> Self {
        Self { worn: vec!["ADM".into(), "ACH_Login5".into()] }
    }
}

fn rarity(code: &str) -> i32 {
    OWNED.iter().find(|(c, _)| *c == code).map_or(0, |(_, r)| *r)
}

impl DemoBadges {
    pub fn send_owned(&self, out: &mut impl Sink) -> Result<(), String> {
        let badges = OWNED
            .iter()
            .enumerate()
            .map(|(i, &(code, rarity))| Badge { id: i as i32 + 1, code: code.into(), owner_count: OWNER_COUNT, rarity })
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
        let heart = RelationshipStatus {
            status: 1,
            friend_count: 3,
            random_friend_id: USER_ID,
            random_friend_name: "Demo".into(),
            random_friend_figure: "hr-115-42.hd-195-19.ch-3030-82.lg-275-1408.sh-295-62".into(),
        };
        let statuses = if user_id == USER_ID { Vec::new() } else { vec![heart] };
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
