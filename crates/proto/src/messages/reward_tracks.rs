use super::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RewardTrackLevel {
    pub required: i32,
    pub points: i32,
    pub premium: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RewardTrackTask {
    pub id: String,
    pub action: String,
    pub parameter: String,
    pub progress: i32,
    pub premium: bool,
    pub levels: Vec<RewardTrackLevel>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RewardTrackPrize {
    pub id: String,
    pub required_points: i32,
    pub product_type: i16,
    pub reward_type: String,
    pub extra: String,
    pub amount: i32,
    pub premium: bool,
    pub available: bool,
    pub claimed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RewardTrackPremium {
    pub points_boost: f64,
    pub instant_points: i32,
    pub cost_diamonds: i32,
    pub cost_credits: i32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct RewardTrack {
    pub id: String,
    pub theme: String,
    pub points: i32,
    pub premium_offer: Option<RewardTrackPremium>,
    pub premium: bool,
    pub complete: bool,
    pub premium_complete: bool,
    pub tasks: Vec<RewardTrackTask>,
    pub prizes: Vec<RewardTrackPrize>,
}

impl RewardTrackTask {
    pub fn has_progress(&self) -> bool {
        self.progress > 0
    }

    pub fn is_complete(&self) -> bool {
        self.levels.iter().all(|level| self.progress >= level.required)
    }

    pub fn active_level_index(&self) -> Option<usize> {
        self.levels.iter().position(|level| self.progress < level.required).or_else(|| self.levels.len().checked_sub(1))
    }

    pub fn active_level(&self) -> Option<&RewardTrackLevel> {
        self.levels.get(self.active_level_index()?)
    }

    pub fn ratio(&self, level: &RewardTrackLevel) -> f64 {
        if level.required <= 0 { 1.0 } else { (f64::from(self.progress) / f64::from(level.required)).clamp(0.0, 1.0) }
    }
}

impl RewardTrackPrize {
    pub fn is_locked(&self, track: &RewardTrack) -> bool {
        self.premium && !track.premium
    }

    pub fn is_reached(&self, track: &RewardTrack) -> bool {
        track.points >= self.required_points
    }

    pub fn is_claimable(&self, track: &RewardTrack) -> bool {
        !self.claimed && !self.is_locked(track) && self.is_reached(track)
    }
}

impl RewardTrack {
    pub fn completed_tasks(&self) -> usize {
        self.tasks.iter().filter(|task| task.is_complete()).count()
    }

    pub fn claimed_prizes(&self) -> usize {
        self.prizes.iter().filter(|prize| prize.claimed).count()
    }
}

fn list<T>(r: &mut Reader, parse: impl Fn(&mut Reader) -> WireResult<T>) -> WireResult<Vec<T>> {
    (0..r.int()?.max(0)).map(|_| parse(r)).collect()
}

impl RewardTrackTask {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            id: r.string()?,
            action: r.string()?,
            parameter: r.string()?,
            progress: r.int()?,
            premium: r.bool()?,
            levels: list(r, |r| Ok(RewardTrackLevel { required: r.int()?, points: r.int()?, premium: r.bool()? }))?,
        })
    }

    fn write(&self, w: &mut Writer) {
        w.str(&self.id).str(&self.action).str(&self.parameter).int(self.progress).bool(self.premium).int(self.levels.len() as i32);
        for level in &self.levels {
            w.int(level.required).int(level.points).bool(level.premium);
        }
    }
}

impl RewardTrackPrize {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            id: r.string()?,
            required_points: r.int()?,
            product_type: r.short()?,
            reward_type: r.string()?,
            extra: r.string()?,
            amount: r.int()?,
            premium: r.bool()?,
            available: r.bool()?,
            claimed: r.bool()?,
        })
    }

    fn write(&self, w: &mut Writer) {
        w.str(&self.id).int(self.required_points).short(self.product_type).str(&self.reward_type).str(&self.extra);
        w.int(self.amount).bool(self.premium).bool(self.available).bool(self.claimed);
    }
}

