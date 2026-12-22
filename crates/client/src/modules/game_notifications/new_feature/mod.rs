mod feature;
mod notice;
mod shade;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    ClaimOutcome, ClaimProduct, GetSecondsUntil, HasClaimedProduct, ProductClaimResult, ProductClaimState, RewardTracks, SecondsUntil,
};
use proto::wire::{Reader, WireResult};

use self::feature::{Feature, Target};
use self::notice::{Click, Notice, Timing};
use crate::engine::browser;
use crate::host::{Alert, AlertKind, Client, ConfirmAction, Ctx, Event, Frame};

const SECONDS_UNTIL: &str = "SecondsUntil";
const CLAIM_STATE: &str = "HasClaimedProductResponse";
const CLAIM_RESULT: &str = "ClaimProductResult";
const FIRST_DELAY: f32 = 2.0;
const RETRY_DELAY: f32 = 2.0;
const MAX_RETRIES: u32 = 3;
const CLAIM_LABEL: &str = "special_items.claim";

#[derive(Debug, Clone, PartialEq, Eq)]
struct Candidates {
    features: Vec<(usize, Feature)>,
    retries: u32,
}

#[derive(Default)]
pub struct NewFeatures {
    wait: Option<f32>,
    candidates: Option<Candidates>,
    tracks: Vec<(String, bool)>,
    settled: bool,
    notices: Vec<Notice>,
}

impl ModuleDef<Client> for NewFeatures {
    const MANIFEST: Manifest = Manifest::new("game_notifications_new_feature")
        .views(views::VIEWS)
        .describe("Notices under the purse that present the new features of the hotel")
        .deps(&["game_notifications"])
        .autoload(43)
        .packets(&["RewardTracks", "SecondsUntil", "HasClaimedProductResponse", "ClaimProductResult"])
        .layer(96);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Condition {
    Met,
    Unmet,
    Unknown,
}

fn condition(feature: &Feature, tracks: &[(String, bool)]) -> Condition {
    let Some(required) = &feature.required_track else { return Condition::Met };
    match tracks.iter().find(|(id, _)| id == required) {
        None => Condition::Unknown,
        Some((_, true)) => Condition::Unmet,
        Some((_, false)) => Condition::Met,
    }
}

impl NewFeatures {
    fn start(&mut self, ctx: &Ctx) {
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let features: Vec<(usize, Feature)> = Feature::active(&boot.gamedata.variables).into_iter().enumerate().collect();
        if !features.is_empty() {
            self.candidates = Some(Candidates { features, retries: 0 });
            self.wait = Some(FIRST_DELAY);
        }
        self.settled = self.candidates.is_none();
    }

    fn consider(&mut self, ctx: &mut Ctx) {
        let Some(Candidates { features, retries }) = self.candidates.take() else { return };
        let mut unknown = Vec::new();
        for (index, feature) in features {
            match condition(&feature, &self.tracks) {
                Condition::Met => self.present(ctx, Notice::new(feature, index)),
                Condition::Unknown => unknown.push((index, feature)),
                Condition::Unmet => {}
            }
        }
        if !unknown.is_empty() && retries < MAX_RETRIES {
            self.candidates = Some(Candidates { features: unknown, retries: retries + 1 });
            self.wait = Some(RETRY_DELAY);
        } else {
            self.tracks = Vec::new();
            self.settled = true;
        }
    }

    fn present(&mut self, ctx: &mut Ctx, mut notice: Notice) {
        for time in [&notice.feature.expiry, &notice.feature.count_down_to].into_iter().flatten() {
            ctx.post(&GetSecondsUntil(time.clone()));
        }
        if notice.timing() == Timing::Ready {
            Self::begin(ctx, &mut notice);
        }
        self.notices.push(notice);
    }

    fn begin(ctx: &mut Ctx, notice: &mut Notice) {
        if let Some(claim) = notice.feature.claim() {
            notice.asking = true;
            return ctx.post(&HasClaimedProduct(claim.to_owned()));
        }
        notice.show(ctx);
        if let Some(claim) = notice.feature.opens_until_claimed.clone() {
            notice.ask_auto_open();
            ctx.post(&HasClaimedProduct(claim));
        }
    }

    fn on_time(&mut self, ctx: &mut Ctx, answer: &SecondsUntil) {
        let now = ctx.time();
        for index in (0..self.notices.len()).rev() {
            let notice = &mut self.notices[index];
            if notice.timing() != Timing::Waiting {
                continue;
            }
            match notice.time(answer, now) {
                Timing::Waiting => {}
                Timing::Ready => Self::begin(ctx, notice),
                Timing::Expired => {
                    self.notices.remove(index);
                }
            }
        }
    }

    fn on_claim_state(&mut self, ctx: &mut Ctx, answer: &ProductClaimState) {
        for index in (0..self.notices.len()).rev() {
            let notice = &mut self.notices[index];
            if notice.asking && notice.feature.claim() == Some(&answer.claim) {
                notice.asking = false;
                if answer.claimed {
                    self.notices.remove(index).close(ctx.state);
                    continue;
                }
                notice.show(ctx);
                if notice.feature.opens_until_claimed.as_ref() == Some(&answer.claim) {
                    Self::open(ctx, notice);
                }
            } else if notice.feature.claim().is_none() && notice.feature.opens_until_claimed.as_ref() == Some(&answer.claim) {
                notice.auto_open_answer(answer.claimed);
            }
        }
    }

