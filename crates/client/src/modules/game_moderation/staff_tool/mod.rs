mod sounds;
mod view;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::RequestBadge;

use self::sounds::{Beat, Tune};
use self::view::{Counter, DURATION, Input, StaffClick, StaffWindow, Tab};
use super::field::Typing;
use crate::windows::menu::{Menu, MenuClick};
use super::shelf::{Shelf, instantiate};
use crate::content::localization::fill;
use crate::host::{Alert, AlertKind, Client, ConfirmAction, Ctx, Event, FRANK, Frame, Notice};
use crate::modules::game_sound::{SoundRequest, Volumes};
use crate::session::notification::{Notification, NotificationStyle};

pub const NAME: &str = "game_moderation_staff_tool";
const VIEW: &str = "new_moderation_tool";
const SHORTEST_WARNING: usize = 50;
const LONGEST_WARNING: usize = 40;
const QUIETEST: f32 = 0.4;
const LOUDEST: f32 = 0.6;
const EVERY_STEP: u8 = 31;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StaffStep {
    Ban,
    Warning,
    Furni,
}

#[derive(Default)]
pub struct StaffTool {
    shelf: Shelf<StaffWindow>,
    menu: Menu,
    typing: Typing,
    done: u8,
    short_warned: bool,
    long_warned: bool,
    tune: Option<(Tune, Volumes)>,
}

impl ModuleDef<Client> for StaffTool {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("The pretended moderation tool of the hotel events")
        .deps(&["game_moderation"])
        .layer(153);
}

fn text(ctx: &Ctx, key: &str, parameters: &[(&str, &str)]) -> String {
    let text = ctx.state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(key)).unwrap_or_default();
    parameters.iter().fold(text, |text, (name, value)| fill(&text, name, value))
}

fn own_name(ctx: &Ctx) -> String {
    ctx.state.me.as_ref().map(|me| me.name.clone()).unwrap_or_default()
}

fn ask(ctx: &mut Ctx, kind: AlertKind, title: &str, summary: String) {
    ctx.emit(Event::Alert(Alert { kind, title: title.into(), summary }));
}

fn request_badge(ctx: &mut Ctx, code: String) {
    if !code.is_empty() {
        ctx.post(&RequestBadge(code));
    }
}

impl StaffTool {
    fn complete(&mut self, ctx: &mut Ctx, step: Tab) {
        self.done |= 1 << step as u8;
        if self.done & EVERY_STEP == EVERY_STEP {
            let code = std::mem::take(&mut ctx.state.moderation.badge_codes.finished);
            request_badge(ctx, code);
        }
    }

    fn close(&mut self, ctx: &mut Ctx) {
        if self.done == 0 {
            let code = std::mem::take(&mut ctx.state.moderation.badge_codes.untouched);
            request_badge(ctx, code);
        }
        self.shelf.remove(0);
    }

    fn warn(&mut self, ctx: &mut Ctx, length: usize) {
        let (key, limit) = if length < SHORTEST_WARNING {
            self.short_warned = true;
            ("moderation.warning.send.validation_short", SHORTEST_WARNING)
        } else {
            self.long_warned = true;
            ("moderation.warning.send.validation_long", LONGEST_WARNING)
        };
        let summary = text(ctx, key, &[("x", &limit.to_string())]);
        ask(ctx, AlertKind::AlertThen(ConfirmAction::StaffTool(StaffStep::Warning)), "${moderation.warning.send.warn_title}", summary);
    }

    fn play_tune(&mut self, ctx: &mut Ctx) {
        let volumes = ctx.state.sound.volumes;
        let generic = volumes.generic.clamp(QUIETEST, LOUDEST);
        ctx.emit(Event::Sound(SoundRequest::PreviewVolumes(Volumes { generic, ..volumes })));
        self.tune = Some((Tune::start(ctx.time()), volumes));
    }

