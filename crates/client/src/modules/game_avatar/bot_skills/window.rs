use proto::messages::{CommandBot, GetBotCommandConfigurationData};
use ui::window::Window;

use super::NAME;
use super::chatter::Chatter;
use crate::host::{Focus, State};
use crate::windows::dialog::{Caret, Dialog, show_input};

pub const CHATTER: i32 = 2;
pub const CHANGE_NAME: i32 = 5;
const NAME_INPUT: &str = "name_input";
pub const TEXT: &str = "chat_text";
const DELAY: &str = "chat_delay_text";
const AUTOMATIC: &str = "auto_chat_checkbox";
const MIXED: &str = "markov_checkbox";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    BotName,
    Text,
    Delay,
}

impl Field {
    const ALL: [Self; 3] = [Self::BotName, Self::Text, Self::Delay];

    fn node(self) -> &'static str {
        match self {
            Self::BotName => NAME_INPUT,
            Self::Text => TEXT,
            Self::Delay => DELAY,
        }
    }

    fn named(node: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|field| field.node() == node)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Save,
    Cancel,
    Help,
    Automatic,
    Mixed,
    Edit(Field),
}

pub fn classify(path: &[String]) -> Option<Click> {
    path.iter().rev().find_map(|name| match name.as_str() {
        "save_button" => Some(Click::Save),
        "cancel_button" => Some(Click::Cancel),
        "help_link" => Some(Click::Help),
        AUTOMATIC => Some(Click::Automatic),
        MIXED => Some(Click::Mixed),
        other => Field::named(other).map(Click::Edit),
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Skill {
    Name(String),
    Chatter(Chatter),
}

pub struct SkillWindow {
    pub bot_id: i32,
    pub skill: i32,
    pub dialog: Dialog,
    value: Skill,
}

fn origin(window: &Window, (x, y): (i32, i32), (width, height): (i32, i32)) -> (i32, i32) {
    let root = window.root.rect;
    let left = (x - root.w / 2).max(0).min(width - root.w);
    let top = (y - root.h).max(0).min(height - root.h);
    (left - root.x, top - root.y)
}

impl SkillWindow {
    pub fn open(state: &mut State, bot_id: i32, skill: i32, at: (i32, i32)) -> Option<Self> {
        let boot = state.boot.clone()?;
        let layouts = &boot.content.ui.pets.bot_skills;
        let layout = match skill {
            CHATTER => &layouts.chatter,
            CHANGE_NAME => &layouts.name,
            _ => return None,
        };
        let mut window = Window::new(layout.root.clone());
        crate::windows::autosize(&mut window, &boot.content.ui, &mut state.text);
        let shown = |name: &str| window.root.find(name).map(|node| node.caption.clone()).unwrap_or_default();
        let value = match skill {
            CHATTER => Skill::Chatter(Chatter { text: shown(TEXT), ..Chatter::default() }),
            _ => Skill::Name(String::new()),
        };
        let origin = origin(&window, at, state.screen.size());
        Some(Self { bot_id, skill, dialog: Dialog::at(window, origin, &mut state.ui), value })
    }

    pub fn request(&self) -> GetBotCommandConfigurationData {
        GetBotCommandConfigurationData { bot_id: self.bot_id, skill: self.skill }
    }

    pub fn command(&self) -> CommandBot {
        let data = match &self.value {
            Skill::Name(name) => name.clone(),
            Skill::Chatter(chatter) => chatter.command(),
        };
        CommandBot { bot_id: self.bot_id, skill: self.skill, data }
    }

    pub fn configure(&mut self, data: String) {
        match &mut self.value {
            Skill::Name(name) => *name = data,
            Skill::Chatter(chatter) => {
                if let Some(parsed) = Chatter::parse(&data) {
                    *chatter = parsed;
                    self.show_choices();
                }
            }
        }
    }

    fn text_mut(&mut self, field: Field) -> Option<&mut String> {
        match (&mut self.value, field) {
            (Skill::Name(name), Field::BotName) => Some(name),
            (Skill::Chatter(chatter), Field::Text) => Some(&mut chatter.text),
            (Skill::Chatter(chatter), Field::Delay) => Some(&mut chatter.delay),
            _ => None,
        }
    }

    pub fn focus(&mut self, field: Field) -> Option<Focus> {
        self.text_mut(field).map(|text| Focus::new(NAME, field.node(), text.clone()))
    }

    pub fn toggle(&mut self, click: Click) {
        let Skill::Chatter(chatter) = &mut self.value else { return };
        match click {
            Click::Automatic => chatter.automatic = !chatter.automatic,
            Click::Mixed => chatter.mixed = !chatter.mixed,
            _ => return,
        }
        self.show_choices();
    }

    fn show_choices(&mut self) {
        if let Skill::Chatter(chatter) = &self.value {
            self.dialog.window.select(AUTOMATIC, chatter.automatic);
            self.dialog.window.select(MIXED, chatter.mixed);
        }
    }

    pub fn sync(&mut self, focus: Option<&Focus>) {
        for field in Field::ALL {
            let focus = focus.filter(|focus| focus.is(NAME, field.node()));
            let Some(text) = self.text_mut(field) else { continue };
            if let Some(focus) = focus
                && focus.text != *text
            {
                text.clone_from(&focus.text);
            }
            let text = std::mem::take(text);
            show_input(&mut self.dialog.window, field.node(), &text, Caret::of(focus));
            if let Some(slot) = self.text_mut(field) {
                *slot = text;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use ui::layout::Node;
    use ui::skin::{Rect, State as Look};

    use super::*;

    fn chatter() -> SkillWindow {
        let named = |name: &str| Node { name: name.into(), ..Node::default() };
        let window = Window::new(Node { children: [TEXT, DELAY, AUTOMATIC, MIXED].map(named).to_vec(), ..Node::default() });
        SkillWindow { bot_id: 401, skill: CHATTER, dialog: Dialog::new(window), value: Skill::Chatter(Chatter::default()) }
    }

    #[test]
    fn the_received_configuration_fills_the_window_and_is_sent_back() {
        let mut open = chatter();
        open.configure("Hi;#;true;#;9;#;false".into());
        open.sync(None);
        let look = |name: &str| open.dialog.window.root.find(name).map(|node| (node.caption.clone(), node.state));
        assert_eq!(look(TEXT), Some(("Hi".into(), Look::Default)));
        assert_eq!(look(AUTOMATIC), Some((String::new(), Look::Selected)));
        open.toggle(Click::Mixed);
        assert_eq!(open.command().data, "Hi;#;true;#;9;#;true");
    }

    #[test]
    fn typed_text_follows_the_focused_field() {
        let mut open = chatter();
        let focus = Focus::new(NAME, DELAY, "15");
        open.sync(Some(&focus));
        assert_eq!(open.command().data, ";#;false;#;15;#;false");
        assert!(open.focus(Field::Text).is_some() && open.focus(Field::BotName).is_none());
    }

    #[test]
    fn windows_rest_on_their_bot_menu_inside_the_screen() {
        let window = Window::new(Node { rect: Rect::new(0, 0, 200, 100), ..Node::default() });
        assert_eq!(origin(&window, (400, 300), (800, 600)), (300, 200));
        assert_eq!(origin(&window, (50, 40), (800, 600)), (0, 0));
        assert_eq!(origin(&window, (790, 300), (800, 600)), (600, 200));
    }
}
