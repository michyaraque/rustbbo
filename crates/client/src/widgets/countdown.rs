use ui::layout::Node;

pub const TYPE: &str = "countdown";
pub const DIGITS: usize = 3;
const MIN_DIGITS: usize = 2;
const MAX_DIGITS: usize = 4;
const COUNTER: &str = "counter";
const SEPARATOR: &str = "separator";
const VALUE: &str = "value";
const UNIT: &str = "unit";
const COLOR_STYLE: &str = "countdown:color_style";
const COLOR_STYLES: [(&str, &str); 2] = [("0x000000", "0xb2ffffff"), ("0xffffff", "0x00000000")];
const UNIT_KEY_PREFIX: &str = "countdown_clock_unit_";

struct Unit {
    key: &'static str,
    seconds: i32,
    limit: i32,
}

const UNITS: [Unit; 5] = [
    Unit { key: "weeks", seconds: 604_800, limit: 100 },
    Unit { key: "days", seconds: 86_400, limit: 7 },
    Unit { key: "hours", seconds: 3_600, limit: 24 },
    Unit { key: "minutes", seconds: 60, limit: 60 },
    Unit { key: "seconds", seconds: 1, limit: 60 },
];

fn first_unit(seconds: i32, digits: usize) -> usize {
    let last = UNITS.len() - digits;
    UNITS[..last].iter().position(|unit| seconds >= unit.seconds).unwrap_or(last)
}

fn readings(seconds: i32, digits: usize) -> impl Iterator<Item = (i32, &'static str)> {
    UNITS.iter().skip(first_unit(seconds, digits)).take(digits).map(move |unit| (seconds / unit.seconds % unit.limit, unit.key))
}

pub fn clock(template: &Node, digits: usize, seconds: i32, localize: impl Fn(&str) -> String) -> Node {
    let digits = digits.clamp(MIN_DIGITS, MAX_DIGITS);
    let mut clock = Node { children: Vec::with_capacity(digits * 2 - 1), ..template.clone() };
    let (Some(counter), Some(separator)) = (template.find(COUNTER), template.find(SEPARATOR)) else { return clock };
    for (index, (value, unit)) in readings(seconds, digits).enumerate() {
        if index > 0 {
            clock.children.push(separator.clone());
        }
        let mut counter = counter.clone();
        if let Some(label) = counter.find_mut(VALUE) {
            label.caption = format!("{value:02}");
        }
        if let Some(label) = counter.find_mut(UNIT) {
            label.caption = localize(&format!("{UNIT_KEY_PREFIX}{unit}"));
        }
        clock.children.push(counter);
    }
    clock
}

pub fn paint(clock: &mut Node, widget: &Node) {
    let style = widget.var(COLOR_STYLE).and_then(|style| style.parse::<usize>().ok());
    let Some((text, etching)) = style.and_then(|style| COLOR_STYLES.get(style)) else { return };
    for unit in clock.children.iter_mut().filter_map(|counter| counter.find_mut(UNIT)) {
        unit.vars.insert("text_color".into(), (*text).into());
        unit.vars.insert("etching_color".into(), (*etching).into());
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Timer {
    seconds: i32,
    since: f64,
    shown: Option<i32>,
}

impl Timer {
    pub fn new(seconds: i32, now: f64) -> Self {
        Self { seconds, since: now, shown: None }
    }

    pub fn changed(&mut self, now: f64) -> Option<i32> {
        let left = (self.seconds - (now - self.since) as i32).max(0);
        (self.shown.replace(left) != Some(left)).then_some(left)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_timer_reports_each_second_once_and_stops_at_zero() {
        let mut timer = Timer::new(2, 10.0);
        assert_eq!([10.0, 10.5, 11.2, 12.0, 15.0].map(|now| timer.changed(now)), [Some(2), None, Some(1), Some(0), None]);
    }

    fn read(seconds: i32) -> Vec<(i32, &'static str)> {
        readings(seconds, DIGITS).collect()
    }

    #[test]
    fn the_largest_unit_reached_comes_first() {
        assert_eq!(read(0), [(0, "hours"), (0, "minutes"), (0, "seconds")]);
        assert_eq!(read(3_725), [(1, "hours"), (2, "minutes"), (5, "seconds")]);
        assert_eq!(read(86_399), [(23, "hours"), (59, "minutes"), (59, "seconds")]);
        assert_eq!(read(90_061), [(1, "days"), (1, "hours"), (1, "minutes")]);
        assert_eq!(read(694_861), [(1, "weeks"), (1, "days"), (1, "hours")]);
        assert_eq!(readings(75, 2).collect::<Vec<_>>(), [(1, "minutes"), (15, "seconds")]);
    }
}
