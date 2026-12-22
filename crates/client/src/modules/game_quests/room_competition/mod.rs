mod panel;
mod required;
mod texts;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    CompetitionEntrySubmitResult, CompetitionVotingInfo, ConfirmLevel, EntryResult, RoomCompetitionInit, SubmitRoomToCompetition,
    SubscriptionInfo, SubscriptionResponse, VoteForRoom, VotingResult,
};
use proto::wire::{Reader, WireResult};

use self::panel::{BUTTON, CLOSE_REGION, FORGET_REGION, INFO_REGION, InfoLink, Panel};
use self::texts::{Mode, Texts};
use super::locale::Locale;
use crate::host::{Client, Ctx, Event, Frame};
use crate::session::talents;
use crate::windows::panel::{clicked, has};

const NEW_IDENTITY: &str = "new.identity";
const NEW_IDENTITY_HIDES: &str = "new.identity.hide.ui";
const HIDE_SECONDS: f64 = 3.0;
const TALENTS_SOURCE: &str = "roomcompetition";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Vote,
    Submit(ConfirmLevel),
    Close,
}

struct Entry {
    link: InfoLink,
    action: Option<Action>,
}

fn entry(result: EntryResult) -> Option<Entry> {
    let (link, action) = match result {
        EntryResult::AskForConfirm => (InfoLink::None, Some(Action::Submit(ConfirmLevel::Commit))),
        EntryResult::AskForAcceptRules => (InfoLink::HotelView, Some(Action::Submit(ConfirmLevel::NotSubmitted))),
        EntryResult::AskForSubmit => (InfoLink::HotelView, Some(Action::Submit(ConfirmLevel::NotConfirmed))),
        EntryResult::PrerequisitesNotMet => (InfoLink::Catalog, None),
        EntryResult::Submitted => (InfoLink::HotelView, Some(Action::Close)),
        EntryResult::DoorNotOpen => (InfoLink::None, None),
        EntryResult::RoomTooOld | EntryResult::Other(_) => return None,
    };
    Some(Entry { link, action })
}

#[derive(Default)]
pub struct RoomCompetition {
    panel: Option<Panel>,
    mode: Mode,
    goal: String,
    votes: i32,
    action: Option<Action>,
    result: Option<EntryResult>,
    hide_at: Option<f64>,
    forgotten: bool,
}

impl ModuleDef<Client> for RoomCompetition {
    const MANIFEST: Manifest = Manifest::new("game_quests_room_competition")
        .views(views::VIEWS)
        .describe("Room competition bar: voting for a room and submitting your own")
        .deps(&["game_quests"])
        .autoload(42)
        .layer(100)
        .packets(&[
            "CompetitionVotingInfo",
            "CompetitionEntrySubmitResult",
            "RoomEntryInfo",
            "ObjectAdd",
            "ObjectRemove",
            "ObjectRemoveMultiple",
            "RoomSettingsSaved",
            "ScrSendUserInfo",
        ]);
}

impl RoomCompetition {
    fn shown(&mut self) -> Option<&mut Panel> {
        self.panel.as_mut().filter(|panel| panel.window.visible)
    }

    fn close(&mut self) {
        if let Some(panel) = self.panel.as_mut() {
            panel.window.visible = false;
        }
        self.goal.clear();
    }

