use snowwar::Desync;

use super::Pane;
use crate::host::{Frame, State};
use crate::modules::game_snowwar::pictures::{caption, show};

const VIEW: &str = "snowwar_timer";
const TIME: &str = "time_left";
const INDICATOR: &str = "checksumIndicator";
const RIGHT_MARGIN: i32 = 50;
const TOP: i32 = 105;
const SECONDS_IN_MINUTE: i32 = 60;
const LAST_SECONDS: std::ops::RangeInclusive<i32> = 1..=5;
const BLINK_MS: f64 = 500.0;
const WHITE: Tint = Tint([0xFF; 3]);
const FADE_STEPS: i32 = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Tint([i32; 3]);

impl Tint {
    fn of(color: u32) -> Self {
        Self([16, 8, 0].map(|shift| ((color >> shift) & 0xFF) as i32))
    }

    fn rgb(self) -> u32 {
        self.0.iter().fold(0, |color, channel| color << 8 | *channel as u32)
    }

    fn step_to(self, target: Self) -> Self {
        let mut stepped = self;
        for (channel, target) in stepped.0.iter_mut().zip(target.0) {
            *channel += (target - *channel) / FADE_STEPS;
        }
        stepped
    }
}

fn alarm_color(desync: Desync) -> u32 {
    match desync {
        Desync::Behind => 0xFF00FF,
        Desync::Checksum => 0xFF0000,
        Desync::Requested => 0x0000FF,
        Desync::Ghost => 0x00FF00,
    }
}

pub struct Timer {
    pane: Pane,
    indicator: Option<Tint>,
    hides_at_ms: Option<f64>,
}

impl Timer {
    pub fn open(state: &mut State) -> Option<Self> {
        let mut pane = Pane::open(state, VIEW)?;
        let is_staff = state.me.as_ref().is_some_and(|me| me.is_employee());
        pane.window.show(INDICATOR, is_staff);
        let indicator = is_staff.then(|| Tint::of(pane.window.root.color.unwrap_or_default()));
        let mut timer = Self { pane, indicator, hides_at_ms: None };
        timer.show(0, 0.0);
        Some(timer)
    }

    pub fn show(&mut self, seconds: i32, now_ms: f64) {
        let root = &mut self.pane.window.root;
        show(root, TIME, true);
        caption(root, TIME, &format!("{:02}:{:02}", seconds / SECONDS_IN_MINUTE, seconds % SECONDS_IN_MINUTE));
        self.pane.is_unsettled = true;
        self.hides_at_ms = LAST_SECONDS.contains(&seconds).then_some(now_ms + BLINK_MS);
    }

    pub fn alarm(&mut self, desync: Desync) {
        if let Some(indicator) = self.indicator.as_mut() {
            let color = alarm_color(desync);
            *indicator = Tint::of(color);
            self.pane.window.root.color = Some(color);
        }
    }

    pub fn fade_indicator(&mut self) {
        let Some(indicator) = self.indicator.as_mut() else { return };
        *indicator = indicator.step_to(WHITE);
        let color = indicator.rgb();
        if let Some(node) = self.pane.window.node_mut(INDICATOR) {
            node.color = Some(color);
        }
    }

    pub fn draw(&mut self, state: &mut State, desktop: (i32, i32), now_ms: f64, frame: &mut Frame) {
        if self.hides_at_ms.take_if(|at| *at <= now_ms).is_some() {
            show(&mut self.pane.window.root, TIME, false);
        }
        self.pane.at(desktop.0 - self.pane.size().0 - RIGHT_MARGIN, TOP);
        self.pane.draw(state, frame, &[]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_indicator_fades_in_whole_steps_and_stops_short_of_white() {
        let mut tint = Tint::of(0xFF00FF);
        tint = tint.step_to(WHITE);
        assert_eq!(tint.rgb(), 0xFF0AFF);
        for _ in 0..200 {
            tint = tint.step_to(WHITE);
        }
        assert_eq!(tint.rgb(), 0xFFE8FF);
    }
}
