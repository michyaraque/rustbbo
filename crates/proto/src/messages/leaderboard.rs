use crate::messages::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum BadgeLeaderboardKind {
    #[default]
    TotalBadges,
    BadgesByRarity,
    AchievementLevel,
    Other(i32),
}

impl BadgeLeaderboardKind {
    pub fn from_wire(v: i32) -> Self {
        match v {
            0 => Self::TotalBadges,
            1 => Self::BadgesByRarity,
            2 => Self::AchievementLevel,
            other => Self::Other(other),
        }
    }

    pub fn to_wire(self) -> i32 {
        match self {
            Self::TotalBadges => 0,
            Self::BadgesByRarity => 1,
            Self::AchievementLevel => 2,
            Self::Other(v) => v,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BadgeLeaderboardEntry {
    pub user_id: i32,
    pub user_name: String,
    pub figure: String,
    pub rank: i32,
    pub score: i32,
}

impl BadgeLeaderboardEntry {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { user_id: r.int()?, user_name: r.string()?, figure: r.string()?, rank: r.int()?, score: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.user_id).str(&self.user_name).str(&self.figure).int(self.rank).int(self.score);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BadgeLeaderboardResult {
    pub kind: BadgeLeaderboardKind,
    pub rarity: i32,
    pub page: i32,
    pub size: i32,
    pub total_entries: i32,
    pub entries: Vec<BadgeLeaderboardEntry>,
    pub own_entry: Option<BadgeLeaderboardEntry>,
}

impl BadgeLeaderboardResult {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (kind, rarity, page, size, total_entries) = (r.int()?, r.int()?, r.int()?, r.int()?, r.int()?);
        let entries = (0..r.int()?.max(0)).map(|_| BadgeLeaderboardEntry::parse(r)).collect::<WireResult<_>>()?;
        let own_entry = if r.bool()? { Some(BadgeLeaderboardEntry::parse(r)?) } else { None };
        Ok(Self { kind: BadgeLeaderboardKind::from_wire(kind), rarity, page, size, total_entries, entries, own_entry })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.kind.to_wire()).int(self.rarity).int(self.page).int(self.size).int(self.total_entries);
        w.int(self.entries.len() as i32);
        for e in &self.entries {
            e.write(w);
        }
        w.bool(self.own_entry.is_some());
        if let Some(own) = &self.own_entry {
            own.write(w);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetBadgeLeaderboard {
    pub kind: BadgeLeaderboardKind,
    pub rarity: i32,
    pub chunk: i32,
    pub size: i32,
}

impl GetBadgeLeaderboard {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { kind: BadgeLeaderboardKind::from_wire(r.int()?), rarity: r.int()?, chunk: r.int()?, size: r.int()? })
    }
}

impl Outgoing for GetBadgeLeaderboard {
    const NAME: &'static str = "GetBadgeLeaderboard";
    fn write(&self, w: &mut Writer) {
        w.int(self.kind.to_wire()).int(self.rarity).int(self.chunk).int(self.size);
    }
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

    fn entry(user_id: i32, rank: i32) -> BadgeLeaderboardEntry {
        BadgeLeaderboardEntry { user_id, user_name: format!("Pino{user_id}"), figure: "hd-180-1".into(), rank, score: 100 - rank }
    }

    #[test]
    fn results_round_trip_with_and_without_an_own_entry() {
        let mut result = BadgeLeaderboardResult {
            kind: BadgeLeaderboardKind::BadgesByRarity,
            rarity: 3,
            page: 1,
            size: 50,
            total_entries: 72,
            entries: vec![entry(1, 51), entry(2, 52)],
            own_entry: Some(entry(9, 60)),
        };
        assert_eq!(BadgeLeaderboardResult::parse(&mut Reader::new(&body(|w| result.write(w)))).unwrap(), result);
        result.own_entry = None;
        assert_eq!(BadgeLeaderboardResult::parse(&mut Reader::new(&body(|w| result.write(w)))).unwrap(), result);
    }

    #[test]
    fn requests_write_kind_rarity_chunk_and_size() {
        let request = GetBadgeLeaderboard { kind: BadgeLeaderboardKind::AchievementLevel, rarity: -1, chunk: 2, size: 50 };
        let b = body(|w| request.write(w));
        assert_eq!(
            b,
            body(|w| {
                w.int(2).int(-1).int(2).int(50);
            })
        );
        assert_eq!(GetBadgeLeaderboard::parse(&mut Reader::new(&b)).unwrap(), request);
        assert_eq!(BadgeLeaderboardKind::from_wire(7), BadgeLeaderboardKind::Other(7));
    }
}
