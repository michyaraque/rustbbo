#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Posture {
    #[default]
    Stand,
    Walk,
    Sit,
    Lay,
    Game(GameAction),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GameAction {
    Run,
    Throw,
    Pick,
    Fall,
    Defeat,
}

impl GameAction {
    pub fn is_fallen(self) -> bool {
        matches!(self, Self::Fall | Self::Defeat)
    }

    pub(crate) fn parameter(self) -> &'static str {
        if self == Self::Defeat { HOLD } else { "" }
    }

    fn state(self) -> &'static str {
        match self {
            Self::Run => "swrun",
            Self::Throw => "swthrow",
            Self::Pick => "swpick",
            Self::Fall | Self::Defeat => "swdieback",
        }
    }
}

pub(crate) const HOLD: &str = "hold";

impl Posture {
    pub(crate) fn is_fallen(self) -> bool {
        matches!(self, Self::Game(action) if action.is_fallen())
    }

    pub fn state(self) -> &'static str {
        match self {
            Posture::Stand => "std",
            Posture::Walk => "mv",
            Posture::Sit => "sit",
            Posture::Lay => "lay",
            Posture::Game(action) => action.state(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Gesture {
    Smile,
    Angry,
    Surprised,
    Sad,
}

impl Gesture {
    pub fn from_id(id: i32) -> Option<Gesture> {
        match id {
            1 => Some(Gesture::Smile),
            2 => Some(Gesture::Angry),
            3 => Some(Gesture::Surprised),
            4 => Some(Gesture::Sad),
            _ => None,
        }
    }

    pub fn state(self) -> &'static str {
        match self {
            Gesture::Smile => "sml",
            Gesture::Angry => "agr",
            Gesture::Surprised => "srp",
            Gesture::Sad => "sad",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Expression {
    Wave,
    Blow,
    Laugh,
    Cry,
    Idle,
    Jump,
    Respect,
    SnowboardOllie,
    Snowboard360,
    RideJump,
    SixSeven,
}

impl Expression {
    pub fn from_id(id: i32) -> Option<Expression> {
        match id {
            1 => Some(Expression::Wave),
            2 => Some(Expression::Blow),
            3 => Some(Expression::Laugh),
            4 => Some(Expression::Cry),
            5 => Some(Expression::Idle),
            6 => Some(Expression::Jump),
            7 => Some(Expression::Respect),
            8 => Some(Expression::SnowboardOllie),
            9 => Some(Expression::Snowboard360),
            10 => Some(Expression::RideJump),
            67 => Some(Expression::SixSeven),
            _ => None,
        }
    }

    pub fn duration_ms(id: i32) -> u32 {
        match id {
            1 => 5000,
            2 => 1400,
            67 => 990,
            3 | 4 | 7 => 2000,
            6 => 700,
            8..=10 => 1500,
            _ => 0,
        }
    }

    pub fn action(self) -> (&'static str, &'static str) {
        match self {
            Expression::Wave => ("wave", ""),
            Expression::Blow => ("blow", ""),
            Expression::Laugh => ("laugh", ""),
            Expression::Cry => ("cry", ""),
            Expression::Idle => ("idle", ""),
            Expression::Jump => ("dance", "2"),
            Expression::Respect => ("respect", ""),
            Expression::SnowboardOllie => ("sbollie", ""),
            Expression::Snowboard360 => ("sb360", ""),
            Expression::RideJump => ("ridejump", ""),
            Expression::SixSeven => ("dance", "sixseven"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Carry {
    pub item: u32,
    pub using: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EffectPose {
    pub id: u32,
    pub start: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Pose {
    pub posture: Posture,
    pub gesture: Option<Gesture>,
    pub dance: Option<u8>,
    pub sign: Option<u32>,
    pub carry: Option<Carry>,
    pub talk: bool,
    pub sleep: bool,
    pub expression: Option<Expression>,
    pub effect: Option<EffectPose>,
    pub body: u8,
    pub head: u8,
    pub counter: u32,
    pub since: u32,
}
