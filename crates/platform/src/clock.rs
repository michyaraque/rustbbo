pub use web_time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub fn unix_millis() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}
