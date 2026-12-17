use proto::messages::{Badge, BadgesFragment, UserBadges, WornBadge};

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