    fn on_claim_result(&mut self, ctx: &mut Ctx, result: &ProductClaimResult) {
        for index in (0..self.notices.len()).rev() {
            let notice = &mut self.notices[index];
            if notice.feature.claim() == Some(&result.claim) {
                notice.claiming = false;
                if result.outcome != ClaimOutcome::Failed {
                    self.notices.remove(index).close(ctx.state);
                }
            } else if notice.feature.opens_until_claimed.as_ref() == Some(&result.claim)
                && matches!(result.outcome, ClaimOutcome::Claimed | ClaimOutcome::AlreadyClaimed)
            {
                notice.stop_auto_open();
            }
        }
    }

    fn receive(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) -> WireResult<()> {
        match name {
            SECONDS_UNTIL if !self.notices.is_empty() => self.on_time(ctx, &SecondsUntil::parse(r)?),
            CLAIM_STATE => self.on_claim_state(ctx, &ProductClaimState::parse(r)?),
            CLAIM_RESULT => self.on_claim_result(ctx, &ProductClaimResult::parse(r)?),
            SECONDS_UNTIL => {}
            _ if !self.settled => {
                self.tracks = RewardTracks::parse(r)?.tracks.into_iter().map(|track| (track.id, track.complete)).collect();
            }
            _ => {}
        }
        Ok(())
    }

    fn open(ctx: &mut Ctx, notice: &mut Notice) {
        notice.opened();
        match &notice.feature.target {
            Target::Claim(claim) => {
                if !notice.asking && !notice.claiming {
                    Self::ask_claim(ctx, claim, notice.index);
                }
            }
            Target::Client(link) => ctx.emit(Event::ClientLink(link.clone())),
            Target::Web(page) => browser::open(page),
            Target::Nothing => {}
        }
    }

    fn ask_claim(ctx: &mut Ctx, claim: &str, index: usize) {
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let text = |key: &str| boot.gamedata.texts.get(key).filter(|text| !text.is_empty());
        let texts = (text(&format!("claim_product.{claim}.title")), text(&format!("claim_product.{claim}.desc")), text(CLAIM_LABEL));
        let (Some(title), Some(summary), Some(ok)) = texts else { return };
        let action = ConfirmAction::ClaimFeature(index);
        ctx.emit(Event::ConfirmWithdrawn(action));
        ctx.emit(Event::Alert(Alert { kind: AlertKind::ConfirmLabelled { action, ok, cancel: None }, title, summary }));
    }

    fn claim(&mut self, ctx: &mut Ctx, index: usize) {
        let Some(notice) = self.notices.iter_mut().find(|notice| notice.index == index) else { return };
        if let Some(claim) = notice.feature.claim() {
            ctx.post(&ClaimProduct(claim.to_owned()));
            notice.claiming = true;
        }
    }
}

impl Module<Client> for NewFeatures {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if let Err(e) = self.receive(ctx, name, r) {
            log::warn!("{name}: {e}");
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::Authenticated { .. } => return self.start(ctx),
            Event::Confirmed(ConfirmAction::ClaimFeature(index)) => return self.claim(ctx, index),
            _ => {}
        }
        for index in 0..self.notices.len() {
            match self.notices[index].event(ctx.state, event) {
                Some(Click::Open) => return Self::open(ctx, &mut self.notices[index]),
                Some(Click::Cancel) => return self.notices.remove(index).close(ctx.state),
                None => {}
            }
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        if let Some(left) = self.wait.as_mut() {
            *left -= dt;
            if *left <= 0.0 {
                self.wait = None;
                self.consider(ctx);
            }
        }
        let now = ctx.time();
        for index in (0..self.notices.len()).rev() {
            if self.notices[index].has_expired(now) {
                ctx.emit(Event::ConfirmWithdrawn(ConfirmAction::ClaimFeature(self.notices[index].index)));
                self.notices.remove(index).close(ctx.state);
            } else if self.notices[index].opens_by_itself(ctx.state, dt) {
                Self::open(ctx, &mut self.notices[index]);
            }
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        for notice in &mut self.notices {
            notice.draw(ctx, frame);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use assets::gamedata::Variables;

    #[test]
    fn a_track_condition_waits_until_the_track_is_known() {
        let variables =
            Variables::parse("notifications.new_feature.active=a,b\nnotifications.new_feature.condition.a=reward_track_incomplete:spring");
        let features = Feature::active(&variables);
        let tracks = |complete| vec![("spring".to_owned(), complete)];
        assert_eq!(condition(&features[0], &[]), Condition::Unknown);
        assert_eq!(condition(&features[0], &tracks(true)), Condition::Unmet);
        assert_eq!(condition(&features[0], &tracks(false)), Condition::Met);
        assert_eq!(condition(&features[1], &[]), Condition::Met);
    }
}
