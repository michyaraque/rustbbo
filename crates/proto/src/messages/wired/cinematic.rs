use crate::messages::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

const STOP: i32 = 70;
const SHAKE: i32 = 71;
const MOVE: i32 = 72;
const FOLLOW: i32 = 73;
const ZOOM: i32 = 74;
const EFFECT: i32 = 75;
const START: i32 = 76;
const DARKNESS: i32 = 79;
const SPEECH: i32 = 80;
const CLOSE_SPEECH: i32 = 86;
const LOCATION_UNIT: f64 = 1000.0;
const MAX_RESERVED: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RoomObjectCategory {
    Furniture,
    WallItem,
    User,
    Other(i32),
}

impl From<i32> for RoomObjectCategory {
    fn from(code: i32) -> Self {
        match code {
            10 => Self::Furniture,
            20 => Self::WallItem,
            100 => Self::User,
            other => Self::Other(other),
        }
    }
}

impl From<RoomObjectCategory> for i32 {
    fn from(category: RoomObjectCategory) -> Self {
        match category {
            RoomObjectCategory::Furniture => 10,
            RoomObjectCategory::WallItem => 20,
            RoomObjectCategory::User => 100,
            RoomObjectCategory::Other(code) => code,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RoomObjectRef {
    pub category: RoomObjectCategory,
    pub id: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CinematicEasing {
    #[default]
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
}

impl From<i32> for CinematicEasing {
    fn from(code: i32) -> Self {
        match code {
            2 => Self::EaseIn,
            3 => Self::EaseOut,
            4 => Self::EaseInOut,
            _ => Self::Linear,
        }
    }
}

impl From<CinematicEasing> for i32 {
    fn from(easing: CinematicEasing) -> Self {
        match easing {
            CinematicEasing::Linear => 1,
            CinematicEasing::EaseIn => 2,
            CinematicEasing::EaseOut => 3,
            CinematicEasing::EaseInOut => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CinematicStart {
    pub allow_walking: bool,
    pub allow_chat: bool,
    pub allow_zoom: bool,
    pub allow_furniture_interaction: bool,
    pub allow_skip: bool,
    pub keep_speech_visible: bool,
    pub allow_clicking_users: bool,
    pub allow_clicking_furni: bool,
    pub zoom_percent: i32,
    pub duration_ms: i32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CinematicMove {
    pub duration_ms: i32,
    pub easing: CinematicEasing,
    pub location: [f64; 3],
    pub target: RoomObjectRef,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CinematicFx {
    pub kind: i32,
    pub duration_ms: i32,
    pub strength_percent: i32,
    pub shake: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CinematicLight {
    pub amount_percent: i32,
    pub radius: i32,
    pub shape: i32,
    pub edge: i32,
    pub target: RoomObjectRef,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CinematicDarkness {
    pub light: Option<CinematicLight>,
    pub smooth: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CinematicSpeech {
    pub speaker: RoomObjectRef,
    pub timeout_ms: i32,
    pub reveal: bool,
    pub next_delay_ms: Option<i32>,
    pub message_id: i32,
    pub speaker_on_right: bool,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CinematicOperation {
    Start(CinematicStart),
    Stop { duration_ms: i32, stop_effects: bool },
    Shake { duration_ms: i32, strength: i32 },
    Move(CinematicMove),
    Follow(RoomObjectRef),
    Zoom { duration_ms: i32, zoom_percent: i32 },
    Effect(CinematicFx),
    Darkness(CinematicDarkness),
    Speech(CinematicSpeech),
    CloseSpeech(RoomObjectRef),
}

struct Params(Vec<i32>);

impl Params {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        let count = r.int()?.max(0) as usize;
        let mut params = Vec::with_capacity(count.min(MAX_RESERVED));
        for _ in 0..count {
            params.push(r.int()?);
        }
        Ok(Self(params))
    }

    fn int(&self, index: usize) -> i32 {
        self.0.get(index).copied().unwrap_or(0)
    }

    fn flag(&self, index: usize) -> bool {
        self.int(index) == 1
    }

    fn object(&self, category: usize, id: usize) -> RoomObjectRef {
        RoomObjectRef { category: self.int(category).into(), id: self.int(id) }
    }
}

impl CinematicOperation {
    fn parse(r: &mut Reader) -> WireResult<Option<Self>> {
        let code = r.int()?;
        let p = Params::parse(r)?;
        Ok(Some(match code {
            START => Self::Start(CinematicStart {
                allow_walking: p.flag(0),
                allow_chat: p.flag(1),
                allow_zoom: p.flag(2),
                zoom_percent: p.int(3),
                duration_ms: p.int(4),
                allow_furniture_interaction: p.flag(5),
                allow_skip: p.flag(6),
                keep_speech_visible: p.flag(7),
                allow_clicking_users: p.flag(8),
                allow_clicking_furni: p.flag(9),
            }),
            STOP => Self::Stop { duration_ms: p.int(0), stop_effects: p.flag(1) },
            SHAKE => Self::Shake { duration_ms: p.int(0), strength: p.int(1) },
            MOVE => Self::Move(CinematicMove {
                duration_ms: p.int(0),
                easing: p.int(1).into(),
                location: [2, 3, 4].map(|i| f64::from(p.int(i)) / LOCATION_UNIT),
                target: RoomObjectRef { id: p.int(6), category: p.int(5).into() },
            }),
            FOLLOW => Self::Follow(p.object(0, 1)),
            ZOOM => Self::Zoom { duration_ms: p.int(0), zoom_percent: p.int(1) },
            EFFECT => Self::Effect(CinematicFx { kind: p.int(0), duration_ms: p.int(1), strength_percent: p.int(2), shake: p.flag(3) }),
            DARKNESS => Self::Darkness(CinematicDarkness {
                light: (p.int(0) == 0).then(|| CinematicLight {
                    amount_percent: p.int(1),
                    radius: p.int(2),
                    shape: p.int(3),
                    edge: p.int(4),
                    target: p.object(6, 7),
                }),
                smooth: p.int(5) == 1,
            }),
            SPEECH => Self::Speech(CinematicSpeech {
                speaker: p.object(0, 1),
                timeout_ms: p.int(2),
                reveal: p.flag(3),
                next_delay_ms: Some(p.int(4)).filter(|&delay| delay >= 0),
                message_id: p.int(5),
                speaker_on_right: p.flag(6),
                text: r.string()?,
            }),
            CLOSE_SPEECH => Self::CloseSpeech(p.object(0, 1)),
            _ => return Ok(None),
        }))
    }

    fn write(&self, w: &mut Writer) {
        let object = |o: &RoomObjectRef| [o.category.into(), o.id];
        let (code, params): (i32, Vec<i32>) = match self {
            Self::Start(s) => (
                START,
                vec![
                    s.allow_walking.into(),
                    s.allow_chat.into(),
                    s.allow_zoom.into(),
                    s.zoom_percent,
                    s.duration_ms,
                    s.allow_furniture_interaction.into(),
                    s.allow_skip.into(),
                    s.keep_speech_visible.into(),
                    s.allow_clicking_users.into(),
                    s.allow_clicking_furni.into(),
                ],
            ),
            Self::Stop { duration_ms, stop_effects } => (STOP, vec![*duration_ms, (*stop_effects).into()]),
            Self::Shake { duration_ms, strength } => (SHAKE, vec![*duration_ms, *strength]),
            Self::Move(m) => {
                let mut params = vec![m.duration_ms, m.easing.into()];
                params.extend(m.location.map(|v| (v * LOCATION_UNIT).round() as i32));
                params.extend(object(&m.target));
                (MOVE, params)
            }
            Self::Follow(target) => (FOLLOW, object(target).to_vec()),
            Self::Zoom { duration_ms, zoom_percent } => (ZOOM, vec![*duration_ms, *zoom_percent]),
            Self::Effect(e) => (EFFECT, vec![e.kind, e.duration_ms, e.strength_percent, e.shake.into()]),
            Self::Darkness(d) => {
                let smooth = d.smooth.into();
                let params = match &d.light {
                    None => vec![1, 0, 0, 0, 0, smooth, 0, 0],
                    Some(l) => {
                        let [category, id] = object(&l.target);
                        vec![0, l.amount_percent, l.radius, l.shape, l.edge, smooth, category, id]
                    }
                };
                (DARKNESS, params)
            }
            Self::Speech(s) => {
                let [category, id] = object(&s.speaker);
                let next = s.next_delay_ms.unwrap_or(-1);
                (SPEECH, vec![category, id, s.timeout_ms, s.reveal.into(), next, s.message_id, s.speaker_on_right.into()])
            }
            Self::CloseSpeech(speaker) => (CLOSE_SPEECH, object(speaker).to_vec()),
        };
        w.int(code).int(params.len() as i32);
        for param in params {
            w.int(param);
        }
        if let Self::Speech(s) = self {
            w.str(&s.text);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct CinematicOperations {
    pub room_id: i32,
    pub operations: Vec<CinematicOperation>,
}

impl CinematicOperations {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let room_id = r.int()?;
        let count = r.int()?.max(0) as usize;
        let mut operations = Vec::with_capacity(count.min(MAX_RESERVED));
        for _ in 0..count {
            operations.extend(CinematicOperation::parse(r)?);
        }
        Ok(Self { room_id, operations })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.room_id).int(self.operations.len() as i32);
        for operation in &self.operations {
            operation.write(w);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WiredCinematicSkip;

impl Outgoing for WiredCinematicSkip {
    const NAME: &'static str = "WiredCinematicSkip";
    fn write(&self, _: &mut Writer) {}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeechResult {
    Next,
    Timeout,
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WiredCinematicSpeechResult {
    pub room_id: i32,
    pub message_id: i32,
    pub result: SpeechResult,
}

impl Outgoing for WiredCinematicSpeechResult {
    const NAME: &'static str = "WiredCinematicSpeechResult";
    fn write(&self, w: &mut Writer) {
        let result = match self.result {
            SpeechResult::Next => 0,
            SpeechResult::Timeout => 1,
            SpeechResult::Cancel => 2,
        };
        w.int(self.room_id).int(self.message_id).int(result);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut w = Writer::begin(&mut bytes, 0);
        f(&mut w);
        w.finish();
        bytes[6..].to_vec()
    }

    #[test]
    fn every_operation_is_read_back() {
        let user = RoomObjectRef { category: RoomObjectCategory::User, id: 4 };
        let chair = RoomObjectRef { category: RoomObjectCategory::Furniture, id: 900 };
        let light = CinematicLight { amount_percent: 80, radius: 3, shape: 2, edge: 1, target: user };
        let message = CinematicOperations {
            room_id: 7,
            operations: vec![
                CinematicOperation::Start(CinematicStart {
                    allow_zoom: true,
                    allow_skip: true,
                    allow_clicking_furni: true,
                    zoom_percent: 200,
                    duration_ms: 800,
                    ..CinematicStart::default()
                }),
                CinematicOperation::Move(CinematicMove {
                    duration_ms: 500,
                    easing: CinematicEasing::EaseInOut,
                    location: [3.0, 4.5, 0.25],
                    target: chair,
                }),
                CinematicOperation::Follow(user),
                CinematicOperation::Zoom { duration_ms: 100, zoom_percent: 150 },
                CinematicOperation::Shake { duration_ms: 1000, strength: 8 },
                CinematicOperation::Effect(CinematicFx { kind: 5, duration_ms: 2000, strength_percent: 50, shake: true }),
                CinematicOperation::Darkness(CinematicDarkness { light: Some(light), smooth: true }),
                CinematicOperation::Darkness(CinematicDarkness { light: None, smooth: false }),
                CinematicOperation::Speech(CinematicSpeech {
                    speaker: user,
                    timeout_ms: 0,
                    reveal: true,
                    next_delay_ms: None,
                    message_id: 12,
                    speaker_on_right: true,
                    text: "Hello".into(),
                }),
                CinematicOperation::CloseSpeech(user),
                CinematicOperation::Stop { duration_ms: 800, stop_effects: true },
            ],
        };
        let bytes = body(|w| message.write(w));
        let mut r = Reader::new(&bytes);
        assert_eq!(CinematicOperations::parse(&mut r).unwrap(), message);
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn unknown_operations_are_skipped_with_their_parameters() {
        let bytes = body(|w| {
            w.int(7).int(2).int(99).int(2).int(1).int(2).int(74).int(2).int(300).int(100);
        });
        let parsed = CinematicOperations::parse(&mut Reader::new(&bytes)).unwrap();
        assert_eq!(parsed.operations, [CinematicOperation::Zoom { duration_ms: 300, zoom_percent: 100 }]);
    }
}
