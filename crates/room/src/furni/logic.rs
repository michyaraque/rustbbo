use assets::furni::FurniModel;
use proto::messages::StuffValues;

use super::behaviour::ModelData;
use super::sound_block::{Pitch, pitch_at};

const SCORE_INTERVAL: f64 = 50.0;
const SCORE_MAX_TIME: f64 = 3000.0;
const VOTE_INTERVAL: f64 = 33.0;
const VOTE_MAX_TIME: f64 = 1000.0;
const WIRED_ENABLED_KEY: &str = "is_wired_enabled";
const CHANNEL_DEFAULT: u32 = 255;
const WHITE: u32 = 0xFFFFFF;
const STICKIE_COLORS: [&str; 8] = ["9CCEFF", "FF9CFF", "9CFF9C", "FFFF33", "FFFFFF", "FF9C9C", "FFCC66", "9CFFFF"];
const STICKIE_DEFAULT: usize = 3;
const RENTER: &str = "renterId";
const SPACE_FREE: i32 = 0;
const SPACE_RENTED: i32 = 1;
const SPACE_RENTED_BY_VIEWER: i32 = 2;
const DELAY_RANGE: i32 = 1000;

#[derive(Debug, Clone, Copy)]
pub struct Ticker {
    target: i32,
    last_update: f64,
    interval: f64,
    base: f64,
    max_time: f64,
}

impl Ticker {
    fn new(base: f64, max_time: f64) -> Self {
        Self { target: 0, last_update: 0.0, interval: base, base, max_time }
    }

    fn aim(&mut self, target: i32, current: i32, now: f64) {
        self.target = target;
        if target != current {
            let distance = (target - current).abs() as f64;
            self.interval = if distance * self.base > self.max_time { (self.max_time / distance).trunc() } else { self.base };
            self.last_update = now;
        }
    }

    fn step(&mut self, current: i32, now: f64) -> Option<i32> {
        if current == self.target || now < self.last_update + self.interval {
            return None;
        }
        let elapsed = now - self.last_update;
        let mut steps = (elapsed / self.interval).trunc() as i32;
        let sign = if self.target < current { -1 } else { 1 };
        if steps > sign * (self.target - current) {
            steps = sign * (self.target - current);
        }
        self.last_update = now - (elapsed - steps as f64 * self.interval);
        Some(current + sign * steps)
    }
}

pub fn recolor_of(values: &StuffValues) -> u32 {
    let StuffValues::Map(_) = values else { return WHITE };
    let channel = |key| {
        values
            .get(key)
            .filter(|v| (1..=3).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|v| v.parse::<u32>().ok())
            .filter(|&v| v <= CHANNEL_DEFAULT)
            .unwrap_or(CHANNEL_DEFAULT)
    };
    (channel("r") << 16) | (channel("g") << 8) | channel("b")
}

