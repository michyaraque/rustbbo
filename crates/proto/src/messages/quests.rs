use crate::messages::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QuestData {
    pub campaign_code: String,
    pub completed_quests_in_campaign: i32,
    pub quest_count_in_campaign: i32,
    pub activity_point_type: i32,
    pub id: i32,
    pub accepted: bool,
    pub kind: String,
    pub image_version: String,
    pub reward_currency_amount: i32,
    pub localization_code: String,
    pub completed_steps: i32,
    pub total_steps: i32,
    pub sort_order: i32,
    pub catalog_page_name: String,
    pub chain_code: String,
    pub easy: bool,
    pub seasonal: bool,
    pub seconds_left: i32,
}

impl QuestData {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let mut q = Self {
            campaign_code: r.string()?,
            completed_quests_in_campaign: r.int()?,
            quest_count_in_campaign: r.int()?,
            activity_point_type: r.int()?,
            id: r.int()?,
            accepted: r.bool()?,
            kind: r.string()?,
            image_version: r.string()?,
            reward_currency_amount: r.int()?,
            localization_code: r.string()?,
            completed_steps: r.int()?,
            total_steps: r.int()?,
            sort_order: r.int()?,
            catalog_page_name: r.string()?,
            chain_code: r.string()?,
            easy: r.bool()?,
            seasonal: r.bool()?,
            seconds_left: 0,
        };
        if q.seasonal {
            q.seconds_left = r.int()?;
        }
        Ok(q)
    }

    pub fn write(&self, w: &mut Writer) {
        w.str(&self.campaign_code).int(self.completed_quests_in_campaign).int(self.quest_count_in_campaign);
        w.int(self.activity_point_type).int(self.id).bool(self.accepted).str(&self.kind).str(&self.image_version);
        w.int(self.reward_currency_amount).str(&self.localization_code).int(self.completed_steps).int(self.total_steps);
        w.int(self.sort_order).str(&self.catalog_page_name).str(&self.chain_code).bool(self.easy).bool(self.seasonal);
        if self.seasonal {
            w.int(self.seconds_left);
        }
    }

    pub fn campaign_key_for(code: &str) -> String {
        format!("quests.{code}")
    }

    pub fn campaign_key(&self) -> String {
        Self::campaign_key_for(&self.campaign_code)
    }

    pub fn quest_key(&self) -> String {
        format!("{}.{}", self.campaign_key(), self.localization_code)
    }

    pub fn completed_campaign(&self) -> bool {
        self.id < 1
    }

    pub fn last_quest_in_campaign(&self) -> bool {
        self.completed_quests_in_campaign >= self.quest_count_in_campaign
    }

    pub fn campaign_chain_code(&self) -> String {
        if self.seasonal { format!("{}.{}", self.campaign_code, self.chain_code) } else { self.campaign_code.clone() }
    }
}

fn quest_list(r: &mut Reader) -> WireResult<Vec<QuestData>> {
    (0..r.int()?.max(0)).map(|_| QuestData::parse(r)).collect()
}

