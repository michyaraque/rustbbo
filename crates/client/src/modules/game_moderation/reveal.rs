const PHRASE: &str = "moderator privileges";

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BadgeCodes {
    pub finished: String,
    pub untouched: String,
}

fn letters_at(text: &str, position: usize) -> String {
    text.split(' ').filter_map(|word| word.chars().nth(position)).collect()
}

pub fn codes(text: &str) -> Option<BadgeCodes> {
    text.to_lowercase().contains(PHRASE).then(|| BadgeCodes { finished: letters_at(text, 0), untouched: letters_at(text, 1) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_announcement_hides_its_codes_in_its_words() {
        let codes = codes("You got Moderator Privileges now a").unwrap();
        assert_eq!((codes.finished.as_str(), codes.untouched.as_str()), ("YgMPna", "oooro"));
        assert_eq!(super::codes("An ordinary announcement"), None);
    }
}
