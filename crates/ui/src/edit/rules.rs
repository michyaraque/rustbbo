#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Restrict {
    ranges: Vec<(char, char)>,
}

impl Restrict {
    pub fn parse(spec: &str) -> Option<Self> {
        let mut chars = spec.chars().peekable();
        let mut ranges = Vec::new();
        let literal = |c: char, chars: &mut std::iter::Peekable<std::str::Chars>| match c {
            '\\' => chars.next().unwrap_or('\\'),
            c => c,
        };
        while let Some(c) = chars.next() {
            let low = literal(c, &mut chars);
            let mut ahead = chars.clone();
            match (ahead.next(), ahead.next()) {
                (Some('-'), Some(next)) => {
                    chars.next();
                    chars.next();
                    let high = literal(next, &mut chars);
                    ranges.push((low, high));
                }
                _ => ranges.push((low, low)),
            }
        }
        (!ranges.is_empty()).then_some(Self { ranges })
    }

    pub fn allows(&self, c: char) -> bool {
        self.ranges.iter().any(|&(low, high)| low <= c && c <= high)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Rules {
    pub multiline: bool,
    pub word_wrap: bool,
    pub max_chars: usize,
    pub restrict: Option<Restrict>,
    pub max_lines: usize,
    pub filter: Option<TextFilter>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextFilter {
    Emoji,
}

impl TextFilter {
    pub const EMOJI: &str = "emoji";

    pub fn named(name: &str) -> Option<Self> {
        (name == Self::EMOJI).then_some(Self::Emoji)
    }

    pub fn apply(self, text: &str) -> String {
        match self {
            Self::Emoji => super::emoji::filter(text),
        }
    }
}

fn hard_lines(text: &str) -> usize {
    1 + text.chars().filter(|c| matches!(c, '\r' | '\n')).count()
}

impl Rules {
    pub fn filtered(&self, text: &str) -> String {
        self.filter.map_or_else(|| text.to_string(), |f| f.apply(text))
    }

    pub fn accepts(&self, text: &str) -> bool {
        self.filter.is_none_or(|f| f.apply(text) == text)
    }

    pub fn too_many_lines(&self, current: &str, caret: usize, input: &str) -> bool {
        if !self.multiline || self.max_lines == 0 {
            return false;
        }
        let at = current.char_indices().nth(caret).map_or(current.len(), |(i, _)| i);
        hard_lines(current) > self.max_lines || hard_lines(&current[..at]) + hard_lines(input) + hard_lines(&current[at..]) - 2 > self.max_lines
    }

    pub fn sanitize(&self, text: &str) -> String {
        text.chars()
            .filter(|&c| self.multiline || !matches!(c, '\r' | '\n'))
            .filter(|&c| self.restrict.as_ref().is_none_or(|r| r.allows(c)))
            .collect()
    }
}
