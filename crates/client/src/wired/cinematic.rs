use proto::messages::CinematicStart;

use crate::engine::pick::Target;

const BAR_RATIO: f64 = 0.12;
const LIGHT_LEVELS: f64 = 255.0;
const HARD_EDGE: f64 = 254.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Phase {
    #[default]
    Idle,
    Running(CinematicStart),
    Ending,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Lit {
    Only(Target),
    Around { center: [f64; 2], radius: f64, vertical: f64, inner: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Cinematic {
    pub phase: Phase,
    pub zooming: bool,
    pub lit: Option<Lit>,
}

pub fn falloff(t: f64) -> f64 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

pub fn light_at(distance: f64, inner: f64) -> f64 {
    let inner = inner.round();
    if inner >= HARD_EDGE {
        return f64::from(u8::from(distance < 1.0));
    }
    1.0 - falloff(((distance * LIGHT_LEVELS - inner) / (LIGHT_LEVELS - inner)).clamp(0.0, 1.0))
}

pub fn bar_height(screen_height: i32, shown: f64) -> i32 {
    (f64::from(screen_height) * BAR_RATIO * shown).round() as i32
}

impl Cinematic {
    fn running(&self) -> Option<&CinematicStart> {
        match &self.phase {
            Phase::Running(start) => Some(start),
            Phase::Idle | Phase::Ending => None,
        }
    }

    pub fn is_running(&self) -> bool {
        self.running().is_some()
    }

    pub fn controls_camera(&self) -> bool {
        self.phase != Phase::Idle
    }

    pub fn allows_walking(&self) -> bool {
        self.running().is_none_or(|s| s.allow_walking)
    }

    pub fn allows_zoom(&self) -> bool {
        self.running().is_none_or(|s| s.allow_zoom)
    }

    pub fn allows_skip(&self) -> bool {
        self.running().is_some_and(|s| s.allow_skip)
    }

    pub fn shows_chat(&self) -> bool {
        self.running().is_none_or(|s| s.keep_speech_visible)
    }

    pub fn shows_chat_input(&self) -> bool {
        self.running().is_none_or(|s| s.keep_speech_visible && s.allow_chat)
    }

    pub fn clickable(&self, target: Target) -> bool {
        self.running().is_none_or(|s| match target {
            Target::Unit(_) => s.allow_clicking_users,
            Target::Furni(_) | Target::WallItem(_) => s.allow_clicking_furni,
        })
    }

    pub fn zoom_by_hand(&mut self) {
        self.zooming = false;
    }

    pub fn bottom_bar(&self, screen_height: i32) -> i32 {
        if self.controls_camera() { bar_height(screen_height, 1.0) } else { 0 }
    }

    pub fn light(&self, target: Target, at: [f64; 2]) -> u8 {
        let light = match self.lit {
            None => 0.0,
            Some(Lit::Only(lit)) => f64::from(u8::from(lit == target)),
            Some(Lit::Around { center, radius, vertical, inner }) => {
                let (dx, dy) = ((at[0] - center[0]) / radius, (at[1] - center[1]) / (radius * vertical));
                light_at(dx.hypot(dy), inner)
            }
        };
        (light * LIGHT_LEVELS).round() as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_running_cinematic_only_allows_what_it_was_started_with() {
        let mut c = Cinematic::default();
        assert!(c.allows_walking() && c.allows_zoom() && c.shows_chat_input() && c.clickable(Target::Unit(1)));
        c.phase = Phase::Running(CinematicStart { allow_chat: true, allow_clicking_furni: true, ..CinematicStart::default() });
        assert!(!c.allows_walking() && !c.allows_zoom() && !c.shows_chat() && !c.shows_chat_input());
        assert!(c.clickable(Target::Furni(1)) && !c.clickable(Target::Unit(1)));
        c.phase = Phase::Ending;
        assert!(c.controls_camera() && !c.is_running() && c.allows_walking());
    }

    #[test]
    fn objects_near_the_spotlight_are_lit_by_their_distance() {
        let around = Lit::Around { center: [0.0, 0.0], radius: 100.0, vertical: 0.5, inner: 0.0 };
        let c = Cinematic { lit: Some(around), ..Cinematic::default() };
        let light = |x: f64, y: f64| c.light(Target::Furni(1), [x, y]);
        assert_eq!((light(0.0, 0.0), light(100.0, 0.0), light(0.0, 50.0)), (255, 0, 0));
        assert_eq!(light(50.0, 0.0), 128);
        let only = Cinematic { lit: Some(Lit::Only(Target::Unit(2))), ..Cinematic::default() };
        assert_eq!((only.light(Target::Unit(2), [900.0, 0.0]), only.light(Target::Unit(3), [0.0, 0.0])), (255, 0));
        assert_eq!((light_at(0.99, 254.0), light_at(1.0, 254.0)), (1.0, 0.0));
    }

    #[test]
    fn bars_take_an_eighth_or_so_of_the_screen() {
        assert_eq!((bar_height(700, 1.0), bar_height(700, 0.5), bar_height(700, 0.0)), (84, 42, 0));
    }
}
