use std::borrow::Cow;

/// Something to pick from a few. `#[derive(Choice)]` makes one of an enum of the plugin.
pub trait Choice: Copy + PartialEq + 'static {
    /// Every one of them, in the order they are shown.
    const OPTIONS: &'static [Self];

    /// How it is shown to the user.
    fn label(self) -> Cow<'static, str>;
}

/// The words of a name written `LikeThis`.
#[doc(hidden)]
pub fn words(name: &str) -> String {
    let mut words = String::with_capacity(name.len() + 4);
    let mut letters = name.chars().peekable();
    let mut before = None::<char>;
    while let Some(letter) = letters.next() {
        let starts = letter.is_uppercase() && before.is_some_and(|before| !before.is_uppercase());
        if starts {
            words.push(' ');
        }
        let is_acronym = letters.peek().is_some_and(|next| next.is_uppercase());
        if starts && !is_acronym {
            words.extend(letter.to_lowercase())
        } else {
            words.push(letter)
        }
        before = Some(letter);
    }
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_shown_as_words() {
        assert_eq!(["CuckooClock", "OnlyMyFriends", "F12", "Off"].map(words), ["Cuckoo clock", "Only my friends", "F12", "Off"]);
    }
}