    fn refresh(&mut self, ctx: &mut Ctx, mode: Mode, goal: String, result: i32) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        (self.mode, self.goal) = (mode, goal);
        self.hide_at = None;
        if self.panel.is_none() {
            self.panel = Panel::open(ctx.state);
        }
        if let Some(panel) = self.panel.as_mut() {
            let texts = Texts { texts: &boot.gamedata.texts, mode, result, goal: &self.goal, votes: self.votes };
            panel.refresh(ctx.state, &boot, &texts);
        }
    }

    fn voting(&mut self, ctx: &mut Ctx, info: CompetitionVotingInfo) {
        let allowed = info.result == VotingResult::Allowed;
        self.votes = info.votes_left;
        self.refresh(ctx, Mode::Vote, info.goal_code, info.result.code());
        self.action = Some(Action::Vote);
        if let Some(panel) = self.panel.as_mut() {
            panel.link_info(if info.result == VotingResult::PerkMissing { InfoLink::Talents } else { InfoLink::Ignored });
            panel.show_button(info.votes_left > 0 && allowed);
            panel.show_button_info(allowed);
        }
    }

    fn submission(&mut self, ctx: &mut Ctx, result: &CompetitionEntrySubmitResult) {
        if result.result == EntryResult::RoomTooOld {
            return;
        }
        self.refresh(ctx, Mode::Submit, result.goal_code.clone(), result.result.code());
        self.result = Some(result.result);
        let (Some(panel), Some(entry)) = (self.panel.as_mut(), entry(result.result)) else { return };
        panel.link_info(entry.link);
        panel.show_button(entry.action.is_some());
        self.action = entry.action;
        if result.result == EntryResult::PrerequisitesNotMet {
            panel.require(result);
        }
    }

    fn room_entered(&mut self, ctx: &mut Ctx) {
        self.close();
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let old_identity = Locale::new(&boot.gamedata).integer(NEW_IDENTITY, 0) == 0;
        if !self.forgotten && (old_identity || !boot.gamedata.variables.boolean(NEW_IDENTITY_HIDES)) {
            ctx.post(&RoomCompetitionInit);
        }
    }

    fn room_changed(&mut self, ctx: &mut Ctx) {
        if self.mode == Mode::Submit && self.shown().is_some() {
            ctx.post(&SubmitRoomToCompetition { goal_code: self.goal.clone(), level: ConfirmLevel::NotAccepted });
        }
    }

    fn receive(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) -> WireResult<()> {
        match name {
            "CompetitionVotingInfo" => self.voting(ctx, CompetitionVotingInfo::parse(r)?),
            "CompetitionEntrySubmitResult" => self.submission(ctx, &CompetitionEntrySubmitResult::parse(r)?),
            "RoomEntryInfo" => self.room_entered(ctx),
            "ScrSendUserInfo" => {
                let info = SubscriptionInfo::parse(r)?;
                if info.vip && info.response == SubscriptionResponse::Purchase {
                    ctx.post(&RoomCompetitionInit);
                }
            }
            _ => self.room_changed(ctx),
        }
        Ok(())
    }

    fn follow_info(&self, ctx: &mut Ctx) {
        match self.panel.as_ref().map_or(InfoLink::None, |panel| panel.info) {
            InfoLink::None | InfoLink::Ignored => {}
            InfoLink::Talents => talents::open_track(ctx, talents::current_track(ctx.state), TALENTS_SOURCE),
            InfoLink::HotelView => ctx.emit(Event::LeaveToHotelView),
            InfoLink::Catalog => {
                let page = ctx.state.boot.as_ref().and_then(|boot| {
                    let key = format!("competition.{}.catalogPage", self.goal);
                    boot.gamedata.variables.get(&key)
                });
                ctx.emit(Event::OpenCatalogPage(page.unwrap_or_default()));
            }
        }
    }

    fn act(&mut self, ctx: &mut Ctx) {
        match self.action {
            Some(Action::Vote) => ctx.post(&VoteForRoom(self.goal.clone())),
            Some(Action::Submit(level)) => ctx.post(&SubmitRoomToCompetition { goal_code: self.goal.clone(), level }),
            Some(Action::Close) => self.dismiss(ctx),
            None => {}
        }
    }

    fn dismiss(&mut self, ctx: &mut Ctx) {
        if self.mode == Mode::Submit && self.result == Some(EntryResult::Submitted) {
            self.close();
            return;
        }
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let farewell = Locale::new(&boot.gamedata).key(&format!("roomcompetition.dontshowagain.info.{}", self.mode.code()));
        if let Some(panel) = self.panel.as_mut() {
            panel.say_farewell(farewell);
        }
        self.hide_at = Some(ctx.time() + HIDE_SECONDS);
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(path) = self.shown().and_then(|panel| clicked(&panel.window, &ctx.state.ui, x, y)) else { return };
        if has(&path, FORGET_REGION) {
            self.forgotten = true;
            self.close();
        } else if has(&path, CLOSE_REGION) {
            self.dismiss(ctx);
        } else if has(&path, BUTTON) {
            self.act(ctx);
        } else if has(&path, INFO_REGION) {
            self.follow_info(ctx);
        }
    }
}

impl Module<Client> for RoomCompetition {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if let Err(e) = self.receive(ctx, name, r) {
            log::warn!("{name}: {e}");
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::RoomLeft => self.close(),
            Event::RoomCompetitionAllowed => self.forgotten = false,
            Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            Event::Hover { x, y } => {
                if let Some(panel) = self.shown() {
                    panel.window.hover(x as i32, y as i32, false);
                }
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let now = ctx.time();
        if self.hide_at.take_if(|at| *at <= now).is_some() {
            self.close();
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        if let Some(panel) = self.shown() {
            panel.draw(ctx.state, &boot.gamedata, frame);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_answer_leads_to_the_next_step() {
        let action = |result| entry(result).and_then(|entry| entry.action);
        assert_eq!(action(EntryResult::AskForAcceptRules), Some(Action::Submit(ConfirmLevel::NotSubmitted)));
        assert_eq!(action(EntryResult::AskForSubmit), Some(Action::Submit(ConfirmLevel::NotConfirmed)));
        assert_eq!(action(EntryResult::AskForConfirm), Some(Action::Submit(ConfirmLevel::Commit)));
        assert_eq!(action(EntryResult::Submitted), Some(Action::Close));
        assert_eq!(action(EntryResult::PrerequisitesNotMet), None);
        assert!(entry(EntryResult::RoomTooOld).is_none());
    }
}