impl RewardTrack {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        let (id, theme, points) = (r.string()?, r.string()?, r.int()?);
        let premium_offer = match r.bool()? {
            true => Some(RewardTrackPremium {
                points_boost: r.double()?,
                instant_points: r.int()?,
                cost_diamonds: r.int()?,
                cost_credits: r.int()?,
            }),
            false => None,
        };
        Ok(Self {
            id,
            theme,
            points,
            premium_offer,
            premium: r.bool()?,
            complete: r.bool()?,
            premium_complete: r.bool()?,
            tasks: list(r, RewardTrackTask::parse)?,
            prizes: list(r, RewardTrackPrize::parse)?,
        })
    }

    fn write(&self, w: &mut Writer) {
        w.str(&self.id).str(&self.theme).int(self.points).bool(self.premium_offer.is_some());
        if let Some(offer) = self.premium_offer {
            w.double(offer.points_boost).int(offer.instant_points).int(offer.cost_diamonds).int(offer.cost_credits);
        }
        w.bool(self.premium).bool(self.complete).bool(self.premium_complete).int(self.tasks.len() as i32);
        for task in &self.tasks {
            task.write(w);
        }
        w.int(self.prizes.len() as i32);
        for prize in &self.prizes {
            prize.write(w);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct RewardTracks {
    pub disabled: bool,
    pub tracks: Vec<RewardTrack>,
    pub reload: bool,
}

impl RewardTracks {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { disabled: r.bool()?, tracks: list(r, RewardTrack::parse)?, reload: r.bool()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.bool(self.disabled).int(self.tracks.len() as i32);
        for track in &self.tracks {
            track.write(w);
        }
        w.bool(self.reload);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RewardTrackProgress {
    pub track: String,
    pub task: String,
    pub progress: i32,
    pub points: i32,
}

impl RewardTrackProgress {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { track: r.string()?, task: r.string()?, progress: r.int()?, points: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.str(&self.track).str(&self.task).int(self.progress).int(self.points);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RewardTrackClaimResult {
    pub track: String,
    pub prize: String,
    pub result: i32,
}

impl RewardTrackClaimResult {
    pub const SUCCESS: i32 = 0;

    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { track: r.string()?, prize: r.string()?, result: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.str(&self.track).str(&self.prize).int(self.result);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RewardTrackPremiumResult {
    pub track: String,
    pub result: i32,
    pub points: i32,
}

impl RewardTrackPremiumResult {
    pub const SUCCESS: i32 = 0;

    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { track: r.string()?, result: r.int()?, points: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.str(&self.track).int(self.result).int(self.points);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaimRewardTrackPrize {
    pub track: String,
    pub prize: String,
}

impl ClaimRewardTrackPrize {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { track: r.string()?, prize: r.string()? })
    }
}

impl Outgoing for ClaimRewardTrackPrize {
    const NAME: &'static str = "ClaimRewardTrackPrize";
    fn write(&self, w: &mut Writer) {
        w.str(&self.track).str(&self.prize);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PurchaseRewardTrackPremium {
    pub track: String,
}

impl PurchaseRewardTrackPremium {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { track: r.string()? })
    }
}

impl Outgoing for PurchaseRewardTrackPremium {
    const NAME: &'static str = "PurchaseRewardTrackPremium";
    fn write(&self, w: &mut Writer) {
        w.str(&self.track);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(f: impl Fn(&mut Writer)) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut w = Writer::begin(&mut bytes, 1);
        f(&mut w);
        w.finish();
        bytes[6..].to_vec()
    }

    #[test]
    fn the_active_level_is_the_first_unfinished_one() {
        let level = |required| RewardTrackLevel { required, points: 10, premium: false };
        let task = |progress| RewardTrackTask { progress, levels: vec![level(1), level(4)], ..RewardTrackTask::default() };
        assert_eq!([0, 1, 4].map(|progress| task(progress).active_level_index()), [Some(0), Some(1), Some(1)]);
        assert_eq!([0, 1, 4].map(|progress| task(progress).is_complete()), [false, false, true]);
        assert_eq!((task(1).ratio(&level(4)), task(9).ratio(&level(4)), task(0).ratio(&level(0))), (0.25, 1.0, 1.0));
        assert_eq!(RewardTrackTask::default().active_level_index(), None);
    }

    #[test]
    fn tracks_survive_a_round_trip() {
        let task = RewardTrackTask {
            id: "dance".into(),
            action: "DANCE".into(),
            progress: 1,
            levels: vec![RewardTrackLevel { required: 2, points: 10, premium: true }],
            ..RewardTrackTask::default()
        };
        let prize = RewardTrackPrize { id: "chair".into(), required_points: 10, product_type: 1, amount: 1, ..RewardTrackPrize::default() };
        let offer = RewardTrackPremium { points_boost: 1.5, instant_points: 20, cost_diamonds: 5, cost_credits: 0 };
        let track = RewardTrack {
            id: "spring".into(),
            theme: "green".into(),
            points: 5,
            premium_offer: Some(offer),
            tasks: vec![task],
            prizes: vec![prize],
            ..RewardTrack::default()
        };
        let bytes = body(|w| ClaimRewardTrackPrize { track: "spring".into(), prize: "chair".into() }.write(w));
        let claim = ClaimRewardTrackPrize::parse(&mut Reader::new(&bytes)).unwrap();
        assert_eq!((claim.track.as_str(), claim.prize.as_str()), ("spring", "chair"));
        let bytes = body(|w| PurchaseRewardTrackPremium { track: "spring".into() }.write(w));
        assert_eq!(PurchaseRewardTrackPremium::parse(&mut Reader::new(&bytes)).unwrap().track, "spring");
        let result = RewardTrackClaimResult { track: "spring".into(), prize: "chair".into(), result: 2 };
        assert_eq!(RewardTrackClaimResult::parse(&mut Reader::new(&body(|w| result.write(w)))).unwrap(), result);
        let result = RewardTrackPremiumResult { track: "spring".into(), result: 0, points: 40 };
        assert_eq!(RewardTrackPremiumResult::parse(&mut Reader::new(&body(|w| result.write(w)))).unwrap(), result);
        let sent = RewardTracks { disabled: false, tracks: vec![track, RewardTrack::default()], reload: true };
        let bytes = body(|w| sent.write(w));
        let mut r = Reader::new(&bytes);
        assert_eq!(RewardTracks::parse(&mut r).unwrap(), sent);
        assert_eq!(r.remaining(), 0);
    }
}
