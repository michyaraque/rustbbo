mod completion;
mod list;
mod run;

use crate::modules::game_room::chooser::Kind;
use crate::additions::{CATALOGUE_LINK, PLUGINS_LINK};
use crate::scene::screenshot::{Extent, Layer, Options};

pub use self::completion::{Added, Completer, Options as Completions, commands_like};
pub use self::list::KNOWN;
pub use self::run::{caller, confirmed, may_edit_the_floor, run};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Express(Expression),
    ExpressThenChat(Expression),
    Sign(i32),
    Zoom(i32),
    Mirror,
    Shake,
    Screenshot(Options),
    Fullscreen,
    FrameRate(u32),
    ToggleStats,
    ShowStats,
    Ping,
    ToggleMouse,
    Link(String),
    Language(String),
    WiredReset,
    PlayTest,
    FloorPlanEditor,
    Camera,
    Chooser(Kind),
    Visit(String),
    VisitRoom(i32),
    ClassifyPeers(String),
    ClassifyRoom(String),
    DropItem,
    Special(Special),
    EjectPets,
    ServerCommand(String),
    WiredRestore(Restore),
    Moderate { name: String, action: Moderation },
    SnowWarResync,
    Nothing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Expression {
    pub id: i32,
    pub tracked_as: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Special {
    PickAll,
    PickAllBuilder,
    ResetScores,
    EjectAll,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Restore {
    Reload,
    RollBack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moderation {
    Kick,
    Mute,
    Ignore,
    Unignore,
}

#[derive(Debug, Clone, Default)]
pub struct Caller {
    pub vip: bool,
    pub employee: bool,
    pub expression_67: bool,
    pub news: bool,
    pub mail: bool,
    pub selected: Option<String>,
}

const WAVE: Expression = Expression { id: 1, tracked_as: None };
const BLOW: Expression = Expression { id: 2, tracked_as: Some("blow") };
const LAUGH: Expression = Expression { id: 3, tracked_as: Some("laugh") };
const IDLE: Expression = Expression { id: 5, tracked_as: Some("idle") };
const JUMP: Expression = Expression { id: 6, tracked_as: Some("jump") };
const RESPECT: Expression = Expression { id: 7, tracked_as: Some("respect") };
const SIX_SEVEN: Expression = Expression { id: 67, tracked_as: Some("67") };
pub const SELECTED: &str = "x";
const HOTEL: &str = "hotel";
const CATALOGUE: &str = "catalogue";
const SLOWEST: u32 = 5;
const FASTEST: u32 = 10_000;

fn number(arg: &str) -> i32 {
    arg.parse().unwrap_or_default()
}

pub fn named(text: &str, caller: &Caller) -> Option<String> {
    let mut words = text.split(' ');
    let is_command = words.next().is_some_and(|first| first.starts_with(':'));
    let selected = caller.selected.as_deref().filter(|_| is_command && words.next() == Some(SELECTED))?;
    Some(text.replacen(" x", &format!(" {selected}"), 1))
}

fn screenshot(text: &str) -> Options {
    let words: Vec<String> = text.split(' ').skip(1).map(str::to_lowercase).collect();
    let has = |wanted: &str| words.iter().any(|word| word == wanted);
    let layer = words.iter().find_map(|word| match word.as_str() {
        "me" => Some(Layer::Me),
        "avatars" => Some(Layer::Avatars),
        "noavatars" => Some(Layer::NoAvatars),
        _ => None,
    });
    Options {
        layer: layer.unwrap_or_default(),
        extent: if has("view") { Extent::View } else { Extent::Room },
        has_background: has("bg") || has("background"),
        hides_me: has("nome"),
        hides_shadows: has("noshadows"),
        crops: has("crop"),
    }
}

pub fn parse(text: &str, caller: &Caller) -> Option<Command> {
    let mut words = text.split(' ');
    let first = words.next()?.to_lowercase();
    let arg = match (words.next().unwrap_or_default(), &caller.selected) {
        (SELECTED, Some(selected)) if first.starts_with(':') => selected.as_str(),
        (arg, _) => arg,
    };
    let moderate = |action| Command::Moderate { name: arg.to_owned(), action };
    Some(match first.as_str() {
        "o/" | "_o/" => Command::Express(WAVE),
        ":kiss" if caller.vip => Command::Express(BLOW),
        ":d" | ";d" if caller.vip => Command::ExpressThenChat(LAUGH),
        ":jump" if caller.vip => Command::Express(JUMP),
        ":67" if caller.vip && caller.expression_67 => Command::Express(SIX_SEVEN),
        ":idle" => Command::Express(IDLE),
        "_b" => Command::Express(RESPECT),
        ":sign" => Command::Sign(number(arg)),
        ":zoom" => Command::Zoom(arg.parse().unwrap_or(1)),
        ":flip" | ":iddqd" => Command::Mirror,
        ":shake" => Command::Shake,
        ":cam" | ":camera" => Command::Camera,
        ":fs" | ":fullscreen" => Command::Fullscreen,
        ":fps" => Command::FrameRate(u32::try_from(number(arg)).unwrap_or_default().clamp(SLOWEST, FASTEST)),
        ":showstats" => Command::ShowStats,
        ":debug" => Command::ToggleStats,
        ":ping" => Command::Ping,
        ":hidemouse" => Command::ToggleMouse,
        ":visit" => Command::Visit(arg.to_owned()),
        ":roomid" => Command::VisitRoom(number(arg)),
        ":uc" if arg == HOTEL => Command::ClassifyPeers(words.next().unwrap_or_default().to_owned()),
        ":uc" => Command::ClassifyRoom(arg.to_owned()),
        ":chooser" => Command::Chooser(Kind::Users),
        ":furni" => Command::Chooser(Kind::Furni),
        ":drop" | ":dropitem" => Command::DropItem,
        ":pickall" => Command::Special(Special::PickAll),
        ":pickallbc" => Command::Special(Special::PickAllBuilder),
        ":resetscores" => Command::Special(Special::ResetScores),
        ":ejectall" => Command::Special(Special::EjectAll),
        ":ejectpets" => Command::EjectPets,
        ":reload" => Command::WiredRestore(Restore::Reload),
        ":rollback" => Command::WiredRestore(Restore::RollBack),
        ":moonwalk" | ":habnam" | ":yyxxabxa" | ":mutepets" => Command::ServerCommand(first),
        ":mpgame" => Command::ServerCommand(named(text, caller).unwrap_or_else(|| text.to_owned())),
        ":kick" => moderate(Moderation::Kick),
        ":shutup" | ":mute" => moderate(Moderation::Mute),
        ":ignore" => moderate(Moderation::Ignore),
        ":unignore" => moderate(Moderation::Unignore),
        ":link" => Command::Link(arg.to_owned()),
        ":plugins" if arg == CATALOGUE => Command::Link(CATALOGUE_LINK.into()),
        ":plugins" => Command::Link(PLUGINS_LINK.into()),
        ":donate" => Command::Link("selfdonation/open".into()),
        ":wf" | ":wired" => Command::Link("wiredmenu/open".into()),
        ":var" | ":variables" => Command::Link("wiredmenu/open/variable_overview".into()),
        ":inspect" | ":inspection" => Command::Link("wiredmenu/open/inspection".into()),
        ":wiredreset" => Command::WiredReset,
        ":playtest" => Command::PlayTest,
        ":floor" | ":bcfloor" => Command::FloorPlanEditor,
        ":csmm" if caller.employee => Command::SnowWarResync,
        ":ss" | ":screenshot" => Command::Screenshot(screenshot(text)),
        ":lang" => Command::Language(arg.to_owned()),
        ":news" if caller.news => Command::Nothing,
        ":mail" if caller.mail => Command::Nothing,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guest(text: &str) -> Option<Command> {
        parse(text, &Caller::default())
    }

    fn vip(text: &str) -> Option<Command> {
        parse(text, &Caller { vip: true, ..Caller::default() })
    }

    fn link(path: &str) -> Option<Command> {
        Some(Command::Link(path.into()))
    }

    #[test]
    fn expressions_need_the_club_the_reference_asks_for() {
        assert_eq!(guest("o/"), Some(Command::Express(WAVE)));
        assert_eq!(vip(":D"), Some(Command::ExpressThenChat(LAUGH)));
        assert_eq!(guest(":D"), None);
        assert_eq!(vip(":kiss"), Some(Command::Express(BLOW)));
        assert_eq!(guest(":jump"), None);
        assert_eq!(vip(":67"), None);
        let enabled = Caller { vip: true, expression_67: true, ..Caller::default() };
        assert_eq!(parse(":67", &enabled), Some(Command::Express(SIX_SEVEN)));
        assert_eq!(guest("hola o/"), None);
    }

    #[test]
    fn numbers_fall_back_like_the_reference() {
        assert_eq!(guest(":SIGN 7"), Some(Command::Sign(7)));
        assert_eq!(guest(":sign"), Some(Command::Sign(0)));
        assert_eq!(guest(":zoom"), Some(Command::Zoom(1)));
        assert_eq!(guest(":zoom 2"), Some(Command::Zoom(2)));
        assert_eq!(guest(":fps 60"), Some(Command::FrameRate(60)));
        assert_eq!(guest(":fps"), Some(Command::FrameRate(SLOWEST)));
        assert_eq!(guest(":fps -4"), Some(Command::FrameRate(SLOWEST)));
        assert_eq!(guest(":roomid 12"), Some(Command::VisitRoom(12)));
    }

    #[test]
    fn the_room_view_is_mirrored_and_shaken() {
        assert_eq!((guest(":flip"), guest(":IDDQD")), (Some(Command::Mirror), Some(Command::Mirror)));
        assert_eq!(guest(":shake"), Some(Command::Shake));
    }

    #[test]
    fn links_open_the_wired_tools() {
        assert_eq!(guest(":WIRED"), link("wiredmenu/open"));
        assert_eq!(guest(":var"), link("wiredmenu/open/variable_overview"));
        assert_eq!(guest(":link navigator/search"), link("navigator/search"));
        assert_eq!(guest(":playtest"), Some(Command::PlayTest));
        assert_eq!(guest(":BCFLOOR"), Some(Command::FloorPlanEditor));
        assert_eq!(guest(":FURNI"), Some(Command::Chooser(Kind::Furni)));
    }

    #[test]
    fn users_are_classified_by_room_or_by_their_peers() {
        assert_eq!(guest(":uc hotel Alma"), Some(Command::ClassifyPeers("Alma".into())));
        assert_eq!(guest(":uc new"), Some(Command::ClassifyRoom("new".into())));
    }

    #[test]
    fn an_x_names_the_selected_user() {
        let caller = Caller { selected: Some("Alma".into()), ..Caller::default() };
        assert_eq!(guest(":visit x"), Some(Command::Visit("x".into())));
        assert_eq!(parse(":VISIT x", &caller), Some(Command::Visit("Alma".into())));
        let kick = Command::Moderate { name: "Alma".into(), action: Moderation::Kick };
        assert_eq!(parse(":kick x", &caller), Some(kick));
        assert_eq!(named(":teleport x now", &caller).as_deref(), Some(":teleport Alma now"));
        assert_eq!((named("hey x", &caller), named(":teleport y", &caller)), (None, None));
    }

    #[test]
    fn server_commands_go_out_as_the_server_reads_them() {
        assert_eq!(guest(":MOONWALK now"), Some(Command::ServerCommand(":moonwalk".into())));
        assert_eq!(guest(":mpgame start 2"), Some(Command::ServerCommand(":mpgame start 2".into())));
    }

    #[test]
    fn commands_out_of_reach_are_said_or_swallowed_like_the_reference() {
        assert_eq!((guest(":csmm"), guest(":news")), (None, None));
        assert_eq!(parse(":csmm", &Caller { employee: true, ..Caller::default() }), Some(Command::SnowWarResync));
        assert_eq!(parse(":news", &Caller { news: true, ..Caller::default() }), Some(Command::Nothing));
        assert_eq!(guest(":lang ES"), Some(Command::Language("ES".into())));
    }

    #[test]
    fn a_screenshot_takes_its_options_in_any_order_and_case() {
        let taken = |options| Some(Command::Screenshot(options));
        assert_eq!(guest(":ss"), taken(Options::default()));
        assert_eq!(guest(":SCREENSHOT ../name.png"), taken(Options::default()));
        let cropped = Options { layer: Layer::Me, has_background: true, crops: true, ..Options::default() };
        assert_eq!(guest(":ss Crop ME background avatars"), taken(cropped));
        let bare = Options { extent: Extent::View, hides_me: true, hides_shadows: true, ..Options::default() };
        assert_eq!(guest(":screenshot view  nome noshadows"), taken(bare));
        assert_eq!(guest(":ss noavatars me"), taken(Options { layer: Layer::NoAvatars, ..Options::default() }));
    }
}
