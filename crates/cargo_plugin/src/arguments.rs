use crate::Trouble;

/// One order of the tool, and what is written after it.
pub struct Order {
    pub name: &'static str,
    /// What goes after its name.
    pub given: &'static str,
    pub help: &'static str,
    /// Each option with what goes after it, and what it is for.
    pub options: &'static [(&'static str, &'static str)],
}

const CLIENT: (&str, &str) = ("--client <file>", "the program of the client, when it is not found. It is only asked once");
const LANGUAGE: (&str, &str) = ("--language <es>", "the language of the hotel, to see your plugin translated");

pub const ORDERS: [Order; 7] = [
    Order {
        name: "new",
        given: "<name>",
        help: "create a plugin in a new folder",
        options: &[("--author <your name>", "the one players see. It is only asked once")],
    },
    Order {
        name: "dev",
        given: "",
        help: "open the client in a demo room with it, and load it again when a file is saved",
        options: &[LANGUAGE, CLIENT],
    },
    Order {
        name: "test",
        given: "[part of a name] [-- <for the tests>]",
        help: "run its tests, without opening the client",
        options: &[("-- --nocapture", "show what they write with println! too; all that goes after -- is for the tests")],
    },
    Order {
        name: "check",
        given: "",
        help: "run its tests and say what is wrong with it",
        options: &[("--texts", "only list every text without a translation, ready to paste in texts/")],
    },
    Order {
        name: "shot",
        given: "[what to do]…",
        help: "take a picture of its window, or of the room after ':my-command', 'enter Pip' or 'click Pip'",
        options: &[
            ("--window <method>", "the window or the panel, by the name of its method"),
            ("--tab <title>", "the tab that is open; several times for one inside another"),
            ("--after <seconds>", "how long to wait before the picture, for what takes time"),
            ("--to <file.png>", "where to leave the picture, instead of shot.png"),
            LANGUAGE,
            ("--keep", "go on with the settings of the last picture, instead of starting anew"),
            CLIENT,
        ],
    },
    Order {
        name: "pack",
        given: "",
        help: "build the file that is shared, with everything inside",
        options: &[("--to <folder>", "leave it in the folder of a list, with its pictures beside it")],
    },
    Order {
        name: "index",
        given: "<folder>",
        help: "write the list of the plugins packed in a folder",
        options: &[("--before <index.json>", "the list that is published, to keep the day of the versions that have not changed")],
    },
];

const COLUMN: usize = 36;

impl Order {
    pub fn named(name: &str) -> Option<&'static Self> {
        ORDERS.iter().find(|order| order.name == name)
    }

    pub fn described(&self) -> String {
        let written = format!("cargo plugin {} {}", self.name, self.given);
        let options = self.options.iter().map(|(option, help)| format!("\n    {option:<width$}{help}", width = COLUMN - 4));
        format!("{written:<COLUMN$}{}{}", self.help, options.collect::<String>())
    }

    fn takes(&self, option: &str) -> bool {
        self.options.iter().any(|(known, _)| known.split(' ').next() == Some(option))
    }
}

/// What the whole tool can do.
pub fn help() -> String {
    ORDERS.iter().map(Order::described).collect::<Vec<_>>().join("\n")
}

/// What goes behind is not for the tool.
const REST: &str = "--";

/// What is written after an order.
pub struct Arguments(Vec<String>);

impl Arguments {
    /// Refuses the options an order does not have.
    pub fn of(order: &Order, given: Vec<String>) -> Result<Self, Trouble> {
        match given.iter().take_while(|given| *given != REST).find(|given| given.starts_with('-') && !order.takes(given)) {
            Some(unknown) => Err(Trouble::Plain(format!(
                "cargo plugin {} has no {unknown}. It is written like this:\n\n{}",
                order.name,
                order.described()
            ))),
            None => Ok(Self(given)),
        }
    }

    /// Whether an option that has nothing after it is there.
    pub fn has(&mut self, name: &str) -> bool {
        let at = self.0.iter().position(|argument| argument == name);
        at.map(|at| self.0.remove(at)).is_some()
    }

    /// What goes after an option.
    pub fn option(&mut self, name: &str) -> Result<Option<String>, Trouble> {
        let Some(at) = self.0.iter().position(|argument| argument == name) else { return Ok(None) };
        self.0.remove(at);
        if self.0.get(at).is_none_or(|value| value.starts_with("--")) {
            return Err(Trouble::Plain(format!("write something after {name}")));
        }
        Ok(Some(self.0.remove(at)))
    }

    /// What goes behind `--`, for the program that the tool runs.
    pub fn passed_on(&mut self) -> Vec<String> {
        let at = self.0.iter().position(|argument| argument == REST);
        at.map(|at| self.0.split_off(at).split_off(1)).unwrap_or_default()
    }

    pub fn next(&mut self) -> Option<String> {
        (!self.0.is_empty()).then(|| self.0.remove(0))
    }

    pub fn rest(self) -> Vec<String> {
        self.0
    }

    /// Refuses what is left.
    pub fn end(self) -> Result<(), Trouble> {
        self.0
            .first()
            .map_or(Ok(()), |left| Err(Trouble::Plain(format!("\"{left}\" is one too many: cargo plugin --help says what there is"))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn given(order: &str, words: &[&str]) -> Result<Arguments, Trouble> {
        let order = Order::named(order).expect("an order");
        Arguments::of(order, words.iter().map(|word| (*word).to_owned()).collect())
    }

    #[test]
    fn options_are_taken_and_the_rest_stays_in_its_order() {
        let mut shot = given("shot", &[":tea", "--to", "a.png", "--keep", "enter Pip"]).expect("all of them exist");
        assert_eq!(shot.option("--to").expect("a file").as_deref(), Some("a.png"));
        assert!(shot.has("--keep") && !shot.has("--keep"));
        assert_eq!(shot.rest(), [":tea", "enter Pip"]);
    }

    #[test]
    fn what_is_not_known_is_refused() {
        let why = given("check", &["--fast"]).err().map(|e| e.to_string()).unwrap_or_default();
        assert!(why.starts_with("cargo plugin check has no --fast"), "{why}");
        assert!(given("shot", &["--to"]).expect("it exists").option("--to").is_err());
        assert!(given("check", &["now"]).expect("it is no option").end().is_err());
        assert!(help().contains("--client <file>"));
        assert!(given("check", &["--", "--nocapture"]).expect("it is not looked at").end().is_err());
    }

    #[test]
    fn what_goes_behind_two_dashes_is_passed_on() {
        let mut test = given("test", &["rings", "--", "--nocapture", "--exact"]).expect("it is well written");
        assert_eq!(test.passed_on(), ["--nocapture", "--exact"]);
        assert_eq!((test.next().as_deref(), test.passed_on()), (Some("rings"), Vec::new()));
        assert!(test.end().is_ok());
    }
}
