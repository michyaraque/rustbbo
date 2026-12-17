#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Expression(i32),
    Sign(i32),
    Zoom(i32),
    Fullscreen,
    WiredMenu(&'static str),
    PlayTest,
    FloorPlanEditor,
}

const WAVE: i32 = 1;
const BLOW: i32 = 2;
const LAUGH: i32 = 3;
const IDLE: i32 = 5;
const JUMP: i32 = 6;
const RESPECT: i32 = 7;

pub fn parse(text: &str) -> Option<Command> {
    let mut words = text.split(' ');
    let first = words.next()?.to_lowercase();
    let arg = words.next().unwrap_or_default();
    match first.as_str() {
        "o/" | "_o/" => Some(Command::Expression(WAVE)),
        ":kiss" => Some(Command::Expression(BLOW)),
        ":d" | ";d" => Some(Command::Expression(LAUGH)),
        ":jump" => Some(Command::Expression(JUMP)),
        ":idle" => Some(Command::Expression(IDLE)),
        "_b" => Some(Command::Expression(RESPECT)),
        ":sign" => arg.parse().ok().map(Command::Sign),
        ":zoom" => Some(Command::Zoom(arg.parse().unwrap_or(1))),
        ":fs" | ":fullscreen" => Some(Command::Fullscreen),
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
        assert_eq!(parse("o/"), Some(Command::Expression(WAVE)));
        assert_eq!(parse(":SIGN 7"), Some(Command::Sign(7)));
        assert_eq!(parse(":zoom"), Some(Command::Zoom(1)));
        assert_eq!(parse(":zoom 2"), Some(Command::Zoom(2)));
        assert_eq!(parse(":fs"), Some(Command::Fullscreen));
        assert_eq!(parse(":WIRED"), Some(Command::WiredMenu("wiredmenu/open")));
        assert_eq!(parse(":var"), Some(Command::WiredMenu("wiredmenu/open/variable_overview")));
        assert_eq!(parse(":playtest"), Some(Command::PlayTest));
        assert_eq!(parse(":floor"), Some(Command::FloorPlanEditor));
        assert_eq!(parse(":BCFLOOR"), Some(Command::FloorPlanEditor));
        assert_eq!(parse("hola o/"), None);
    }
}
