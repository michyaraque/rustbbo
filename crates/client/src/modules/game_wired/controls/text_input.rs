#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextInput {
    pub text: String,
    pub max_chars: usize,
    pub disabled: bool,
    pub placeholder: Option<String>,
    pub show_limit: bool,
    pub tooltip: Option<String>,
    pub restrict: Option<&'static str>,
    pub area: Option<i32>,
    pub width: Option<i32>,
    pub readonly: bool,
    pub max_lines: usize,
    pub filter: Option<ui::edit::TextFilter>,
}

impl TextInput {
    pub fn new(max_chars: usize) -> Self {
        Self {
            text: String::new(),
            max_chars,
            disabled: false,
            placeholder: None,
            show_limit: true,
            tooltip: None,
            restrict: None,
            area: None,
            width: None,
            readonly: false,
            max_lines: 0,
            filter: None,
        }
    }

    pub fn area_text(&self) -> String {
        self.text.replace("\n\r", "\n").replace('\r', "\n")
    }

    pub fn set_area(&mut self, text: &str) {
        self.set(&text.replace('\n', "\r"));
    }

    fn allows(&self, c: char) -> bool {
        self.restrict.is_none_or(|r| restricted(r, c))
    }

    pub fn set(&mut self, text: &str) {
        self.text = text.to_string();
    }

    pub fn type_text(&mut self, text: &str) {
        let filtered = self.filter.map_or_else(|| text.to_string(), |f| f.apply(text));
        let allowed = filtered.chars().filter(|&c| self.allows(c));
        let next: String = if self.max_chars > 0 { allowed.take(self.max_chars).collect() } else { allowed.collect() };
        let lines = |t: &str| 1 + t.chars().filter(|c| matches!(c, '\r' | '\n')).count();
        if self.max_lines > 0 && lines(&next) > self.max_lines && lines(&next) > lines(&self.text) {
            return;
        }
        self.text = next;
    }

    pub fn warn(&self) -> bool {
        let e = self.max_chars;
        if !self.show_limit || e <= 10 {
            return false;
        }
        let t = (e / 5).clamp(6, 30);
        self.text.chars().count() > e - t
    }
}

fn restricted(restrict: &str, c: char) -> bool {
    let chars: Vec<char> = restrict.chars().collect();
    let mut allowed = chars.first() == Some(&'^');
    let mut include = true;
    let mut i = 0;
    while i < chars.len() {
        let mut ch = chars[i];
        if ch == '^' {
            include = !include;
            i += 1;
            continue;
        }
        if ch == '\\' && i + 1 < chars.len() {
            i += 1;
            ch = chars[i];
        }
        let (low, high) = if i + 2 < chars.len() && chars[i + 1] == '-' {
            i += 2;
            (ch, chars[i])
        } else {
            (ch, ch)
        };
        if (low..=high).contains(&c) {
            allowed = include;
        }
        i += 1;
    }
    allowed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_texts_warn_near_their_limit() {
        let mut t = TextInput::new(100);
        t.set(&"a".repeat(80));
        assert!(!t.warn());
        t.type_text(&"a".repeat(150));
        assert_eq!(t.text.len(), 100);
        assert!(t.warn());
    }

    #[test]
    fn flash_restrict_supports_ranges_and_exclusions() {
        assert!(restricted("a-zA-Z0-9_", 'q') && restricted("a-zA-Z0-9_", '_'));
        assert!(!restricted("a-zA-Z0-9_", '-') && !restricted("a-zA-Z0-9_", ' '));
        assert!(restricted("^\t", 'x') && !restricted("^\t", '\t'));
    }
}
