use crate::game::Desync;
use crate::location::Location;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundCue {
    GetSnowball,
    Hit,
    KnockDown,
    Miss,
    Throw,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    Sound(SoundCue),
    SnowballWaitOver { human: i32 },
    PlayerHit { victim: i32, attacker: i32 },
    HumanRemoved { human: i32 },
    SnowballRemoved { snowball: i32, splash: Option<Location> },
    OutOfSync(Desync),
}
