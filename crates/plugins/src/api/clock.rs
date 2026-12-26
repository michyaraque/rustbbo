use std::fmt;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::drawing;
use crate::later;
use crate::program::{Owns, Part};

choices! {
    /// A day of the week.
    Weekday {
        /// The first day of the week.
        Monday,
        /// The second day of the week.
        Tuesday,
        /// The third day of the week.
        Wednesday,
        /// The fourth day of the week.
        Thursday,
        /// The fifth day of the week.
        Friday,
        /// The sixth day of the week.
        Saturday,
        /// The last day of the week.
        Sunday,
    }
}

/// A date and a time, as the clock of the computer shows them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Date {
    /// The year, with its four digits.
    pub year: i16,
    /// From 1 to 12.
    pub month: u8,
    /// From 1 to 31.
    pub day: u8,
    /// The day of the week.
    pub weekday: Weekday,
    /// From 0 to 23.
    pub hour: u8,
    /// From 0 to 59.
    pub minute: u8,
    /// From 0 to 59.
    pub second: u8,
}

/// A day, without its time. The one that comes before is less than the one that comes after, and written as a text it is
/// `2025-03-14`. The first value of a setting is before every other day.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Day {
    /// The year, with its four digits.
    pub year: i16,
    /// From 1 to 12.
    pub month: u8,
    /// From 1 to 31.
    pub day: u8,
}

impl From<Date> for Day {
    fn from(Date { year, month, day, .. }: Date) -> Self {
        Self { year, month, day }
    }
}

impl fmt::Display for Day {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// The time.
#[plugin_macros::calls(Clock)]
pub trait ClockHost {
    /// The date and the time of the computer.
    fn now(&mut self) -> Date;

    /// Seconds since 1970, to compare two moments or save one.
    fn seconds(&mut self) -> i64;

    /// How long the client has been open.
    fn open_for(&mut self) -> Duration;

    /// Wakes the plugin later. `Clock.after(…)` and a `Timer` are easier.
    #[while_drawing]
    fn wake(&mut self, number: u32, wait: Duration, again: Again);

    /// Forgets a wake. `timer.stop()` is easier.
    #[while_drawing]
    fn forget(&mut self, number: u32);

    /// Wakes the plugin again and again, to do things in the name of the player. `timer.automate(…)` is easier.
    #[needs(Automation)]
    #[while_drawing]
    fn automate(&mut self, number: u32, period: Duration);
}

choices! {
    /// Whether something happens one time or goes on.
    Again {
        /// Only one time.
        Once,
        /// Until it is stopped.
        Always,
    }
}

impl Clock {
    /// The day of the computer: `if self.day != Clock.today() { … }`.
    pub fn today(&self) -> Day {
        self.now().into()
    }

    /// Runs something once, after some time. A `Timer` does it too, and can be stopped.
    ///
    /// `Clock.after(Duration::from_secs(5), Self::ring);` or, for more than one thing, `|plugin| { … }` in its place.
    #[track_caller]
    pub fn after<P: Part>(&self, wait: Duration, run: impl FnOnce(&mut P) + 'static)
    where
        (): Owns<P>,
    {
        if !drawing::leaves_out("Clock.after") {
            later::after(wait, run);
        }
    }
}

/// Something that is going to run, and can be stopped or paused. As a field of the plugin, with `#[skip]`, it is stopped at
/// first.
///
/// Written as a text it is the time it has left, such as `4:59`. It also stops when it is dropped.
#[derive(Debug, Default)]
pub struct Timer {
    number: Option<u32>,
}

impl Timer {
    /// Runs something once, after some time. What it was doing before stops.
    ///
    /// `self.timer.after(Duration::from_secs(60), Self::ring);` or, for more than one thing, `|plugin| { … }` in its place.
    #[track_caller]
    pub fn after<P: Part>(&mut self, wait: Duration, run: impl FnOnce(&mut P) + 'static)
    where
        (): Owns<P>,
    {
        if drawing::leaves_out("timer.after") {
            return;
        }
        self.stop();
        self.number = Some(later::after(wait, run));
    }

    /// Runs something again and again. What it was doing before stops. To speak, walk, use furni or do anything else in the
    /// name of the player each time, use `automate`.
    ///
    /// `self.timer.every(Duration::from_secs(1), Self::look);` or, for more than one thing, `|plugin| { … }` in its place.
    #[track_caller]
    pub fn every<P: Part>(&mut self, period: Duration, run: impl Fn(&mut P) + 'static)
    where
        (): Owns<P>,
    {
        if drawing::leaves_out("timer.every") {
            return;
        }
        self.stop();
        self.number = Some(later::every(period, run));
    }

    /// Runs something again and again, as `every`, and lets it do things in the name of the player each time. What it was doing
    /// before stops.
    ///
    /// `self.timer.automate(Duration::from_secs(5), |_: &mut Self| Chat.say("Welcome"));`
    #[track_caller]
    pub fn automate<P: Part>(&mut self, period: Duration, run: impl Fn(&mut P) + 'static)
    where
        (): Owns<P>,
    {
        if drawing::leaves_out("timer.automate") {
            return;
        }
        self.stop();
        self.number = Some(later::automate(period, run));
    }

    /// It does not run any more.
    pub fn stop(&mut self) {
        if let Some(number) = self.number.take() {
            later::forget(number);
        }
    }

    /// Stops the time, until `go_on`.
    pub fn pause(&mut self) {
        self.number.into_iter().for_each(later::pause);
    }

    /// Goes on from where `pause` left it.
    pub fn go_on(&mut self) {
        self.number.into_iter().for_each(later::go_on);
    }

    /// Whether its time passes: it has begun, and is neither paused nor over.
    pub fn is_running(&self) -> bool {
        self.number.is_some_and(later::is_running)
    }

    /// Whether there is nothing to wait for: it has not begun, it was stopped or it is over. A paused one is not stopped.
    pub fn is_stopped(&self) -> bool {
        !self.number.is_some_and(later::is_waiting)
    }

    /// The time until it runs, or nothing when it is stopped. A window or an overlay that shows it is drawn again every
    /// second.
    pub fn left(&self) -> Duration {
        self.number.map(later::left).unwrap_or_default()
    }

    /// How much of its time has passed, from `0.0` to `1.0`: `ui.progress("", self.timer.progress());`.
    pub fn progress(&self) -> f32 {
        self.number.map(later::progress).unwrap_or_default()
    }
}

impl Drop for Timer {
    fn drop(&mut self) {
        self.stop();
    }
}

impl fmt::Display for Timer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let left = self.left();
        let seconds = left.as_secs() + u64::from(left.subsec_nanos() > 0);
        match (seconds / 3600, seconds / 60 % 60, seconds % 60) {
            (0, minutes, seconds) => write!(f, "{minutes}:{seconds:02}"),
            (hours, minutes, seconds) => write!(f, "{hours}:{minutes:02}:{seconds:02}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_are_ordered_and_written() {
        let day = |year, month, day| Day { year, month, day };
        let mut days = [day(2025, 3, 14), day(2024, 12, 31), day(2025, 2, 28), Day::default()];
        days.sort_unstable();
        assert_eq!(days.map(|day| day.to_string()), ["0000-00-00", "2024-12-31", "2025-02-28", "2025-03-14"]);
    }
}
