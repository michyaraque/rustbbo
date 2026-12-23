use super::commands::SELECTED;
use super::outgoing::COMMAND_PREFIX;
use super::typing::Draft;

pub const WHISPER_KEY: &str = "widgets.chatinput.mode.whisper";
pub const SHOUT_KEY: &str = "widgets.chatinput.mode.shout";
pub const SPEAK_KEY: &str = "widgets.chatinput.mode.speak";
pub const WHISPER_DEFAULT: &str = ":tell";
pub const SHOUT_DEFAULT: &str = ":shout";
pub const SPEAK_DEFAULT: &str = ":speak";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    Speak,
    Shout,
    Whisper(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outgoing {
    pub kind: Kind,
    pub text: String,
    pub keep: String,
}

pub struct Modes<'a> {
    pub whisper: &'a str,
    pub shout: &'a str,
    pub speak: &'a str,
}

fn calls(word: &str, mode: &str) -> bool {
    let spoken = || mode.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    word == mode || word.strip_prefix(':').is_some_and(|name| !name.is_empty() && name.to_lowercase() == spoken())
}

impl Modes<'_> {
    pub fn split(&self, line: &str, shift: bool, selected: Option<&str>) -> Outgoing {
        let mut words: Vec<&str> = line.split(' ').collect();
        let mut kind = if shift { Kind::Shout } else { Kind::Speak };
        let mut keep = String::new();
        match words.first().copied() {
            Some(":dev") => {}
            Some(w) if calls(w, self.whisper) => {
                let to = match (words.get(1).copied().unwrap_or_default(), selected) {
                    (SELECTED, Some(selected)) => selected.to_owned(),
                    (to, _) => to.to_owned(),
                };
                keep = format!("{w} {to} ");
                words.drain(..words.len().min(2));
                kind = Kind::Whisper(to);
            }
            Some(w) if calls(w, self.shout) => {
                words.remove(0);
                kind = Kind::Shout;
            }
            Some(w) if calls(w, self.speak) => {
                words.remove(0);
                kind = Kind::Speak;
            }
            _ => {}
        }
        Outgoing { kind, text: words.join(" "), keep }
    }

    pub fn draft(&self, line: &str) -> Draft {
        if line.is_empty() {
            return Draft::Empty;
        }
        let mut words = line.splitn(3, ' ');
        let is_whisper = words.next().is_some_and(|word| calls(word, self.whisper));
        let is_silent = match is_whisper {
            true => words.nth(1).is_none_or(|text| text.trim().is_empty()),
            false => line.starts_with(COMMAND_PREFIX),
        };
        if is_silent { Draft::Private } else { Draft::Spoken }
    }

    pub fn revised(&self, before: &str, now: &str, peer: Option<&str>) -> Option<String> {
        if let Some(peer) = peer
            && before.len() < now.len()
            && now.strip_suffix(' ') == Some(self.whisper)
        {
            return Some(self.whisper_prefix(peer));
        }
        let mut words = before.split(' ');
        let is_bare_whisper =
            words.next().is_some_and(|word| calls(word, self.whisper)) && words.nth(1) == Some("") && words.next().is_none();
        (is_bare_whisper && before.strip_suffix(' ') == Some(now)).then(String::new)
    }

    pub fn whisper_prefix(&self, name: &str) -> String {
        if name.is_empty() { format!("{} ", self.whisper) } else { format!("{} {name} ", self.whisper) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODES: Modes = Modes { whisper: ":tell", shout: ":shout", speak: ":speak" };

    #[test]
    fn shift_shouts_unless_a_prefix_says_otherwise() {
        assert_eq!(MODES.split("hello", true, None).kind, Kind::Shout);
        assert_eq!(MODES.split(":speak hello", true, None).kind, Kind::Speak);
        assert_eq!(MODES.split(":tell Pip hello", true, None).kind, Kind::Whisper("Pip".into()));
        assert_eq!(MODES.split("hello", false, None).kind, Kind::Speak);
    }

    #[test]
    fn whisper_lines_target_the_second_word_and_keep_the_prefix() {
        let out = MODES.split(":tell Pip hello there", false, None);
        assert_eq!(out.kind, Kind::Whisper("Pip".into()));
        assert_eq!(out.text, "hello there");
        assert_eq!(out.keep, ":tell Pip ");
    }

    #[test]
    fn shout_and_speak_prefixes_are_removed() {
        assert_eq!(MODES.split(":shout hey", false, None), Outgoing { kind: Kind::Shout, text: "hey".into(), keep: String::new() });
        assert_eq!(MODES.split(":speak hey", false, None).kind, Kind::Speak);
        assert_eq!(MODES.split(":speak hey", false, None).text, "hey");
        assert_eq!(MODES.split("plain words", false, None).text, "plain words");
    }

    #[test]
    fn whisper_prefix_matches_the_chat_input_special_message() {
        assert_eq!(MODES.whisper_prefix("Pip"), ":tell Pip ");
        assert_eq!(MODES.whisper_prefix(""), ":tell ");
    }

    const SPANISH: Modes = Modes { whisper: "Susurrar", shout: "¡Gritar!", speak: "Hablar" };

    #[test]
    fn a_colon_calls_a_mode_the_hotel_names_without_it() {
        let whisper = Outgoing { kind: Kind::Whisper("Pip".into()), text: "hola".into(), keep: ":susurrar Pip ".into() };
        assert_eq!(SPANISH.split(":susurrar Pip hola", false, None), whisper);
        assert_eq!(SPANISH.split("Susurrar Pip hola", false, None).keep, "Susurrar Pip ");
        assert_eq!(SPANISH.split(":gritar hola", false, None).kind, Kind::Shout);
        assert_eq!(SPANISH.split(":hablar hola", true, None).kind, Kind::Speak);
        assert_eq!(SPANISH.split("susurrar es facil", false, None).kind, Kind::Speak);
        assert_eq!(SPANISH.split(": hola", false, None).text, ": hola");
    }

    #[test]
    fn commands_and_whispers_without_words_are_private_drafts() {
        for line in ["Susurrar", "Susurrar ", "Susurrar Pip", "Susurrar Pip ", "Susurrar Pip  ", ":susurrar Pip ", ":kick Pip hola", ":"] {
            assert_eq!(SPANISH.draft(line), Draft::Private, "{line}");
        }
        for line in ["Susurrar Pip h", "Susurrar Pip hola a todos", ":susurrar Pip hola", "Susurra", "Susurrarle a Pip", "susurrar es facil", "¡Gritar! hola", "Hablar hola", "hola :)"] {
            assert_eq!(SPANISH.draft(line), Draft::Spoken, "{line}");
        }
        assert_eq!((MODES.draft(":tell Pip "), MODES.draft(":tell Pip hola")), (Draft::Private, Draft::Spoken));
        assert_eq!(MODES.draft(""), Draft::Empty);
    }

    #[test]
    fn an_x_whispers_to_the_selected_user() {
        let out = SPANISH.split(":susurrar x hola x", false, Some("Pip"));
        assert_eq!((out.kind, out.text.as_str(), out.keep.as_str()), (Kind::Whisper("Pip".into()), "hola x", ":susurrar Pip "));
        assert_eq!(SPANISH.split("Susurrar x hola", false, Some("Pip")).kind, Kind::Whisper("Pip".into()));
        assert_eq!(SPANISH.split(":susurrar x hola", false, None).kind, Kind::Whisper("x".into()));
        assert_eq!(SPANISH.split(":susurrar Alma hola", false, Some("Pip")).kind, Kind::Whisper("Alma".into()));
    }

    #[test]
    fn a_space_after_the_whisper_word_names_the_selected_user() {
        assert_eq!(MODES.revised(":tell", ":tell ", Some("Pip")).as_deref(), Some(":tell Pip "));
        assert_eq!(MODES.revised(":tell", ":tell ", None), None);
        assert_eq!(MODES.revised(":tell P", ":tell ", Some("Pip")), None);
        assert_eq!(SPANISH.revised(":susurrar", ":susurrar ", Some("Pip")), None);
    }

    #[test]
    fn erasing_after_the_name_leaves_the_whisper() {
        assert_eq!(MODES.revised(":tell Pip ", ":tell Pip", Some("Pip")).as_deref(), Some(""));
        assert_eq!(SPANISH.revised(":susurrar Pip ", ":susurrar Pip", None).as_deref(), Some(""));
        assert_eq!(MODES.revised(":tell Pip a", ":tell Pip ", None), None);
        assert_eq!(MODES.revised(":tell ", ":tell", None), None);
        assert_eq!(MODES.revised("hola Pip ", "hola Pip", None), None);
    }
}
