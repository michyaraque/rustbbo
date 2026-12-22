use crate::engine::pick::Target;
use crate::host::State;
use crate::modules::game_room::chooser::Kind;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Expression(i32),
    ExpressionThenChat(i32),
    Sign(i32),
    Zoom(i32),
    Fullscreen,
    Debug,
    WiredMenu(&'static str),
    PlayTest,
    FloorPlanEditor,
    Camera,
    Chooser(Kind),
    Visit(Visited),
    ClassifyPeers(String),
    ClassifyRoom(Visited),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Visited {
    Named(String),
    Selected,
}

impl Visited {
    fn of(arg: &str) -> Self {
        if arg == SELECTED { Self::Selected } else { Self::Named(arg.to_string()) }
    }

    pub fn name(self, state: &State) -> String {
        match self {
            Self::Named(name) => name,
            Self::Selected => match state.selected {
                Some(Target::Unit(index)) => state.units.get(index).map(|unit| unit.info.name.clone()),
                _ => None,
            }
            .unwrap_or_else(|| SELECTED.to_string()),
        }
    }
}

const WAVE: i32 = 1;
const BLOW: i32 = 2;
const LAUGH: i32 = 3;
const IDLE: i32 = 5;
const JUMP: i32 = 6;
const RESPECT: i32 = 7;
const SELECTED: &str = "x";
const HOTEL: &str = "hotel";

pub fn parse(text: &str, vip: bool) -> Option<Command> {
    let mut words = text.split(' ');
    let first = words.next()?.to_lowercase();
    let arg = words.next().unwrap_or_default();
    match first.as_str() {
        "o/" | "_o/" => Some(Command::Expression(WAVE)),
        ":kiss" if vip => Some(Command::Expression(BLOW)),
        ":d" | ";d" if vip => Some(Command::ExpressionThenChat(LAUGH)),
        ":jump" if vip => Some(Command::Expression(JUMP)),
        ":idle" => Some(Command::Expression(IDLE)),
        "_b" => Some(Command::Expression(RESPECT)),
        ":sign" => arg.parse().ok().map(Command::Sign),
        ":zoom" => Some(Command::Zoom(arg.parse().unwrap_or(1))),
        ":cam" | ":camera" => Some(Command::Camera),
        ":fs" | ":fullscreen" => Some(Command::Fullscreen),
        ":visit" => Some(Command::Visit(Visited::of(arg))),
        ":uc" if arg == HOTEL => Some(Command::ClassifyPeers(words.next().unwrap_or_default().to_string())),
        ":uc" => Some(Command::ClassifyRoom(Visited::of(arg))),
        ":chooser" => Some(Command::Chooser(Kind::Users)),
        ":furni" => Some(Command::Chooser(Kind::Furni)),
        ":debug" => Some(Command::Debug),
        ":wf" | ":wired" => Some(Command::WiredMenu("wiredmenu/open")),
        ":var" | ":variables" => Some(Command::WiredMenu("wiredmenu/open/variable_overview")),
        ":inspect" | ":inspection" => Some(Command::WiredMenu("wiredmenu/open/inspection")),
        ":playtest" => Some(Command::PlayTest),
        ":floor" | ":bcfloor" => Some(Command::FloorPlanEditor),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_the_legacy_commands() {
        assert_eq!(parse("o/", false), Some(Command::Expression(WAVE)));
        assert_eq!(parse(":D", true), Some(Command::ExpressionThenChat(LAUGH)));
        assert_eq!(parse(":D", false), None);
        assert_eq!(parse(":kiss", true), Some(Command::Expression(BLOW)));
        assert_eq!(parse(":jump", false), None);
        assert_eq!(parse(":SIGN 7", false), Some(Command::Sign(7)));
        assert_eq!(parse(":zoom", false), Some(Command::Zoom(1)));
        assert_eq!(parse(":zoom 2", false), Some(Command::Zoom(2)));
        assert_eq!(parse(":cam", false), Some(Command::Camera));
        assert_eq!(parse(":fs", false), Some(Command::Fullscreen));
        assert_eq!(parse(":chooser", false), Some(Command::Chooser(Kind::Users)));
        assert_eq!(parse(":FURNI", false), Some(Command::Chooser(Kind::Furni)));
        assert_eq!(parse(":DEBUG", false), Some(Command::Debug));
        assert_eq!(parse(":WIRED", false), Some(Command::WiredMenu("wiredmenu/open")));
        assert_eq!(parse(":var", false), Some(Command::WiredMenu("wiredmenu/open/variable_overview")));
        assert_eq!(parse(":playtest", false), Some(Command::PlayTest));
        assert_eq!(parse(":floor", false), Some(Command::FloorPlanEditor));
        assert_eq!(parse(":BCFLOOR", false), Some(Command::FloorPlanEditor));
        assert_eq!(parse("hola o/", false), None);
    }

    #[test]
    fn users_are_classified_by_room_or_by_their_peers() {
        assert_eq!(parse(":uc hotel Alma", false), Some(Command::ClassifyPeers("Alma".into())));
        assert_eq!(parse(":uc new", false), Some(Command::ClassifyRoom(Visited::Named("new".into()))));
        assert_eq!(parse(":uc x", false), Some(Command::ClassifyRoom(Visited::Selected)));
    }

    #[test]
    fn visits_a_named_user_or_the_selected_one() {
        let named = |name: &str| Some(Command::Visit(Visited::Named(name.into())));
        assert_eq!(parse(":visit Alma", false), named("Alma"));
        assert_eq!(parse(":VISIT Alma now", false), named("Alma"));
        assert_eq!(parse(":visit", false), named(""));
        assert_eq!(parse(":visit x", false), Some(Command::Visit(Visited::Selected)));
    }
}
