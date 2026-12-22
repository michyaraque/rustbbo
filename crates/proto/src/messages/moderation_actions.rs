use super::Outgoing;
use crate::wire::Writer;

pub const NO_TOPIC: i32 = -999;
const NO_ISSUE: i32 = -1;
const GUEST_ROOM: i32 = 0;

macro_rules! id_request {
    ($($ty:ident),* $(,)?) => {$(
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub struct $ty(pub i32);

        impl Outgoing for $ty {
            const NAME: &'static str = stringify!($ty);
            fn write(&self, w: &mut Writer) {
                w.int(self.0);
            }
        }
    )*};
}

id_request!(GetModeratorUserInfo, GetModeratorRoomInfo, GetUserChatlog, GetCfhChatlog, GetRoomVisits);

fn write_ids(w: &mut Writer, ids: &[i32]) {
    w.int(ids.len() as i32);
    for &id in ids {
        w.int(id);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetRoomChatlog(pub i32);

impl Outgoing for GetRoomChatlog {
    const NAME: &'static str = "GetRoomChatlog";
    fn write(&self, w: &mut Writer) {
        w.int(GUEST_ROOM).int(self.0);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickIssues<'a> {
    pub issues: &'a [i32],
    pub retry_enabled: bool,
    pub retry_count: i32,
    pub reason: &'a str,
}

impl Outgoing for PickIssues<'_> {
    const NAME: &'static str = "PickIssues";
    fn write(&self, w: &mut Writer) {
        write_ids(w, self.issues);
        w.bool(self.retry_enabled).int(self.retry_count).str(self.reason);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseIssues<'a>(pub &'a [i32]);

impl Outgoing for ReleaseIssues<'_> {
    const NAME: &'static str = "ReleaseIssues";
    fn write(&self, w: &mut Writer) {
        write_ids(w, self.0);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolution {
    Useless,
    Resolved,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloseIssues<'a> {
    pub issues: &'a [i32],
    pub resolution: Resolution,
}

impl Outgoing for CloseIssues<'_> {
    const NAME: &'static str = "CloseIssues";
    fn write(&self, w: &mut Writer) {
        w.int(match self.resolution {
            Resolution::Useless => 1,
            Resolution::Resolved => 3,
        });
        write_ids(w, self.issues);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloseIssueDefaultAction<'a> {
    pub issue_id: i32,
    pub others: &'a [i32],
    pub topic_id: i32,
}

impl Outgoing for CloseIssueDefaultAction<'_> {
    const NAME: &'static str = "CloseIssueDefaultAction";
    fn write(&self, w: &mut Writer) {
        w.int(self.issue_id);
        write_ids(w, self.others);
        w.int(self.topic_id);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SanctionSubject {
    Issue(i32),
    Account(i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModToolSanction {
    pub subject: SanctionSubject,
    pub topic_id: i32,
}

impl Outgoing for ModToolSanction {
    const NAME: &'static str = "ModToolSanction";
    fn write(&self, w: &mut Writer) {
        let (issue, account) = match self.subject {
            SanctionSubject::Issue(id) => (id, -1),
            SanctionSubject::Account(id) => (-1, id),
        };
        w.int(issue).int(account).int(self.topic_id);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModToolPreferences {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Outgoing for ModToolPreferences {
    const NAME: &'static str = "ModToolPreferences";
    fn write(&self, w: &mut Writer) {
        w.int(self.x).int(self.y).int(self.width).int(self.height);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sanctioned<'a> {
    pub user_id: i32,
    pub message: &'a str,
    pub topic_id: i32,
    pub issue_id: Option<i32>,
}

impl Sanctioned<'_> {
    fn write_always(&self, w: &mut Writer) {
        w.int(self.user_id).str(self.message).int(self.topic_id).int(self.issue_id.unwrap_or(NO_ISSUE));
    }

    fn write_known_issue(&self, w: &mut Writer) {
        if let Some(issue) = self.issue_id {
            w.int(issue);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DefaultSanction<'a> {
    pub user_id: i32,
    pub topic_id: i32,
    pub message: &'a str,
    pub issue_id: Option<i32>,
}

impl Outgoing for DefaultSanction<'_> {
    const NAME: &'static str = "DefaultSanction";
    fn write(&self, w: &mut Writer) {
        w.int(self.user_id).int(self.topic_id).str(self.message).int(self.issue_id.unwrap_or(NO_ISSUE));
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModAlert<'a>(pub Sanctioned<'a>);

impl Outgoing for ModAlert<'_> {
    const NAME: &'static str = "ModAlert";
    fn write(&self, w: &mut Writer) {
        self.0.write_always(w);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModKick<'a>(pub Sanctioned<'a>);

impl Outgoing for ModKick<'_> {
    const NAME: &'static str = "ModKick";
    fn write(&self, w: &mut Writer) {
        self.0.write_always(w);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModMute<'a>(pub Sanctioned<'a>);

impl Outgoing for ModMute<'_> {
    const NAME: &'static str = "ModMute";
    fn write(&self, w: &mut Writer) {
        w.int(self.0.user_id).str(self.0.message).int(self.0.topic_id);
        self.0.write_known_issue(w);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BanScope {
    Account,
    AvatarOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModBan<'a> {
    pub sanctioned: Sanctioned<'a>,
    pub sanction_type: i32,
    pub scope: BanScope,
}

impl Outgoing for ModBan<'_> {
    const NAME: &'static str = "ModBan";
    fn write(&self, w: &mut Writer) {
        let user = &self.sanctioned;
        w.int(user.user_id).str(user.message).int(user.topic_id).int(self.sanction_type).bool(self.scope == BanScope::AvatarOnly);
        user.write_known_issue(w);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModTradingLock<'a> {
    pub sanctioned: Sanctioned<'a>,
    pub minutes: i32,
}

impl Outgoing for ModTradingLock<'_> {
    const NAME: &'static str = "ModTradingLock";
    fn write(&self, w: &mut Writer) {
        let user = &self.sanctioned;
        w.int(user.user_id).str(user.message).int(self.minutes).int(user.topic_id);
        user.write_known_issue(w);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModMessage<'a>(pub Sanctioned<'a>);

impl Outgoing for ModMessage<'_> {
    const NAME: &'static str = "ModMessage";
    fn write(&self, w: &mut Writer) {
        w.int(self.0.user_id).str(self.0.message).str("").str("").int(self.0.topic_id);
        self.0.write_known_issue(w);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoomAction {
    Alert,
    Kick,
    Message,
    MessageAndSoftKick,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModeratorAction<'a> {
    pub action: RoomAction,
    pub message: &'a str,
}

impl Outgoing for ModeratorAction<'_> {
    const NAME: &'static str = "ModeratorAction";
    fn write(&self, w: &mut Writer) {
        w.int(match self.action {
            RoomAction::Alert => 0,
            RoomAction::Kick => 1,
            RoomAction::Message => 3,
            RoomAction::MessageAndSoftKick => 4,
        });
        w.str(self.message).str("");
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModerateRoom {
    pub room_id: i32,
    pub lock: bool,
    pub rename: bool,
    pub kick: bool,
}

impl Outgoing for ModerateRoom {
    const NAME: &'static str = "ModerateRoom";
    fn write(&self, w: &mut Writer) {
        w.int(self.room_id).int(self.lock.into()).int(self.rename.into()).int(self.kick.into());
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerUsersClassification<'a>(pub &'a str);

impl Outgoing for PeerUsersClassification<'_> {
    const NAME: &'static str = "PeerUsersClassification";
    fn write(&self, w: &mut Writer) {
        w.str(self.0);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomUsersClassification<'a>(pub &'a str);

impl Outgoing for RoomUsersClassification<'_> {
    const NAME: &'static str = "RoomUsersClassification";
    fn write(&self, w: &mut Writer) {
        w.str(self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::Reader;

    fn body(message: &impl Outgoing) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        message.write(&mut w);
        w.finish();
        out.split_off(6)
    }

    fn ints(message: &impl Outgoing) -> Vec<i32> {
        let bytes = body(message);
        let mut r = Reader::new(&bytes);
        std::iter::from_fn(|| (r.remaining() > 0).then(|| r.int().unwrap())).collect()
    }

    #[test]
    fn issue_lists_are_counted() {
        assert_eq!(ints(&ReleaseIssues(&[4, 5])), [2, 4, 5]);
        assert_eq!(ints(&CloseIssues { issues: &[4], resolution: Resolution::Resolved }), [3, 1, 4]);
        assert_eq!(ints(&CloseIssueDefaultAction { issue_id: 7, others: &[8], topic_id: 2 }), [7, 1, 8, 2]);
    }

    #[test]
    fn a_sanction_is_asked_for_an_issue_or_an_account() {
        assert_eq!(ints(&ModToolSanction { subject: SanctionSubject::Issue(3), topic_id: 9 }), [3, -1, 9]);
        assert_eq!(ints(&ModToolSanction { subject: SanctionSubject::Account(3), topic_id: 9 }), [-1, 3, 9]);
    }

    #[test]
    fn only_some_actions_leave_out_a_missing_issue() {
        let user = Sanctioned { user_id: 6, message: "", topic_id: 1, issue_id: None };
        let lengths = |issue_id| {
            let user = Sanctioned { issue_id, ..user };
            [
                body(&ModAlert(user)).len(),
                body(&ModKick(user)).len(),
                body(&ModMute(user)).len(),
                body(&ModTradingLock { sanctioned: user, minutes: 60 }).len(),
                body(&ModMessage(user)).len(),
                body(&ModBan { sanctioned: user, sanction_type: 3, scope: BanScope::AvatarOnly }).len(),
            ]
        };
        assert_eq!(lengths(None), [14, 14, 10, 14, 14, 15]);
        assert_eq!(lengths(Some(5)), [14, 14, 14, 18, 18, 19]);
    }

    #[test]
    fn room_moderation_sends_its_checks_as_numbers() {
        assert_eq!(ints(&ModerateRoom { room_id: 2, lock: true, rename: false, kick: true }), [2, 1, 0, 1]);
        assert_eq!(ints(&GetRoomChatlog(2)), [0, 2]);
    }
}
