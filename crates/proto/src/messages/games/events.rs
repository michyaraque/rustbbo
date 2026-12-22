use super::{HUMAN_OBJECT, HumanData, SnowmanOutcome, Trajectory};
use crate::wire::{Reader, WireError, WireResult, Writer};

const HUMAN_LEFT: i32 = 1;
const MOVE_TARGET: i32 = 2;
const THROW_AT_HUMAN: i32 = 3;
const THROW_AT_POSITION: i32 = 4;
const MAKE_SNOWBALL: i32 = 7;
const CREATE_SNOWBALL: i32 = 8;
const MACHINE_CREATES_SNOWBALL: i32 = 11;
const TAKE_FROM_MACHINE: i32 = 12;
const SNOWMAN_WAVE: i32 = 13;
const CREATE_BOT: i32 = 14;
const SNOWMAN_FINISH: i32 = 15;
const ENEMY_TEAM: i32 = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GameEvent {
    HumanLeft { human: i32 },
    MoveTarget { human: i32, x: i32, y: i32 },
    ThrowAtHuman { human: i32, target: i32, trajectory: Trajectory },
    ThrowAtPosition { human: i32, x: i32, y: i32, trajectory: Trajectory },
    MakeSnowball { human: i32 },
    CreateSnowball { snowball: i32, human: i32, x: i32, y: i32, trajectory: Trajectory },
    MachineCreatesSnowball { machine: i32 },
    TakeFromMachine { human: i32, machine: i32 },
    SnowmanWave { snowman: i32, wave: i32, enemies: i32 },
    CreateBot(Box<HumanData>),
    SnowmanFinish { snowman: i32, outcome: SnowmanOutcome },
}

impl GameEvent {
    fn parse(r: &mut Reader) -> WireResult<Option<Self>> {
        Ok(Some(match r.int()? {
            HUMAN_LEFT => Self::HumanLeft { human: r.int()? },
            MOVE_TARGET => Self::MoveTarget { human: r.int()?, x: r.int()?, y: r.int()? },
            THROW_AT_HUMAN => Self::ThrowAtHuman { human: r.int()?, target: r.int()?, trajectory: Trajectory(r.int()?) },
            THROW_AT_POSITION => Self::ThrowAtPosition { human: r.int()?, x: r.int()?, y: r.int()?, trajectory: Trajectory(r.int()?) },
            MAKE_SNOWBALL => Self::MakeSnowball { human: r.int()? },
            CREATE_SNOWBALL => {
                Self::CreateSnowball { snowball: r.int()?, human: r.int()?, x: r.int()?, y: r.int()?, trajectory: Trajectory(r.int()?) }
            }
            MACHINE_CREATES_SNOWBALL => Self::MachineCreatesSnowball { machine: r.int()? },
            TAKE_FROM_MACHINE => Self::TakeFromMachine { human: r.int()?, machine: r.int()? },
            SNOWMAN_WAVE => Self::SnowmanWave { snowman: r.int()?, wave: r.int()?, enemies: r.int()? },
            CREATE_BOT => Self::CreateBot(Box::new(parse_bot(r)?)),
            SNOWMAN_FINISH => Self::SnowmanFinish { snowman: r.int()?, outcome: parse_terminal_outcome(r)? },
            _ => return Ok(None),
        }))
    }

    pub fn write(&self, w: &mut Writer) {
        match self {
            Self::HumanLeft { human } => w.int(HUMAN_LEFT).int(*human),
            Self::MoveTarget { human, x, y } => w.int(MOVE_TARGET).int(*human).int(*x).int(*y),
            Self::ThrowAtHuman { human, target, trajectory } => w.int(THROW_AT_HUMAN).int(*human).int(*target).int(trajectory.0),
            Self::ThrowAtPosition { human, x, y, trajectory } => w.int(THROW_AT_POSITION).int(*human).int(*x).int(*y).int(trajectory.0),
            Self::MakeSnowball { human } => w.int(MAKE_SNOWBALL).int(*human),
            Self::CreateSnowball { snowball, human, x, y, trajectory } => {
                w.int(CREATE_SNOWBALL).int(*snowball).int(*human).int(*x).int(*y).int(trajectory.0)
            }
            Self::MachineCreatesSnowball { machine } => w.int(MACHINE_CREATES_SNOWBALL).int(*machine),
            Self::TakeFromMachine { human, machine } => w.int(TAKE_FROM_MACHINE).int(*human).int(*machine),
            Self::SnowmanWave { snowman, wave, enemies } => w.int(SNOWMAN_WAVE).int(*snowman).int(*wave).int(*enemies),
            Self::CreateBot(human) => {
                human.write(w.int(CREATE_BOT).int(HUMAN_OBJECT));
                w
            }
            Self::SnowmanFinish { snowman, outcome } => w.int(SNOWMAN_FINISH).int(*snowman).int(outcome.to_wire()),
        };
    }
}

fn parse_bot(r: &mut Reader) -> WireResult<HumanData> {
    let kind = r.int()?;
    if kind != HUMAN_OBJECT {
        return Err(WireError::Unsupported(kind));
    }
    let human = HumanData::parse(r)?;
    let variables = &human.variables;
    if variables.bot != 1 || variables.user_id != 0 || variables.team != ENEMY_TEAM {
        return Err(WireError::Unsupported(variables.bot));
    }
    Ok(human)
}

fn parse_terminal_outcome(r: &mut Reader) -> WireResult<SnowmanOutcome> {
    match SnowmanOutcome::from_wire(r.int()?)? {
        SnowmanOutcome::Pending => Err(WireError::Unsupported(0)),
        outcome => Ok(outcome),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimedEvent {
    pub subturn: i32,
    pub event: GameEvent,
}

pub(super) fn parse_timed_events(r: &mut Reader) -> WireResult<Vec<TimedEvent>> {
    let mut events = Vec::new();
    for subturn in 0..r.int()?.max(0) {
        for _ in 0..r.int()?.max(0) {
            if let Some(event) = GameEvent::parse(r)? {
                events.push(TimedEvent { subturn, event });
            }
        }
    }
    Ok(events)
}

pub(super) fn write_timed_events(w: &mut Writer, events: &[TimedEvent]) {
    let subturns = events.iter().map(|timed| timed.subturn + 1).max().unwrap_or(0);
    w.int(subturns);
    for subturn in 0..subturns {
        let due = events.iter().filter(|timed| timed.subturn == subturn);
        w.int(due.clone().count() as i32);
        due.for_each(|timed| timed.event.write(w));
    }
}
