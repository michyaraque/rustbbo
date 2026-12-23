use std::ops::Range;

const SEPARATORS: [char; 25] =
    ['~', '%', '&', '!', '\\', ';', ':', '"', '\'', ',', '<', '>', '?', '#', '.', '-', '(', ')', '=', '[', ']', '{', '}', '^', '_'];

pub fn is_separator(c: char) -> bool {
    c.is_whitespace() || c == '\u{FEFF}' || SEPARATORS.contains(&c)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Forward,
    Backward,
}

pub struct Words<'a> {
    chars: &'a [char],
}

impl<'a> Words<'a> {
    pub fn new(chars: &'a [char]) -> Self {
        Self { chars }
    }

    fn separator(&self, i: usize) -> bool {
        self.chars.get(i).is_none_or(|&c| is_separator(c))
    }

    pub fn previous_boundary(&self, index: usize) -> usize {
        let mut t = index.min(self.chars.len());
        while t > 0 && self.separator(t - 1) {
            t -= 1;
        }
        while t > 0 && !self.separator(t - 1) {
            t -= 1;
        }
        t
    }

    pub fn next_boundary(&self, index: usize) -> usize {
        let len = self.chars.len();
        let mut t = index.min(len);
        while t < len && self.separator(t) {
            t += 1;
        }
        while t < len && !self.separator(t) {
            t += 1;
        }
        t
    }

    pub fn placeholder_at(&self, index: usize) -> Option<Range<usize>> {
        let line = |c: &char| !matches!(c, '\r' | '\n');
        let start =
            (0..=index).rev().take_while(|&i| self.chars.get(i).is_some_and(line)).find(|&i| self.chars[i..].starts_with(&['$', '(']))?;
        let length = self.chars[start..].iter().take_while(|c| line(c)).position(|&c| c == ')')?;
        let end = start + length + 1;
        (index < end).then_some(start..end)
    }

    pub fn range_at(&self, index: usize, direction: Direction) -> Range<usize> {
        let len = self.chars.len();
        if len == 0 {
            return 0..0;
        }
        let mut r = index.min(len - 1) as isize;
        if self.separator(r as usize) {
            match direction {
                Direction::Forward => {
                    while (r as usize) < len && self.separator(r as usize) {
                        r += 1;
                    }
                    if r as usize >= len {
                        return len..len;
                    }
                }
                Direction::Backward => {
                    while r >= 0 && self.separator(r as usize) {
                        r -= 1;
                    }
                    if r < 0 {
                        return 0..0;
                    }
                }
            }
        }
        let (mut a, mut s) = (r as usize, r as usize + 1);
        while a > 0 && !self.separator(a - 1) {
            a -= 1;
        }
        while s < len && !self.separator(s) {
            s += 1;
        }
        a..s
    }

    pub fn range_at_caret(&self, caret: usize, direction: Direction) -> Range<usize> {
        let len = self.chars.len();
        let r = caret.min(len);
        match direction {
            _ if len == 0 => 0..0,
            Direction::Backward if r == 0 => 0..0,
            Direction::Backward => self.range_at(r - 1, Direction::Backward),
            Direction::Forward if r >= len => len..len,
            Direction::Forward => self.range_at(r, Direction::Forward),
        }
    }
}
