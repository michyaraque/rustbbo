use plugins::actions::{Argument, Replies};
use plugins::events::Answered;
use plugins::ui::{Change, Kind, TextLook, Touch, Widget};
use ui::window::Window;

use super::board::{Board, Outcome};
use super::markup;
use crate::host::{Ctx, Event, Frame};
use crate::modules::client_plugins::cover::Cover;
use crate::windows::view_panel::{Panel, is_close};

const WIDTH: i32 = 340;
const FIELD: u32 = 1;
const NO: u32 = 2;
const YES: u32 = 3;
const OTHERS: u32 = 10;
const LONGEST: u32 = 200;

/// What happens when the user says yes.
#[derive(Debug, Clone, PartialEq)]
pub enum Purpose {
    Write { action: usize, given: Argument },
    Agree { action: usize, given: Argument, text: Option<String> },
    Run { action: usize, given: Argument, replies: Replies },
    Touch { action: usize, given: Argument, touch: Touch },
    Tell { number: i32, question: String, writes: Writes },
}

/// Whether a question is answered with a text besides yes or no.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Writes {
    Nothing,
    Text,
}

pub enum Answer {
    Waiting,
    No,
    Yes(Box<Purpose>),
}

/// A window that asks something in the name of a plugin.
pub struct Asker {
    pub plugin: String,
    purpose: Purpose,
    question: String,
    written: String,
    board: Board,
    panel: Panel,
}

fn button(id: u32, label: String) -> Widget {
    Widget::new(id, Kind::Button { label, question: String::new() })
}

impl Asker {
    pub fn open(ctx: &mut Ctx, plugin: &Cover, title: &str, question: String, written: String, purpose: Purpose) -> Option<Self> {
        let mut asker = Self {
            plugin: plugin.about().id.clone(),
            purpose,
            question,
            written,
            board: Board::new(),
            panel: Panel::of(ctx, Window::new(ui::layout::Node::default())),
        };
        let widgets = asker.widgets(ctx);
        asker.board.fill(ctx, plugin, widgets);
        let root = asker.board.question(ctx, plugin, title, WIDTH)?;
        asker.panel = Panel::of(ctx, Window::new(root)).centred();
        asker.board.focus(ctx, FIELD);
        Some(asker)
    }

    fn widgets(&self, ctx: &Ctx) -> Vec<Widget> {
        let label = |key: &str| ctx.state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(key)).unwrap_or_default();
        let mut widgets = vec![Widget::new(OTHERS, Kind::Text { text: self.question.clone(), look: TextLook::default() })];
        if matches!(self.purpose, Purpose::Write { .. } | Purpose::Tell { writes: Writes::Text, .. }) {
            widgets.push(Widget::new(
                FIELD,
                Kind::Input {
                    label: String::new(),
                    value: self.written.clone(),
                    placeholder: String::new(),
                    longest: LONGEST,
                    lines: 1,
                    is_secret: false,
                },
            ));
        }
        widgets.push(Widget::new(OTHERS + 1, Kind::Space(2)));
        let buttons = vec![button(NO, label("generic.cancel")), button(YES, label("generic.ok"))];
        widgets.push(Widget::new(OTHERS + 2, Kind::Row(buttons)));
        widgets
    }

    pub fn event(&mut self, ctx: &mut Ctx, event: &Event) -> Answer {
        if let Event::Submit { focus } = event
            && self.board.owns(focus)
        {
            ctx.state.focus = None;
            return Answer::Yes(Box::new(self.answer()));
        }
        self.board.follow(ctx, event);
        let Some(path) = self.panel.clicked(&ctx.state.ui, event) else { return Answer::Waiting };
        if is_close(&path) {
            return Answer::No;
        }
        match self.board.click(ctx, &self.panel.window, &path) {
            Some(Outcome::Touched(Touch { id: YES, .. })) => Answer::Yes(Box::new(self.answer())),
            Some(Outcome::Touched(Touch { id: NO, .. })) => Answer::No,
            _ => Answer::Waiting,
        }
    }

    /// What to tell the plugin when it was the one that asked.
    pub fn told(&self, answer: &Answer) -> Option<(i32, Answered)> {
        let Purpose::Tell { number, question, .. } = &self.purpose else { return None };
        let is_yes = matches!(answer, Answer::Yes(_));
        let text = if is_yes { self.written.clone() } else { String::new() };
        Some((*number, Answered { question: question.clone(), is_yes, text }))
    }

    fn answer(&self) -> Purpose {
        match &self.purpose {
            Purpose::Write { action, given } => {
                let replies = Replies { text: Some(self.written.clone()), is_sure: false };
                Purpose::Run { action: *action, given: given.clone(), replies }
            }
            Purpose::Agree { action, given, text } => {
                Purpose::Run { action: *action, given: given.clone(), replies: Replies { text: text.clone(), is_sure: true } }
            }
            other => other.clone(),
        }
    }

    pub fn leave(&self, ctx: &mut Ctx) {
        self.board.leave(ctx);
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame, plugin: &Cover) {
        let mut is_outdated = self.board.turns_field(ctx);
        if let Some(Touch { change: Change::Text(text), .. }) = self.board.typed(ctx) {
            is_outdated = true;
            self.written = text;
            let widgets = self.widgets(ctx);
            self.board.fill(ctx, plugin, widgets);
        }
        if is_outdated && let Some(root) = self.panel.window.root.find_mut(markup::FRAME) {
            self.board.write_fields(ctx, root);
        }
        self.panel.draw(ctx, frame, &[]);
    }
}
