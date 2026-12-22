use proto::messages::{
    CfhChatlog, ChatLine, ChatRecord, ChatRecordContext, ChatRecordKind, Issue, IssueState, ModeratedRoom, ModeratorInit,
    ModeratorPermissions, ModeratorRoomInfo, ModeratorUserInfo, UserChatlog,
};
use proto::wire::{Reader, WireResult};

use super::room::Sink;

const OWN_ID: i32 = 1;
pub const MODERATOR: &str = "demo.moderator";
const SECURITY: i32 = 5;
const OWN_NAME: &str = "Demo";
const ISSUES: i32 = 40;
const LINES: i32 = 300;
const VISITS: i32 = 120;
const USERS: [(i32, &str); 4] = [(2, "Alma"), (3, "Rex"), (4, "Nico"), (5, "Lía")];
const TOPICS: [i32; 4] = [6, 9, 34, 14];
const TALK: [&str; 4] = [
    "hello everybody",
    "does anyone want to trade a lamp for a chair, I have been looking for one all day long and nobody answers",
    "this line was invented for the demo hotel",
    "bye",
];
const REVEAL: &str = "Demo hotel: everybody here has Moderator Privileges today";

pub const HANDLED: [&str; 21] = [
    "GetModeratorUserInfo",
    "GetModeratorRoomInfo",
    "GetRoomChatlog",
    "GetUserChatlog",
    "GetCfhChatlog",
    "GetRoomVisits",
    "PickIssues",
    "ReleaseIssues",
    "CloseIssues",
    "CloseIssueDefaultAction",
    "ModToolSanction",
    "DefaultSanction",
    "ModAlert",
    "ModBan",
    "ModKick",
    "ModMessage",
    "ModMute",
    "ModTradingLock",
    "RoomUsersClassification",
    "PeerUsersClassification",
    "ModToolPreferences",
];

#[derive(Default)]
pub struct DemoModeration {
    issues: Vec<Issue>,
}

fn user(index: i32) -> (i32, &'static str) {
    USERS[index.rem_euclid(USERS.len() as i32) as usize]
}

fn name_of(id: i32) -> &'static str {
    USERS.iter().find(|(user, _)| *user == id).map_or(OWN_NAME, |(_, name)| name)
}

fn issue(index: i32) -> Issue {
    let ((reporter_id, reporter_name), (reported_id, reported_name)) = (user(index), user(index + 1));
    let about_room = index % 5 == 4;
    Issue {
        id: 500 + index,
        state: if index % 7 == 6 { IssueState::Picked } else { IssueState::Open },
        category_id: if about_room { 7 } else { 1 },
        reported_category_id: TOPICS[index as usize % TOPICS.len()],
        age_ms: 60_000 * index,
        priority: 1 + index / 4,
        grouping_id: if index < 3 { 77 } else { 0 },
        reporter_id,
        reporter_name: reporter_name.into(),
        reported_id: if about_room {
            0
        } else if index < 3 {
            3
        } else {
            reported_id
        },
        reported_name: if index < 3 { "Rex" } else { reported_name }.into(),
        picker_id: if index % 7 == 6 { 5 } else { 0 },
        picker_name: if index % 7 == 6 { "Lía" } else { "" }.into(),
        message: format!("Invented report number {index} of the demo hotel"),
        ..Issue::default()
    }
}

fn record(kind: ChatRecordKind, lines: i32, highlighted: Option<i32>) -> ChatRecord {
    let line = |index: i32| {
        let (user_id, user_name) = if index % 9 == 8 { (0, "") } else { user(index) };
        ChatLine {
            time: format!("{:02}:{:02}", 10 + index / 60, index % 60),
            user_id,
            user_name: user_name.into(),
            text: TALK[index as usize % TALK.len()].into(),
            highlighted: highlighted == Some(index),
        }
    };
    let context = ChatRecordContext {
        room_id: 1,
        room_name: "Demo lobby".into(),
        group_id: 21,
        thread_id: 1,
        message_id: 1,
        extra_data_id: "demo".into(),
        ..ChatRecordContext::default()
    };
    ChatRecord { kind, context, lines: (0..lines).map(line).collect() }
}

fn user_info(id: i32) -> ModeratorUserInfo {
    ModeratorUserInfo {
        user_id: id,
        name: name_of(id).into(),
        registered_minutes_ago: 900_000,
        login_minutes_ago: 42,
        online: true,
        calls_for_help: 7,
        abusive_calls_for_help: 1,
        cautions: id % 3,
        bans: 2,
        identity_id: 100 + id,
        email: "somebody@example.test".into(),
        last_sanction: "2020-01-02 03:04".into(),
        sanction_age_hours: 6,
        ..ModeratorUserInfo::default()
    }
}

impl DemoModeration {
    pub fn promote(&mut self, out: &mut impl Sink) -> Result<(), String> {
        self.issues = (0..ISSUES).map(issue).collect();
        let init = ModeratorInit {
            issues: self.issues.clone(),
            message_templates: vec!["Please be nice to the other guests.".into(), "This was your last warning.".into()],
            permissions: ModeratorPermissions {
                issues: true,
                chatlogs: true,
                alert: true,
                kick: true,
                ban: true,
                room_alert: true,
                room_kick: true,
            },
            room_message_templates: vec!["Please keep this room friendly.".into()],
        };
        out.send("UserRights", |w| {
            w.int(0).int(SECURITY).bool(false);
        })?;
        out.send("ModeratorToolPreferences", |w| {
            w.int(40).int(30).int(750).int(620);
        })?;
        out.send("ModeratorInit", |w| init.write(w))
    }