fn write_quest_list(w: &mut Writer, quests: &[QuestData]) {
    w.int(quests.len() as i32);
    for q in quests {
        q.write(w);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QuestList {
    pub quests: Vec<QuestData>,
    pub open_window: bool,
}

pub fn parse_quests(r: &mut Reader) -> WireResult<QuestList> {
    Ok(QuestList { quests: quest_list(r)?, open_window: r.bool()? })
}

impl QuestList {
    pub fn write(&self, w: &mut Writer) {
        write_quest_list(w, &self.quests);
        w.bool(self.open_window);
    }
}

pub fn parse_seasonal_quests(r: &mut Reader) -> WireResult<Vec<QuestData>> {
    quest_list(r)
}

pub fn write_seasonal_quests(w: &mut Writer, quests: &[QuestData]) {
    write_quest_list(w, quests);
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestCompleted {
    pub quest: QuestData,
    pub show_dialog: bool,
}

pub fn parse_quest_completed(r: &mut Reader) -> WireResult<QuestCompleted> {
    Ok(QuestCompleted { quest: QuestData::parse(r)?, show_dialog: r.bool()? })
}

impl QuestCompleted {
    pub fn write(&self, w: &mut Writer) {
        self.quest.write(w);
        w.bool(self.show_dialog);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestCancelled {
    pub expired: bool,
    pub quest: QuestData,
}

pub fn parse_quest_cancelled(r: &mut Reader) -> WireResult<QuestCancelled> {
    Ok(QuestCancelled { expired: r.bool()?, quest: QuestData::parse(r)? })
}

impl QuestCancelled {
    pub fn write(&self, w: &mut Writer) {
        w.bool(self.expired);
        self.quest.write(w);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DailyQuest {
    pub quest: QuestData,
    pub easy_quest_count: i32,
    pub hard_quest_count: i32,
}

pub fn parse_quest_daily(r: &mut Reader) -> WireResult<Option<DailyQuest>> {
    if !r.bool()? {
        return Ok(None);
    }
    Ok(Some(DailyQuest { quest: QuestData::parse(r)?, easy_quest_count: r.int()?, hard_quest_count: r.int()? }))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetDailyQuest {
    pub easy: bool,
    pub index: i32,
}

impl Outgoing for GetDailyQuest {
    const NAME: &'static str = "GetDailyQuest";
    fn write(&self, w: &mut Writer) {
        w.bool(self.easy).int(self.index);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActivateQuest(pub i32);

impl Outgoing for ActivateQuest {
    const NAME: &'static str = "ActivateQuest";
    fn write(&self, w: &mut Writer) {
        w.int(self.0);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CancelQuest;

impl Outgoing for CancelQuest {
    const NAME: &'static str = "CancelQuest";
    fn write(&self, _: &mut Writer) {}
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

    fn quest(id: i32, seasonal: bool) -> QuestData {
        QuestData {
            campaign_code: "testcamp".into(),
            completed_quests_in_campaign: 2,
            quest_count_in_campaign: 5,
            activity_point_type: 0,
            id,
            accepted: true,
            kind: "PLACE_ITEM".into(),
            image_version: "1".into(),
            reward_currency_amount: 10,
            localization_code: "PLACEITEM".into(),
            completed_steps: 1,
            total_steps: 3,
            sort_order: 4,
            catalog_page_name: "plants".into(),
            chain_code: "chain".into(),
            easy: false,
            seasonal,
            seconds_left: if seasonal { 90 } else { 0 },
        }
    }

    #[test]
    fn quest_list_round_trips_with_seasonal_tail() {
        let list = QuestList { quests: vec![quest(3, false), quest(4, true)], open_window: true };
        let b = body(|w| list.write(w));
        assert_eq!(parse_quests(&mut Reader::new(&b)).unwrap(), list);
    }

    #[test]
    fn quest_keys_and_chain_codes() {
        let q = quest(3, false);
        assert_eq!(q.quest_key(), "quests.testcamp.PLACEITEM");
        assert_eq!(q.campaign_chain_code(), "testcamp");
        assert_eq!(quest(3, true).campaign_chain_code(), "testcamp.chain");
        assert!(quest(0, false).completed_campaign());
        assert!(!q.last_quest_in_campaign());
    }

    #[test]
    fn completed_cancelled_and_daily() {
        let done = QuestCompleted { quest: quest(5, false), show_dialog: true };
        let b = body(|w| done.write(w));
        assert_eq!(parse_quest_completed(&mut Reader::new(&b)).unwrap(), done);
        let cancelled = QuestCancelled { expired: true, quest: quest(6, true) };
        let b = body(|w| cancelled.write(w));
        assert_eq!(parse_quest_cancelled(&mut Reader::new(&b)).unwrap(), cancelled);
        let b = body(|w| {
            w.bool(true);
            quest(7, false).write(w);
            w.int(2).int(1);
        });
        let daily = parse_quest_daily(&mut Reader::new(&b)).unwrap().unwrap();
        assert_eq!((daily.quest.id, daily.easy_quest_count, daily.hard_quest_count), (7, 2, 1));
        assert_eq!(
            parse_quest_daily(&mut Reader::new(&body(|w| {
                w.bool(false);
            })))
            .unwrap(),
            None
        );
    }
}
