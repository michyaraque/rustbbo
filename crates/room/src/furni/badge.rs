use proto::messages::StuffValues;

const BADGE: usize = 1;
const NO_ACHIEVEMENT: &str = "ACH_0";
const RESOLUTION_LOGIC: &str = "furniture_achievement_resolution";
const ACHIEVED_STATE: i32 = 2;
const LARGE_SCALE: i32 = 64;
const LARGE_BOX: f64 = 40.0;
const SMALL_BOX: f64 = 20.0;
const SHIFTED_KINDS: [&str; 2] = ["china_c24_resolution1", "china_c24_resolution2"];
const SHIFTED_DIRECTION: i32 = 2;
const SHIFT: f64 = -40.0;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct BadgeDisplay {
    code: Option<Box<str>>,
    only_in: Option<i32>,
    is_loaded: bool,
}

impl BadgeDisplay {
    pub(super) fn receive(&mut self, logic: &str, values: &StuffValues) {
        let resolution = logic == RESOLUTION_LOGIC;
        self.only_in = resolution.then_some(ACHIEVED_STATE);
        let StuffValues::Strings(values) = values else { return };
        let code = values.get(BADGE).filter(|code| !code.is_empty() && !(resolution && *code == NO_ACHIEVEMENT));
        if self.code.as_deref() != code.map(String::as_str) {
            self.code = code.map(|code| code.as_str().into());
            self.is_loaded = false;
        }
    }

    pub(super) fn code(&self) -> Option<&str> {
        self.code.as_deref()
    }

    pub(super) fn loaded(&mut self) {
        self.is_loaded = self.code.is_some();
    }

    pub(super) fn shows(&self, state: i32) -> bool {
        self.is_loaded && self.only_in.is_none_or(|only| only == state)
    }

    pub(super) fn is_loaded(&self) -> bool {
        self.is_loaded
    }
}

pub(super) fn centred(kind: &str, scale: i32, direction: i32, (width, height): (u32, u32)) -> (f64, f64) {
    let (width, height) = (f64::from(width), f64::from(height));
    if scale != LARGE_SCALE {
        return ((SMALL_BOX - width) / 2.0, (SMALL_BOX - height) / 2.0);
    }
    let shift = if direction == SHIFTED_DIRECTION && SHIFTED_KINDS.contains(&kind) { SHIFT } else { 0.0 };
    ((LARGE_BOX - width) / 2.0 + shift, (LARGE_BOX - height) / 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(code: &str) -> StuffValues {
        StuffValues::Strings(vec!["0".into(), code.into()])
    }

    #[test]
    fn the_display_follows_the_badge_of_its_data() {
        let mut display = BadgeDisplay::default();
        display.receive("furniture_badge_display", &values("ACH_Test1"));
        assert!(!display.shows(0));
        display.receive("furniture_badge_display", &values("ACH_Test2"));
        display.loaded();
        assert_eq!((display.code(), display.shows(0)), (Some("ACH_Test2"), true));
        display.receive("furniture_badge_display", &values("ACH_Test3"));
        assert_eq!((display.code(), display.shows(0)), (Some("ACH_Test3"), false));
        display.loaded();
        display.receive("furniture_badge_display", &values(""));
        assert_eq!((display.code(), display.shows(0)), (None, false));
    }

    #[test]
    fn resolutions_show_their_badge_once_achieved() {
        let mut display = BadgeDisplay::default();
        display.receive(RESOLUTION_LOGIC, &values(NO_ACHIEVEMENT));
        assert_eq!(display.code(), None);
        display.receive(RESOLUTION_LOGIC, &values("ACH_Test1"));
        display.loaded();
        assert!(!display.shows(1) && display.shows(ACHIEVED_STATE));
    }

    #[test]
    fn badges_are_centred_in_their_box() {
        assert_eq!(centred("badge_display", 64, 2, (40, 38)), (0.0, 1.0));
        assert_eq!(centred("china_c24_resolution1", 64, 2, (40, 40)), (-40.0, 0.0));
        assert_eq!(centred("badge_display", 32, 2, (20, 19)), (0.0, 0.5));
    }
}
