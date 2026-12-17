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
}

impl Rules {
    pub fn sanitize(&self, text: &str) -> String {
        text.chars()
            .filter(|&c| self.multiline || !matches!(c, '\r' | '\n'))
            .filter(|&c| self.restrict.as_ref().is_none_or(|r| r.allows(c)))
            .collect()
    }
}
