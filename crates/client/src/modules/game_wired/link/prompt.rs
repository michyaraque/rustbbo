use ui::layout::localize;
use ui::window::{Context, Window};

use crate::content::UiContent;
use crate::engine::text::TextCache;
use crate::host::{Boot, Ctx, Frame};
use crate::windows::dialog::{Dialog, named};
use crate::windows::{WindowPainter, autosize};

const DESCRIPTION: &str = "DESCRIPTION";
const OK: &str = "_alert_button_ok";
const CANCEL: &str = "_alert_button_cancel";
const CUSTOM: &str = "_alert_button_custom";
const BUTTONS: &str = "_alert_button_list";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Question {
    DeleteNetwork,
    ReceiveLocalInfo,
}

impl Question {
    fn texts(self) -> (&'static str, &'static str) {
        match self {
            Self::DeleteNetwork => ("${wiredlink.delete.title}", "${wiredlink.delete.confirm}"),
            Self::ReceiveLocalInfo => ("${wiredlink.receive.local.title}", "${wiredlink.receive.local.info}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Accepted,
    Closed,
}

fn answer(path: &[String]) -> Option<Answer> {
    if named(path, OK) {
        Some(Answer::Accepted)
    } else if [CANCEL, "header_button_close", "close_button"].iter().any(|n| named(path, n)) {
        Some(Answer::Closed)
    } else {
        None
    }
}

pub struct Prompt {
    pub question: Question,
    dialog: Dialog,
}

impl Prompt {
    pub fn new(boot: &Boot, text: &mut TextCache, question: Question) -> Self {
        let ui: &UiContent = &boot.content.ui;
        let (title, summary) = question.texts();
        let localized = |key: &str| localize(key, |k| boot.gamedata.texts.get(k));
        let mut root = match question {
            Question::DeleteNetwork => ui.confirm.root.clone(),
            Question::ReceiveLocalInfo => ui.alert.root.clone(),
        };
        root.set_caption(&localized(title));
        if let Some(node) = root.find_tag_mut(DESCRIPTION) {
            node.caption = localized(summary);
        }
        if question == Question::ReceiveLocalInfo
            && let Some(list) = root.find_mut(BUTTONS)
        {
            list.children.retain(|c| ![CANCEL, CUSTOM].contains(&&*c.name));
        }
        let mut window = Window::new(root).in_context(Context::Popups);
        window.arrange();
        autosize(&mut window, ui, text);
        Self { question, dialog: Dialog::new(window) }
    }

    pub fn press(&mut self, ctx: &Ctx, x: i32, y: i32) {
        self.dialog.press(&ctx.state.ui, x, y);
    }

    pub fn release(&mut self) {
        self.dialog.release();
    }

    pub fn hover(&mut self, x: i32, y: i32) {
        self.dialog.hover(x, y);
    }

    pub fn click(&self, ctx: &Ctx, x: i32, y: i32) -> Option<Answer> {
        answer(&self.dialog.clicked(&ctx.state.ui, x, y)?)
    }

    pub fn draw(&mut self, ctx: &mut Ctx, ui: &UiContent, frame: &mut Frame) {
        self.dialog.place(ctx);
        let state = &mut *ctx.state;
        WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(&mut self.dialog.window, &mut state.ui);
    }
}
