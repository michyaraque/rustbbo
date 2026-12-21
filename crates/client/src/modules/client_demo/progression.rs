use proto::messages::{
    ClaimDailyTask, ClaimRewardTrackPrize, DailyTask, DailyTaskReward, DailyTaskStatus, DailyTaskUpdate, PurchaseRewardTrackPremium,
    RewardTrack, RewardTrackClaimResult, RewardTrackLevel, RewardTrackPremium, RewardTrackPremiumResult, RewardTrackPrize,
    RewardTrackProgress, RewardTrackTask, RewardTracks, write_daily_tasks,
};
use proto::wire::Reader;

use super::room::Sink;

pub const HANDLED: [&str; 4] = ["GetDailyTasks", "ClaimDailyTask", "ClaimRewardTrackPrize", "PurchaseRewardTrackPremium"];
const PROGRESS_COMMAND: &str = ":progress";
const RELOAD_COMMAND: &str = ":reloadtracks";
const GROUP_INVITATIONS: i32 = 1;
const PENDING_TASK: i64 = 2;
const DAY_LEFT: i32 = 15 * 3600;
const TRACK: &str = "introduction";
const DANCE_TASK: &str = "dance_in_room";
const PURCHASE_FAILED: i32 = 1;
const FLOOR_ITEM: i16 = 1;
const EFFECT: i16 = 2;
const BADGE: i16 = 4;
const BOT: i16 = 6;
const CURRENCY: i16 = 8;
const CHAT_STYLE: i16 = 9;
const PET: i16 = 10;
const HABBICON: i16 = 12;
const BOT_FIGURE: &str = "hr-115-42.hd-195-19.ch-3030-82.lg-275-1408.sh-295-62";
const PET_FIGURE: &str = "0 3 F5E3A0";

fn reward(product_type: i16, item: &str, amount: i32) -> DailyTaskReward {
    DailyTaskReward { product_type, reward_type: item.into(), extra: String::new(), amount }
}

fn daily_tasks() -> Vec<DailyTask> {
    let task = |id: i64, code: &str, repeats: i32, status: DailyTaskStatus, rewards: Vec<DailyTaskReward>| DailyTask {
        id,
        code: code.into(),
        quest_type: "FIND_STUFF".into(),
        required: 3,
        repeats,
        status,
        seconds_left: DAY_LEFT,
        rewards,
        ..DailyTask::default()
    };
    let bonus = DailyTask { bonus: true, ..task(5, "1734083605369_G", 0, DailyTaskStatus::Active, vec![reward(BADGE, "ACH_Motto1", 1)]) };
    let expired =
        DailyTask { seconds_left: -1, ..task(6, "1734083261885_G", 3, DailyTaskStatus::Completed, vec![reward(CURRENCY, "0", 25)]) };
    vec![
        task(1, "1734011389107_G", 3, DailyTaskStatus::Completed, vec![reward(CURRENCY, "0", 50)]),
        task(PENDING_TASK, "1734011773612_G", 2, DailyTaskStatus::Active, vec![reward(FLOOR_ITEM, "18", 1), reward(CURRENCY, "5", 5)]),
        task(3, "1734017532958_G", 3, DailyTaskStatus::Claimed, vec![reward(FLOOR_ITEM, "13", 2)]),
        task(4, "1734080389144_G", 0, DailyTaskStatus::Active, vec![reward(CURRENCY, "0", 10)]),
        bonus,
        expired,
    ]
}

fn track(id: &str, theme: &str, points: i32) -> RewardTrack {
    let task = |id: &str, action: &str, progress: i32, levels: &[(i32, i32)]| RewardTrackTask {
        id: id.into(),
        action: action.into(),
        progress,
        levels: levels.iter().map(|&(required, points)| RewardTrackLevel { required, points, premium: false }).collect(),
        ..RewardTrackTask::default()
    };
    let prize = |required_points: i32, product_type: i16, item: &str, amount: i32| RewardTrackPrize {
        id: format!("free_{required_points}"),
        required_points,
        product_type,
        reward_type: item.into(),
        amount,
        ..RewardTrackPrize::default()
    };
    let premium = |prize: RewardTrackPrize| RewardTrackPrize { id: format!("premium_{}", prize.required_points), premium: true, ..prize };
    let figure = |figure: &str, prize: RewardTrackPrize| RewardTrackPrize { extra: figure.into(), ..prize };
    RewardTrack {
        id: id.into(),
        theme: theme.into(),
        points,
        premium_offer: Some(RewardTrackPremium { points_boost: 1.25, instant_points: 100, cost_diamonds: 20, cost_credits: 25 }),
        tasks: vec![
            task(DANCE_TASK, "DANCE", 0, &[(1, 20), (5, 30), (10, 50)]),
            task("change_motto", "CHANGE_MOTTO", 1, &[(1, 10)]),
            task("buy_catalog_furni", "BUY_FROM_CATALOGUE", 2, &[(5, 25)]),
            task("change_outfit", "CHANGE_FIGURE", 0, &[(1, 15)]),
            task("make_friends", "REQUEST_FRIEND", 3, &[(1, 10), (5, 25), (10, 40), (25, 60)]),
            task("feed_pet", "PET_EAT", 0, &[(3, 20)]),
        ],
        prizes: vec![
            RewardTrackPrize { claimed: true, ..prize(10, CURRENCY, "0", 50) },
            prize(30, FLOOR_ITEM, "18", 1),
            premium(prize(30, BADGE, "ACH_Motto1", 1)),
            prize(60, EFFECT, "2", 1),
            premium(prize(60, FLOOR_ITEM, "13", 3)),
            figure(PET_FIGURE, prize(100, PET, "0", 1)),
            premium(figure(BOT_FIGURE, prize(100, BOT, "0", 1))),
            prize(150, CHAT_STYLE, "3", 1),
            prize(200, HABBICON, "101", 1),
            premium(prize(200, CURRENCY, "5", 10)),
            prize(260, FLOOR_ITEM, "13", 1),
        ],
        ..RewardTrack::default()
    }
}

