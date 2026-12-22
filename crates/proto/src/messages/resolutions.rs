use crate::messages::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

const SELECTABLE: i32 = 0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolutionAchievement {
    pub id: i32,
    pub level: i32,
    pub badge_id: String,
    pub required_level: i32,
    pub state: i32,
}

impl ResolutionAchievement {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { id: r.int()?, level: r.int()?, badge_id: r.string()?, required_level: r.int()?, state: r.int()? })
    }

    pub fn is_selectable(&self) -> bool {
        self.state == SELECTABLE
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AchievementResolutions {
    pub furni_id: i32,
    pub achievements: Vec<ResolutionAchievement>,
    pub seconds_left: i32,
}

impl AchievementResolutions {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let furni_id = r.int()?;
        let achievements = (0..r.int()?.max(0)).map(|_| ResolutionAchievement::parse(r)).collect::<WireResult<_>>()?;
        Ok(Self { furni_id, achievements, seconds_left: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.furni_id).int(self.achievements.len() as i32);
        for a in &self.achievements {
            w.int(a.id).int(a.level).str(&a.badge_id).int(a.required_level).int(a.state);
        }
        w.int(self.seconds_left);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AchievementResolutionProgress {
    pub furni_id: i32,
    pub achievement_id: i32,
    pub badge_code: String,
    pub progress: i32,
    pub total: i32,
    pub seconds_left: i32,
}

impl AchievementResolutionProgress {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            furni_id: r.int()?,
            achievement_id: r.int()?,
            badge_code: r.string()?,
            progress: r.int()?,
            total: r.int()?,
            seconds_left: r.int()?,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.furni_id).int(self.achievement_id).str(&self.badge_code);
        w.int(self.progress).int(self.total).int(self.seconds_left);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AchievementResolutionCompleted {
    pub furni_class: String,
    pub badge_code: String,
}

impl AchievementResolutionCompleted {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { furni_class: r.string()?, badge_code: r.string()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.str(&self.furni_class).str(&self.badge_code);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetResolutionAchievements {
    pub furni_id: i32,
    pub achievement_id: Option<i32>,
}

impl GetResolutionAchievements {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { furni_id: r.int()?, achievement_id: Some(r.int()?).filter(|&id| id != 0) })
    }
}

impl Outgoing for GetResolutionAchievements {
    const NAME: &'static str = "GetResolutionAchievements";

    fn write(&self, w: &mut Writer) {
        w.int(self.furni_id).int(self.achievement_id.unwrap_or(0));
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResetResolutionAchievement(pub i32);

impl Outgoing for ResetResolutionAchievement {
    const NAME: &'static str = "ResetResolutionAchievement";

    fn write(&self, w: &mut Writer) {
        w.int(self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        f(&mut w);
        w.finish();
        out[6..].to_vec()
    }

    #[test]
    fn the_offered_achievements_round_trip() {
        let achievement = |id, state| ResolutionAchievement { id, level: 2, badge_id: "ACH_Test3".into(), required_level: 4, state };
        let offer = AchievementResolutions { furni_id: 31, achievements: vec![achievement(5, 0), achievement(6, 2)], seconds_left: 900 };
        let bytes = body(|w| offer.write(w));
        let parsed = AchievementResolutions::parse(&mut Reader::new(&bytes)).unwrap();
        assert_eq!(parsed, offer);
        assert_eq!(parsed.achievements.iter().map(ResolutionAchievement::is_selectable).collect::<Vec<_>>(), [true, false]);
        assert!(AchievementResolutions::parse(&mut Reader::new(&bytes[..bytes.len() - 2])).is_err());
    }

    #[test]
    fn progress_and_completion_round_trip() {
        let progress = AchievementResolutionProgress {
            furni_id: 31,
            achievement_id: 5,
            badge_code: "ACH_Test4".into(),
            progress: 3,
            total: 8,
            seconds_left: 60,
        };
        assert_eq!(AchievementResolutionProgress::parse(&mut Reader::new(&body(|w| progress.write(w)))).unwrap(), progress);
        let completed = AchievementResolutionCompleted { furni_class: "statue".into(), badge_code: "ACH_Test4".into() };
        assert_eq!(AchievementResolutionCompleted::parse(&mut Reader::new(&body(|w| completed.write(w)))).unwrap(), completed);
    }

    #[test]
    fn asking_without_an_achievement_sends_zero() {
        let request = |achievement_id| GetResolutionAchievements { furni_id: 31, achievement_id };
        let zero = body(|w| {
            w.int(31).int(0);
        });
        assert_eq!(body(|w| request(None).write(w)), zero);
        for sent in [request(None), request(Some(7))] {
            assert_eq!(GetResolutionAchievements::parse(&mut Reader::new(&body(|w| sent.write(w)))).unwrap(), sent);
        }
    }
}