    pub fn command(&mut self, out: &mut impl Sink, text: &str) -> Result<bool, String> {
        match text.trim() {
            ":mod" => self.promote(out)?,
            ":reveal" => out.send("Broadcast", |w| {
                w.str(REVEAL);
            })?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn assign(&mut self, out: &mut impl Sink, ids: &[i32], picker: Option<(i32, &str)>) -> Result<(), String> {
        for issue in self.issues.iter_mut().filter(|issue| ids.contains(&issue.id)) {
            issue.state = if picker.is_some() { IssueState::Picked } else { IssueState::Open };
            (issue.picker_id, issue.picker_name) = picker.map_or((0, String::new()), |(id, name)| (id, name.into()));
            out.send("IssueInfo", |w| issue.write(w))?;
        }
        Ok(())
    }

    fn close(&mut self, out: &mut impl Sink, ids: &[i32]) -> Result<(), String> {
        self.issues.retain(|issue| !ids.contains(&issue.id));
        for id in ids {
            out.send("IssueDeleted", |w| {
                w.int(*id);
            })?;
        }
        Ok(())
    }

    fn evidence(&self, out: &mut impl Sink, id: i32) -> Result<(), String> {
        let Some(issue) = self.issues.iter().find(|issue| issue.id == id) else { return Ok(()) };
        let kind = [ChatRecordKind::RoomChat, ChatRecordKind::ForumMessage, ChatRecordKind::Photo][issue.id as usize % 3];
        let evidence = CfhChatlog {
            call_id: id,
            caller_id: issue.reporter_id,
            reported_id: issue.reported_id,
            record_id: 9000 + id,
            record: record(kind, LINES, Some(LINES / 2)),
        };
        out.send("CfhChatlog", |w| evidence.write(w))
    }

    pub fn handle(&mut self, out: &mut impl Sink, name: &str, r: &mut Reader) -> Result<(), String> {
        self.answer(out, name, r).map_err(|error| error.to_string())?
    }

    fn answer(&mut self, out: &mut impl Sink, name: &str, r: &mut Reader) -> WireResult<Result<(), String>> {
        let ids = |r: &mut Reader| -> WireResult<Vec<i32>> { (0..r.int()?).map(|_| r.int()).collect() };
        Ok(match name {
            "GetModeratorUserInfo" => {
                let info = user_info(r.int()?);
                out.send("ModeratorUserInfo", |w| info.write(w))
            }
            "GetModeratorRoomInfo" => {
                let room = ModeratedRoom {
                    name: "Demo lobby".into(),
                    description: "An invented room with a description long enough to need a second line".into(),
                    tags: vec!["demo".into(), "lobby".into()],
                };
                let info = ModeratorRoomInfo {
                    room_id: r.int()?,
                    users: 4,
                    owner_in_room: true,
                    owner_id: OWN_ID,
                    owner_name: OWN_NAME.into(),
                    room: Some(room),
                };
                out.send("ModeratorRoomInfo", |w| info.write(w))
            }
            "GetRoomChatlog" => {
                r.int()?;
                let mut log = record(ChatRecordKind::RoomChat, LINES, None);
                log.context.room_id = r.int()?;
                out.send("RoomChatlog", |w| log.write(w))
            }
            "GetUserChatlog" => {
                let user_id = r.int()?;
                let rooms = vec![record(ChatRecordKind::RoomChat, 4, None), record(ChatRecordKind::ImSession, 3, None)];
                let log = UserChatlog { user_id, user_name: name_of(user_id).into(), rooms };
                out.send("UserChatlog", |w| log.write(w))
            }
            "GetCfhChatlog" => self.evidence(out, r.int()?),
            "GetRoomVisits" => {
                let user_id = r.int()?;
                out.send("RoomVisits", |w| {
                    w.int(user_id).str(name_of(user_id)).int(VISITS);
                    for index in 0..VISITS {
                        w.int(1 + index % 3).str(&format!("Invented room {index}")).int(index / 60).int(index % 60);
                    }
                })
            }
            "PickIssues" => {
                let picked = ids(r)?;
                self.assign(out, &picked, Some((OWN_ID, OWN_NAME)))
            }
            "ReleaseIssues" => {
                let released = ids(r)?;
                self.assign(out, &released, None)
            }
            "CloseIssues" => {
                r.int()?;
                let closed = ids(r)?;
                self.close(out, &closed)
            }
            "CloseIssueDefaultAction" => {
                let mut closed = vec![r.int()?];
                closed.extend(ids(r)?);
                self.close(out, &closed)
            }
            "ModToolSanction" => {
                let (issue_id, account_id) = (r.int()?, r.int()?);
                let reported = self.issues.iter().find(|issue| issue.id == issue_id).map_or(account_id, |issue| issue.reported_id);
                out.send("CfhSanction", |w| {
                    w.int(issue_id).int(reported).str("Ban").int(168).int(0).bool(false).str("trade lock").str("");
                })
            }
            "RoomUsersClassification" | "PeerUsersClassification" => out.send("UserClassification", |w| {
                w.int(USERS.len() as i32);
                for (id, name) in USERS {
                    w.int(id).str(name).str("invented");
                }
            }),
            "ModToolPreferences" => Ok(()),
            _ => {
                let user_id = r.int()?;
                out.send("ModeratorActionResult", |w| {
                    w.int(user_id).bool(name != "ModBan");
                })
            }
        })
    }
}
