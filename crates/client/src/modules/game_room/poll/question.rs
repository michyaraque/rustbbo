use proto::messages::{PollContents, PollQuestion, PollQuestionKind};
use ui::layout::Node;
use ui::skin::State as Look;
use ui::window::{Context, Window};

use super::questionnaire::{Answer, Questionnaire};
use super::{FIELD, NAME, label};
use crate::content::localization::Params;
use crate::host::{Ctx, Focus, Frame};
use crate::windows::dialog::{Dialog, named};
use crate::windows::{WindowPainter, autosize};

const VIEW: &str = "poll_question";
const HEADLINE: &str = "poll_question_headline";
const TEXT: &str = "poll_question_text";
const NUMBER: &str = "poll_question_number";
const CONTAINER: &str = "poll_question_answer_container";
const OK: &str = "poll_question_button_ok";
const CANCEL: &str = "poll_question_cancel";
const CLOSE: &str = "header_button_close";
const RADIO_VIEW: &str = "poll_answer_radiobutton_input";
const CHECKBOX_VIEW: &str = "poll_answer_checkbox_input";
const TEXT_VIEW: &str = "poll_answer_text_input";
const LIST: &str = "poll_answer_itemlist";
const CHOICE_TEXT: &str = "poll_answer_entity_text";
const CHOICE_PREFIX: &str = "poll_answer_entity#";
const SELECTABLE: &str = "POLL_SELECTABLE_ITEM";
const INPUT: &str = "poll_answer_input";
const CARET: &str = "caret";
const CONFIRM_VIEW: &str = "poll_cancel_confirm";
const CONFIRM_OK: &str = "poll_cancel_confirm_button_ok";
const CONFIRM_CANCEL: &str = "poll_cancel_confirm_button_cancel";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Kept,
    Finished,
    Cancelled,
}

pub struct QuestionDialog {
    questions: Questionnaire,
    pub dialog: Dialog,
    pub confirm: Option<Dialog>,
    written: String,
}

fn fill_choices(answers: &mut Node, question: &PollQuestion) {
    let Some(list) = answers.find_mut(LIST) else { return };
    let Some(template) = list.children.drain(..).next() else { return };
    list.children.extend(question.choices.iter().enumerate().map(|(index, choice)| {
        let mut entry = template.clone();
        entry.name = format!("{CHOICE_PREFIX}{index}").into();
        if let Some(text) = entry.find_mut(CHOICE_TEXT) {
            text.caption.clone_from(&choice.text);
        }
        entry
    }));
}

fn choices(root: &mut Node) -> impl Iterator<Item = &mut Node> {
    root.find_mut(LIST).into_iter().flat_map(|list| &mut list.children).filter_map(|entry| entry.find_tag_mut(SELECTABLE))
}

fn choose(root: &mut Node, picked: usize, kind: PollQuestionKind) {
    for (index, choice) in choices(root).enumerate() {
        let selected = choice.state == Look::Selected;
        let wanted = match kind {
            PollQuestionKind::Checkbox if index == picked => !selected,
            PollQuestionKind::Checkbox => selected,
            _ => index == picked,
        };
        if wanted != selected {
            choice.state = if wanted { Look::Selected } else { Look::Default };
        }
    }
}

fn chosen(root: &mut Node) -> Vec<usize> {
    choices(root).enumerate().filter(|(_, choice)| choice.state == Look::Selected).map(|(index, _)| index).collect()
}

fn view_of(kind: PollQuestionKind) -> &'static str {
    match kind {
        PollQuestionKind::Radio => RADIO_VIEW,
        PollQuestionKind::Checkbox => CHECKBOX_VIEW,
        _ => TEXT_VIEW,
    }
}

fn present(ctx: &mut Ctx, questions: &Questionnaire) -> Option<Dialog> {
    let question = questions.current()?;
    let mut answers = ctx.state.instantiate(view_of(question.kind))?;
    fill_choices(&mut answers, question);
    let mut window = Window::new(ctx.state.instantiate(VIEW)?);
    window.caption(HEADLINE, questions.title());
    window.caption(TEXT, question.text.as_str());
    if let Some(number) = window.node_mut(NUMBER) {
        number.caption =
            number.caption.fill_param("number", &questions.number().to_string()).fill_param("count", &questions.total().to_string());
    }
    if let Some(container) = window.node_mut(CONTAINER) {
        container.children = vec![answers];
    }
    label(ctx, &mut window, OK, "ok");
    let boot = ctx.state.boot.as_ref()?;
    autosize(&mut window, &boot.content.ui, &mut ctx.state.text);
    Some(Dialog::new(window))
}

impl QuestionDialog {
    pub fn open(ctx: &mut Ctx, contents: PollContents) -> Option<Self> {
        let mut questions = Questionnaire::new(contents);
        questions.advance()?;
        let dialog = present(ctx, &questions)?;
        Some(Self { questions, dialog, confirm: None, written: String::new() })
    }

