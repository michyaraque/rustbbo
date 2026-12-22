const SEPARATOR: &str = ";#;";
const OLD_SEPARATOR: char = ';';

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Chatter {
    pub text: String,
    pub automatic: bool,
    pub delay: String,
    pub mixed: bool,
}

fn is_true(value: &str) -> bool {
    value.eq_ignore_ascii_case("true") || value == "1"
}

fn leading_number(text: &str) -> i32 {
    let text = text.trim_start();
    let digits = text.strip_prefix(['-', '+']).unwrap_or(text);
    let end = digits.find(|c: char| !c.is_ascii_digit()).unwrap_or(digits.len());
    text[..text.len() - digits.len() + end].parse().unwrap_or(0)
}

impl Chatter {
    pub fn parse(data: &str) -> Option<Self> {
        let parts: Vec<&str> = if data.contains(SEPARATOR) { data.split(SEPARATOR).collect() } else { data.split(OLD_SEPARATOR).collect() };
        let (text, automatic, delay, mixed) = match *parts.as_slice() {
            [text, automatic, delay] => (text, automatic, delay, ""),
            [text, automatic, delay, mixed] => (text, automatic, delay, mixed),
            _ => return None,
        };
        Some(Self { text: text.into(), automatic: is_true(automatic), delay: leading_number(delay).to_string(), mixed: is_true(mixed) })
    }

    pub fn command(&self) -> String {
        let text = self.text.replace(SEPARATOR, " ");
        [text, self.automatic.to_string(), leading_number(&self.delay).to_string(), self.mixed.to_string()].join(SEPARATOR)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_formats_of_the_configuration_are_read() {
        let current = Chatter::parse("Hello; friend;#;true;#;10;#;1").unwrap();
        assert_eq!(current, Chatter { text: "Hello; friend".into(), automatic: true, delay: "10".into(), mixed: true });
        let old = Chatter::parse("Hello;0;7").unwrap();
        assert_eq!(old, Chatter { text: "Hello".into(), automatic: false, delay: "7".into(), mixed: false });
        assert_eq!(Chatter::parse("Hello"), None);
    }

    #[test]
    fn the_command_keeps_the_separator_out_of_the_text() {
        let chatter = Chatter { text: "a;#;b".into(), automatic: true, delay: "12 s".into(), mixed: false };
        assert_eq!(chatter.command(), "a b;#;true;#;12;#;false");
        assert_eq!(Chatter { delay: "soon".into(), ..chatter }.command(), "a b;#;true;#;0;#;false");
    }
}
