use framework::{Manifest, Module, ModuleDef};
use proto::messages::{RewardTrack, RewardTrackClaimResult, RewardTrackPremiumResult, RewardTrackPrize, RewardTrackProgress, RewardTrackTask};
use proto::wire::Reader;

use crate::content::localization::fill;
use crate::host::{Client, Ctx, Event};
use crate::session::notification::{Notification, NotificationIcon, NotificationStyle};
use crate::session::pending::TrackRewards;

const FREE_ICON: &str = "reward_track_free_track";
const PREMIUM_ICON: &str = "reward_track_premium_track";
const TASK_ICON: &str = "reward_track_tasks_";
const TASK_COMPLETED: &str = "reward_track.task.notification.completed";
const CLAIM_SUCCESS: &str = "reward_track.claim.notification.success";
const CLAIM_FAILED: &str = "reward_track.claim.notification.fail.";
const PREMIUM_SUCCESS: &str = "reward_track.premium.notification.success";
const PREMIUM_FAILED: &str = "reward_track.premium.notification.fail.";

#[derive(Default)]
pub struct RewardTrackModule {
    tracks: Vec<RewardTrack>,
}

impl ModuleDef<Client> for RewardTrackModule {
    const MANIFEST: Manifest = Manifest::new("game_quests_reward_track")
        .describe("Reward tracks: claimable prizes, progress and claim notices")
        .deps(&["game_quests"])
        .autoload(42)
        .packets(&["RewardTracks", "RewardTrackProgress", "RewardTrackClaimResult", "RewardTrackPremiumPurchaseResult"]);
}

fn claimable(track: &RewardTrack, prize: &RewardTrackPrize) -> bool {
    !prize.claimed && (track.premium || !prize.premium) && track.points >= prize.required_points
}

fn rewards(tracks: &[RewardTrack]) -> Vec<TrackRewards> {
    tracks
        .iter()
        .map(|t| TrackRewards { track: t.id.clone(), claimable: t.prizes.iter().filter(|p| claimable(t, p)).count() as i32 })
        .collect()
}

fn text(ctx: &Ctx, key: &str) -> String {
    ctx.state.boot.as_ref().and_then(|b| b.gamedata.texts.get(key)).unwrap_or_else(|| key.to_string())
}

fn has_asset(ctx: &Ctx, name: &str) -> bool {
    ctx.state.boot.as_ref().is_some_and(|b| b.content.ui.url(name).is_some())
}

fn task_icon(ctx: &Ctx, track: &str, task: &RewardTrackTask) -> String {
    let own = format!("{TASK_ICON}{track}_{}", task.id);
    if has_asset(ctx, &own) { own } else { format!("{TASK_ICON}{}", task.action.to_lowercase()) }
}

fn notify(ctx: &mut Ctx, text: String, icon: Option<&str>, link: Option<String>) {
    let mut notification = Notification::new(text, NotificationStyle::Info);
    if let Some(icon) = icon.filter(|i| has_asset(ctx, i)) {
        notification = notification.icon(NotificationIcon::Asset(icon.into()));
    }
    notification.link = link;
    ctx.emit(Event::Notify(notification));
}

impl RewardTrackModule {
    fn track(&mut self, id: &str) -> Option<&mut RewardTrack> {
        self.tracks.iter_mut().find(|t| t.id == id)
    }

    fn progressed(&mut self, ctx: &mut Ctx, progress: &RewardTrackProgress) {
        let Some(track) = self.track(&progress.track) else { return };
        let gained = progress.points - track.points;
        track.points = progress.points;
        let Some(task) = track.tasks.iter_mut().find(|t| t.id == progress.task) else { return };
        task.progress = progress.progress;
        if gained > 0 {
            let icon = task_icon(ctx, &progress.track, task);
            let text = fill(&text(ctx, TASK_COMPLETED), "points", &gained.to_string());
            notify(ctx, text, Some(&icon), Some(format!("reward_track/open/{}", progress.track)));
        }
    }

    fn claimed(&mut self, ctx: &mut Ctx, claim: &RewardTrackClaimResult) {
        if claim.result != RewardTrackClaimResult::SUCCESS {
            let text = text(ctx, &format!("{CLAIM_FAILED}{}", claim.result));
            return notify(ctx, text, None, None);
        }
        let Some(track) = self.track(&claim.track) else { return };
        let prize = track.prizes.iter_mut().find(|p| p.id == claim.prize);
        let premium = prize.is_some_and(|p| {
            p.claimed = true;
            p.premium
        });
        notify(ctx, text(ctx, CLAIM_SUCCESS), Some(if premium { PREMIUM_ICON } else { FREE_ICON }), None);
    }

    fn premium_purchased(&mut self, ctx: &mut Ctx, purchase: &RewardTrackPremiumResult) {
        if purchase.result != RewardTrackPremiumResult::SUCCESS {
            let text = text(ctx, &format!("{PREMIUM_FAILED}{}", purchase.result));
            return notify(ctx, text, None, None);
        }
        let Some(track) = self.track(&purchase.track) else { return };
        (track.premium, track.points) = (true, purchase.points);
        notify(ctx, text(ctx, PREMIUM_SUCCESS), None, None);
    }
}

impl Module<Client> for RewardTrackModule {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "RewardTracks" => {
                let Ok(list) = proto::messages::RewardTracks::parse(r) else { return };
                self.tracks = if list.disabled { Vec::new() } else { list.tracks };
            }
            "RewardTrackProgress" => {
                let Ok(progress) = RewardTrackProgress::parse(r) else { return };
                self.progressed(ctx, &progress);
            }
            "RewardTrackClaimResult" => {
                let Ok(claim) = RewardTrackClaimResult::parse(r) else { return };
                self.claimed(ctx, &claim);
            }
            _ => {
                let Ok(purchase) = RewardTrackPremiumResult::parse(r) else { return };
                self.premium_purchased(ctx, &purchase);
            }
        }
        ctx.state.pending.set_reward_tracks(rewards(&self.tracks));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prizes_wait_when_their_points_are_reached_and_their_tier_is_owned() {
        let prize = |required_points, premium, claimed| RewardTrackPrize { required_points, premium, claimed, ..RewardTrackPrize::default() };
        let mut track = RewardTrack {
            id: "spring".into(),
            points: 20,
            prizes: vec![prize(10, false, true), prize(20, false, false), prize(20, true, false), prize(30, false, false)],
            ..RewardTrack::default()
        };
        assert_eq!(rewards(std::slice::from_ref(&track)), vec![TrackRewards { track: "spring".into(), claimable: 1 }]);
        track.premium = true;
        assert_eq!(rewards(&[track])[0].claimable, 2);
    }
}
