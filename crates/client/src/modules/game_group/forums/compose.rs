use proto::messages::{ForumData, ForumMessage, ForumThread, PostForumMessage};
use render::Quad;
use ui::window::Window;

use super::markup::quoted_line;
use super::rows::{Look, set_caption};
use super::texts::Texts;
use super::top;
use crate::imaging::badge_slots::BadgeSlots;
use crate::host::{Ctx, Focus, Frame};
use crate::windows::html_labels::HtmlLabels;
use crate::windows::{WindowPainter, autosize};

pub const OWNER: &str = "game_group_forums";
const SUBJECT: &str = "thread_subject";
const MESSAGE: &str = "message_text";
const FIELDS: [&str; 2] = [SUBJECT, MESSAGE];
const HELP: &str = "formatting_help";
const STATUS: &str = "status_text";
const POST: &str = "post_btn";
const SUBJECT_MIN: usize = 10;
const SUBJECT_MAX: usize = 120;
const MESSAGE_MIN: usize = 10;
const MESSAGE_MAX: usize = 4000;
pub const COOLDOWN: f64 = 30.0;
const CHECK_INTERVAL: f64 = 1.0;
const WIRE_BREAK: &str = "\r";
const FIELD_BREAK: &str = "\n";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Close,
    Group,
    Post,
    Field(&'static str),
}

