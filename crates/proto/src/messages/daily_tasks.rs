use super::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DailyTaskStatus {
    #[default]
    Active,
    Completed,
    Claimed,
}

impl DailyTaskStatus {
    pub fn from_code(code: i8) -> Self {
        match code {
            1 => Self::Completed,
            2 => Self::Claimed,
            _ => Self::Active,
        }
    }

    pub fn code(self) -> i8 {
        self as i8
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DailyTaskReward {
    pub product_type: i16,
    pub reward_type: String,
    pub extra: String,
    pub amount: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DailyTask {
    pub id: i64,
    pub code: String,
    pub quest_type: String,
    pub bonus: bool,
    pub image_version: String,
    pub catalog_page: String,
    pub required: i32,
    pub repeats: i32,
    pub status: DailyTaskStatus,
    pub seconds_left: i32,
    pub rewards: Vec<DailyTaskReward>,
}

impl DailyTask {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let mut task = Self {
            id: r.long()?,
            code: r.string()?,
            quest_type: r.string()?,
            bonus: r.bool()?,
            image_version: r.string()?,
            catalog_page: r.string()?,
            required: r.int()?,
            repeats: r.int()?,
            status: DailyTaskStatus::from_code(r.byte()?),
            seconds_left: r.int()?,
            rewards: Vec::new(),
        };
        for _ in 0..r.int()?.max(0) {
            task.rewards.push(DailyTaskReward { product_type: r.short()?, reward_type: r.string()?, extra: r.string()?, amount: r.int()? });
        }
        Ok(task)
    }

    pub fn write(&self, w: &mut Writer) {
        w.long(self.id).str(&self.code).str(&self.quest_type).bool(self.bonus).str(&self.image_version).str(&self.catalog_page);
        w.int(self.required).int(self.repeats).byte(self.status.code()).int(self.seconds_left).int(self.rewards.len() as i32);
        for reward in &self.rewards {
            w.short(reward.product_type).str(&reward.reward_type).str(&reward.extra).int(reward.amount);
        }
    }
}

pub fn parse_daily_tasks(r: &mut Reader) -> WireResult<Vec<DailyTask>> {
    (0..r.int()?.max(0)).map(|_| DailyTask::parse(r)).collect()
}

pub fn write_daily_tasks(w: &mut Writer, tasks: &[DailyTask]) {
    w.int(tasks.len() as i32);
    for task in tasks {
        task.write(w);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DailyTaskUpdate {
    pub id: i64,
    pub repeats: i32,
    pub status: DailyTaskStatus,
    pub seconds_left: i32,
}

impl DailyTaskUpdate {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { id: r.long()?, repeats: r.int()?, status: DailyTaskStatus::from_code(r.byte()?), seconds_left: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.long(self.id).int(self.repeats).byte(self.status.code()).int(self.seconds_left);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetDailyTasks;

impl Outgoing for GetDailyTasks {
    const NAME: &'static str = "GetDailyTasks";
    fn write(&self, _: &mut Writer) {}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClaimDailyTask {
    pub id: i64,
}

impl ClaimDailyTask {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { id: i64::from(r.int()?) })
    }
}

impl Outgoing for ClaimDailyTask {
    const NAME: &'static str = "ClaimDailyTask";
    fn write(&self, w: &mut Writer) {
        w.int(self.id as i32);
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
    fn tasks_and_updates_survive_a_round_trip() {
        let reward = DailyTaskReward { product_type: 1, reward_type: "chair".into(), extra: String::new(), amount: 2 };
        let task = DailyTask {
            id: 1 << 40,
            code: "wave".into(),
            quest_type: "WAVE".into(),
            required: 3,
            repeats: 3,
            status: DailyTaskStatus::Completed,
            seconds_left: 60,
            rewards: vec![reward],
            ..DailyTask::default()
        };
        let bytes = body(|w| write_daily_tasks(w, std::slice::from_ref(&task)));
        assert_eq!(parse_daily_tasks(&mut Reader::new(&bytes)).unwrap(), vec![task]);
        let update = DailyTaskUpdate { id: 7, repeats: 1, status: DailyTaskStatus::Claimed, seconds_left: -1 };
        let bytes = body(|w| update.write(w));
        assert_eq!(DailyTaskUpdate::parse(&mut Reader::new(&bytes)).unwrap(), update);
    }

    #[test]
    fn a_claim_sends_the_id_as_an_integer_although_it_arrives_as_a_long() {
        let claim = ClaimDailyTask { id: 0x0102_0304 };
        let bytes = body(|w| claim.write(w));
        assert_eq!(bytes, [1, 2, 3, 4]);
        assert_eq!(ClaimDailyTask::parse(&mut Reader::new(&bytes)).unwrap(), claim);
    }
}
