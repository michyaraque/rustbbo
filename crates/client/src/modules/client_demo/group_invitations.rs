use proto::messages::{
    CancelGroupInvitation, GroupInvitationAction, GroupInvitationActionResult, GroupInvitationChange, GroupInvitationUpdate, GroupInviter,
    GroupSearchResult, GroupSection, GroupSummary, ListedGroup, ListedGroupDetail, MemberRank, ReceivedGroupInvitation,
};
use proto::wire::Reader;

use super::groups::{DemoGroups, FIGURES, int, member};
use super::room::Sink;

pub const HANDLED: [&str; 8] = [
    "SearchGroups",
    "RespondToGroupInvitation",
    "RejectAllGroupInvitations",
    "CancelGroupInvitation",
    "GetGroupInvitationSettings",
    "SetGroupInvitationSettings",
    "InviteFriendToGroup",
    "InviteRoomUserToGroup",
];

const COMMAND: &str = ":groupinvite";
const ROOM: i32 = 1;
const FULL_GROUP: i32 = 502;
const GROUP_FULL: i32 = 4;
const UNKNOWN_GROUP: i32 = 2;
const FIRST_GROUP: i32 = 500;
const PUBLIC_GROUPS: i32 = 130;
const BADGES: [&str; 3] = ["b01014s01024", "b02034s02044", "b03054s04064"];
const SUBJECTS: [&str; 6] = ["Pixel", "Garden", "Night", "Paper", "Cloud", "Marble"];
const KINDS: [&str; 5] = ["Club", "Society", "Makers", "Friends", "Guild"];
const INVITERS: [(i32, &str); 4] = [(2, "Alma"), (0, ""), (3, "Nico"), (9, "")];

#[derive(Default)]
struct Pending {
    invitation_id: i32,
    group: GroupSummary,
    inviter: (i32, &'static str),
}

pub struct DemoInvitations {
    pending: Vec<Pending>,
    mode: i32,
    next_id: i32,
}

fn public_group(index: i32) -> GroupSummary {
    let at = |len: usize, by: i32| (index / by) as usize % len;
    GroupSummary {
        group_id: FIRST_GROUP + index,
        name: format!("{} {} {}", SUBJECTS[at(SUBJECTS.len(), 1)], KINDS[at(KINDS.len(), 6)], index + 1),
        description: if index % 3 == 0 {
            "An invented group for people who decorate rooms, trade plants and meet every evening to show what they have built during the day.".into()
        } else {
            "An invented demo group.".into()
        },
        badge_code: BADGES[at(BADGES.len(), 1)].into(),
        members: 400 - index * 3,
        role: 0,
        home_room_id: if index % 4 == 3 { 0 } else { 2 },
    }
}

impl Default for DemoInvitations {
    fn default() -> Self {
        let mut invitations = Self { pending: Vec::new(), mode: 1, next_id: 900 };
        for index in 0..INVITERS.len() as i32 {
            invitations.add(index);
        }
        invitations
    }
}

impl DemoInvitations {
    fn add(&mut self, index: i32) -> &Pending {
        self.next_id += 1;
        let inviter = INVITERS[index as usize % INVITERS.len()];
        self.pending.insert(0, Pending { invitation_id: self.next_id, group: public_group(index), inviter });
        &self.pending[0]
    }

    fn count(&self) -> i32 {
        self.pending.len() as i32
    }

    pub fn send_login(&self, out: &mut impl Sink) -> Result<(), String> {
        out.send("GroupInvitationCount", |w| {
            w.int(self.count());
        })
    }

    fn listed(&self, section: GroupSection, groups: &DemoGroups) -> Vec<ListedGroup> {
        let own = |least: i32| {
            groups
                .summaries()
                .into_iter()
                .filter(|group| group.role >= least)
                .map(|group| ListedGroup { group, detail: ListedGroupDetail::Plain })
                .collect()
        };
        match section {
            GroupSection::All => own(1),
            GroupSection::Administrated => own(2),
            GroupSection::Owned => own(3),
            GroupSection::Invitations => self
                .pending
                .iter()
                .map(|pending| ListedGroup {
                    group: pending.group.clone(),
                    detail: ListedGroupDetail::Invitation {
                        invitation_id: pending.invitation_id,
                        inviter: GroupInviter { user_id: pending.inviter.0, name: pending.inviter.1.into() },
                    },
                })
                .collect(),
            GroupSection::Trending => (0..PUBLIC_GROUPS)
                .map(|index| ListedGroup {
                    group: public_group(index),
                    detail: ListedGroupDetail::Trending { score: PUBLIC_GROUPS - index },
                })
                .collect(),
            GroupSection::New => (0..PUBLIC_GROUPS)
                .rev()
                .map(|index| ListedGroup { group: public_group(index), detail: ListedGroupDetail::Created { date: "14-05-2026".into() } })
                .collect(),
        }
    }