pub struct DemoProgression {
    tasks: Vec<DailyTask>,
    tracks: Vec<RewardTrack>,
    refuse_purchase: bool,
}

impl Default for DemoProgression {
    fn default() -> Self {
        Self { tasks: daily_tasks(), tracks: vec![track(TRACK, "blue", 70), track("habboween2026", "orange", 40)], refuse_purchase: true }
    }
}

impl DemoProgression {
    pub fn send_login(&self, out: &mut impl Sink) -> Result<(), String> {
        self.send_tasks(out)?;
        self.send_tracks(out, false)?;
        out.send("GroupInvitationCount", |w| {
            w.int(GROUP_INVITATIONS);
        })
    }

    fn send_tasks(&self, out: &mut impl Sink) -> Result<(), String> {
        out.send("DailyTasksActiveList", |w| write_daily_tasks(w, &self.tasks))
    }

    fn send_tracks(&self, out: &mut impl Sink, reload: bool) -> Result<(), String> {
        let tracks = RewardTracks { disabled: false, tracks: self.tracks.clone(), reload };
        out.send("RewardTracks", |w| tracks.write(w))
    }

    fn update_task(&mut self, out: &mut impl Sink, id: i64, status: DailyTaskStatus) -> Result<(), String> {
        let Some(task) = self.tasks.iter_mut().find(|task| task.id == id) else { return Ok(()) };
        (task.repeats, task.status) = (task.required, status);
        let update = DailyTaskUpdate { id, repeats: task.repeats, status, seconds_left: task.seconds_left };
        out.send("DailyTasksTaskUpdate", |w| update.write(w))
    }

    fn advance(&mut self, out: &mut impl Sink) -> Result<(), String> {
        self.update_task(out, PENDING_TASK, DailyTaskStatus::Completed)?;
        let Some(track) = self.tracks.iter_mut().find(|track| track.id == TRACK) else { return Ok(()) };
        let Some(task) = track.tasks.iter_mut().find(|task| task.id == DANCE_TASK) else { return Ok(()) };
        task.progress += 1;
        track.points += task.levels.iter().filter(|level| level.required == task.progress).map(|level| level.points).sum::<i32>();
        let progress =
            RewardTrackProgress { track: track.id.clone(), task: task.id.clone(), progress: task.progress, points: track.points };
        out.send("RewardTrackProgress", |w| progress.write(w))
    }

    pub fn command(&mut self, out: &mut impl Sink, text: &str) -> Result<bool, String> {
        match text {
            PROGRESS_COMMAND => self.advance(out)?,
            RELOAD_COMMAND => self.send_tracks(out, true)?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn claim_prize(&mut self, out: &mut impl Sink, claim: ClaimRewardTrackPrize) -> Result<(), String> {
        let prize = self.tracks.iter_mut().find(|t| t.id == claim.track).and_then(|t| t.prizes.iter_mut().find(|p| p.id == claim.prize));
        let result = match prize {
            Some(prize) => {
                prize.claimed = true;
                RewardTrackClaimResult::SUCCESS
            }
            None => 1,
        };
        let answer = RewardTrackClaimResult { track: claim.track, prize: claim.prize, result };
        out.send("RewardTrackClaimResult", |w| answer.write(w))
    }

    fn purchase(&mut self, out: &mut impl Sink, purchase: PurchaseRewardTrackPremium) -> Result<(), String> {
        let refused = std::mem::take(&mut self.refuse_purchase);
        let Some(track) = self.tracks.iter_mut().find(|track| track.id == purchase.track) else { return Ok(()) };
        if !refused {
            track.premium = true;
            track.points += track.premium_offer.map_or(0, |offer| offer.instant_points);
        }
        let result = if refused { PURCHASE_FAILED } else { RewardTrackPremiumResult::SUCCESS };
        let answer = RewardTrackPremiumResult { track: purchase.track, result, points: track.points };
        out.send("RewardTrackPremiumPurchaseResult", |w| answer.write(w))
    }

    pub fn handle(&mut self, out: &mut impl Sink, name: &str, r: &mut Reader) -> Result<(), String> {
        let malformed = |e: proto::wire::WireError| format!("{name}: {e}");
        match name {
            "ClaimDailyTask" => {
                let claim = ClaimDailyTask::parse(r).map_err(malformed)?;
                self.update_task(out, claim.id, DailyTaskStatus::Claimed)
            }
            "ClaimRewardTrackPrize" => self.claim_prize(out, ClaimRewardTrackPrize::parse(r).map_err(malformed)?),
            "PurchaseRewardTrackPremium" => self.purchase(out, PurchaseRewardTrackPremium::parse(r).map_err(malformed)?),
            _ => self.send_tasks(out),
        }
    }
}
