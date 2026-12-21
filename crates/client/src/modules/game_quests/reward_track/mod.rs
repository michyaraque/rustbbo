mod bar;
mod confirmation;
mod details;
mod prize_layout;
mod prizes;
mod tasks;
mod theme;
mod views;
mod window;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    ClaimRewardTrackPrize, PurchaseRewardTrackPremium, RewardTrack, RewardTrackClaimResult, RewardTrackPremiumResult, RewardTrackProgress,
    RewardTrackTask, RewardTracks,
};
use proto::wire::Reader;

use self::confirmation::{Answer, Confirmation};
use self::window::{Click, Context, TrackWindow, Viewer, classify};
use super::locale::Locale;
use crate::content::UiContent;
use crate::content::localization::fill;
use crate::host::{Alert, AlertKind, Boot, Client, Ctx, Event, Frame};
use crate::imaging::product_icon::Catalogue;
use crate::session::notification::{Notification, NotificationIcon, NotificationStyle};
use crate::session::pending::TrackRewards;
use crate::windows::panel::{self, Drag};

const LINK: &str = "reward_track";
const OPEN: &str = "open";
const FREE_ICON: &str = "reward_track_free_track";
const PREMIUM_ICON: &str = "reward_track_premium_track";
const TASK_ICON: &str = "reward_track_tasks_";
const TASK_COMPLETED: &str = "reward_track.task.notification.completed";
const CLAIM_SUCCESS: &str = "reward_track.claim.notification.success";
const CLAIM_FAILED: &str = "reward_track.claim.notification.fail.";
const PREMIUM_SUCCESS: &str = "reward_track.premium.notification.success";
const PREMIUM_FAILED: &str = "reward_track.premium.notification.fail.";
const TRACK_COPIED: &str = "reward_track.debug.copy_track_id.success";
const TASK_COPIED: &str = "reward_track.debug.copy_task_id.success";
const RELOAD_TITLE: &str = "reward_track.reload.title";
const RELOAD_TEXT: &str = "reward_track.reload.desc";
const MILLISECONDS: f64 = 1000.0;

#[derive(Default)]
pub struct RewardTrackModule {
    tracks: Vec<RewardTrack>,
    views: Vec<TrackWindow>,
    active: Option<String>,
    confirmation: Option<Confirmation>,
    drags: [Drag; 2],
}

impl ModuleDef<Client> for RewardTrackModule {
    const MANIFEST: Manifest = Manifest::new("game_quests_reward_track")
        .views(views::VIEWS)
        .describe("Reward tracks: prizes, tasks, premium purchase, progress and claim notices")
        .deps(&["game_quests"])
        .autoload(42)
        .layer(110)
        .packets(&["RewardTracks", "RewardTrackProgress", "RewardTrackClaimResult", "RewardTrackPremiumPurchaseResult"]);
}

fn rewards(tracks: &[RewardTrack]) -> Vec<TrackRewards> {
    tracks
        .iter()
        .map(|t| TrackRewards { track: t.id.clone(), claimable: t.prizes.iter().filter(|p| p.is_claimable(t)).count() as i32 })
        .collect()
}

fn text(ctx: &Ctx, key: &str) -> String {
    ctx.state.boot.as_ref().and_then(|b| b.gamedata.texts.get(key)).unwrap_or_else(|| key.to_owned())
}

fn has_asset(ctx: &Ctx, name: &str) -> bool {
    ctx.state.boot.as_ref().is_some_and(|b| b.content.ui.url(name).is_some())
}

fn task_icon(ui: &UiContent, track: &str, task: &RewardTrackTask) -> String {
    let own = format!("{TASK_ICON}{track}_{}", task.id);
    if ui.url(&own).is_some() { own } else { format!("{TASK_ICON}{}", task.action.to_lowercase()) }
}

fn notify(ctx: &mut Ctx, text: String, icon: Option<&str>, link: Option<String>) {
    let mut notification = Notification::new(text, NotificationStyle::Info);
    if let Some(icon) = icon.filter(|i| has_asset(ctx, i)) {
        notification = notification.icon(NotificationIcon::Asset(icon.into()));
    }
    notification.link = link;
    ctx.emit(Event::Notify(notification));
}

fn with_context<T>(boot: &Boot, track: &str, now: f64, action: impl FnOnce(&Context) -> T) -> T {
    let ui = &boot.content.ui;
    action(&Context {
        catalogue: Catalogue { ui, chat: &boot.content.chat, gamedata: &boot.gamedata },
        task_icon: &|task| task_icon(ui, track, task),
        now: now * MILLISECONDS,
    })
}

fn viewer(ctx: &Ctx) -> Viewer {
    if ctx.state.me.as_ref().is_some_and(|me| me.is_employee()) { Viewer::Staff } else { Viewer::Player }
}

impl RewardTrackModule {
    fn track_mut(&mut self, id: &str) -> Option<&mut RewardTrack> {
        self.tracks.iter_mut().find(|t| t.id == id)
    }

