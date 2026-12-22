use crate::wire::{Reader, WireResult, Writer};

const NOBODY: i32 = -1;

fn list<T>(r: &mut Reader, count: i32, parse: impl Fn(&mut Reader) -> WireResult<T>) -> WireResult<Vec<T>> {
    (0..count.max(0)).map(|_| parse(r)).collect()
}

fn strings(r: &mut Reader) -> WireResult<Vec<String>> {
    let count = r.int()?;
    list(r, count, |r| r.string())
}

fn write_strings(w: &mut Writer, texts: &[String]) {
    w.int(texts.len() as i32);
    for text in texts {
        w.str(text);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IssueState {
    #[default]
    Open,
    Picked,
    Closed,
    Other(i32),
}

impl IssueState {
    pub fn from_wire(value: i32) -> Self {
        match value {
            1 => Self::Open,
            2 => Self::Picked,
            3 => Self::Closed,
            other => Self::Other(other),
        }
    }

    pub fn to_wire(self) -> i32 {
        match self {
            Self::Open => 1,
            Self::Picked => 2,
            Self::Closed => 3,
            Self::Other(other) => other,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatternMatch {
    pub pattern: String,
    pub start: i32,
    pub end: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Issue {
    pub id: i32,
    pub state: IssueState,
    pub category_id: i32,
    pub reported_category_id: i32,
    pub age_ms: i32,
    pub priority: i32,
    pub grouping_id: i32,
    pub reporter_id: i32,
    pub reporter_name: String,
    pub reported_id: i32,
    pub reported_name: String,
    pub picker_id: i32,
    pub picker_name: String,
    pub message: String,
    pub chat_record_id: i32,
    pub patterns: Vec<PatternMatch>,
}

impl Issue {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            id: r.int()?,
            state: IssueState::from_wire(r.int()?),
            category_id: r.int()?,
            reported_category_id: r.int()?,
            age_ms: r.int()?,
            priority: r.int()?,
            grouping_id: r.int()?,
            reporter_id: r.int()?,
            reporter_name: r.string()?,
            reported_id: r.int()?,
            reported_name: r.string()?,
            picker_id: r.int()?,
            picker_name: r.string()?,
            message: r.string()?,
            chat_record_id: r.int()?,
            patterns: {
                let count = r.int()?;
                list(r, count, |r| Ok(PatternMatch { pattern: r.string()?, start: r.int()?, end: r.int()? }))?
            },
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.id).int(self.state.to_wire()).int(self.category_id).int(self.reported_category_id).int(self.age_ms).int(self.priority);
        w.int(self.grouping_id).int(self.reporter_id).str(&self.reporter_name).int(self.reported_id).str(&self.reported_name);
        w.int(self.picker_id).str(&self.picker_name).str(&self.message).int(self.chat_record_id).int(self.patterns.len() as i32);
        for found in &self.patterns {
            w.str(&found.pattern).int(found.start).int(found.end);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ModeratorPermissions {
    pub issues: bool,
    pub chatlogs: bool,
    pub alert: bool,
    pub kick: bool,
    pub ban: bool,
    pub room_alert: bool,
    pub room_kick: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ModeratorInit {
    pub issues: Vec<Issue>,
    pub message_templates: Vec<String>,
    pub permissions: ModeratorPermissions,
    pub room_message_templates: Vec<String>,
}

impl ModeratorInit {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let count = r.int()?;
        let issues = list(r, count, Issue::parse)?;
        let message_templates = strings(r)?;
        strings(r)?;
        let permissions = ModeratorPermissions {
            issues: r.bool()?,
            chatlogs: r.bool()?,
            alert: r.bool()?,
            kick: r.bool()?,
            ban: r.bool()?,
            room_alert: r.bool()?,
            room_kick: r.bool()?,
        };
        Ok(Self { issues, message_templates, permissions, room_message_templates: strings(r)? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.issues.len() as i32);
        for issue in &self.issues {
            issue.write(w);
        }
        write_strings(w, &self.message_templates);
        w.int(0);
        let allowed = self.permissions;
        w.bool(allowed.issues).bool(allowed.chatlogs).bool(allowed.alert).bool(allowed.kick).bool(allowed.ban);
        w.bool(allowed.room_alert).bool(allowed.room_kick);
        write_strings(w, &self.room_message_templates);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ModeratorToolPreferences {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl ModeratorToolPreferences {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { x: r.int()?, y: r.int()?, width: r.int()?, height: r.int()? })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FailedPick {
    pub issue_id: i32,
    pub picker_id: i32,
}

impl FailedPick {
    pub fn is_taken_by_other(&self, me: i32) -> bool {
        self.picker_id != NOBODY && self.picker_id != me
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssuePickFailed {
    pub issues: Vec<FailedPick>,
    pub retry_enabled: bool,
    pub retry_count: i32,
}

impl IssuePickFailed {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let count = r.int()?;
        let issues = list(r, count, |r| {
            let failed = FailedPick { issue_id: r.int()?, picker_id: r.int()? };
            r.str()?;
            Ok(failed)
        })?;
        Ok(Self { issues, retry_enabled: r.bool()?, retry_count: r.int()? })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModeratorActionResult {
    pub user_id: i32,
    pub success: bool,
}

impl ModeratorActionResult {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { user_id: r.int()?, success: r.bool()? })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ModeratorUserInfo {
    pub user_id: i32,
    pub name: String,
    pub figure: String,
    pub registered_minutes_ago: i32,
    pub login_minutes_ago: i32,
    pub online: bool,
    pub calls_for_help: i32,
    pub abusive_calls_for_help: i32,
    pub cautions: i32,
    pub bans: i32,
    pub trading_locks: i32,
    pub trading_lock_expiry: String,
    pub last_purchase: String,
    pub identity_id: i32,
    pub identity_bans: i32,
    pub email: String,
    pub classification: String,
    pub last_sanction: String,
    pub sanction_age_hours: i32,
}

impl ModeratorUserInfo {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let mut info = Self {
            user_id: r.int()?,
            name: r.string()?,
            figure: r.string()?,
            registered_minutes_ago: r.int()?,
            login_minutes_ago: r.int()?,
            online: r.bool()?,
            calls_for_help: r.int()?,
            abusive_calls_for_help: r.int()?,
            cautions: r.int()?,
            bans: r.int()?,
            trading_locks: r.int()?,
            trading_lock_expiry: r.string()?,
            last_purchase: r.string()?,
            identity_id: r.int()?,
            identity_bans: r.int()?,
            email: r.string()?,
            classification: r.string()?,
            ..Self::default()
        };
        if r.remaining() > 0 {
            info.last_sanction = r.string()?;
            info.sanction_age_hours = r.int()?;
        }
        Ok(info)
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.user_id).str(&self.name).str(&self.figure).int(self.registered_minutes_ago).int(self.login_minutes_ago);
        w.bool(self.online).int(self.calls_for_help).int(self.abusive_calls_for_help).int(self.cautions).int(self.bans);
        w.int(self.trading_locks).str(&self.trading_lock_expiry).str(&self.last_purchase).int(self.identity_id);
        w.int(self.identity_bans).str(&self.email).str(&self.classification).str(&self.last_sanction).int(self.sanction_age_hours);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModeratedRoom {
    pub name: String,
    pub description: String,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModeratorRoomInfo {
    pub room_id: i32,
    pub users: i32,
    pub owner_in_room: bool,
    pub owner_id: i32,
    pub owner_name: String,
    pub room: Option<ModeratedRoom>,
}

impl ModeratorRoomInfo {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            room_id: r.int()?,
            users: r.int()?,
            owner_in_room: r.bool()?,
            owner_id: r.int()?,
            owner_name: r.string()?,
            room: match r.bool()? {
                true => Some(ModeratedRoom { name: r.string()?, description: r.string()?, tags: strings(r)? }),
                false => None,
            },
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.room_id).int(self.users).bool(self.owner_in_room).int(self.owner_id).str(&self.owner_name).bool(self.room.is_some());
        if let Some(room) = &self.room {
            w.str(&room.name).str(&room.description);
            write_strings(w, &room.tags);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomVisit {
    pub room_id: i32,
    pub room_name: String,
    pub hour: i32,
    pub minute: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomVisits {
    pub user_id: i32,
    pub user_name: String,
    pub visits: Vec<RoomVisit>,
}

impl RoomVisits {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (user_id, user_name, count) = (r.int()?, r.string()?, r.int()?);
        let visits = list(r, count, |r| Ok(RoomVisit { room_id: r.int()?, room_name: r.string()?, hour: r.int()?, minute: r.int()? }))?;
        Ok(Self { user_id, user_name, visits })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassifiedUser {
    pub user_id: i32,
    pub name: String,
    pub class: String,
}

pub fn parse_user_classification(r: &mut Reader) -> WireResult<Vec<ClassifiedUser>> {
    let count = r.int()?;
    let mut users = list(r, count, |r| Ok(ClassifiedUser { user_id: r.int()?, name: r.string()?, class: r.string()? }))?;
    let mut known = ahash::AHashSet::with_capacity(users.len());
    users.retain(|user| known.insert(user.user_id));
    Ok(users)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CfhSanction {
    pub issue_id: i32,
    pub account_id: i32,
    pub name: String,
    pub hours: i32,
    pub avatar_only: bool,
    pub trade_lock: String,
    pub machine_ban: String,
}

impl CfhSanction {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (issue_id, account_id, name, hours) = (r.int()?, r.int()?, r.string()?, r.int()?);
        r.int()?;
        let avatar_only = r.bool()?;
        let optional = |r: &mut Reader| if r.remaining() > 0 { r.string() } else { Ok(String::new()) };
        Ok(Self { issue_id, account_id, name, hours, avatar_only, trade_lock: optional(r)?, machine_ban: optional(r)? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(write: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        write(&mut w);
        w.finish();
        out.split_off(6)
    }

    #[test]
    fn the_init_message_carries_issues_templates_and_permissions() {
        let issue = Issue {
            id: 7,
            state: IssueState::Picked,
            category_id: 3,
            message: "invented".into(),
            patterns: vec![PatternMatch { pattern: "word".into(), start: 1, end: 4 }],
            ..Issue::default()
        };
        let init = ModeratorInit {
            issues: vec![issue],
            message_templates: vec!["Be nice".into()],
            permissions: ModeratorPermissions { issues: true, ban: true, ..ModeratorPermissions::default() },
            room_message_templates: vec!["Calm down".into(), "Bye".into()],
        };
        let bytes = body(|w| init.write(w));
        let mut r = Reader::new(&bytes);
        assert_eq!(ModeratorInit::parse(&mut r).unwrap(), init);
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn the_unused_templates_of_the_init_message_are_skipped() {
        let bytes = body(|w| {
            w.int(0).int(0).int(2).str("a").str("b");
            w.bool(true).bool(false).bool(false).bool(false).bool(false).bool(false).bool(true).int(1).str("room");
        });
        let init = ModeratorInit::parse(&mut Reader::new(&bytes)).unwrap();
        assert!(init.permissions.issues && init.permissions.room_kick && !init.permissions.chatlogs);
        assert_eq!(init.room_message_templates, ["room"]);
    }

    #[test]
    fn a_failed_pick_tells_who_has_the_issue() {
        let bytes = body(|w| {
            w.int(2).int(5).int(-1).str("").int(6).int(40).str("Alma").bool(true).int(3);
        });
        let failed = IssuePickFailed::parse(&mut Reader::new(&bytes)).unwrap();
        assert_eq!((failed.retry_enabled, failed.retry_count), (true, 3));
        assert!(!failed.issues[0].is_taken_by_other(1));
        assert!(failed.issues[1].is_taken_by_other(1) && !failed.issues[1].is_taken_by_other(40));
    }

    #[test]
    fn user_info_may_come_without_the_last_sanction() {
        let info = ModeratorUserInfo {
            user_id: 4,
            name: "Alma".into(),
            last_sanction: "2020-01-02 03:04".into(),
            sanction_age_hours: 12,
            ..ModeratorUserInfo::default()
        };
        let bytes = body(|w| info.write(w));
        assert_eq!(ModeratorUserInfo::parse(&mut Reader::new(&bytes)).unwrap(), info);
        let sanction = 2 + info.last_sanction.len() + 4;
        let short = ModeratorUserInfo::parse(&mut Reader::new(&bytes[..bytes.len() - sanction])).unwrap();
        assert_eq!((short.name.as_str(), short.last_sanction.as_str(), short.sanction_age_hours), ("Alma", "", 0));
    }

    #[test]
    fn a_room_that_no_longer_exists_has_no_details() {
        let mut info = ModeratorRoomInfo { room_id: 9, users: 2, owner_in_room: true, owner_id: 3, owner_name: "Nico".into(), room: None };
        let bytes = body(|w| info.write(w));
        assert_eq!(ModeratorRoomInfo::parse(&mut Reader::new(&bytes)).unwrap(), info);
        info.room = Some(ModeratedRoom { name: "Lobby".into(), description: "x".into(), tags: vec!["chat".into()] });
        let bytes = body(|w| info.write(w));
        assert_eq!(ModeratorRoomInfo::parse(&mut Reader::new(&bytes)).unwrap(), info);
    }

    #[test]
    fn a_repeated_user_keeps_its_first_class() {
        let bytes = body(|w| {
            w.int(3).int(1).str("Alma").str("a").int(2).str("Nico").str("b").int(1).str("Alma").str("c");
        });
        let users = parse_user_classification(&mut Reader::new(&bytes)).unwrap();
        assert_eq!(users.iter().map(|u| (u.user_id, u.class.as_str())).collect::<Vec<_>>(), [(1, "a"), (2, "b")]);
    }

    #[test]
    fn the_extra_locks_of_a_sanction_are_optional() {
        let bytes = body(|w| {
            w.int(5).int(-1).str("Mute").int(1).int(0).bool(false);
        });
        let sanction = CfhSanction::parse(&mut Reader::new(&bytes)).unwrap();
        assert_eq!((sanction.issue_id, sanction.hours, sanction.trade_lock.as_str()), (5, 1, ""));
    }
}
