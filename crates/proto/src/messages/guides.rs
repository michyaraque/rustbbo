use crate::messages::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuideTicket {
    NewUserTour,
    Instructions,
    UserTour,
    BullyReport,
    Other(i32),
}

impl GuideTicket {
    pub fn from_wire(id: i32) -> Self {
        match id {
            0 => Self::NewUserTour,
            1 => Self::Instructions,
            2 => Self::UserTour,
            3 => Self::BullyReport,
            other => Self::Other(other),
        }
    }

    pub fn wire(self) -> i32 {
        match self {
            Self::NewUserTour => 0,
            Self::Instructions => 1,
            Self::UserTour => 2,
            Self::BullyReport => 3,
            Self::Other(id) => id,
        }
    }

    pub fn is_tour(self) -> bool {
        matches!(self, Self::NewUserTour | Self::UserTour)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GuideQueues {
    pub tours: bool,
    pub help: bool,
    pub reviews: bool,
}

impl GuideQueues {
    pub fn is_empty(self) -> bool {
        self == Self::default()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuideSessionOnDutyUpdate {
    pub on_duty: bool,
    pub queues: GuideQueues,
}

impl Outgoing for GuideSessionOnDutyUpdate {
    const NAME: &'static str = "GuideSessionOnDutyUpdate";
    fn write(&self, w: &mut Writer) {
        w.bool(self.on_duty).bool(self.queues.tours).bool(self.queues.help).bool(self.queues.reviews);
    }
}

impl GuideSessionOnDutyUpdate {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { on_duty: r.bool()?, queues: GuideQueues { tours: r.bool()?, help: r.bool()?, reviews: r.bool()? } })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuideSessionCreate {
    pub ticket: GuideTicket,
    pub description: String,
}

impl Outgoing for GuideSessionCreate {
    const NAME: &'static str = "GuideSessionCreate";
    fn write(&self, w: &mut Writer) {
        w.int(self.ticket.wire()).str(&self.description);
    }
}

impl GuideSessionCreate {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { ticket: GuideTicket::from_wire(r.int()?), description: r.string()? })
    }
}

macro_rules! empty_message {
    ($($ty:ident),* $(,)?) => {$(
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub struct $ty;

        impl Outgoing for $ty {
            const NAME: &'static str = stringify!($ty);
            fn write(&self, _: &mut Writer) {}
        }
    )*};
}

macro_rules! flag_message {
    ($($ty:ident),* $(,)?) => {$(
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub struct $ty(pub bool);

        impl Outgoing for $ty {
            const NAME: &'static str = stringify!($ty);
            fn write(&self, w: &mut Writer) {
                w.bool(self.0);
            }
        }
    )*};
}

macro_rules! text_message {
    ($($ty:ident),* $(,)?) => {$(
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct $ty(pub String);

        impl Outgoing for $ty {
            const NAME: &'static str = stringify!($ty);
            fn write(&self, w: &mut Writer) {
                w.str(&self.0);
            }
        }
    )*};
}

empty_message!(
    GuideSessionGetRequesterRoom,
    GuideSessionInviteRequester,
    GuideSessionRequesterCancels,
    GuideSessionResolved,
    ChatReviewGuideDetached,
    GetPendingCallsForHelp,
    DeletePendingCallsForHelp,
);
flag_message!(GuideSessionFeedback, GuideSessionGuideDecides, GuideSessionIsTyping, ChatReviewGuideDecidesOnOffer);
text_message!(GuideSessionMessage, GuideSessionReport);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuideOnDutyStatus {
    pub on_duty: bool,
    pub guides: i32,
    pub helpers: i32,
    pub guardians: i32,
}

impl GuideOnDutyStatus {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { on_duty: r.bool()?, guides: r.int()?, helpers: r.int()?, guardians: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.bool(self.on_duty).int(self.guides).int(self.helpers).int(self.guardians);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuideSessionAttached {
    pub as_guide: bool,
    pub ticket: GuideTicket,
    pub description: String,
    pub wait_seconds: i32,
}

impl GuideSessionAttached {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { as_guide: r.bool()?, ticket: GuideTicket::from_wire(r.int()?), description: r.string()?, wait_seconds: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.bool(self.as_guide).int(self.ticket.wire()).str(&self.description).int(self.wait_seconds);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GuideParty {
    pub id: i32,
    pub name: String,
    pub figure: String,
}

impl GuideParty {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { id: r.int()?, name: r.string()?, figure: r.string()? })
    }

    fn write(&self, w: &mut Writer) {
        w.int(self.id).str(&self.name).str(&self.figure);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuideSessionStarted {
    pub requester: GuideParty,
    pub guide: GuideParty,
}

impl GuideSessionStarted {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { requester: GuideParty::parse(r)?, guide: GuideParty::parse(r)? })
    }

    pub fn write(&self, w: &mut Writer) {
        self.requester.write(w);
        self.guide.write(w);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuideSessionEnd {
    Disconnected,
    ClosedByUser,
    ClosedByGuide,
}

impl GuideSessionEnd {
    pub fn from_wire(reason: i32) -> Self {
        match reason {
            0 => Self::Disconnected,
            1 => Self::ClosedByUser,
            _ => Self::ClosedByGuide,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuideSessionError {
    Rejected,
    NotEnoughHelpers,
    Generic,
}

impl GuideSessionError {
    pub fn from_wire(code: i32) -> Self {
        match code {
            1 => Self::Rejected,
            2 | 3 => Self::NotEnoughHelpers,
            _ => Self::Generic,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuideChatLine {
    pub text: String,
    pub sender_id: i32,
}

impl GuideChatLine {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { text: r.string()?, sender_id: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.str(&self.text).int(self.sender_id);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuideRoomInvitation {
    pub room_id: i32,
    pub room_name: String,
}

impl GuideRoomInvitation {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { room_id: r.int()?, room_name: r.string()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.room_id).str(&self.room_name);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingGuideTicket {
    pub ticket: GuideTicket,
    pub seconds_ago: i32,
    pub is_guide: bool,
    pub party_name: String,
    pub party_figure: String,
    pub description: String,
    pub room_name: String,
}

impl PendingGuideTicket {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        let mut pending = Self {
            ticket: GuideTicket::from_wire(r.int()?),
            seconds_ago: r.int()?,
            is_guide: r.bool()?,
            party_name: String::new(),
            party_figure: String::new(),
            description: String::new(),
            room_name: String::new(),
        };
        let has_party = match pending.ticket {
            GuideTicket::BullyReport => !pending.is_guide,
            GuideTicket::Other(_) => false,
            _ => true,
        };
        if has_party {
            pending.party_name = r.string()?;
            pending.party_figure = r.string()?;
        }
        match pending.ticket {
            GuideTicket::BullyReport if has_party => pending.room_name = r.string()?,
            GuideTicket::Instructions => pending.description = r.string()?,
            _ => {}
        }
        Ok(pending)
    }

    fn write(&self, w: &mut Writer) {
        w.int(self.ticket.wire()).int(self.seconds_ago).bool(self.is_guide);
        match self.ticket {
            GuideTicket::NewUserTour | GuideTicket::UserTour => w.str(&self.party_name).str(&self.party_figure),
            GuideTicket::BullyReport if !self.is_guide => w.str(&self.party_name).str(&self.party_figure).str(&self.room_name),
            GuideTicket::Instructions => w.str(&self.party_name).str(&self.party_figure).str(&self.description),
            _ => w,
        };
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuideReportingStatus {
    Allowed,
    Pending(PendingGuideTicket),
    Refused(&'static str),
}

const STATUS_PENDING: i32 = 1;

impl GuideReportingStatus {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(match r.int()? {
            0 => Self::Allowed,
            STATUS_PENDING => Self::Pending(PendingGuideTicket::parse(r)?),
            2 => Self::Refused("blocked"),
            3 => Self::Refused("tooquick"),
            _ => Self::Refused(""),
        })
    }

    pub fn write_pending(pending: &PendingGuideTicket, w: &mut Writer) {
        w.int(STATUS_PENDING);
        pending.write(w);
    }
}

pub fn parse_pending_calls(r: &mut Reader) -> WireResult<Vec<String>> {
    (0..r.int()?.max(0))
        .map(|_| {
            let (_id, _time) = (r.str()?, r.str()?);
            r.string()
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewVote {
    Fine,
    Bad,
    VeryBad,
}

impl ReviewVote {
    pub fn wire(self) -> i32 {
        match self {
            Self::Fine => 0,
            Self::Bad => 1,
            Self::VeryBad => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChatReviewGuideVote(pub ReviewVote);

impl Outgoing for ChatReviewGuideVote {
    const NAME: &'static str = "ChatReviewGuideVote";
    fn write(&self, w: &mut Writer) {
        w.int(self.0.wire());
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoteStatus {
    Waiting,
    Fine,
    Bad,
    VeryBad,
    NoVote,
    Searching,
}

impl VoteStatus {
    pub fn from_wire(status: i32) -> Option<Self> {
        Some(match status {
            0 => Self::Waiting,
            1 => Self::Fine,
            2 => Self::Bad,
            3 => Self::VeryBad,
            4 => Self::NoVote,
            5 => Self::Searching,
            _ => return None,
        })
    }

    pub fn of_vote(vote: i32) -> Self {
        match vote {
            0 => Self::Fine,
            1 => Self::Bad,
            2 => Self::VeryBad,
            -1 => Self::NoVote,
            _ => Self::Waiting,
        }
    }
}

impl From<ReviewVote> for VoteStatus {
    fn from(vote: ReviewVote) -> Self {
        Self::of_vote(vote.wire())
    }
}

pub fn parse_voting_status(r: &mut Reader) -> WireResult<Vec<VoteStatus>> {
    let count = r.int()?.max(0);
    let mut statuses = Vec::with_capacity((count as usize).min(r.remaining() / 4));
    for _ in 0..count {
        statuses.extend(VoteStatus::from_wire(r.int()?));
    }
    Ok(statuses)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatReviewSession {
    pub voting_seconds: i32,
    pub record: String,
}

impl ChatReviewSession {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { voting_seconds: r.int()?, record: r.string()? })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatReviewResults {
    pub winning: VoteStatus,
    pub own: VoteStatus,
    pub votes: Vec<VoteStatus>,
}

impl ChatReviewResults {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { winning: VoteStatus::of_vote(r.int()?), own: VoteStatus::of_vote(r.int()?), votes: parse_voting_status(r)? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut buf = Vec::new();
        let mut w = Writer::begin(&mut buf, 1);
        f(&mut w);
        w.finish();
        buf[6..].to_vec()
    }

    #[test]
    fn session_messages_survive_a_round_trip() {
        let attached = GuideSessionAttached {
            as_guide: true,
            ticket: GuideTicket::Instructions,
            description: "how do I trade".into(),
            wait_seconds: 40,
        };
        assert_eq!(GuideSessionAttached::parse(&mut Reader::new(&body(|w| attached.write(w)))).unwrap(), attached);
        let party = |id: i32, name: &str| GuideParty { id, name: name.into(), figure: "hd-180-1".into() };
        let started = GuideSessionStarted { requester: party(4, "Asker"), guide: party(9, "Helper") };
        assert_eq!(GuideSessionStarted::parse(&mut Reader::new(&body(|w| started.write(w)))).unwrap(), started);
        let status = GuideOnDutyStatus { on_duty: true, guides: 1, helpers: 2, guardians: 3 };
        assert_eq!(GuideOnDutyStatus::parse(&mut Reader::new(&body(|w| status.write(w)))).unwrap(), status);
        let create = GuideSessionCreate { ticket: GuideTicket::UserTour, description: "show me around".into() };
        assert_eq!(GuideSessionCreate::parse(&mut Reader::new(&body(|w| create.write(w)))).unwrap(), create);
    }

    #[test]
    fn duty_updates_write_tours_before_help_and_reviews() {
        let update = GuideSessionOnDutyUpdate { on_duty: true, queues: GuideQueues { tours: false, help: true, reviews: false } };
        assert_eq!(body(|w| update.write(w)), [1, 0, 1, 0]);
    }

    #[test]
    fn pending_tickets_read_only_the_fields_of_their_kind() {
        let ticket = |ticket: GuideTicket, is_guide: bool| PendingGuideTicket {
            ticket,
            seconds_ago: 90,
            is_guide,
            party_name: String::new(),
            party_figure: String::new(),
            description: String::new(),
            room_name: String::new(),
        };
        let bully = PendingGuideTicket {
            party_name: "Rude".into(),
            party_figure: "hd-1".into(),
            room_name: "Plaza".into(),
            ..ticket(GuideTicket::BullyReport, false)
        };
        let question =
            PendingGuideTicket { party_name: "Kind".into(), description: "help me".into(), ..ticket(GuideTicket::Instructions, false) };
        for pending in [bully, question, ticket(GuideTicket::BullyReport, true), ticket(GuideTicket::UserTour, false)] {
            let bytes = body(|w| GuideReportingStatus::write_pending(&pending, w));
            let mut r = Reader::new(&bytes);
            assert_eq!(GuideReportingStatus::parse(&mut r).unwrap(), GuideReportingStatus::Pending(pending));
            assert_eq!(r.remaining(), 0);
        }
        assert_eq!(
            GuideReportingStatus::parse(&mut Reader::new(&body(|w| {
                w.int(3);
            })))
            .unwrap(),
            GuideReportingStatus::Refused("tooquick")
        );
    }

    #[test]
    fn votes_map_to_the_status_shown() {
        let bytes = body(|w| {
            w.int(1).int(-1).int(3).int(1).int(4).int(5);
        });
        let results = ChatReviewResults::parse(&mut Reader::new(&bytes)).unwrap();
        assert_eq!((results.winning, results.own), (VoteStatus::Bad, VoteStatus::NoVote));
        assert_eq!(results.votes, [VoteStatus::Fine, VoteStatus::NoVote, VoteStatus::Searching]);
        assert_eq!(VoteStatus::from(ReviewVote::VeryBad), VoteStatus::VeryBad);
    }

    #[test]
    fn pending_calls_keep_only_their_messages() {
        let bytes = body(|w| {
            w.int(2).str("1").str("now").str("first").str("2").str("now").str("second");
        });
        assert_eq!(parse_pending_calls(&mut Reader::new(&bytes)).unwrap(), ["first", "second"]);
    }
}