    fn proceed(&mut self, ctx: &mut Ctx) -> Outcome {
        let answer = match self.questions.current().map(|question| question.kind) {
            Some(PollQuestionKind::Radio | PollQuestionKind::Checkbox) => Answer::Chosen(chosen(&mut self.dialog.window.root)),
            _ => Answer::Written(std::mem::take(&mut self.written)),
        };
        if let Some(reply) = self.questions.answer(answer) {
            ctx.post(&reply);
        }
        self.leave_field(ctx);
        self.questions.advance();
        match present(ctx, &self.questions) {
            Some(dialog) => {
                self.dialog = dialog;
                Outcome::Kept
            }
            None => Outcome::Finished,
        }
    }

    pub fn leave_field(&mut self, ctx: &mut Ctx) {
        ctx.state.focus.take_if(|focus| focus.is(NAME, FIELD));
        self.written.clear();
    }

    fn ask_to_cancel(&mut self, ctx: &mut Ctx) {
        if self.confirm.is_some() {
            return;
        }
        let Some(root) = ctx.state.instantiate(CONFIRM_VIEW) else { return };
        let mut window = Window::new(root).in_context(Context::Popups);
        label(ctx, &mut window, CONFIRM_OK, "ok");
        if let Some(boot) = ctx.state.boot.as_ref() {
            autosize(&mut window, &boot.content.ui, &mut ctx.state.text);
        }
        self.confirm = Some(Dialog::new(window));
    }

    fn click_confirm(&mut self, path: &[String]) -> Outcome {
        if named(path, CONFIRM_OK) {
            self.confirm = None;
            return Outcome::Cancelled;
        }
        if named(path, CONFIRM_CANCEL) || named(path, CLOSE) {
            self.confirm = None;
        }
        Outcome::Kept
    }

    pub fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> Outcome {
        if let Some(path) = self.confirm.as_ref().and_then(|confirm| confirm.clicked(&ctx.state.ui, x, y)) {
            return self.click_confirm(&path);
        }
        let Some(path) = self.dialog.clicked(&ctx.state.ui, x, y) else { return Outcome::Kept };
        if named(&path, OK) {
            return self.proceed(ctx);
        }
        if named(&path, CANCEL) || named(&path, CLOSE) {
            self.ask_to_cancel(ctx);
        } else if named(&path, INPUT) {
            ctx.state.focus = Some(Focus::new(NAME, FIELD, self.written.clone()));
        } else if let Some(picked) = path.iter().find_map(|part| part.strip_prefix(CHOICE_PREFIX)?.parse().ok()) {
            let kind = self.questions.current().map_or(PollQuestionKind::Radio, |question| question.kind);
            choose(&mut self.dialog.window.root, picked, kind);
        }
        Outcome::Kept
    }

    fn sync_field(&mut self, ctx: &Ctx) {
        let typed = ctx.state.focus.as_ref().filter(|focus| focus.is(NAME, FIELD));
        if let Some(focus) = typed
            && focus.text != self.written
        {
            self.written.clone_from(&focus.text);
        }
        let Some(input) = self.dialog.window.node_mut(INPUT) else { return };
        if input.caption != self.written {
            input.caption.clone_from(&self.written);
        }
        let caret = if typed.is_some() { "true" } else { "false" };
        if input.var(CARET) != Some(caret) {
            input.vars.insert(CARET.into(), caret.into());
        }
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.sync_field(ctx);
        for dialog in std::iter::once(&mut self.dialog).chain(self.confirm.as_mut()) {
            dialog.place(ctx);
            let state = &mut *ctx.state;
            let Some(boot) = state.boot.as_ref() else { return };
            WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
                .window(&mut dialog.window, &mut state.ui);
        }
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::PollChoice;

    use super::*;

    fn answers(count: usize) -> Node {
        let named = |name: &str, children| Node { name: name.into(), children, ..Node::default() };
        let mut choice = named("choice", Vec::new());
        choice.tags.push(SELECTABLE.into());
        let entry = named("poll_answer_entity", vec![choice, named(CHOICE_TEXT, Vec::new())]);
        let mut root = named("content", vec![named(LIST, vec![entry])]);
        let choice = |index: usize| PollChoice { value: index.to_string(), text: format!("Option {index}"), category: 0 };
        let question = PollQuestion {
            id: 1,
            sort_order: 0,
            kind: PollQuestionKind::Checkbox,
            text: String::new(),
            category: 0,
            answer_type: 0,
            answer_count: count as i32,
            choices: (0..count).map(choice).collect(),
            children: Vec::new(),
        };
        fill_choices(&mut root, &question);
        root
    }

    #[test]
    fn every_choice_gets_its_own_row() {
        let root = answers(3);
        let row = root.find("poll_answer_entity#2").and_then(|row| row.find(CHOICE_TEXT));
        assert_eq!(row.map(|text| text.caption.as_str()), Some("Option 2"));
        assert!(root.find("poll_answer_entity#3").is_none());
    }

    #[test]
    fn checkboxes_add_up_and_radio_buttons_replace_each_other() {
        let mut boxes = answers(3);
        for picked in [0, 2, 0, 1] {
            choose(&mut boxes, picked, PollQuestionKind::Checkbox);
        }
        assert_eq!(chosen(&mut boxes), [1, 2]);
        let mut radio = answers(3);
        for picked in [0, 2, 2] {
            choose(&mut radio, picked, PollQuestionKind::Radio);
        }
        assert_eq!(chosen(&mut radio), [2]);
    }
}
