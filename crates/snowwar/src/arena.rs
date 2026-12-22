use crate::event::Effect;
use crate::ghost::GhostMode;
use crate::location::Location;
use crate::stage::{HumanRef, ObjectRef, OwnPlayer, Stage};
use proto::messages::games::{GameEvent, GameMode, GameObject, SnowmanOutcome, TimedEvent, Trajectory};

pub const PULSE_MILLISECONDS: f64 = 50.0;
pub const SUBTURNS_PER_TURN: i32 = 3;

#[derive(Debug, Clone)]
enum Action {
    Leave(HumanRef),
    Move(HumanRef, Location),
    ThrowAtHuman(HumanRef, HumanRef),
    ThrowAt(HumanRef, Location),
    MakeSnowball(HumanRef),
    CreateSnowball { snowball: i32, human: HumanRef, target: Location, trajectory: Trajectory },
    FillMachine(ObjectRef),
    GiveSnowball(HumanRef, ObjectRef),
    StartWave { snowman: ObjectRef, wave: i32, enemies: i32 },
    FinishSnowman(ObjectRef, SnowmanOutcome),
    Resolve(GameEvent),
}

#[derive(Debug, Clone)]
struct Scheduled {
    turn: i32,
    subturn: i32,
    action: Action,
}

#[derive(Debug, Clone)]
pub struct Arena {
    pub(crate) stage: Stage,
    queue: Vec<Scheduled>,
    turn: i32,
    subturn: i32,
    skips_stage: bool,
    checksum: Option<(i32, i64)>,
    ghosted: Option<i32>,
}

impl Arena {
    pub fn new(stage: Stage) -> Self {
        Self { stage, queue: Vec::new(), turn: 0, subturn: 0, skips_stage: false, checksum: None, ghosted: None }
    }

    pub fn load(&mut self, objects: Vec<GameObject>) {
        self.stage.load(objects, OwnPlayer { user_id: 0, ghost_mode: GhostMode::Disabled });
    }

    pub fn stage(&self) -> &Stage {
        &self.stage
    }

    pub fn turn(&self) -> i32 {
        self.turn
    }

    pub fn subturn(&self) -> i32 {
        self.subturn
    }

    pub fn checksum(&self, turn: i32) -> Option<i64> {
        self.checksum.filter(|(computed, _)| *computed == turn).map(|(_, checksum)| checksum)
    }

    pub fn drain_effects(&mut self) -> std::vec::Drain<'_, Effect> {
        self.stage.drain_effects()
    }

    pub(crate) fn mirror_to_ghost(&mut self, human: Option<i32>) {
        self.ghosted = human;
    }

    pub fn schedule(&mut self, turn: i32, event: TimedEvent) {
        let subturn = event.subturn;
        if self.stage.mode == GameMode::Cooperative || matches!(event.event, GameEvent::CreateBot(_)) {
            self.queue.push(Scheduled { turn, subturn, action: Action::Resolve(event.event) });
            return;
        }
        let actions = resolve(&self.stage, self.ghosted, &event.event);
        self.queue.extend(actions.into_iter().flatten().map(|action| Scheduled { turn, subturn, action }));
    }

    pub(crate) fn schedule_ghost_move(&mut self, ghost: HumanRef, target: Location) {
        self.queue.push(Scheduled { turn: self.turn, subturn: self.subturn, action: Action::Move(ghost, target) });
    }

    pub(crate) fn seek(&mut self, turn: i32, checksum: i32) {
        self.turn = turn;
        self.subturn = 0;
        self.checksum = Some((turn, checksum.into()));
        self.queue.clear();
        self.skips_stage = true;
    }

    pub fn pulse(&mut self) {
        let (turn, subturn) = (self.turn, self.subturn);
        for due in self.queue.extract_if(.., |scheduled| scheduled.turn == turn && scheduled.subturn == subturn) {
            apply(&mut self.stage, self.ghosted, due.action);
        }
        if !self.skips_stage {
            self.stage.subturn();
        }
        self.subturn += 1;
        if self.subturn >= SUBTURNS_PER_TURN {
            self.checksum = Some((turn, self.stage.checksum(turn)));
            self.queue.retain(|scheduled| scheduled.turn > turn);
            self.turn += 1;
            self.subturn = 0;
            self.skips_stage = false;
        }
    }
}

fn resolve(stage: &Stage, ghosted: Option<i32>, event: &GameEvent) -> [Option<Action>; 2] {
    let ghost = |human: i32| {
        let ghost = stage.human(human).filter(|_| ghosted == Some(human))?.ghost_id();
        stage.find_human(ghost)
    };
    let at = |x: i32, y: i32| Location::flat(x, y);
    let single = |action: Option<Action>| [action, None];
    match *event {
        GameEvent::HumanLeft { human } => single(stage.find_human(human).map(Action::Leave)),
        GameEvent::MoveTarget { human, x, y } => single(stage.find_human(human).map(|human| Action::Move(human, at(x, y)))),
        GameEvent::ThrowAtHuman { human, target, .. } => {
            let throw = |human: Option<HumanRef>| Some(Action::ThrowAtHuman(human?, stage.find_human(target)?));
            [throw(stage.find_human(human)), throw(ghost(human))]
        }
        GameEvent::ThrowAtPosition { human, x, y, .. } => {
            [stage.find_human(human), ghost(human)].map(|human| Some(Action::ThrowAt(human?, at(x, y))))
        }
        GameEvent::MakeSnowball { human } => [stage.find_human(human), ghost(human)].map(|human| human.map(Action::MakeSnowball)),
        GameEvent::CreateSnowball { snowball, human, x, y, trajectory } => {
            single(stage.find_human(human).map(|human| Action::CreateSnowball { snowball, human, target: at(x, y), trajectory }))
        }
        GameEvent::MachineCreatesSnowball { machine } => single(stage.find(machine).map(Action::FillMachine)),
        GameEvent::TakeFromMachine { human, machine } => {
            single(stage.find_human(human).zip(stage.find(machine)).map(|(human, giver)| Action::GiveSnowball(human, giver)))
        }
        GameEvent::SnowmanWave { snowman, wave, enemies } => {
            single(stage.find(snowman).map(|snowman| Action::StartWave { snowman, wave, enemies }))
        }
        GameEvent::SnowmanFinish { snowman, outcome } => single(stage.find(snowman).map(|snowman| Action::FinishSnowman(snowman, outcome))),
        GameEvent::CreateBot(_) => [None, None],
    }
}

fn apply(stage: &mut Stage, ghosted: Option<i32>, action: Action) {
    match action {
        Action::Leave(human) => stage.remove(human),
        Action::Move(human, target) => stage.change_move_target(human, target),
        Action::ThrowAtHuman(human, target) => stage.throw(human, stage.human_at(target).location),
        Action::ThrowAt(human, target) => stage.throw(human, target),
        Action::MakeSnowball(human) => stage.human_at_mut(human).start_making_snowball(),
        Action::CreateSnowball { snowball, human, target, trajectory } => stage.create_snowball(snowball, human, target, trajectory),
        Action::FillMachine(machine) => stage.fill_machine(machine),
        Action::GiveSnowball(human, giver) => stage.give_snowball(human, giver),
        Action::StartWave { snowman, wave, enemies } => stage.start_wave(snowman, wave, enemies),
        Action::FinishSnowman(snowman, outcome) => stage.finish_snowman(snowman, outcome),
        Action::Resolve(GameEvent::CreateBot(human)) => stage.join(*human),
        Action::Resolve(event) => {
            for action in resolve(stage, ghosted, &event).into_iter().flatten() {
                apply(stage, ghosted, action);
            }
        }
    }
}
