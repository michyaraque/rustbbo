use proto::messages::{DailyTask, DailyTaskStatus, DailyTaskUpdate, RewardTrack, RewardTrackLevel, RewardTrackPrize, RewardTrackProgress, RewardTrackTask, RewardTracks, write_daily_tasks};

use super::room::Sink;

const UNREAD_FORUMS: i32 = 2;
const GROUP_INVITATIONS: i32 = 1;
const PENDING_TASK: i64 = 2;
const TRACK: &str = "introduction";
const DANCE_TASK: &str = "dance";
const PROGRESS_POINTS: i32 = 20;

fn tasks() -> Vec<DailyTask> {
    let task = |id: i64, code: &str, repeats: i32, status: DailyTaskStatus| DailyTask {
        id,
        code: code.into(),
        quest_type: code.to_uppercase(),
        required: 3,
        repeats,
        status,
        seconds_left: 3600,
        ..DailyTask::default()
    };
    vec![task(1, "dance", 3, DailyTaskStatus::Completed), task(PENDING_TASK, "wave", 2, DailyTaskStatus::Active)]
}

fn tracks() -> RewardTracks {
    let prize = |id: &str, required_points: i32| RewardTrackPrize {
        id: id.into(),
        required_points,
        product_type: 1,
        reward_type: "chair_norja".into(),
        amount: 1,
        ..RewardTrackPrize::default()
    };
    let task = RewardTrackTask {
        id: DANCE_TASK.into(),
        action: "DANCE".into(),
        levels: vec![RewardTrackLevel { required: 1, points: PROGRESS_POINTS, premium: false }],
        ..RewardTrackTask::default()
    };
    let track = |id: &str, points: i32| RewardTrack {
        id: id.into(),
        points,
        tasks: vec![task.clone()],
        prizes: vec![prize("first", 10), prize("second", 20), prize("third", 40)],
        ..RewardTrack::default()
    };
    RewardTracks { disabled: false, tracks: vec![track(TRACK, 20), track("habboween2026", 10)], reload: false }
}

pub fn send_login(out: &mut impl Sink) -> Result<(), String> {
    out.send("DailyTasksActiveList", |w| write_daily_tasks(w, &tasks()))?;
    out.send("RewardTracks", |w| tracks().write(w))?;
    out.send("GroupInvitationCount", |w| {
        w.int(GROUP_INVITATIONS);
    })
}

pub fn send_unread_forums(out: &mut impl Sink) -> Result<(), String> {
    out.send("UnreadForumsCount", |w| {
        w.int(UNREAD_FORUMS);
    })
}

pub fn advance(out: &mut impl Sink) -> Result<(), String> {
    let update = DailyTaskUpdate { id: PENDING_TASK, repeats: 3, status: DailyTaskStatus::Completed, seconds_left: 3600 };
    out.send("DailyTasksTaskUpdate", |w| update.write(w))?;
    let progress = RewardTrackProgress { track: TRACK.into(), task: DANCE_TASK.into(), progress: 1, points: 20 + PROGRESS_POINTS };
    out.send("RewardTrackProgress", |w| progress.write(w))
}
