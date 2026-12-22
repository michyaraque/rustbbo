use std::ops::RangeInclusive;

use proto::messages::QuestData;

const FUTURE_DAYS: i32 = 2;
const LEAD_DAYS: i32 = 3;
const MAXIMUM_DAYS: i32 = 42;
pub const DAYS_PER_VIEW: i32 = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DayState {
    Active,
    Inactive,
    Completed,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Back,
    Forward,
}

impl Step {
    pub fn delta(self) -> i32 {
        match self {
            Self::Back => -1,
            Self::Forward => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Reach {
    pub back: bool,
    pub forward: bool,
}

#[derive(Debug, Default)]
pub struct Days {
    quests: Vec<QuestData>,
    states: Vec<DayState>,
    current: i32,
    highest: i32,
    total: i32,
    maximum: i32,
    view: i32,
}

fn index_of(quest: &QuestData) -> i32 {
    quest.sort_order - 1
}

impl Days {
    pub fn receive(&mut self, quests: Vec<QuestData>, maximum: Option<i32>) {
        let known = self.total;
        self.current = quests.iter().map(|quest| quest.sort_order).fold(0, i32::max);
        self.highest = quests.iter().map(index_of).fold(0, i32::max);
        self.quests = quests;
        self.maximum = maximum.unwrap_or(if self.maximum > 0 { self.maximum } else { MAXIMUM_DAYS });
        self.total = self.maximum.min(self.highest + 1 + FUTURE_DAYS);
        let first = self.states.is_empty();
        if first {
            self.view = self.last_view().min(self.current - LEAD_DAYS).max(0);
        }
        if first || self.total > known {
            self.states = (0..self.total).map(|index| self.initial_state(index)).collect();
        }
        for quest in self.quests.iter().filter(|quest| quest.completed_campaign()) {
            if let Some(state) = usize::try_from(index_of(quest)).ok().and_then(|index| self.states.get_mut(index)) {
                *state = DayState::Completed;
            }
        }
    }

    fn initial_state(&self, index: i32) -> DayState {
        match self.quest(index) {
            Some(quest) if quest.completed_campaign() => DayState::Completed,
            Some(_) => DayState::Active,
            None if index > self.highest => DayState::Inactive,
            None => DayState::Unknown,
        }
    }

    pub fn quest(&self, index: i32) -> Option<&QuestData> {
        self.quests.iter().find(|quest| index_of(quest) == index)
    }

    pub fn state(&self, index: i32) -> DayState {
        usize::try_from(index).ok().and_then(|index| self.states.get(index)).copied().unwrap_or(DayState::Unknown)
    }

    pub fn current(&self) -> i32 {
        self.current
    }

    pub fn flashing(&self) -> Option<i32> {
        let index = self.current - 1;
        (self.state(index) == DayState::Active).then_some(index)
    }

    pub fn view(&self) -> i32 {
        self.view
    }

    fn last_view(&self) -> i32 {
        self.maximum - DAYS_PER_VIEW
    }

    pub fn background_count(&self) -> usize {
        (self.states.len()).div_ceil(DAYS_PER_VIEW as usize) + 1
    }

    pub fn shown(&self, scroll: Option<Step>) -> RangeInclusive<i32> {
        let (first, last) = self.edges(scroll);
        first.max(0)..=last.min(self.states.len() as i32 - 1)
    }

    fn edges(&self, scroll: Option<Step>) -> (i32, i32) {
        let (first, last) = (self.view - 1, self.view + DAYS_PER_VIEW + 1);
        match scroll {
            Some(Step::Back) => (first - 1, last),
            Some(Step::Forward) => (first, last + 1),
            None => (first, last),
        }
    }

    pub fn is_clickable(&self, index: i32, scroll: Option<Step>) -> bool {
        let (first, last) = self.edges(scroll);
        self.state(index) == DayState::Active && index > first && index < last
    }

    pub fn reach(&self) -> Reach {
        Reach { back: self.view > 0, forward: self.view < self.last_view().min(self.total - LEAD_DAYS - 1) }
    }

    pub fn target(&self, step: Step) -> Option<i32> {
        let allowed = match step {
            Step::Back => self.view > 0,
            Step::Forward => self.view < self.highest,
        };
        Some(self.view + step.delta()).filter(|target| allowed && *target < self.total)
    }

    pub fn advance(&mut self, step: Step) {
        self.view += step.delta();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quest(day: i32, id: i32) -> QuestData {
        QuestData { id, sort_order: day, ..QuestData::default() }
    }

    fn days(count: i32) -> Days {
        let mut days = Days::default();
        days.receive((1..=count).map(|day| quest(day, day)).collect(), None);
        days
    }

    #[test]
    fn the_calendar_opens_near_the_current_day_with_two_days_to_come() {
        let days = days(12);
        assert_eq!((days.current(), days.view(), days.shown(None)), (12, 9, 8..=13));
        assert_eq!(
            [11, 12, 13, 14].map(|day| days.state(day)),
            [DayState::Active, DayState::Inactive, DayState::Inactive, DayState::Unknown]
        );
        assert_eq!((days.flashing(), days.reach()), (Some(11), Reach { back: true, forward: true }));
        assert_eq!(days.background_count(), 3);
    }

    #[test]
    fn missing_days_stay_unknown_and_completed_ones_are_remembered() {
        let mut days = Days::default();
        days.receive(vec![quest(1, 0), quest(3, 7)], None);
        assert_eq!([0, 1, 2].map(|day| days.state(day)), [DayState::Completed, DayState::Unknown, DayState::Active]);
        days.receive(vec![quest(1, 0), quest(3, 0)], None);
        assert_eq!((days.state(2), days.flashing()), (DayState::Completed, None));
    }

    #[test]
    fn scrolling_stops_at_both_ends() {
        let mut days = days(12);
        assert_eq!((days.target(Step::Forward), days.target(Step::Back)), (Some(10), Some(8)));
        days.advance(Step::Forward);
        assert_eq!((days.view(), days.reach().forward), (10, false));
        for _ in 0..10 {
            days.advance(Step::Back);
        }
        assert_eq!((days.target(Step::Back), days.reach()), (None, Reach { back: false, forward: true }));
        assert_eq!(days.shown(Some(Step::Forward)), 0..=9);
    }

    #[test]
    fn only_active_days_inside_the_view_take_clicks() {
        let days = days(12);
        assert_eq!([8, 9, 11, 12].map(|day| days.is_clickable(day, None)), [false, true, true, false]);
        assert!(days.is_clickable(8, Some(Step::Back)));
    }
}
