use std::cell::RefCell;
use std::rc::Rc;

use plugins::permission::Permission;
use plugins::requests::Network;

use super::places;

pub const OWN: &str = "plugins";

pub fn begins_the_own_command(written: &str) -> bool {
    let words = written.to_lowercase();
    words.strip_prefix(':').is_some_and(|begun| OWN.starts_with(begun.trim_end()))
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reach {
    pub permissions: Vec<Permission>,
    pub network: Network,
}

impl Reach {
    pub fn has(&self, permission: Permission) -> bool {
        self.permissions.contains(&permission)
    }

    fn covers(&self, other: &Self) -> bool {
        other.permissions.iter().all(|&permission| self.has(permission)) && self.network.covers(&other.network)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Needed {
    Nothing,
    Only(Permission),
    ThePlayer,
}

fn needed(command: &str) -> Needed {
    match command {
        "67" | "d" | "drop" | "dropitem" | "habnam" | "idle" | "jump" | "kiss" | "moonwalk" | "sign" | "yyxxabxa" => {
            Needed::Only(Permission::Look)
        }
        "ejectall" | "ejectpets" | "kick" | "mpgame" | "mute" | "mutepets" | "reload" | "resetscores" | "rollback" | "shutup" | "uc" => {
            Needed::Only(Permission::Moderate)
        }
        "pickall" | "pickallbc" => Needed::Only(Permission::Furni),
        "ignore" | "unignore" => Needed::Only(Permission::Interact),
        "roomid" | "visit" => Needed::Only(Permission::Travel),
        "link" | "plugins" | "screenshot" | "ss" => Needed::ThePlayer,
        _ => Needed::Nothing,
    }
}

#[derive(Debug, Clone, Default)]
pub struct Commands(Rc<RefCell<Vec<(String, Reach)>>>);

impl Commands {
    pub fn set(&self, commands: impl IntoIterator<Item = (String, Reach)>) {
        self.0.replace(commands.into_iter().collect());
    }

    pub fn admit(&self, line: &str, own: &Reach) -> bool {
        let Some((command, _)) = places::command(line) else { return true };
        let is_needed_met = match needed(&command) {
            Needed::Nothing => true,
            Needed::Only(permission) => own.has(permission),
            Needed::ThePlayer => false,
        };
        is_needed_met && self.0.borrow().iter().filter(|(name, _)| *name == command).all(|(_, owner)| own.covers(owner))
    }
}

#[cfg(test)]
mod tests {
    use plugins::api::Method;

    use super::*;
    use crate::modules::game_chat::commands::KNOWN;

    fn reach(permissions: &[Permission], hosts: &[&str]) -> Reach {
        let network = Network::declared(hosts.iter().map(|&host| host.into()).collect(), Vec::new(), Vec::new());
        Reach { permissions: permissions.to_vec(), network }
    }

    #[test]
    fn a_command_never_reaches_more_of_the_internet_than_the_plugin_that_writes_it() {
        let commands = Commands::default();
        let bot = Network::declared(vec!["example.com".into()], vec![Method::Get, Method::Delete], vec!["Authorization".into()]);
        commands.set([("clear".into(), Reach { permissions: vec![Permission::Web], network: bot.clone() })]);
        let plain = reach(&[Permission::Web], &["example.com"]);
        assert!(!commands.admit(":clear", &plain), "it would delete and sign in");
        assert!(commands.admit(":clear", &Reach { permissions: vec![Permission::Web], network: bot }));
    }

    #[test]
    fn a_command_never_does_more_than_the_plugin_that_writes_it() {
        let commands = Commands::default();
        commands.set([("gift".into(), reach(&[Permission::Trade], &[])), ("ask".into(), reach(&[Permission::Web], &["example.com"]))]);
        let speaks = reach(&[Permission::Speak], &[]);
        for line in ["hello", ":sit", ":ping", "a :kick"] {
            assert!(commands.admit(line, &speaks), "{line}");
        }
        for line in [":kick Pip", " :KICK Pip", ":pickall", ":ejectall", ":visit Pip", ":link x/y", ":gift Pip", ":ask"] {
            assert!(!commands.admit(line, &speaks), "{line}");
        }
        assert!(commands.admit(":kick Pip", &reach(&[Permission::Speak, Permission::Moderate], &[])));
        assert!(commands.admit(":gift Pip", &reach(&[Permission::Speak, Permission::Trade], &[])));
        assert!(!commands.admit(":ask", &reach(&[Permission::Web], &["other.example"])), "it reaches another page");
    }

    #[test]
    fn what_opens_the_plugins_is_known_while_it_is_written() {
        assert!([":", ":pl", ":PLUGINS", ":plugins "].into_iter().all(begins_the_own_command));
        assert!(!["", "plugins", ":kick", ":pluginsx"].into_iter().any(begins_the_own_command));
    }

    #[test]
    fn a_new_command_of_the_client_has_to_be_looked_at() {
        let harmless = [
            "bcfloor",
            "cam",
            "camera",
            "chooser",
            "csmm",
            "debug",
            "donate",
            "flip",
            "floor",
            "fps",
            "fs",
            "fullscreen",
            "furni",
            "hidemouse",
            "iddqd",
            "inspect",
            "inspection",
            "lang",
            "mail",
            "news",
            "ping",
            "playtest",
            "shake",
            "showstats",
            "var",
            "variables",
            "wf",
            "wired",
            "wiredreset",
            "zoom",
        ];
        let free: Vec<&str> = KNOWN.iter().map(|command| command.name).filter(|name| needed(name) == Needed::Nothing).collect();
        assert_eq!(free, harmless, "say in `needed` what the new one takes, or add it here");
    }
}
