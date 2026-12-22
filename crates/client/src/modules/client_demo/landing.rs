use proto::messages::{BonusRareInfo, SecondsUntil};

use super::newcomers::DemoNewcomers;
use super::room::Sink;

pub const HOTEL_VIEW: &str = "demo.hotel.view";

#[derive(Debug, Clone, Default)]
pub struct DemoLanding {
    pub stay_in_hotel_view: bool,
    pub newcomers: DemoNewcomers,
}

impl DemoLanding {
    pub fn room_to_enter(&self) -> i32 {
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

const BONUS_PRODUCT: &str = "bonusbag26_4";
const TIME_FORMAT: &str = "%Y-%m-%d %H:%M";

fn seconds_between(now: jiff::civil::DateTime, time: &str) -> i32 {
    jiff::civil::DateTime::strptime(TIME_FORMAT, time.trim())
        .ok()
        .and_then(|time| i32::try_from(time.duration_since(now).as_secs()).ok())
        .unwrap_or(0)
}

pub fn seconds_until(out: &mut impl Sink, time: &str) -> Result<(), String> {
    let reply = SecondsUntil { time: time.to_string(), seconds: seconds_between(jiff::ZonedDateTime::now().datetime(), time) };
    out.send("SecondsUntil", |w| {
        w.str(&reply.time).int(reply.seconds);
    })
}

pub fn bonus_rare(out: &mut impl Sink) -> Result<(), String> {
    let info = BonusRareInfo { product_code: BONUS_PRODUCT.into(), class_id: 1, total_coins: 120, coins_still_required: 20 };
    out.send("BonusRareInfo", |w| {
        w.str(&info.product_code).int(info.class_id).int(info.total_coins).int(info.coins_still_required);
    })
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

    #[test]
    fn seconds_count_down_to_the_given_time() {
        let now = jiff::civil::date(2001, 1, 1).at(10, 0, 0, 0);
        assert_eq!(seconds_between(now, "2001-01-01 11:30"), 5_400);
        assert_eq!(seconds_between(now, "2001-01-01 09:59"), -60);
        assert_eq!(seconds_between(now, "soon"), 0);
    }
}
