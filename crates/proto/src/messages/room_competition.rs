use crate::messages::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VotingResult {
    Allowed,
    PerkMissing,
    BadgeMissing,
    Other(i32),
}

impl VotingResult {
    fn from_wire(code: i32) -> Self {
        match code {
            0 => Self::Allowed,
            1 => Self::PerkMissing,
            2 => Self::BadgeMissing,
            other => Self::Other(other),
        }
    }

    pub fn code(self) -> i32 {
        match self {
            Self::Allowed => 0,
            Self::PerkMissing => 1,
            Self::BadgeMissing => 2,
            Self::Other(code) => code,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompetitionVotingInfo {
    pub goal_id: i32,
    pub goal_code: String,
    pub result: VotingResult,
    pub votes_left: i32,
}

impl CompetitionVotingInfo {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { goal_id: r.int()?, goal_code: r.string()?, result: VotingResult::from_wire(r.int()?), votes_left: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.goal_id).str(&self.goal_code).int(self.result.code()).int(self.votes_left);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryResult {
    Submitted,
    AskForSubmit,
    AskForConfirm,
    PrerequisitesNotMet,
    DoorNotOpen,
    RoomTooOld,
    AskForAcceptRules,
    Other(i32),
}

impl EntryResult {
    fn from_wire(code: i32) -> Self {
        match code {
            0 => Self::Submitted,
            1 => Self::AskForSubmit,
            2 => Self::AskForConfirm,
            3 => Self::PrerequisitesNotMet,
            4 => Self::DoorNotOpen,
            5 => Self::RoomTooOld,
            6 => Self::AskForAcceptRules,
            other => Self::Other(other),
        }
    }

    pub fn code(self) -> i32 {
        match self {
            Self::Submitted => 0,
            Self::AskForSubmit => 1,
            Self::AskForConfirm => 2,
            Self::PrerequisitesNotMet => 3,
            Self::DoorNotOpen => 4,
            Self::RoomTooOld => 5,
            Self::AskForAcceptRules => 6,
            Self::Other(code) => code,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompetitionEntrySubmitResult {
    pub goal_id: i32,
    pub goal_code: String,
    pub result: EntryResult,
    pub required_furnis: Vec<String>,
    pub missing_furnis: Vec<String>,
}

fn parse_classes(r: &mut Reader) -> WireResult<Vec<String>> {
    (0..r.int()?.max(0)).map(|_| r.string()).collect()
}

impl CompetitionEntrySubmitResult {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            goal_id: r.int()?,
            goal_code: r.string()?,
            result: EntryResult::from_wire(r.int()?),
            required_furnis: parse_classes(r)?,
            missing_furnis: parse_classes(r)?,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.goal_id).str(&self.goal_code).int(self.result.code());
        for classes in [&self.required_furnis, &self.missing_furnis] {
            w.int(classes.len() as i32);
            for class in classes {
                w.str(class);
            }
        }
    }

    pub fn is_missing(&self, class: &str) -> bool {
        self.missing_furnis.iter().any(|missing| missing == class)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomCompetitionInit;

impl Outgoing for RoomCompetitionInit {
    const NAME: &'static str = "RoomCompetitionInit";

    fn write(&self, _: &mut Writer) {}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmLevel {
    NotAccepted,
    NotSubmitted,
    NotConfirmed,
    Commit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubmitRoomToCompetition {
    pub goal_code: String,
    pub level: ConfirmLevel,
}

impl Outgoing for SubmitRoomToCompetition {
    const NAME: &'static str = "SubmitRoomToCompetition";

    fn write(&self, w: &mut Writer) {
        let level = match self.level {
            ConfirmLevel::NotAccepted => 0,
            ConfirmLevel::NotSubmitted => 1,
            ConfirmLevel::NotConfirmed => 2,
            ConfirmLevel::Commit => 3,
        };
        w.str(&self.goal_code).int(level);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoteForRoom(pub String);

impl Outgoing for VoteForRoom {
    const NAME: &'static str = "VoteForRoom";

    fn write(&self, w: &mut Writer) {
        w.str(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        f(&mut w);
        w.finish();
        out[6..].to_vec()
    }

    #[test]
    fn voting_info_round_trips_with_every_result() {
        for code in 0..4 {
            let info =
                CompetitionVotingInfo { goal_id: 3, goal_code: "garden".into(), result: VotingResult::from_wire(code), votes_left: 2 };
            assert_eq!(info.result.code(), code);
            assert_eq!(CompetitionVotingInfo::parse(&mut Reader::new(&body(|w| info.write(w)))).unwrap(), info);
        }
    }

    #[test]
    fn the_submit_result_knows_which_furni_are_missing() {
        let result = CompetitionEntrySubmitResult {
            goal_id: 3,
            goal_code: "garden".into(),
            result: EntryResult::PrerequisitesNotMet,
            required_furnis: vec!["chair*2".into(), "lamp".into()],
            missing_furnis: vec!["lamp".into()],
        };
        let parsed = CompetitionEntrySubmitResult::parse(&mut Reader::new(&body(|w| result.write(w)))).unwrap();
        assert_eq!(parsed, result);
        assert_eq!((parsed.is_missing("chair*2"), parsed.is_missing("lamp")), (false, true));
        assert!((0..9).all(|code| EntryResult::from_wire(code).code() == code));
    }

    #[test]
    fn the_confirm_level_travels_as_a_number() {
        let submit = SubmitRoomToCompetition { goal_code: "garden".into(), level: ConfirmLevel::Commit };
        assert_eq!(
            body(|w| submit.write(w)),
            body(|w| {
                w.str("garden").int(3);
            })
        );
    }
}
