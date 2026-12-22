use proto::messages::{
    TALENT_CITIZENSHIP, TALENT_HELPER, TalentLevel, TalentLevelUp, TalentProduct, TalentRewards, TalentState, TalentTask, TalentTrack,
};
use proto::wire::Reader;

use super::room::Sink;

pub const HANDLED: [&str; 6] =
    ["GetTalentTrack", "GetTalentTrackLevel", "GetBadgePointLimits", "GetEmailStatus", "ChangeEmail", "GuideAdvertisementRead"];

const LEVELS: i32 = 5;
const OPEN_LEVEL: i32 = 2;
const EMAIL_ERROR: i32 = 2;
const EMAIL_SENT: i32 = 0;
const TASKS: [&str; 8] = [
    "ACH_HabboWayGraduate1",
    "ACH_RoomEntry1",
    "ACH_AvatarLooks1",
    "ACH_GuideAdvertisementReader1",
    "ACH_EmailVerification1",
    "ACH_GuideGroupMember1",
    "ACH_SafetyQuizGraduate1",
    "ACH_RespectGiven1",
];
const TASKS_PER_LEVEL: usize = 5;

type Sent = Result<(), String>;

fn rewards(level: i32) -> TalentRewards {
    if level < OPEN_LEVEL {
        return TalentRewards::default();
    }
    TalentRewards { perks: vec!["TRADE".into()], products: vec![TalentProduct { code: "HC1".into(), vip_days: 7 }] }
}

fn track(name: &str) -> TalentTrack {
    let level = |level: i32| {
        let state = |index: usize| match level {
            _ if level < OPEN_LEVEL => TalentState::Achieved,
            OPEN_LEVEL if index == 0 => TalentState::Achieved,
            OPEN_LEVEL => TalentState::Ongoing,
            _ => TalentState::Locked,
        };
        let task = |index: usize| TalentTask {
            achievement_id: level * 100 + index as i32,
            required_level: 1,
            badge: TASKS[(index + level as usize) % TASKS.len()].into(),
            state: state(index),
            score: index as i32,
            total_score: 5,
        };
        TalentLevel { level, state: state(1), tasks: (0..TASKS_PER_LEVEL).map(task).collect(), rewards: rewards(level) }
    };
    TalentTrack::new(name.into(), (0..LEVELS).map(level).collect())
}

pub fn handle(out: &mut impl Sink, name: &str, r: &mut Reader) -> Sent {
    match name {
        "GetTalentTrack" => {
            let name = r.string().unwrap_or_default();
            if name == TALENT_CITIZENSHIP || name == TALENT_HELPER {
                out.send("TalentTrack", |w| track(&name).write(w))?;
            }
            Ok(())
        }
        "GetTalentTrackLevel" => {
            let name = r.string().unwrap_or_default();
            out.send("TalentTrackLevel", |w| {
                w.str(&name).int(OPEN_LEVEL).int(LEVELS);
            })
        }
        "GetBadgePointLimits" => out.send("BadgePointLimits", |w| {
            w.int(3).str("RoomEntry").int(1).int(1).int(5).str("RespectGiven").int(1).int(1).int(2).str("Login").int(1).int(5).int(50);
        }),
        "GetEmailStatus" => out.send("EmailStatusResult", |w| {
            w.str("demo@mail.example").bool(false).bool(true);
        }),
        "ChangeEmail" => {
            let valid = r.string().unwrap_or_default().contains('@');
            out.send("ChangeEmailResult", |w| {
                w.int(if valid { EMAIL_SENT } else { EMAIL_ERROR });
            })
        }
        "GuideAdvertisementRead" => {
            let up = TalentLevelUp { track: TALENT_HELPER.into(), level: OPEN_LEVEL + 1, rewards: rewards(OPEN_LEVEL + 1) };
            out.send("TalentLevelUp", |w| up.write(w))
        }
        _ => Ok(()),
    }
}