    fn with_view(&mut self, ctx: &Ctx, id: &str, action: impl FnOnce(&mut TrackWindow, &RewardTrack, &Context)) {
        let track = self.tracks.iter().find(|t| t.id == id);
        let view = self.views.iter_mut().find(|v| v.track == id);
        if let (Some(boot), Some(track), Some(view)) = (ctx.state.boot.as_ref(), track, view) {
            with_context(boot, id, ctx.time(), |context| action(view, track, context));
        }
    }

    fn shown(&self) -> Option<&TrackWindow> {
        self.views.iter().find(|view| view.window.visible)
    }

    fn shown_mut(&mut self) -> Option<&mut TrackWindow> {
        self.views.iter_mut().find(|view| view.window.visible)
    }

    fn open(&mut self, ctx: &mut Ctx, id: &str) {
        let Some(track) = self.tracks.iter().find(|t| t.id == id) else { return };
        if !self.views.iter().any(|view| view.track == id) {
            let Some(boot) = ctx.state.boot.as_ref() else { return };
            let Some(view) = with_context(boot, id, ctx.time(), |context| TrackWindow::new(track, viewer(ctx), context)) else { return };
            self.views.push(view);
        }
        let mut location = None;
        if let Some(active) = self.active.replace(id.to_owned())
            && let Some(view) = self.views.iter_mut().find(|view| view.track == active)
        {
            let bounds = view.window.bounds();
            location = Some((bounds.x, bounds.y));
            view.window.visible = false;
        }
        if let Some(view) = self.views.iter_mut().find(|view| view.track == id) {
            view.place(location, ctx.state.screen.size());
            view.window.visible = true;
            ctx.state.ui.activate(view.window.id());
        }
    }

    fn replace(&mut self, ctx: &mut Ctx, list: RewardTracks) {
        let showing = self.shown().is_some();
        if list.reload || list.disabled || !self.tracks.is_empty() {
            self.views.clear();
            self.active = None;
            self.confirmation = None;
        }
        self.tracks = if list.disabled { Vec::new() } else { list.tracks };
        if list.reload && showing {
            let alert = Alert { kind: AlertKind::Alert, title: text(ctx, RELOAD_TITLE), summary: text(ctx, RELOAD_TEXT) };
            ctx.emit(Event::Alert(alert));
        }
    }

    fn progressed(&mut self, ctx: &mut Ctx, progress: &RewardTrackProgress) {
        let Some(track) = self.track_mut(&progress.track) else { return };
        let gained = progress.points - track.points;
        track.points = progress.points;
        let task = track.tasks.iter().position(|t| t.id == progress.task);
        if let Some(index) = task {
            track.tasks[index].progress = progress.progress;
        }
        self.with_view(ctx, &progress.track, |view, track, context| match task {
            Some(index) => view.progressed(track, index, context),
            None => view.points_changed(track, context),
        });
        let task = self.tracks.iter().find(|t| t.id == progress.track).zip(task).map(|(track, index)| &track.tasks[index]);
        if let (Some(task), Some(boot)) = (task.filter(|_| gained > 0), ctx.state.boot.as_ref()) {
            let icon = task_icon(&boot.content.ui, &progress.track, task);
            let text = fill(&text(ctx, TASK_COMPLETED), "points", &gained.to_string());
            notify(ctx, text, Some(&icon), Some(format!("{LINK}/{OPEN}/{}", progress.track)));
        }
    }

    fn claimed(&mut self, ctx: &mut Ctx, claim: &RewardTrackClaimResult) {
        if claim.result != RewardTrackClaimResult::SUCCESS {
            let text = text(ctx, &format!("{CLAIM_FAILED}{}", claim.result));
            return notify(ctx, text, None, None);
        }
        let Some(track) = self.track_mut(&claim.track) else { return };
        let prize = track.prizes.iter_mut().find(|p| p.id == claim.prize);
        let premium = prize.is_some_and(|p| {
            p.claimed = true;
            p.premium
        });
        self.with_view(ctx, &claim.track, TrackWindow::points_changed);
        notify(ctx, text(ctx, CLAIM_SUCCESS), Some(if premium { PREMIUM_ICON } else { FREE_ICON }), None);
    }

    fn premium_purchased(&mut self, ctx: &mut Ctx, purchase: &RewardTrackPremiumResult) {
        if purchase.result != RewardTrackPremiumResult::SUCCESS {
            if let Some(confirmation) = self.confirmation.as_mut() {
                confirmation.refused(ctx.time());
            }
            let text = text(ctx, &format!("{PREMIUM_FAILED}{}", purchase.result));
            return notify(ctx, text, None, None);
        }
        self.confirmation = None;
        let Some(track) = self.track_mut(&purchase.track) else { return };
        (track.premium, track.points) = (true, purchase.points);
        self.with_view(ctx, &purchase.track, TrackWindow::points_changed);
        notify(ctx, text(ctx, PREMIUM_SUCCESS), None, None);
    }

    fn confirm_premium(&mut self, ctx: &Ctx, id: &str) {
        let track = self.tracks.iter().find(|t| t.id == id);
        if let (Some(boot), Some(track)) = (ctx.state.boot.as_ref(), track) {
            self.confirmation = Some(Confirmation::new(track, &boot.content.ui, &Locale::new(&boot.gamedata)));
        }
    }