    fn search(&self, out: &mut impl Sink, r: &mut Reader, groups: &DemoGroups) -> Result<(), String> {
        let (request_id, section, page_index, page_size) = (int(r), int(r), int(r), int(r));
        let query = r.string().unwrap_or_default();
        let mut found = GroupSection::from_wire(section).map(|section| self.listed(section, groups)).unwrap_or_default();
        found.retain(|entry| entry.group.name.to_lowercase().contains(&query.to_lowercase()));
        let total = found.len() as i32;
        let entries = found.into_iter().skip((page_index * page_size) as usize).take(page_size as usize).collect();
        let result = GroupSearchResult { request_id, result_code: 0, section, page_index, page_size, query, total, entries };
        out.send("GroupSearchResult", |w| result.write(w))
    }

    fn answer(&mut self, out: &mut impl Sink, result: GroupInvitationActionResult) -> Result<(), String> {
        out.send("GroupInvitationActionResult", |w| result.write(w))
    }

    fn respond(&mut self, out: &mut impl Sink, r: &mut Reader) -> Result<(), String> {
        let (invitation_id, rejected) = (int(r), int(r) == 1);
        let Some(at) = self.pending.iter().position(|pending| pending.invitation_id == invitation_id) else { return Ok(()) };
        let group_id = self.pending[at].group.group_id;
        let refused = !rejected && group_id == FULL_GROUP;
        if !refused {
            self.pending.remove(at);
        }
        let action = if rejected { GroupInvitationAction::Reject } else { GroupInvitationAction::Accept };
        let result = GroupInvitationActionResult {
            invitation_id,
            group_id,
            action,
            result_code: if refused { GROUP_FULL } else { 0 },
            still_pending: refused,
            count: Some(self.count()),
            group: None,
        };
        self.answer(out, result)
    }

    pub fn handle(&mut self, out: &mut impl Sink, name: &str, r: &mut Reader, groups: &mut DemoGroups) -> Result<(), String> {
        match name {
            "SearchGroups" => self.search(out, r, groups),
            "RespondToGroupInvitation" => self.respond(out, r),
            "RejectAllGroupInvitations" => {
                self.pending.clear();
                let result = GroupInvitationActionResult {
                    invitation_id: 0,
                    group_id: 0,
                    action: GroupInvitationAction::RejectAll,
                    result_code: 0,
                    still_pending: false,
                    count: Some(0),
                    group: None,
                };
                self.answer(out, result)
            }
            "CancelGroupInvitation" => {
                let CancelGroupInvitation { group_id, invitation_id } = CancelGroupInvitation { group_id: int(r), invitation_id: int(r) };
                if let Some(group) = groups.find(group_id) {
                    group.members.retain(|known| known.invitation_id != invitation_id);
                }
                let result = GroupInvitationActionResult {
                    invitation_id,
                    group_id,
                    action: GroupInvitationAction::Cancel,
                    result_code: 0,
                    still_pending: false,
                    count: None,
                    group: None,
                };
                self.answer(out, result)
            }
            "GetGroupInvitationSettings" | "SetGroupInvitationSettings" => {
                if name == "SetGroupInvitationSettings" {
                    self.mode = int(r);
                }
                out.send("GroupInvitationSettings", |w| {
                    w.int(0).int(self.mode);
                })
            }
            "InviteFriendToGroup" => {
                let (group_id, user_id) = (int(r), int(r));
                self.next_id += 1;
                let invitation_id = self.next_id;
                let known = groups.find(group_id).map(|group| {
                    let name = format!("Friend {user_id}");
                    let figure = FIGURES[user_id.unsigned_abs() as usize % FIGURES.len()];
                    let mut invited = member(MemberRank::Invited, user_id, &name, figure);
                    invited.invitation_id = invitation_id;
                    group.members.push(invited);
                });
                out.send("GroupInviteFriendResult", |w| {
                    w.int(group_id).int(user_id).int(if known.is_some() { 0 } else { UNKNOWN_GROUP });
                })
            }
            _ => {
                let user_id = int(r);
                out.send("GroupInviteFriendResult", |w| {
                    w.int(super::groups::DEMO_GROUP_ID).int(user_id).int(0);
                })
            }
        }
    }

    pub fn command(&mut self, out: &mut impl Sink, text: &str) -> Result<bool, String> {
        let Some(argument) = text.strip_prefix(COMMAND) else { return Ok(false) };
        let index = argument.trim().parse().unwrap_or(self.next_id % PUBLIC_GROUPS);
        let count = self.count() + 1;
        let added = self.add(index);
        let received = ReceivedGroupInvitation {
            room_id: ROOM,
            group: added.group.clone(),
            inviter: GroupInviter { user_id: added.inviter.0, name: added.inviter.1.into() },
        };
        let update = GroupInvitationUpdate {
            invitation_id: added.invitation_id,
            group_id: added.group.group_id,
            count,
            change: GroupInvitationChange::Received(Box::new(received)),
        };
        out.send("GroupInvitationUpdate", |w| update.write(w))?;
        Ok(true)
    }
}
