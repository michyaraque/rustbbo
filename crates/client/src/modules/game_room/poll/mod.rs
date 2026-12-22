mod offer;
mod question;
mod questionnaire;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{PollContents, PollOffer};
use proto::wire::{Reader, WireResult};
use ui::window::Window;

use self::offer::{OfferDialog, Reply};
use self::question::{Outcome, QuestionDialog};
use crate::host::{Alert, AlertKind, Client, Ctx, Event, Frame};
use crate::windows::WindowPainter;
use crate::windows::dialog::Dialog;

const NAME: &str = "game_room_poll";
const FIELD: &str = "answer";
const ERROR_TITLE: &str = "${win_error}";
const ERROR_TEXT: &str = "???";
const THANKS_TITLE: &str = "${poll_thanks_title}";

fn label(ctx: &Ctx, window: &mut Window, button: &str, key: &str) {
    let text = ctx.state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(key));
    if let Some(button) = window.node_mut(button) {
        button.set_caption(text.as_deref().unwrap_or(key));
    }
}

struct Session {
    poll_id: i32,
    offer: Option<OfferDialog>,
    questions: Option<QuestionDialog>,
    end_message: String,
}

impl Session {
    fn dialogs(&mut self) -> impl Iterator<Item = &mut Dialog> {
        let offer = self.offer.iter_mut().map(|offer| &mut offer.dialog);
        let questions = self.questions.iter_mut().flat_map(|open| std::iter::once(&mut open.dialog).chain(open.confirm.as_mut()));
        offer.chain(questions)
    }
}

#[derive(Default)]
pub struct Polls {
    sessions: Vec<Session>,
}

impl ModuleDef<Client> for Polls {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Polls offered in a room")
        .deps(&["game_room"])
        .autoload(40)
        .layer(113)
        .packets(&["PollOffer", "PollContents", "PollError"]);
}

impl Polls {
    fn offer(&mut self, ctx: &mut Ctx, offer: PollOffer) {
        let poll_id = offer.id;
        let dialog = OfferDialog::open(ctx, offer);
        match self.sessions.iter_mut().find(|session| session.poll_id == poll_id) {
            Some(session) => session.offer = dialog,
            None => self.sessions.push(Session { poll_id, offer: dialog, questions: None, end_message: String::new() }),
        }
    }

    fn ask(&mut self, ctx: &mut Ctx, contents: PollContents) {
        let Some(at) = self.sessions.iter().position(|session| session.poll_id == contents.id) else { return };
        self.leave(ctx, at);
        let session = &mut self.sessions[at];
        session.offer = None;
        session.end_message.clone_from(&contents.end_message);
        session.questions = QuestionDialog::open(ctx, contents);
        if session.questions.is_none() {
            self.finish(ctx, at);
        }
    }

    fn leave(&mut self, ctx: &mut Ctx, at: usize) {
        if let Some(open) = self.sessions[at].questions.as_mut() {
            open.leave_field(ctx);
        }
    }

    fn finish(&mut self, ctx: &mut Ctx, at: usize) {
        let summary = self.sessions.remove(at).end_message;
        ctx.emit(Event::Alert(Alert { kind: AlertKind::Alert, title: THANKS_TITLE.into(), summary }));
    }

    fn cancel(&mut self, ctx: &mut Ctx, at: usize) {
        self.leave(ctx, at);
        self.sessions.remove(at);
    }

    fn clear(&mut self, ctx: &mut Ctx) {
        for at in (0..self.sessions.len()).rev() {
            self.cancel(ctx, at);
        }
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        for at in 0..self.sessions.len() {
            let session = &mut self.sessions[at];
            let path = session.offer.as_ref().and_then(|offer| offer.dialog.clicked(&ctx.state.ui, x, y));
            if let (Some(offer), Some(path)) = (session.offer.as_mut(), path) {
                if offer.click(ctx, &path) == Some(Reply::Dismissed) {
                    self.cancel(ctx, at);
                }
                return;
            }
            match session.questions.as_mut().map_or(Outcome::Kept, |open| open.click(ctx, x, y)) {
                Outcome::Kept => {}
                Outcome::Finished => return self.finish(ctx, at),
                Outcome::Cancelled => return self.cancel(ctx, at),
            }
        }
    }

    fn handle(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) -> WireResult<()> {
        match name {
            "PollOffer" => self.offer(ctx, PollOffer::parse(r)?),
            "PollContents" => self.ask(ctx, PollContents::parse(r)?),
            _ => ctx.emit(Event::Alert(Alert { kind: AlertKind::Alert, title: ERROR_TITLE.into(), summary: ERROR_TEXT.into() })),
        }
        Ok(())
    }
}

impl Module<Client> for Polls {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if ctx.state.room.is_none() {
            return;
        }
        if let Err(error) = self.handle(ctx, name, r) {
            log::warn!("{name}: {error}");
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if self.sessions.is_empty() {
            return;
        }
        match *event {
            Event::RoomLeft | Event::RoomSessionStarted { .. } => self.clear(ctx),
            Event::Press { x, y } => {
                for dialog in self.sessions.iter_mut().flat_map(Session::dialogs) {
                    dialog.press(&ctx.state.ui, x as i32, y as i32);
                }
            }
            Event::Release { .. } => self.sessions.iter_mut().flat_map(Session::dialogs).for_each(Dialog::release),
            Event::Hover { x, y } => {
                for dialog in self.sessions.iter_mut().flat_map(Session::dialogs) {
                    dialog.hover(x as i32, y as i32);
                }
            }
            Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            Event::Submit { ref focus } if focus.is(NAME, FIELD) => {
                if let Some(focus) = ctx.state.focus.as_mut() {
                    focus.insert("\n");
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        for session in &mut self.sessions {
            if let Some(offer) = session.offer.as_mut() {
                offer.dialog.place(ctx);
                let state = &mut *ctx.state;
                let Some(boot) = state.boot.as_ref() else { return };
                WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
                    .window(&mut offer.dialog.window, &mut state.ui);
            }
            if let Some(open) = session.questions.as_mut() {
                open.draw(ctx, frame);
            }
        }
    }
}
