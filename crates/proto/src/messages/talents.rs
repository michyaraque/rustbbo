use crate::messages::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

pub const TALENT_CITIZENSHIP: &str = "citizenship";
pub const TALENT_HELPER: &str = "helper";
pub const PERK_CITIZEN: &str = "CITIZEN";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TalentState {
    Locked,
    Ongoing,
    Achieved,
}

impl TalentState {
    fn from_wire(state: i32) -> Self {
        match state {
            1 => Self::Ongoing,
            2 => Self::Achieved,
            _ => Self::Locked,
        }
    }

    fn wire(self) -> i32 {
        match self {
            Self::Locked => 0,
            Self::Ongoing => 1,
            Self::Achieved => 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TalentTask {
    pub achievement_id: i32,
    pub required_level: i32,
    pub badge: String,
    pub state: TalentState,
    pub score: i32,
    pub total_score: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TalentProduct {
    pub code: String,
    pub vip_days: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TalentRewards {
    pub perks: Vec<String>,
    pub products: Vec<TalentProduct>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TalentLevel {
    pub level: i32,
    pub state: TalentState,
    pub tasks: Vec<TalentTask>,
    pub rewards: TalentRewards,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TalentTrack {
    pub name: String,
    pub levels: Vec<TalentLevel>,
    current: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TalentLevelUp {
    pub track: String,
    pub level: i32,
    pub rewards: TalentRewards,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TalentTrackLevel {
    pub track: String,
    pub level: i32,
    pub max_level: i32,
}

fn list<T>(r: &mut Reader, item: impl Fn(&mut Reader) -> WireResult<T>) -> WireResult<Vec<T>> {
    (0..r.int()?.max(0)).map(|_| item(r)).collect()
}

impl TalentTask {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            achievement_id: r.int()?,
            required_level: r.int()?,
            badge: r.string()?,
            state: TalentState::from_wire(r.int()?),
            score: r.int()?,
            total_score: r.int()?,
        })
    }

    fn write(&self, w: &mut Writer) {
        w.int(self.achievement_id).int(self.required_level).str(&self.badge);
        w.int(self.state.wire()).int(self.score).int(self.total_score);
    }
}

impl TalentRewards {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        let perks = list(r, |r| r.string())?;
        let products = list(r, |r| Ok(TalentProduct { code: r.string()?, vip_days: r.int()? }))?;
        Ok(Self { perks, products })
    }

    fn write(&self, w: &mut Writer) {
        w.int(self.perks.len() as i32);
        for perk in &self.perks {
            w.str(perk);
        }
        w.int(self.products.len() as i32);
        for product in &self.products {
            w.str(&product.code).int(product.vip_days);
        }
    }
}

impl TalentLevel {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        let (level, state) = (r.int()?, TalentState::from_wire(r.int()?));
        Ok(Self { level, state, tasks: list(r, TalentTask::parse)?, rewards: TalentRewards::parse(r)? })
    }

    fn progress(&self) -> f64 {
        let achieved = self.tasks.iter().filter(|task| task.state == TalentState::Achieved).count();
        if achieved == 0 { 0.0 } else { achieved as f64 / self.tasks.len() as f64 }
    }
}

impl TalentTrack {
    pub fn new(name: String, levels: Vec<TalentLevel>) -> Self {
        let current = levels.iter().rposition(|level| level.state == TalentState::Ongoing).unwrap_or(0);
        Self { name, levels, current }
    }

    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self::new(r.string()?, list(r, TalentLevel::parse)?))
    }

    pub fn write(&self, w: &mut Writer) {
        w.str(&self.name).int(self.levels.len() as i32);
        for level in &self.levels {
            w.int(level.level).int(level.state.wire()).int(level.tasks.len() as i32);
            level.tasks.iter().for_each(|task| task.write(w));
            level.rewards.write(w);
        }
    }

    pub fn remove_first_level(&mut self) {
        if !self.levels.is_empty() {
            self.levels.remove(0);
        }
        self.current = self.current.saturating_sub(1);
    }

    pub fn progress_per_level(&self) -> f64 {
        if self.levels.is_empty() { 0.0 } else { 1.0 / self.levels.len() as f64 }
    }

    pub fn progress(&self) -> f64 {
        let Some(level) = self.levels.get(self.current) else { return 0.0 };
        ((self.current as f64 + level.progress()) * self.progress_per_level()).clamp(0.0, 1.0)
    }

    pub fn task(&self, achievement_id: i32) -> Option<&TalentTask> {
        let open = self.levels.iter().rev().filter(|level| level.state != TalentState::Locked);
        open.flat_map(|level| level.tasks.iter().find(|task| task.achievement_id == achievement_id)).next()
    }
}

impl TalentLevelUp {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { track: r.string()?, level: r.int()?, rewards: TalentRewards::parse(r)? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.str(&self.track).int(self.level);
        self.rewards.write(w);
    }
}

impl TalentTrackLevel {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { track: r.string()?, level: r.int()?, max_level: r.int()? })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetTalentTrack(pub String);

impl Outgoing for GetTalentTrack {
    const NAME: &'static str = "GetTalentTrack";
    fn write(&self, w: &mut Writer) {
        w.str(&self.0);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetTalentTrackLevel(pub String);

impl Outgoing for GetTalentTrackLevel {
    const NAME: &'static str = "GetTalentTrackLevel";
    fn write(&self, w: &mut Writer) {
        w.str(&self.0);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuideAdvertisementRead;

impl Outgoing for GuideAdvertisementRead {
    const NAME: &'static str = "GuideAdvertisementRead";
    fn write(&self, _: &mut Writer) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(id: i32, state: TalentState) -> TalentTask {
        TalentTask { achievement_id: id, required_level: 1, badge: format!("TST_Task{id}"), state, score: 1, total_score: 4 }
    }

    fn level(level: i32, state: TalentState, tasks: Vec<TalentTask>) -> TalentLevel {
        let rewards = TalentRewards { perks: vec!["TRADE".into()], products: vec![TalentProduct { code: "lamp".into(), vip_days: 7 }] };
        TalentLevel { level, state, tasks, rewards }
    }

    fn track() -> TalentTrack {
        use TalentState::{Achieved, Locked, Ongoing};
        let levels = vec![
            level(0, Achieved, vec![task(1, Achieved)]),
            level(1, Ongoing, vec![task(2, Achieved), task(3, Ongoing)]),
            level(2, Locked, vec![task(4, Locked)]),
            level(3, Locked, Vec::new()),
        ];
        TalentTrack::new(TALENT_HELPER.into(), levels)
    }

    #[test]
    fn tracks_and_level_ups_round_trip() {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        track().write(&mut w);
        let up = TalentLevelUp { track: TALENT_CITIZENSHIP.into(), level: 2, rewards: level(1, TalentState::Locked, Vec::new()).rewards };
        up.write(&mut w);
        w.finish();
        let mut r = Reader::new(&out[6..]);
        assert_eq!(TalentTrack::parse(&mut r).unwrap(), track());
        assert_eq!(TalentLevelUp::parse(&mut r).unwrap(), up);
    }

    #[test]
    fn progress_counts_the_levels_and_the_achieved_tasks_of_the_current_one() {
        let mut track = track();
        assert_eq!((track.progress_per_level(), track.progress()), (0.25, 0.375));
        track.remove_first_level();
        assert_eq!((track.levels.len(), (track.progress() * 6.0).round()), (3, 1.0));
        assert_eq!(TalentTrack::default().progress(), 0.0);
    }

    #[test]
    fn only_tasks_of_open_levels_are_found() {
        assert_eq!(track().task(3).map(|task| task.badge.clone()), Some("TST_Task3".into()));
        assert!(track().task(4).is_none());
    }
}
