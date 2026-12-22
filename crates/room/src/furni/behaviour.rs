use assets::furni::Visualization;

use super::guild::GuildData;

const BOTTLE_SLOW1: i32 = 20;
const BOTTLE_SLOW2: i32 = 9;
const BOTTLE_ROLL: i32 = -1;
const WHEEL_SLOW1: i32 = 10;
const WHEEL_SLOW2: i32 = 20;
const WHEEL_START_ROLL: i32 = 31;
const WHEEL_ROLL: i32 = 32;
const RANDOMIZER_SLOW1: i32 = 20;
const RANDOMIZER_SLOW2: i32 = 10;
const RANDOMIZER_START_ROLL: i32 = 31;
const RANDOMIZER_ROLL: i32 = 32;
const RANDOMIZER_OFF: i32 = 30;
const QUEUE_ROLL_ONCE: i32 = 2;
const QUEUE_NORMAL: i32 = 1;
const QUEUE_DURATION: i32 = 15;
const HIDE_COUNTER_SCORE: i32 = -1;
const RESULT_HIDDEN: i32 = -1;
const HIDE_RESULTS_STATES: [i32; 2] = [-1, 1];
const FRAME_INCREASE: i32 = 1;
const RECOLORABLE_TAG: &str = "recolorable";
const WIRED_EMBLEM_TAG: &str = "wired_emblem";

#[derive(Debug, Clone, Copy, Default)]
pub struct Pending {
    items: [i32; 3],
    len: usize,
}

impl Pending {
    fn set(&mut self, items: &[i32]) {
        self.len = items.len().min(self.items.len());
        self.items[..self.len].copy_from_slice(&items[..self.len]);
    }

    fn shift(&mut self) -> Option<i32> {
        if self.len == 0 {
            return None;
        }
        let first = self.items[0];
        self.items.copy_within(1..self.len, 0);
        self.len -= 1;
        Some(first)
    }