pub fn classify(path: &[String]) -> Option<Click> {
    path.iter().rev().find_map(|name| {
        Some(match name.as_str() {
            "header_button_close" | "cancel_btn" => Click::Close,
            "top_click_area" => Click::Group,
            POST => Click::Post,
            other => Click::Field(FIELDS.into_iter().find(|field| *field == other)?),
        })
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Problem {
    ShortSubject,
    ShortMessage,
    Cooldown(i32),
}

fn problem(subject: Option<&str>, message: &str, since_post: f64) -> Option<Problem> {
    let length = |text: &str| text.encode_utf16().count();
    if subject.is_some_and(|subject| length(subject) <= SUBJECT_MIN) {
        Some(Problem::ShortSubject)
    } else if length(message) <= MESSAGE_MIN {
        Some(Problem::ShortMessage)
    } else if since_post < COOLDOWN {
        Some(Problem::Cooldown((COOLDOWN - since_post).floor() as i32 + 1))
    } else {
        None
    }
}

fn quote(message: &ForumMessage, draft: &str, texts: Texts) -> String {
    let mut quoted = draft.to_owned();
    if !quoted.is_empty() {
        quoted.push_str("\n\n");
    }
    quoted.push_str(&texts.with(
        "groupforum.compose.reply_template",
        &[("author_name", &message.author_name), ("creation_time", &texts.ago(message.created_seconds_ago))],
    ));
    quoted.push('\n');
    let mut skipping = false;
    for line in message.text.split(WIRE_BREAK) {
        let nested = quoted_line(line).is_some();
        let skipped = texts.get("groupforum.compose.skipped_quote");
        let shown = match (nested, skipping) {
            (true, true) => None,
            (true, false) => Some(skipped.as_str()),
            (false, _) => Some(line),
        };
        if let Some(shown) = shown {
            quoted.push_str("> ");
            quoted.push_str(shown);
            quoted.push('\n');
        }
        skipping = nested;
    }
    quoted.push('\n');
    quoted
}

pub struct Compose {
    pub window: Window,
    pub group_id: i32,
    thread: Option<ForumThread>,
    subject: String,
    message: String,
    posting: bool,
    hint: bool,
    next_check: f64,
    labels: HtmlLabels,
    badges: BadgeSlots,
    dirty: bool,
    activate: bool,
}

pub struct Draft<'a> {
    pub forum: &'a ForumData,
    pub thread: Option<&'a ForumThread>,
    pub quoted: Option<&'a ForumMessage>,
}

impl Compose {
    pub fn new(draft: Draft, beside: (i32, i32), desktop_width: i32, look: &mut Look) -> Self {
        let mut window = Window::new(look.ui.forums.compose.root.clone());
        let rect = window.root.rect;
        window.origin = (beside.0.min(desktop_width - rect.w) - rect.x, beside.1 - rect.y);
        for (field, limit) in [(SUBJECT, SUBJECT_MAX), (MESSAGE, MESSAGE_MAX)] {
            if let Some(input) = window.node_mut(field) {
                input.vars.insert("max_chars".into(), limit.to_string().into());
                input.caption.clear();
            }
        }
        let mut compose = Self {
            window,
            group_id: draft.forum.summary.group_id,
            thread: None,
            subject: String::new(),
            message: String::new(),
            posting: false,
            hint: true,
            next_check: 0.0,
            labels: HtmlLabels::default(),
            badges: BadgeSlots::default(),
            dirty: true,
            activate: true,
        };
        if let Some(help) = compose.window.node_mut(HELP) {
            compose.labels.attach(help, "compose_help", &look.texts.get("groupforum.compose.formatting_help"), look.ui, look.cache);
        }
        compose.fill(draft, look.texts);
        compose
    }

    pub fn focus(&mut self, draft: Draft, texts: Texts) {
        if !self.posting {
            if self.thread.is_some() && draft.thread.is_none() {
                self.subject.clear();
            }
            self.fill(draft, texts);
        }
        self.activate = true;
    }

    fn fill(&mut self, draft: Draft, texts: Texts) {
        self.group_id = draft.forum.summary.group_id;
        self.thread = draft.thread.cloned();
        top::show_group(&mut self.window.root, draft.forum);
        self.badges.show(super::rows::GROUP_ICON.to_owned(), &draft.forum.summary.icon);
        let key = if let Some(thread) = &self.thread {
            self.subject.clone_from(&thread.header);
            "groupforum.compose.subject_replying_to"
        } else {
            "groupforum.compose.subject"
        };
        set_caption(&mut self.window.root, "thread_subject_header", &texts.get(key));
        self.window.enable(SUBJECT, self.thread.is_none());
        if let Some(message) = draft.quoted {
            self.message = quote(message, &self.message, texts);
        }
        self.next_check = 0.0;
        self.dirty = true;
    }

    pub fn text(&self, field: &str) -> &str {
        if field == SUBJECT { &self.subject } else { &self.message }
    }

    pub fn sync_focus(&mut self, focus: Option<&Focus>) {
        let focus = focus.filter(|focus| focus.owner == OWNER);
        if let Some(focus) = focus {
            let text = if focus.field == SUBJECT { &mut self.subject } else { &mut self.message };
            if *text != focus.text {
                text.clone_from(&focus.text);
                self.next_check = 0.0;
            }
        }
        for (field, text) in [(SUBJECT, &self.subject), (MESSAGE, &self.message)] {
            if let Some(input) = self.window.node_mut(field) {
                if input.caption != *text {
                    input.caption.clone_from(text);
                }
                let caret = focus.is_some_and(|focus| focus.field == field);
                input.vars.insert("caret".into(), if caret { "true" } else { "false" }.into());
            }
        }
    }

    fn problem(&self, since_post: f64) -> Option<Problem> {
        let subject = self.thread.is_none().then_some(self.subject.as_str());
        problem(subject, &self.message, since_post)
    }

    pub fn check(&mut self, now: f64, since_post: f64, texts: Texts) {
        if self.posting || now < self.next_check {
            return;
        }
        let hint = std::mem::take(&mut self.hint);
        self.next_check = now + CHECK_INTERVAL;
        let problem = self.problem(since_post);
        self.window.enable(POST, problem.is_none());
        let status = match problem {
            Some(Problem::ShortSubject) => texts.get("groupforum.compose.subject_too_short"),
            Some(Problem::ShortMessage) => texts.get("groupforum.compose.message_too_short"),
            Some(Problem::Cooldown(seconds)) => {
                texts.with("groupforum.compose.post_cooldown", &[("time_remaining", &texts.duration(seconds))])
            }
            None if hint => texts.get("groupforum.compose.reply_hint"),
            None => String::new(),
        };
        self.set_status(&status);
    }

    fn set_status(&mut self, status: &str) {
        if self.window.root.find(STATUS).is_some_and(|node| node.caption != status) {
            self.window.caption(STATUS, status);
            self.dirty = true;
        }
    }

    pub fn post(&mut self, since_post: f64, texts: Texts) -> Option<PostForumMessage> {
        if self.posting || self.problem(since_post).is_some() {
            return None;
        }
        self.posting = true;
        for name in [SUBJECT, MESSAGE, POST] {
            self.window.enable(name, false);
        }
        self.set_status(&texts.get("groupforum.compose.posting"));
        let thread_id = self.thread.as_ref().map_or(0, |thread| thread.thread_id);
        let subject = if self.thread.is_none() { self.subject.clone() } else { String::new() };
        Some(PostForumMessage { group_id: self.group_id, thread_id, subject, message: self.message.replace(FIELD_BREAK, WIRE_BREAK) })
    }

    pub fn link_at(&self, x: i32, y: i32) -> Option<String> {
        self.labels.link_at(&self.window, x, y)
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        self.badges.load(ctx, &mut self.window.root);
        let state = &mut *ctx.state;
        if std::mem::take(&mut self.dirty) {
            autosize(&mut self.window, ui, &mut state.text);
        }
        self.labels.draw(&self.window, &mut state.text);
        let bitmaps: Vec<(&str, &[Quad])> = self.labels.bitmaps().collect();
        WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&bitmaps)
            .window(&mut self.window, &mut state.ui);
        if std::mem::take(&mut self.activate) {
            state.ui.activate(self.window.id());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use assets::gamedata::Gamedata;

    #[test]
    fn posts_need_a_long_subject_and_message_and_a_pause() {
        assert_eq!(problem(Some("ten chars!"), "a long enough message", 60.0), Some(Problem::ShortSubject));
        assert_eq!(problem(Some("eleven char"), "too short", 60.0), Some(Problem::ShortMessage));
        assert_eq!(problem(None, "a long enough message", 5.5), Some(Problem::Cooldown(25)));
        assert_eq!(problem(None, "a long enough message", COOLDOWN), None);
    }

    #[test]
    fn replies_quote_the_message_and_skip_older_quotes() {
        let mut gamedata = Gamedata {
            variables: Default::default(),
            texts: Default::default(),
            furnidata: Default::default(),
            resources: Default::default(),
            pets: Default::default(),
        };
        gamedata.texts.extend("groupforum.compose.reply_template=%AUTHOR_NAME% wrote:\ngroupforum.compose.skipped_quote=[skipped]");
        let message = ForumMessage { author_name: "Alma".into(), text: "> old\r> older\rnew".into(), ..ForumMessage::default() };
        assert_eq!(quote(&message, "Hi", Texts(&gamedata)), "Hi\n\nAlma wrote:\n> [skipped]\n> new\n\n");
    }

    #[test]
    fn clicks_find_fields_and_buttons() {
        let path = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
        assert_eq!(classify(&path(&["frame", "message_text_container", "message_text"])), Some(Click::Field(MESSAGE)));
        assert_eq!(classify(&path(&["frame", "cancel_btn"])), Some(Click::Close));
        assert_eq!(classify(&path(&["frame", "icon_background"])), None);
    }
}
