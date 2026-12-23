use std::fmt::Write;

use platform::clock::{Duration, Instant};
use platform::vitals::Vitals;
use platform::watchdog::{Journal, Watchdog};

use crate::host::Phase;

const PERIOD: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Waiting,
    Events,
    Logic,
    Draw,
    Acquire,
    Present,
    Reopen,
}

impl Stage {
    pub const NAMES: [&str; 7] = [
        "waiting for the next turn",
        "window events",
        "game logic",
        "drawing",
        "waiting for the screen",
        "presenting",
        "replacing the graphics device",
    ];
}

type Spent = [Duration; Stage::NAMES.len()];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Posture {
    Front,
    Back,
    Hidden,
    Minimized,
}

impl Posture {
    pub fn name(self) -> &'static str {
        match self {
            Self::Front => "in front",
            Self::Back => "in the background",
            Self::Hidden => "hidden",
            Self::Minimized => "minimized",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Picture {
    New,
    Same,
}

#[derive(Debug, Clone, Copy)]
pub struct Turn {
    pub posture: Posture,
    pub picture: Picture,
    pub module: Option<(&'static str, f32)>,
    pub phases: [f32; Phase::ALL.len()],
}

#[derive(Debug, Clone, Copy, Default)]
struct Longest {
    gap: Duration,
    spent: Spent,
    module: Option<(&'static str, f32)>,
    phases: [f32; Phase::ALL.len()],
}

#[derive(Debug)]
struct Period {
    posture: Posture,
    begun: Instant,
    vitals: Option<Vitals>,
    gaps: Vec<Duration>,
    pictures: u32,
    longest: Longest,
}

impl Period {
    fn describe(&mut self, now: Instant, vitals: Option<Vitals>) -> String {
        let millis = |d: Duration| d.as_secs_f64() * 1000.0;
        let lasted = now.saturating_duration_since(self.begun).as_secs_f64().max(f64::EPSILON);
        self.gaps.sort_unstable();
        let share = |percent: usize| {
            self.gaps.get((self.gaps.len() * percent / 100).min(self.gaps.len().saturating_sub(1))).copied().unwrap_or_default()
        };
        let mut line = format!(
            "{}, {lasted:.1} s: {:.1} pictures/s, {:.1} turns/s, a turn {:.1} ms (1% under {:.1}, 1% over {:.1}), longest {:.1} ms",
            self.posture.name(),
            f64::from(self.pictures) / lasted,
            self.gaps.len() as f64 / lasted,
            millis(share(50)),
            millis(share(1)),
            millis(share(99)),
            millis(self.longest.gap),
        );
        let mut between = " (";
        for (name, spent) in Stage::NAMES.iter().zip(self.longest.spent).filter(|(_, spent)| millis(*spent) >= 0.1) {
            let _ = write!(line, "{between}{name} {:.1}", millis(spent));
            between = ", ";
        }
        for (phase, cost) in Phase::ALL.iter().zip(self.longest.phases).filter(|(_, cost)| *cost >= 1.0) {
            let _ = write!(line, "{between}{} {cost:.1}", phase.label());
            between = ", ";
        }
        if let Some((module, cost)) = self.longest.module {
            let _ = write!(line, "{between}slowest module {module} {cost:.1}");
        }
        if between == ", " {
            line.push(')');
        }
        if let Some((before, after)) = self.vitals.zip(vitals) {
            let _ = write!(line, "; {}", after.since(before, now.saturating_duration_since(self.begun)));
        }
        line
    }
}

#[derive(Debug)]
struct Record {
    period: Option<Period>,
    turned: Option<Instant>,
    before: Spent,
}

impl Record {
    fn turn(&mut self, turn: Turn, spent: Spent, now: Instant) -> Option<String> {
        let gap = self.turned.replace(now).map(|before| now.saturating_duration_since(before));
        let spent_now: Spent = std::array::from_fn(|i| spent[i].saturating_sub(self.before[i]));
        self.before = spent;
        let over = self.period.as_ref().is_none_or(|p| p.posture != turn.posture || now.saturating_duration_since(p.begun) >= PERIOD);
        let mut told = None;
        if over {
            let vitals = Vitals::now();
            let mut gaps = Vec::new();
            if let Some(mut ended) = self.period.take() {
                told = Some(ended.describe(now, vitals));
                gaps = ended.gaps;
                gaps.clear();
            }
            self.period = Some(Period { posture: turn.posture, begun: now, vitals, gaps, pictures: 0, longest: Longest::default() });
        }
        let period = self.period.as_mut()?;
        period.pictures += u32::from(turn.picture == Picture::New);
        if let Some(gap) = gap {
            period.gaps.push(gap);
            if gap > period.longest.gap {
                period.longest = Longest { gap, spent: spent_now, module: turn.module, phases: turn.phases };
            }
        }
        told
    }
}

#[derive(Debug)]
pub struct Rhythm {
    watchdog: Watchdog,
    stage: Stage,
    entered: Instant,
    spent: Spent,
    record: Option<(Journal, Record)>,
}

impl Rhythm {
    pub fn new(watchdog: Watchdog, record: Option<Journal>) -> Self {
        Self {
            watchdog,
            stage: Stage::Waiting,
            entered: Instant::now(),
            spent: Spent::default(),
            record: record.map(|journal| (journal, Record { period: None, turned: None, before: Spent::default() })),
        }
    }

    pub fn enter(&mut self, stage: Stage) {
        self.watchdog.enter(stage as u8);
        if self.record.is_none() {
            return;
        }
        let now = Instant::now();
        self.spent[self.stage as usize] += now.saturating_duration_since(self.entered);
        (self.stage, self.entered) = (stage, now);
    }

    pub fn is_recorded(&self) -> bool {
        self.record.is_some()
    }

    pub fn turn(&mut self, turn: Turn) {
        if let Some((journal, record)) = self.record.as_mut()
            && let Some(line) = record.turn(turn, self.spent, Instant::now())
        {
            journal.note(&line);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    fn turn(posture: Posture, picture: Picture) -> Turn {
        Turn { posture, picture, module: Some(("game_room", 2.0)), phases: Default::default() }
    }

    fn record() -> Record {
        Record { period: None, turned: None, before: Spent::default() }
    }

    #[test]
    fn a_period_tells_its_rate_and_where_its_longest_turn_went() {
        let (mut record, start) = (record(), Instant::now());
        let mut spent = Spent::default();
        let mut told = None;
        let mut at = ms(0);
        for i in 0..200 {
            let gap = if i == 100 { ms(90) } else { ms(30) };
            spent[Stage::Waiting as usize] += ms(20);
            spent[Stage::Draw as usize] += gap - ms(20);
            at += gap;
            told = told.or(record.turn(turn(Posture::Back, if i % 2 == 0 { Picture::New } else { Picture::Same }), spent, start + at));
        }
        let told = told.expect("a period is over after five seconds");
        assert!(told.starts_with("in the background, 5.0 s: 16.6 pictures/s, 32.7 turns/s, a turn 30.0 ms"), "{told}");
        assert!(told.contains("longest 90.0 ms (waiting for the next turn 20.0, drawing 70.0, slowest module game_room 2.0)"), "{told}");
    }

    #[test]
    fn a_change_of_posture_ends_the_period() {
        let (mut record, start) = (record(), Instant::now());
        assert_eq!(record.turn(turn(Posture::Front, Picture::New), Spent::default(), start), None);
        assert_eq!(record.turn(turn(Posture::Front, Picture::New), Spent::default(), start + ms(10)), None);
        let told = record.turn(turn(Posture::Minimized, Picture::Same), Spent::default(), start + ms(20)).expect("the window changed");
        assert!(told.starts_with("in front, 0.0 s"), "{told}");
    }
}
