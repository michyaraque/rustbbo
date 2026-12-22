use crate::messages::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GroupSummary {
    pub group_id: i32,
    pub name: String,
    pub description: String,
    pub badge_code: String,
    pub members: i32,
    pub role: i32,
    pub home_room_id: i32,
}

impl GroupSummary {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            group_id: r.int()?,
            name: r.string()?,
            description: r.string()?,
            badge_code: r.string()?,
            members: r.int()?,
            role: r.int()?,
            home_room_id: r.int()?,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.group_id).str(&self.name).str(&self.description).str(&self.badge_code);
        w.int(self.members).int(self.role).int(self.home_room_id);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GroupSection {
    All,
    Owned,
    Administrated,
    Invitations,
    #[default]
    Trending,
    New,
}

impl GroupSection {
    pub const ALL: [Self; 6] = [Self::All, Self::Owned, Self::Administrated, Self::Invitations, Self::Trending, Self::New];

    pub fn from_wire(value: i32) -> Option<Self> {
        Self::ALL.into_iter().find(|section| section.to_wire() == value)
    }

    pub fn to_wire(self) -> i32 {
        match self {
            Self::All => 0,
            Self::Owned => 1,
            Self::Administrated => 2,
            Self::Invitations => 3,
            Self::Trending => 4,
            Self::New => 5,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupInviter {
    pub user_id: i32,
    pub name: String,
}

impl GroupInviter {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { user_id: r.int()?, name: r.string()? })
    }

    fn write(&self, w: &mut Writer) {
        w.int(self.user_id).str(&self.name);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListedGroupDetail {
    Plain,
    Invitation { invitation_id: i32, inviter: GroupInviter },
    Trending { score: i32 },
    Created { date: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedGroup {
    pub group: GroupSummary,
    pub detail: ListedGroupDetail,
}

impl ListedGroup {
    fn parse(r: &mut Reader, section: Option<GroupSection>) -> WireResult<Self> {
        let group = GroupSummary::parse(r)?;
        let detail = match section {
            Some(GroupSection::Invitations) => ListedGroupDetail::Invitation { invitation_id: r.int()?, inviter: GroupInviter::parse(r)? },
            Some(GroupSection::Trending) => ListedGroupDetail::Trending { score: r.int()? },
            Some(GroupSection::New) => ListedGroupDetail::Created { date: r.string()? },
            _ => ListedGroupDetail::Plain,
        };
        Ok(Self { group, detail })
    }

    fn write(&self, w: &mut Writer) {
        self.group.write(w);
        match &self.detail {
            ListedGroupDetail::Plain => {}
            ListedGroupDetail::Invitation { invitation_id, inviter } => {
                w.int(*invitation_id);
                inviter.write(w);
            }
            ListedGroupDetail::Trending { score } => {
                w.int(*score);
            }
            ListedGroupDetail::Created { date } => {
                w.str(date);
            }
        }
    }

    pub fn invitation_id(&self) -> Option<i32> {
        match self.detail {
            ListedGroupDetail::Invitation { invitation_id, .. } if invitation_id != 0 => Some(invitation_id),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupSearchResult {
    pub request_id: i32,
    pub result_code: i32,
    pub section: i32,
    pub page_index: i32,
    pub page_size: i32,
    pub query: String,
    pub total: i32,
    pub entries: Vec<ListedGroup>,
}

impl GroupSearchResult {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (request_id, result_code, section) = (r.int()?, r.int()?, r.int()?);
        let (page_index, page_size, query, total) = (r.int()?, r.int()?, r.string()?, r.int()?);
        let kind = GroupSection::from_wire(section);
        let entries = (0..r.int()?.max(0)).map(|_| ListedGroup::parse(r, kind)).collect::<WireResult<_>>()?;
        Ok(Self { request_id, result_code, section, page_index, page_size, query, total, entries })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.request_id).int(self.result_code).int(self.section).int(self.page_index).int(self.page_size);
        w.str(&self.query).int(self.total).int(self.entries.len() as i32);
        for entry in &self.entries {
            entry.write(w);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupInvitationAction {
    Accept,
    Reject,
    Cancel,
    RejectAll,
    Unknown(i32),
}

impl GroupInvitationAction {
    fn from_wire(value: i32) -> Self {
        match value {
            0 => Self::Accept,
            1 => Self::Reject,
            2 => Self::Cancel,
            3 => Self::RejectAll,
            other => Self::Unknown(other),
        }
    }

    fn to_wire(self) -> i32 {
        match self {
            Self::Accept => 0,
            Self::Reject => 1,
            Self::Cancel => 2,
            Self::RejectAll => 3,
            Self::Unknown(other) => other,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupInvitationActionResult {
    pub invitation_id: i32,
    pub group_id: i32,
    pub action: GroupInvitationAction,
    pub result_code: i32,
    pub still_pending: bool,
    pub count: Option<i32>,
    pub group: Option<GroupSummary>,
}

impl GroupInvitationActionResult {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            invitation_id: r.int()?,
            group_id: r.int()?,
            action: GroupInvitationAction::from_wire(r.int()?),
            result_code: r.int()?,
            still_pending: r.bool()?,
            count: if r.bool()? { Some(r.int()?) } else { None },
            group: if r.bool()? { Some(GroupSummary::parse(r)?) } else { None },
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.invitation_id).int(self.group_id).int(self.action.to_wire()).int(self.result_code);
        w.bool(self.still_pending).bool(self.count.is_some());
        if let Some(count) = self.count {
            w.int(count);
        }
        w.bool(self.group.is_some());
        if let Some(group) = &self.group {
            group.write(w);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceivedGroupInvitation {
    pub room_id: i32,
    pub group: GroupSummary,
    pub inviter: GroupInviter,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GroupInvitationChange {
    Received(Box<ReceivedGroupInvitation>),
    Removed,
    Unknown(i32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupInvitationUpdate {
    pub invitation_id: i32,
    pub group_id: i32,
    pub count: i32,
    pub change: GroupInvitationChange,
}

const RECEIVED: i32 = 0;
const REMOVED: i32 = 1;

impl GroupInvitationUpdate {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (change, invitation_id, group_id, count) = (r.int()?, r.int()?, r.int()?, r.int()?);
        let change = match change {
            RECEIVED => GroupInvitationChange::Received(Box::new(ReceivedGroupInvitation {
                room_id: r.int()?,
                group: GroupSummary::parse(r)?,
                inviter: GroupInviter::parse(r)?,
            })),
            REMOVED => GroupInvitationChange::Removed,
            other => GroupInvitationChange::Unknown(other),
        };
        Ok(Self { invitation_id, group_id, count, change })
    }

    pub fn write(&self, w: &mut Writer) {
        let change = match self.change {
            GroupInvitationChange::Received(_) => RECEIVED,
            GroupInvitationChange::Removed => REMOVED,
            GroupInvitationChange::Unknown(other) => other,
        };
        w.int(change).int(self.invitation_id).int(self.group_id).int(self.count);
        if let GroupInvitationChange::Received(received) = &self.change {
            w.int(received.room_id);
            received.group.write(w);
            received.inviter.write(w);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroupInvitationSettings {
    pub result_code: i32,
    pub mode: i32,
}

impl GroupInvitationSettings {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { result_code: r.int()?, mode: r.int()? })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroupInviteResult {
    pub group_id: i32,
    pub user_id: i32,
    pub result_code: i32,
}

impl GroupInviteResult {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { group_id: r.int()?, user_id: r.int()?, result_code: r.int()? })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchGroups {
    pub request_id: i32,
    pub section: GroupSection,
    pub page_index: i32,
    pub page_size: i32,
    pub query: String,
}

impl Outgoing for SearchGroups {
    const NAME: &'static str = "SearchGroups";

    fn write(&self, w: &mut Writer) {
        w.int(self.request_id).int(self.section.to_wire()).int(self.page_index).int(self.page_size).str(&self.query);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvitationAnswer {
    Accept,
    Reject,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RespondToGroupInvitation {
    pub invitation_id: i32,
    pub answer: InvitationAnswer,
}

impl Outgoing for RespondToGroupInvitation {
    const NAME: &'static str = "RespondToGroupInvitation";

    fn write(&self, w: &mut Writer) {
        w.int(self.invitation_id).int(match self.answer {
            InvitationAnswer::Accept => 0,
            InvitationAnswer::Reject => 1,
        });
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CancelGroupInvitation {
    pub group_id: i32,
    pub invitation_id: i32,
}

impl Outgoing for CancelGroupInvitation {
    const NAME: &'static str = "CancelGroupInvitation";

    fn write(&self, w: &mut Writer) {
        w.int(self.group_id).int(self.invitation_id);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RejectAllGroupInvitations;

impl Outgoing for RejectAllGroupInvitations {
    const NAME: &'static str = "RejectAllGroupInvitations";

    fn write(&self, _: &mut Writer) {}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetGroupInvitationSettings;

impl Outgoing for GetGroupInvitationSettings {
    const NAME: &'static str = "GetGroupInvitationSettings";

    fn write(&self, _: &mut Writer) {}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetGroupInvitationSettings {
    pub mode: i32,
}

impl Outgoing for SetGroupInvitationSettings {
    const NAME: &'static str = "SetGroupInvitationSettings";

    fn write(&self, w: &mut Writer) {
        w.int(self.mode);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InviteFriendToGroup {
    pub group_id: i32,
    pub user_id: i32,
}

impl Outgoing for InviteFriendToGroup {
    const NAME: &'static str = "InviteFriendToGroup";

    fn write(&self, w: &mut Writer) {
        w.int(self.group_id).int(self.user_id);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InviteRoomUserToGroup {
    pub user_id: i32,
}

impl Outgoing for InviteRoomUserToGroup {
    const NAME: &'static str = "InviteRoomUserToGroup";

    fn write(&self, w: &mut Writer) {
        w.int(self.user_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 1);
        f(&mut w);
        w.finish();
        out[6..].to_vec()
    }

    fn group(id: i32) -> GroupSummary {
        GroupSummary {
            group_id: id,
            name: "Pixel Club".into(),
            description: "Invented".into(),
            badge_code: "b0101".into(),
            members: 12,
            role: 2,
            home_room_id: 40,
        }
    }

    fn inviter() -> GroupInviter {
        GroupInviter { user_id: 9, name: "Vera".into() }
    }

    #[test]
    fn each_section_carries_its_own_detail() {
        let details = [
            (0, ListedGroupDetail::Plain),
            (3, ListedGroupDetail::Invitation { invitation_id: 5, inviter: inviter() }),
            (4, ListedGroupDetail::Trending { score: 7 }),
            (5, ListedGroupDetail::Created { date: "01-02-2020".into() }),
        ];
        for (section, detail) in details {
            let result = GroupSearchResult {
                request_id: 2,
                result_code: 0,
                section,
                page_index: 1,
                page_size: 100,
                query: "pix".into(),
                total: 130,
                entries: vec![ListedGroup { group: group(1), detail: detail.clone() }, ListedGroup { group: group(2), detail }],
            };
            assert_eq!(GroupSearchResult::parse(&mut Reader::new(&body(|w| result.write(w)))).unwrap(), result, "section {section}");
        }
    }

    #[test]
    fn only_results_that_carry_a_count_or_a_group_read_them() {
        for (count, group) in [(Some(3), None), (None, Some(group(4))), (None, None), (Some(0), Some(group(4)))] {
            let result = GroupInvitationActionResult {
                invitation_id: 1,
                group_id: 4,
                action: GroupInvitationAction::Reject,
                result_code: 0,
                still_pending: false,
                count,
                group,
            };
            assert_eq!(GroupInvitationActionResult::parse(&mut Reader::new(&body(|w| result.write(w)))).unwrap(), result);
        }
    }

    #[test]
    fn received_invitations_carry_their_room_group_and_inviter() {
        let received = ReceivedGroupInvitation { room_id: 40, group: group(4), inviter: inviter() };
        for change in [GroupInvitationChange::Received(Box::new(received)), GroupInvitationChange::Removed] {
            let update = GroupInvitationUpdate { invitation_id: 8, group_id: 4, count: 2, change };
            assert_eq!(GroupInvitationUpdate::parse(&mut Reader::new(&body(|w| update.write(w)))).unwrap(), update);
        }
    }

    #[test]
    fn searches_and_answers_keep_the_reference_order() {
        let search = SearchGroups { request_id: 1, section: GroupSection::New, page_index: 2, page_size: 100, query: "a".into() };
        assert_eq!(
            body(|w| search.write(w)),
            body(|w| {
                w.int(1).int(5).int(2).int(100).str("a");
            })
        );
        let answer = RespondToGroupInvitation { invitation_id: 6, answer: InvitationAnswer::Reject };
        assert_eq!(
            body(|w| answer.write(w)),
            body(|w| {
                w.int(6).int(1);
            })
        );
        let cancel = CancelGroupInvitation { group_id: 4, invitation_id: 6 };
        assert_eq!(
            body(|w| cancel.write(w)),
            body(|w| {
                w.int(4).int(6);
            })
        );
    }
}
