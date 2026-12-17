pub const HOTEL_VIEW: &str = "demo.hotel.view";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DemoLanding {
    pub stay_in_hotel_view: bool,
}

impl DemoLanding {
    pub fn room_to_enter(self) -> i32 {
        if self.stay_in_hotel_view { 0 } else { 1 }
    }
}

pub fn now() -> String {
    let now = jiff::ZonedDateTime::now();
    format!("{:04}-{:02}-{:02} {:02}:{:02}", now.year(), now.month(), now.day(), now.hour(), now.minute())
}

pub fn timing_code(scheduling: &str, now: &str) -> String {
    scheduling
        .split(';')
        .filter_map(|entry| entry.split_once(','))
        .filter(|(start, _)| start.trim() <= now)
        .max_by(|a, b| a.0.trim().cmp(b.0.trim()))
        .map(|(_, code)| code.trim().to_string())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_latest_started_entry_is_the_current_code() {
        let scheduling = "2001-01-01 10:00,first;2001-01-03 10:00,third;2001-01-02 10:00,second";
        assert_eq!(timing_code(scheduling, "2001-01-02 12:00"), "second");
        assert_eq!(timing_code(scheduling, "2001-01-05 00:00"), "third");
        assert_eq!(timing_code(scheduling, "2000-12-31 00:00"), "");
        assert_eq!(timing_code("", "2001-01-02 12:00"), "");
    }
}