    fn claim(&mut self, ctx: &mut Ctx, id: &str, index: usize) {
        let Some(track) = self.tracks.iter().find(|t| t.id == id) else { return };
        let Some(prize) = track.prizes.get(index).filter(|prize| !prize.claimed) else { return };
        if prize.is_locked(track) {
            self.confirm_premium(ctx, id);
        } else if prize.is_claimable(track) {
            ctx.post(&ClaimRewardTrackPrize { track: id.to_owned(), prize: prize.id.clone() });
        }
    }

    fn click_confirmation(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> bool {
        let Some(confirmation) = self.confirmation.as_mut() else { return false };
        let Some(path) = panel::clicked(&confirmation.window, &ctx.state.ui, x, y) else { return false };
        match confirmation.answer(&path) {
            Some(Answer::Confirm) => {
                confirmation.wait();
                ctx.post(&PurchaseRewardTrackPremium { track: confirmation.track.clone() });
            }
            Some(Answer::Cancel) => self.confirmation = None,
            None => {}
        }
        true
    }

    fn copy(ctx: &mut Ctx, id: String, notice: &str) {
        if viewer(ctx) == Viewer::Staff {
            ctx.state.clipboard = Some(id);
            notify(ctx, text(ctx, notice), None, None);
        }
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if self.click_confirmation(ctx, x, y) {
            return;
        }
        let Some(view) = self.shown_mut() else { return };
        let Some(click) = panel::clicked(&view.window, &ctx.state.ui, x, y).and_then(|path| classify(&path)) else { return };
        let id = view.track.clone();
        match click {
            Click::Close => view.window.visible = false,
            Click::Hint => {
                if let Some(link) = view.hint() {
                    ctx.emit(Event::ClientLink(link.to_owned()));
                }
            }
            Click::TrackName => Self::copy(ctx, id, TRACK_COPIED),
            Click::TaskName => {
                let view = self.views.iter().find(|view| view.track == id);
                let track = self.tracks.iter().find(|track| track.id == id);
                if let Some(task) = view.zip(track).and_then(|(view, track)| view.selected_task(track)) {
                    Self::copy(ctx, task.id.clone(), TASK_COPIED);
                }
            }
            Click::Turn(turn) => self.with_view(ctx, &id, |view, track, context| view.turn(track, turn, context)),
            Click::Filter(filter) => self.with_view(ctx, &id, |view, track, context| view.set_filter(track, filter, context)),
            Click::Task(index) => self.with_view(ctx, &id, |view, track, context| view.select_task(track, index, context)),
            Click::Prize(index) => self.claim(ctx, &id, index),
            Click::Premium => self.confirm_premium(ctx, &id),
        }
    }

    fn press(&mut self, ctx: &Ctx, x: i32, y: i32) {
        let confirmation = self.confirmation.as_ref().map(|confirmation| &confirmation.window);
        let track = self.views.iter().map(|view| &view.window).find(|window| window.visible);
        for (drag, window) in self.drags.iter_mut().zip([confirmation, track]) {
            if window.is_some_and(|window| drag.press(window, &ctx.state.ui, x, y)) {
                return;
            }
        }
    }

    fn hover(&mut self, x: i32, y: i32) {
        if let Some(confirmation) = self.confirmation.as_mut() {
            self.drags[0].hover(&mut confirmation.window, x, y);
        }
        if let Some(view) = self.views.iter_mut().find(|view| view.window.visible) {
            self.drags[1].hover(&mut view.window, x, y);
            view.hover(x, y);
        }
    }
}

impl Module<Client> for RewardTrackModule {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "RewardTracks" => {
                let Ok(list) = RewardTracks::parse(r) else { return };
                self.replace(ctx, list);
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

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::ClientLink(link) => {
                let mut parts = link.split('/');
                if let (Some(LINK), Some(OPEN), Some(track)) = (parts.next(), parts.next(), parts.next()) {
                    self.open(ctx, track);
                }
            }
            &Event::Press { x, y } => self.press(ctx, x as i32, y as i32),
            &Event::Hover { x, y } => self.hover(x as i32, y as i32),
            Event::Release { .. } => self.drags.iter_mut().for_each(Drag::release),
            &Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            &Event::Wheel { steps, x, y } => {
                if let Some(view) = self.shown_mut() {
                    panel::wheel(&mut view.window, steps, x as i32, y as i32);
                }
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let now = ctx.time();
        for view in &mut self.views {
            view.advance(now * MILLISECONDS);
        }
        if let Some(confirmation) = self.confirmation.as_mut() {
            confirmation.advance(now);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        if let Some(view) = self.shown_mut() {
            view.draw(ui, ctx.state, frame);
        }
        if let Some(confirmation) = self.confirmation.as_mut() {
            confirmation.draw(ui, ctx.state, frame);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::messages::RewardTrackPrize;

    #[test]
    fn prizes_wait_when_their_points_are_reached_and_their_tier_is_owned() {
        let prize =
            |required_points, premium, claimed| RewardTrackPrize { required_points, premium, claimed, ..RewardTrackPrize::default() };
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