    fn perform(&mut self, ctx: &mut Ctx, tab: Tab) {
        let name = own_name(ctx);
        let Some(staff) = self.shelf.get_mut(0) else { return };
        match tab {
            Tab::Ban => {
                let duration = staff.prepare_ban(&name);
                let action = if staff.is_unban_chosen() { "UNBAN" } else { "BAN" };
                let parameters = [("action", action), ("user", name.as_str()), ("duration", duration.as_str())];
                let summary = text(ctx, "moderation.ban_management.do.desc", &parameters);
                let kind = AlertKind::ConfirmThen(ConfirmAction::StaffTool(StaffStep::Ban));
                ask(ctx, kind, "${moderation.ban_management.do.title}", summary);
            }
            Tab::HotelAlert => {
                let summary = staff.text(Input::HotelAlert).to_owned();
                staff.write(Input::HotelAlert, "");
                let notice = Notice { illustration: Some(FRANK), ..Notice::default() };
                ask(ctx, AlertKind::Notice(Box::new(notice)), "${notifications.broadcast.title}", summary);
                self.complete(ctx, tab);
            }
            Tab::Warning => {
                let length = staff.text(Input::Warning).chars().count();
                self.warn(ctx, length);
            }
            Tab::Coins => {
                staff.set_amount(Counter::Coins, 1);
                staff.allow_coins(false);
                self.play_tune(ctx);
            }
            Tab::Furni => {
                let kind = AlertKind::AlertThen(ConfirmAction::StaffTool(StaffStep::Furni));
                ask(ctx, kind, "${error.title}", "${moderation.give_furni.too_many_requests}".into());
            }
        }
    }

    fn answered(&mut self, ctx: &mut Ctx, step: StaffStep) {
        match step {
            StaffStep::Ban => self.complete(ctx, Tab::Ban),
            StaffStep::Furni => self.complete(ctx, Tab::Furni),
            StaffStep::Warning if self.short_warned && self.long_warned => self.complete(ctx, Tab::Warning),
            StaffStep::Warning => {}
        }
    }

    fn open_tab(&mut self, ctx: &Ctx, tab: Tab) {
        let name = own_name(ctx);
        let Some(staff) = self.shelf.get_mut(0) else { return };
        staff.show(Some(tab));
        match tab {
            Tab::Coins => staff.write_coins_user(&name),
            Tab::Furni => staff.write(Input::FurniUser, &name),
            Tab::Ban | Tab::HotelAlert | Tab::Warning => {}
        }
    }

    fn input(&mut self, ctx: &mut Ctx, event: &Event) {
        self.menu.track(event);
        let shelf = &self.shelf;
        match self.menu.click(event, |_, menu| shelf.get(0)?.window.rect_of(menu)) {
            MenuClick::Chosen(choice) => {
                if let Some(menu) = self.shelf.get_mut(0).and_then(|staff| staff.window.node_mut(DURATION)) {
                    ui::dropmenu::select(menu, choice.index);
                }
                return;
            }
            MenuClick::Dismissed => return,
            MenuClick::Elsewhere => {}
        }
        let Some(click) = self.shelf.handle(&ctx.state.ui, event).and_then(|click| view::classify(&click.path)) else { return };
        let Some(staff) = self.shelf.get_mut(0) else { return };
        match click {
            StaffClick::Close => self.close(ctx),
            StaffClick::Return => staff.show(None),
            StaffClick::Open(tab) => self.open_tab(ctx, tab),
            StaffClick::Perform(tab) => self.perform(ctx, tab),
            StaffClick::Input(input) => staff.focus(ctx, &mut self.typing, input),
            StaffClick::Step(counter, by) => staff.step(counter, by),
            StaffClick::Radio(radio) => staff.choose_radio(radio),
            StaffClick::Durations => self.menu.open(ctx, &staff.window, DURATION),
        }
    }

    fn follow_tune(&mut self, ctx: &mut Ctx) {
        while let Some((beat, volumes)) = self.tune.as_mut().and_then(|(tune, volumes)| Some((tune.next(ctx.time())?, *volumes))) {
            match beat {
                Beat::Sound(cue) => ctx.emit(Event::Sound(SoundRequest::Play(cue))),
                Beat::Middle => {
                    ctx.emit(Event::Notify(Notification::new("${generic.is_this_trax}", NotificationStyle::SoundMachine)));
                }
                Beat::End => {
                    self.tune = None;
                    if let Some(staff) = self.shelf.get_mut(0) {
                        staff.allow_coins(true);
                    }
                    ctx.emit(Event::Sound(SoundRequest::PreviewVolumes(volumes)));
                    self.complete(ctx, Tab::Coins);
                }
            }
        }
    }
}

impl Module<Client> for StaffTool {
    fn load(&mut self, ctx: &mut Ctx) {
        if let Some(root) = instantiate(ctx, VIEW) {
            self.shelf.put(StaffWindow::new(root));
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::Confirmed(ConfirmAction::StaffTool(step)) | Event::Dismissed(ConfirmAction::StaffTool(step)) => self.answered(ctx, step),
            _ => self.input(ctx, event),
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        self.follow_tune(ctx);
        if let Some(staff) = self.shelf.get_mut(0) {
            staff.sync(ctx, &self.typing);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.shelf.draw(ctx, frame);
        self.menu.draw(ctx, frame);
    }
}
