/// A command of the client, for those who look for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Known {
    pub name: &'static str,
    pub description: &'static str,
}

const fn known(name: &'static str, description: &'static str) -> Known {
    Known { name, description }
}

pub const KNOWN: &[Known] = &[
    known("67", "Makes the 67 gesture"),
    known("bcfloor", "Opens the floor plan editor"),
    known("cam", "Opens the camera"),
    known("camera", "Opens the camera"),
    known("chooser", "Lists the users of the room"),
    known("csmm", "Asks again for the state of the snow game"),
    known("d", "Laughs, and says it"),
    known("debug", "Shows or hides the performance panel"),
    known("donate", "Opens the window to give furni to yourself"),
    known("drop", "Drops what you have in your hand"),
    known("dropitem", "Drops what you have in your hand"),
    known("ejectall", "Sends the furni of the others back to their inventories"),
    known("ejectpets", "Sends the pets of the others back to their inventories"),
    known("flip", "Mirrors the room"),
    known("floor", "Opens the floor plan editor"),
    known("fps", "Limits the frames of each second: :fps 60"),
    known("fs", "Enters or leaves the full screen"),
    known("fullscreen", "Enters or leaves the full screen"),
    known("furni", "Lists the furni of the room"),
    known("habnam", "Dances like in the old days"),
    known("hidemouse", "Shows or hides the pointer"),
    known("iddqd", "Mirrors the room"),
    known("idle", "Falls asleep"),
    known("ignore", "Ignores a user: :ignore name"),
    known("inspect", "Opens the wired inspection"),
    known("inspection", "Opens the wired inspection"),
    known("jump", "Jumps"),
    known("kick", "Kicks a user out of the room: :kick name"),
    known("kiss", "Blows a kiss"),
    known("lang", "Kept from other times: does nothing"),
    known("link", "Opens a part of the client by its link"),
    known("mail", "Kept from other times: does nothing"),
    known("moonwalk", "Walks backwards"),
    known("mpgame", "Controls the game of the room"),
    known("mute", "Mutes a user for two minutes: :mute name"),
    known("mutepets", "Mutes the pets of the room"),
    known("news", "Kept from other times: does nothing"),
    known("pickall", "Takes all your furni to the inventory"),
    known("pickallbc", "Takes the furni of the builders club away"),
    known("ping", "Shows how long the hotel takes to answer"),
    known("playtest", "Turns the wired test mode on or off"),
    known("plugins", "Opens the plugins"),
    known("reload", "Loads the state of the room again"),
    known("resetscores", "Resets the scores of the room"),
    known("rollback", "Takes the room back to its saved state"),
    known("roomid", "Goes to a room by its number"),
    known("screenshot", "Saves a picture of the room"),
    known("shake", "Shakes the room"),
    known("showstats", "Shows the performance panel"),
    known("shutup", "Mutes a user for two minutes: :shutup name"),
    known("sign", "Holds up a sign: :sign 7"),
    known("ss", "Saves a picture of the room"),
    known("uc", "Classifies the users of the room, for the staff"),
    known("unignore", "Stops ignoring a user: :unignore name"),
    known("var", "Opens the wired variables"),
    known("variables", "Opens the wired variables"),
    known("visit", "Goes to the room where a user is: :visit name"),
    known("wf", "Opens the wired tools"),
    known("wired", "Opens the wired tools"),
    known("wiredreset", "Empties the wired editor"),
    known("yyxxabxa", "The oldest secret"),
    known("zoom", "Changes the zoom of the room: :zoom 2"),
];

#[cfg(test)]
mod tests {
    use super::super::{Caller, parse};
    use super::*;

    const PARSER: &str = include_str!("mod.rs");

    fn parsed() -> Vec<&'static str> {
        let body = PARSER.split("pub fn parse(").nth(1).and_then(|rest| rest.split("#[cfg(test)]").next()).expect("the parser");
        let arms = body.lines().filter(|line| line.contains("=>")).filter_map(|line| line.split(" => ").next());
        arms.flat_map(|arm| arm.split('"').skip(1).step_by(2)).filter_map(|word| word.strip_prefix(':')).collect()
    }

    #[test]
    fn every_command_of_the_client_is_listed_once_and_exists() {
        let caller = Caller { vip: true, employee: true, expression_67: true, news: true, mail: true, selected: None };
        for command in KNOWN {
            assert!(parse(&format!(":{}", command.name), &caller).is_some(), "{} does not exist", command.name);
        }
        let mut names = parsed();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names, KNOWN.iter().map(|command| command.name).collect::<Vec<_>>());
    }
}