    fn is_empty(&self) -> bool {
        self.len == 0
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Behaviour {
    Static,
    GiftWrapped,
    GiftWrappedFireworks,
    Fireworks,
    WaterArea,
    SoundBlock { remainder: f64 },
    Animated { resetting: bool },
    CounterClock,
    ScoreBoard,
    VoteCounter,
    VoteMajority,
    Recolorable,
    Chest,
    Bottle { queue: Pending, running: bool },
    Wheel { queue: Pending, running: bool },
    Randomizer { queue: Pending, running: bool },
    QueueTile { queue: Pending, counter: i32 },
    Branding { background: bool },
}

pub enum Request {
    Ignore,
    Play(i32),
}

impl Behaviour {
    pub fn of(visualization: Visualization) -> Self {
        match visualization {
            Visualization::GiftWrapped => Self::GiftWrapped,
            Visualization::GiftWrappedFireworks => Self::GiftWrappedFireworks,
            Visualization::Fireworks => Self::Fireworks,
            Visualization::WaterArea => Self::WaterArea,
            Visualization::SoundBlock => Self::SoundBlock { remainder: 0.0 },
            Visualization::ResettingAnimated => Self::Animated { resetting: true },
            Visualization::CounterClock => Self::CounterClock,
            Visualization::ScoreBoard => Self::ScoreBoard,
            Visualization::VoteCounter => Self::VoteCounter,
            Visualization::VoteMajority => Self::VoteMajority,
            Visualization::Recolorable => Self::Recolorable,
            Visualization::FurniChest | Visualization::CoinsChest => Self::Chest,
            Visualization::Bottle => Self::Bottle { queue: Pending::default(), running: false },
            Visualization::Wheel => Self::Wheel { queue: Pending::default(), running: false },
            Visualization::ValRandomizer => Self::Randomizer { queue: Pending::default(), running: false },
            Visualization::QueueTile => Self::QueueTile { queue: Pending::default(), counter: 0 },
            Visualization::Background => Self::Branding { background: true },
            Visualization::Billboard => Self::Branding { background: false },
            v if v.is_animated() => Self::Animated { resetting: false },
            _ => Self::Static,
        }
    }

    pub fn is_animated(&self) -> bool {
        !matches!(self, Self::Static | Self::GiftWrapped | Self::Branding { .. })
    }

    pub fn resetting(&self) -> bool {
        matches!(self, Self::Animated { resetting: true } | Self::QueueTile { .. })
    }

    pub fn has_particles(&self) -> bool {
        matches!(self, Self::Fireworks | Self::GiftWrappedFireworks)
    }

    pub fn frame_increase(&mut self, data: &ModelData) -> i32 {
        let Self::SoundBlock { remainder } = self else { return FRAME_INCREASE };
        *remainder += data.sound_pace.unwrap_or(1.0);
        let whole = remainder.trunc();
        *remainder -= whole;
        whole as i32
    }

    pub fn fixed_animation(&self) -> bool {
        matches!(self, Self::CounterClock | Self::ScoreBoard)
    }

    pub fn request(&mut self, id: i32, direction: i32) -> Request {
        match self {
            Self::Bottle { queue, running } => {
                if id == BOTTLE_ROLL {
                    if !*running {
                        *running = true;
                        queue.set(&[BOTTLE_ROLL]);
                    }
                    return Request::Ignore;
                }
                if !(0..=7).contains(&id) {
                    return Request::Ignore;
                }
                if *running {
                    *running = false;
                    queue.set(&[BOTTLE_SLOW1, BOTTLE_SLOW2 + id, id]);
                    return Request::Ignore;
                }
                Request::Play(id)
            }
            Self::Wheel { queue, running } => {
                if id == -1 {
                    if !*running {
                        *running = true;
                        queue.set(&[WHEEL_START_ROLL, WHEEL_ROLL]);
                    }
                    return Request::Ignore;
                }
                if id <= 0 || id > WHEEL_SLOW1 {
                    return Request::Ignore;
                }
                if *running {
                    *running = false;
                    queue.set(&[WHEEL_SLOW1 + id, WHEEL_SLOW2 + id, id]);
                    return Request::Ignore;
                }
                Request::Play(id)
            }
            Self::Randomizer { queue, running } => {
                if id == 0 {
                    if !*running {
                        *running = true;
                        queue.set(&[RANDOMIZER_START_ROLL, RANDOMIZER_ROLL]);
                    }
                    return Request::Ignore;
                }
                if id <= 0 || id > RANDOMIZER_SLOW2 {
                    return Request::Ignore;
                }
                if *running {
                    *running = false;
                    let face = if direction == 2 { 5 - id } else { id };
                    queue.set(&[RANDOMIZER_SLOW1 + face, RANDOMIZER_SLOW2 + face, RANDOMIZER_OFF]);
                    return Request::Ignore;
                }
                Request::Play(RANDOMIZER_OFF)
            }
            Self::QueueTile { queue, counter } => {
                if id == QUEUE_ROLL_ONCE {
                    queue.set(&[QUEUE_NORMAL]);
                    *counter = QUEUE_DURATION;
                }
                Request::Play(id)
            }
            Self::WaterArea => Request::Play(0),
            _ => Request::Play(id),
        }
    }

    pub fn next_queued(&mut self, last_played: impl Fn(usize) -> bool) -> Option<i32> {
        match self {
            Self::Bottle { queue, .. } if last_played(0) => queue.shift(),
            Self::Wheel { queue, .. } if last_played(1) && last_played(2) && last_played(3) => queue.shift(),
            Self::Randomizer { queue, .. } if last_played(11) => queue.shift(),
            Self::QueueTile { queue, counter } => {
                if *counter > 0 {
                    *counter -= 1;
                }
                if *counter == 0 && !queue.is_empty() { queue.shift() } else { None }
            }
            _ => None,
        }
    }

    pub fn digit(&self, tag: &str, animation_id: i32, data: &ModelData) -> Option<i32> {
        let value = match self {
            Self::CounterClock => {
                return match tag {
                    "seconds_sprite" => Some(animation_id % 60 % 10),
                    "ten_seconds_sprite" => Some(animation_id % 60 / 10),
                    "minutes_sprite" => Some(animation_id / 60 % 10),
                    "ten_minutes_sprite" => Some(animation_id / 60 / 10 % 10),
                    _ => None,
                };
            }
            Self::ScoreBoard => {
                return match tag {
                    "ones_sprite" => Some(animation_id % 10),
                    "tens_sprite" => Some(animation_id / 10 % 10),
                    "hundreds_sprite" => Some(animation_id / 100 % 10),
                    "thousands_sprite" => Some(animation_id / 1000 % 10),
                    _ => None,
                };
            }
            Self::VoteCounter => data.vote_count,
            Self::VoteMajority => data.vote_result,
            _ => return None,
        };
        let value = value.unwrap_or(0);
        match tag {
            "ones_sprite" => Some(value % 10),
            "tens_sprite" => Some(value / 10 % 10),
            "hundreds_sprite" => Some(value / 100 % 10),
            _ => None,
        }
    }

    pub fn hides(&self, tag: &str, state: i32, data: &ModelData) -> bool {
        let digit = matches!(tag, "ones_sprite" | "tens_sprite" | "hundreds_sprite");
        match self {
            Self::VoteCounter => digit && data.vote_count.unwrap_or(0) == HIDE_COUNTER_SCORE,
            Self::VoteMajority => digit && (HIDE_RESULTS_STATES.contains(&state) || data.vote_result.unwrap_or(0) == RESULT_HIDDEN),
            Self::Chest => !data.chest_wired && tag == WIRED_EMBLEM_TAG,
            _ => false,
        }
    }

    pub fn color(&self, tag: &str, data: &ModelData) -> Option<u32> {
        if let Some(guild) = data.guild.as_ref() {
            match tag {
                "COLOR1" => return Some(guild.color1),
                "COLOR2" => return Some(guild.color2),
                _ => {}
            }
        }
        match self {
            Self::Recolorable if tag == RECOLORABLE_TAG => Some(data.recolor.unwrap_or(0xFFFFFF)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ModelData {
    pub vote_count: Option<i32>,
    pub vote_result: Option<i32>,
    pub recolor: Option<u32>,
    pub chest_wired: bool,
    pub invisible_hidden: bool,
    pub guild: Option<GuildData>,
    pub viewer: i32,
    pub sound_pace: Option<f64>,
}
