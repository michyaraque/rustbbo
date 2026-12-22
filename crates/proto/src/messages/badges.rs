use crate::messages::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

pub const MAX_WORN_BADGES: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Badge {
    pub id: i32,
    pub code: String,
    pub owner_count: i32,
    pub rarity: i32,
}

impl Badge {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { id: r.int()?, code: r.string()?, owner_count: r.int()?, rarity: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.id).str(&self.code).int(self.owner_count).int(self.rarity);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadgesFragment {
    pub total: i32,
    pub index: i32,
    pub badges: Vec<Badge>,
}

pub fn parse_badges(r: &mut Reader) -> WireResult<BadgesFragment> {
    let (total, index) = (r.int()?, r.int()?);
    let badges = (0..r.int()?.max(0)).map(|_| Badge::parse(r)).collect::<WireResult<_>>()?;
    Ok(BadgesFragment { total, index, badges })
}

impl BadgesFragment {
    pub fn write(&self, w: &mut Writer) {
        w.int(self.total).int(self.index).int(self.badges.len() as i32);
        for b in &self.badges {
            b.write(w);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WornBadge {
    pub slot: i32,
    pub code: String,
    pub owner_count: i32,
    pub rarity: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserBadges {
    pub user_id: i32,
    pub badges: Vec<WornBadge>,
}

pub fn parse_user_badges(r: &mut Reader) -> WireResult<UserBadges> {
    let user_id = r.int()?;
    let badges = (0..r.int()?.max(0))
        .map(|_| Ok(WornBadge { slot: r.int()?, code: r.string()?, owner_count: r.int()?, rarity: r.int()? }))
        .collect::<WireResult<_>>()?;
    Ok(UserBadges { user_id, badges })
}

impl UserBadges {
    pub fn write(&self, w: &mut Writer) {
        w.int(self.user_id).int(self.badges.len() as i32);
        for b in &self.badges {
            w.int(b.slot).str(&b.code).int(b.owner_count).int(b.rarity);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AchievementLevelUp {
    pub kind: i32,
    pub level: i32,
    pub badge: Badge,
    pub points: i32,
    pub removed_badge: String,
    pub category: String,
    pub show_dialog: bool,
}

pub fn parse_achievement_level_up(r: &mut Reader) -> WireResult<AchievementLevelUp> {
    let (kind, level, badge_id, code, points) = (r.int()?, r.int()?, r.int()?, r.string()?, r.int()?);
    let (_reward, _reward_type, _user, _achievement) = (r.int()?, r.int()?, r.int()?, r.int()?);
    let (removed_badge, category, show_dialog) = (r.string()?, r.string()?, r.bool()?);
    let (owner_count, rarity) = (r.int()?, r.int()?);
    Ok(AchievementLevelUp {
        kind,
        level,
        badge: Badge { id: badge_id, code, owner_count, rarity },
        points,
        removed_badge,
        category,
        show_dialog,
    })
}

pub fn write_activated_badges(w: &mut Writer, worn: &[&str]) {
    for slot in 0..MAX_WORN_BADGES {
        w.int(slot as i32 + 1).str(worn.get(slot).copied().unwrap_or_default());
    }
}

pub fn parse_activated_badges(r: &mut Reader) -> WireResult<Vec<String>> {
    let mut worn = Vec::new();
    while r.remaining() > 0 {
        r.int()?;
        let code = r.string()?;
        if !code.is_empty() {
            worn.push(code);
        }
    }
    Ok(worn)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadgePointLimit {
    pub code: String,
    pub limit: i32,
}

pub fn parse_badge_point_limits(r: &mut Reader) -> WireResult<Vec<BadgePointLimit>> {
    let mut limits = Vec::new();
    for _ in 0..r.int()?.max(0) {
        let base = r.string()?;
        for _ in 0..r.int()?.max(0) {
            limits.push(BadgePointLimit { code: format!("ACH_{base}{}", r.int()?), limit: r.int()? });
        }
    }
    Ok(limits)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetBadgePointLimits;

impl Outgoing for GetBadgePointLimits {
    const NAME: &'static str = "GetBadgePointLimits";
    fn write(&self, _: &mut Writer) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut buf = Vec::new();
        let mut w = Writer::begin(&mut buf, 1);
        f(&mut w);
        w.finish();
        buf[6..].to_vec()
    }

    #[test]
    fn badges_round_trip() {
        let fragment =
            BadgesFragment { total: 1, index: 0, badges: vec![Badge { id: 3, code: "ACH_Login1".into(), owner_count: 10, rarity: 0 }] };
        assert_eq!(parse_badges(&mut Reader::new(&body(|w| fragment.write(w)))).unwrap(), fragment);
        let worn = UserBadges { user_id: 1, badges: vec![WornBadge { slot: 1, code: "ADM".into(), owner_count: 0, rarity: 2 }] };
        assert_eq!(parse_user_badges(&mut Reader::new(&body(|w| worn.write(w)))).unwrap(), worn);
        let b = body(|w| {
            w.int(1)
                .int(2)
                .int(9)
                .str("ACH_Login2")
                .int(10)
                .int(5)
                .int(0)
                .int(1)
                .int(4)
                .str("ACH_Login1")
                .str("identity")
                .bool(true)
                .int(3)
                .int(0);
        });
        let up = parse_achievement_level_up(&mut Reader::new(&b)).unwrap();
        assert_eq!((up.badge.code.as_str(), up.removed_badge.as_str(), up.badge.owner_count), ("ACH_Login2", "ACH_Login1", 3));
        let b = body(|w| write_activated_badges(w, &["ADM", "ACH_Login1"]));
        assert_eq!(parse_activated_badges(&mut Reader::new(&b)).unwrap(), vec!["ADM".to_string(), "ACH_Login1".to_string()]);
    }

    #[test]
    fn point_limits_name_every_level_of_a_badge() {
        let bytes = body(|w| {
            w.int(2).str("Login").int(2).int(1).int(5).int(2).int(10).str("Tester").int(0);
        });
        let limit = |code: &str, limit: i32| BadgePointLimit { code: code.into(), limit };
        assert_eq!(parse_badge_point_limits(&mut Reader::new(&bytes)).unwrap(), [limit("ACH_Login1", 5), limit("ACH_Login2", 10)]);
    }
}