pub fn rental_state(values: &StuffValues, viewer: i32) -> i32 {
    match values.get(RENTER) {
        None => SPACE_FREE,
        Some(renter) if renter.trim().parse() == Ok(viewer) => SPACE_RENTED_BY_VIEWER,
        Some(_) => SPACE_RENTED,
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Received {
    pub time_ms: f64,
    pub updated_ms: f64,
    pub altitude: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tick {
    Idle,
    State,
    Data,
}

impl Tick {
    fn state(changed: bool) -> Self {
        if changed { Self::State } else { Self::Idle }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Logic {
    Plain,
    Score(Ticker),
    VoteCounter(Ticker),
    VoteMajority,
    Recolorable,
    Chest,
    Branding,
    Stickie,
    Pushable,
    RentableSpace,
    Link,
    SoundBlock { state: Option<i32>, pitch: Pitch },
    IceStorm { next: Option<(f64, i32)> },
}

impl Logic {
    pub fn of(model: &FurniModel) -> Self {
        match &*model.logic_type {
            "furniture_score" => Self::Score(Ticker::new(SCORE_INTERVAL, SCORE_MAX_TIME)),
            "furniture_vote_counter" => Self::VoteCounter(Ticker::new(VOTE_INTERVAL, VOTE_MAX_TIME)),
            "furniture_vote_majority" => Self::VoteMajority,
            "furniture_recolorable" => Self::Recolorable,
            "furniture_furnichest" | "furniture_coinschest" => Self::Chest,
            "furniture_bg" | "furniture_bb" => Self::Branding,
            "furniture_stickie" => Self::Stickie,
            super::pushable::LOGIC_TYPE => Self::Pushable,
            "furniture_rentable_space" => Self::RentableSpace,
            "furniture_internal_link" | "furniture_editable_internal_link" => Self::Link,
            "furniture_soundblock" => {
                let fixed = model.sound_sample.is_some_and(|sample| sample.no_pitch);
                Self::SoundBlock { state: None, pitch: if fixed { Pitch::Fixed } else { Pitch::ByHeight } }
            }
            "furniture_es" => Self::IceStorm { next: None },
            _ => Self::Plain,
        }
    }

    pub fn receive(&mut self, state: i32, values: &StuffValues, object_state: &mut i32, data: &mut ModelData, received: Received) -> Tick {
        let now = received.time_ms;
        match self {
            Self::Score(ticker) => {
                ticker.aim(state, *object_state, now);
                return Tick::Data;
            }
            Self::VoteCounter(ticker) => {
                if let StuffValues::VoteResult(result) = *values {
                    if ticker.last_update == 0.0 {
                        ticker.target = result;
                        data.vote_count = Some(result);
                        ticker.last_update = now;
                    } else {
                        ticker.aim(result, data.vote_count.unwrap_or(0), now);
                    }
                }
            }
            Self::VoteMajority => {
                if let StuffValues::VoteResult(result) = *values {
                    data.vote_result = Some(result);
                }
            }
            Self::Recolorable => {
                data.recolor = Some(recolor_of(values));
            }
            Self::Chest => {
                if let StuffValues::Map(_) = values {
                    data.chest_wired = values.get(WIRED_ENABLED_KEY) == Some("1");
                }
            }
            Self::Branding => {
                *object_state = 0;
                return Tick::Data;
            }
            Self::Pushable => {
                *object_state = super::pushable::animation_value(state);
                return Tick::Data;
            }
            Self::RentableSpace => {
                *object_state = rental_state(values, data.viewer);
                return Tick::Data;
            }
            Self::SoundBlock { state: last, pitch } => {
                if last.replace(state).is_some_and(|last| last != state) {
                    data.sound_pace = Some(pitch_at(received.altitude, *pitch));
                }
            }
            Self::IceStorm { next } => {
                let (shown, delay) = (state.div_euclid(DELAY_RANGE), state % DELAY_RANGE);
                if delay != 0 {
                    *next = Some((received.updated_ms + f64::from(delay), shown));
                    return Tick::Idle;
                }
                *next = None;
                *object_state = shown;
                return Tick::Data;
            }
            Self::Plain | Self::Stickie | Self::Link => {}
        }
        *object_state = state;
        Tick::Data
    }

    pub fn item_color(&self, data: &str) -> Option<u16> {
        match self {
            Self::Stickie => Some(STICKIE_COLORS.iter().position(|c| *c == data).unwrap_or(STICKIE_DEFAULT) as u16 + 1),
            _ => None,
        }
    }

    pub fn tick(&mut self, object_state: &mut i32, data: &mut ModelData, now: f64) -> Tick {
        match self {
            Self::Score(ticker) => Tick::state(ticker.step(*object_state, now).map(|s| *object_state = s).is_some()),
            Self::VoteCounter(ticker) => {
                Tick::state(ticker.step(data.vote_count.unwrap_or(0), now).map(|count| data.vote_count = Some(count)).is_some())
            }
            Self::IceStorm { next } => match next.take_if(|(due, _)| now >= *due) {
                Some((_, state)) => {
                    *object_state = state;
                    Tick::Data
                }
                None => Tick::Idle,
            },
            _ => Tick::Idle,
        }
    }
}
