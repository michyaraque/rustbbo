use proto::messages::CampaignCalendar;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DayState {
    Unlocked,
    Available,
    Expired,
    Future,
}

impl DayState {
    pub fn of(calendar: &CampaignCalendar, day: i32) -> Self {
        if calendar.opened.contains(&day) {
            Self::Unlocked
        } else if day > calendar.current_day {
            Self::Future
        } else if calendar.missed.contains(&day) {
            Self::Expired
        } else {
            Self::Available
        }
    }

    pub fn text_key(self) -> &'static str {
        match self {
            Self::Unlocked => "campaign.calendar.info.unlocked",
            Self::Available => "campaign.calendar.info.available.desktop",
            Self::Expired => "campaign.calendar.info.expired",
            Self::Future => "campaign.calendar.info.future",
        }
    }

    pub fn is_locked(self) -> bool {
        matches!(self, Self::Expired | Self::Future)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rail {
    pub item: i32,
    pub gap: i32,
    pub count: i32,
    pub width: i32,
}

impl Rail {
    pub fn length(self, items: i32) -> i32 {
        items * self.item + (items - 1).max(0) * self.gap
    }

    pub fn fitting(self, room: i32) -> i32 {
        self.length(room.div_euclid(self.item + self.gap))
    }

    pub fn scroll(self, selected: i32, content: i32) -> i32 {
        let last = (self.length(self.count) - self.width).max(0);
        (self.length(selected) - (content - self.item) / 2).clamp(0, last)
    }

    pub fn left_of(self, day: i32) -> i32 {
        day * (self.item + self.gap)
    }

    pub fn shown(self, scroll: i32) -> impl Iterator<Item = i32> {
        (0..self.count).filter(move |&day| {
            let left = self.left_of(day) - scroll;
            left < self.width && left + self.item > 0
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_is_open_waiting_missed_or_still_to_come() {
        let calendar = CampaignCalendar { current_day: 3, days: 6, opened: vec![0], missed: vec![1, 5], ..CampaignCalendar::default() };
        let states = [0, 1, 2, 3, 4, 5].map(|day| DayState::of(&calendar, day));
        use DayState::{Available, Expired, Future, Unlocked};
        assert_eq!(states, [Unlocked, Expired, Available, Available, Future, Future]);
        assert_eq!(states.map(DayState::is_locked), [false, true, false, false, true, true]);
    }

    #[test]
    fn the_rail_centres_the_selected_day_and_stops_at_its_ends() {
        let rail = Rail { item: 202, gap: 4, count: 24, width: 1026 };
        assert_eq!((rail.length(0), rail.length(1), rail.length(5), rail.fitting(1100)), (0, 202, 1026, 1026));
        assert_eq!([0, 10, 23].map(|day| rail.scroll(day, 1026)), [0, rail.length(10) - 412, rail.length(24) - 1026]);
        assert_eq!(rail.shown(0).collect::<Vec<_>>(), [0, 1, 2, 3, 4]);
        assert_eq!(rail.shown(100).collect::<Vec<_>>(), [0, 1, 2, 3, 4, 5]);
    }
}
