mod emoji;
mod layout;
mod rules;
mod words;

use std::ops::Range;

pub use layout::{CaretRect, FieldLayout, SelectionRect, line_fits};
pub use rules::{Restrict, Rules, TextFilter};
use words::{Direction, Words};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Selection {
    pub anchor: usize,
    pub caret: usize,
}

impl Selection {
    pub const fn at(index: usize) -> Self {
        Self { anchor: index, caret: index }
    }

    pub const fn range(anchor: usize, caret: usize) -> Self {
        Self { anchor, caret }
    }

    pub fn begin(self) -> usize {
        self.anchor.min(self.caret)
    }

    pub fn end(self) -> usize {
        self.anchor.max(self.caret)
    }

    pub fn is_empty(self) -> bool {
        self.anchor == self.caret
    }

    pub fn clamp(self, len: usize) -> Self {
        Self { anchor: self.anchor.min(len), caret: self.caret.min(len) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Left,
    Right,
    Home,
    End,
    Up,
    Down,
    Backspace,
    Delete,
    SelectAll,
    Copy,
    Cut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modifiers {
    pub shift: bool,
    pub ctrl: bool,
}

impl Key {
    pub fn changes_text(self) -> bool {
        matches!(self, Self::Cut | Self::Backspace | Self::Delete)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Outcome {
    pub changed: bool,
    pub clipboard: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Unit {
    #[default]
    Character,
    Word(Range<usize>),
    Line(Range<usize>),
}

fn byte_at(text: &str, index: usize) -> usize {
    text.char_indices().nth(index).map_or(text.len(), |(b, _)| b)
}

pub struct Editor<'a> {
    pub text: &'a mut String,
    pub selection: &'a mut Selection,
    pub rules: &'a Rules,
    pub layout: &'a FieldLayout,
}

impl Editor<'_> {
    fn len(&self) -> usize {
        self.text.chars().count()
    }

    fn chars(&self) -> Vec<char> {
        self.text.chars().collect()
    }

    fn set_range(&mut self, anchor: usize, caret: usize) {
        let len = self.len();
        *self.selection = Selection::range(anchor.min(len), caret.min(len));
    }

    fn move_to(&mut self, index: usize, extend: bool) {
        let index = index.min(self.len());
        match extend {
            true => self.set_range(self.selection.anchor, index),
            false => *self.selection = Selection::at(index),
        }
    }

    pub fn selected_text(&self) -> String {
        let s = self.selection.clamp(self.len());
        self.text.chars().skip(s.begin()).take(s.end() - s.begin()).collect()
    }

    pub fn select_all(&mut self) {
        self.set_range(0, self.len());
    }

    pub fn delete_selected(&mut self) -> bool {
        let s = self.selection.clamp(self.len());
        if s.is_empty() {
            return false;
        }
        let (from, to) = (byte_at(self.text, s.begin()), byte_at(self.text, s.end()));
        self.text.replace_range(from..to, "");
        let mut caret = s.begin();
        if !self.rules.accepts(self.text) {
            let filtered = self.rules.filtered(self.text);
            caret = self.text.chars().zip(filtered.chars()).take(s.begin()).take_while(|(a, b)| a == b).count();
            *self.text = filtered;
        }
        *self.selection = Selection::at(caret);
        true
    }

    fn replace_selected(&mut self, input: &str) -> bool {
        let inserted = self.rules.sanitize(input);
        let len = self.len();
        let s = self.selection.clamp(len);
        let count = inserted.chars().count();
        let max = self.rules.max_chars;
        if max > 0 && len - (s.end() - s.begin()) + count > max {
            let room = max.saturating_sub(len - (s.end() - s.begin()));
            if room == 0 {
                return false;
            }
            let fitted: String = inserted.chars().take(room).collect();
            let fitted = self.rules.filtered(&fitted);
            return !fitted.is_empty() && self.replace_selected(&fitted);
        }
        let (from, to) = (byte_at(self.text, s.begin()), byte_at(self.text, s.end()));
        if self.text[from..to] == inserted {
            *self.selection = Selection::at(s.begin() + count);
            return false;
        }
        if self.rules.filter.is_some() {
            let candidate = format!("{}{}{}", &self.text[..from], inserted, &self.text[to..]);
            if !self.rules.accepts(&candidate) {
                return false;
            }
        }
        self.text.replace_range(from..to, &inserted);
        *self.selection = Selection::at(s.begin() + count);
        true
    }

    pub fn insert(&mut self, input: &str) -> bool {
        let sanitized = self.rules.sanitize(&self.rules.filtered(input));
        let caret = self.selection.clamp(self.len()).caret;
        !sanitized.is_empty() && !self.rules.too_many_lines(self.text, caret, &sanitized) && self.replace_selected(&sanitized)
    }

    fn lines(&self) -> bool {
        (self.rules.multiline || self.rules.word_wrap) && !self.layout.is_empty()
    }

    fn line_start(&self, index: usize) -> usize {
        if self.lines() { self.layout.line_start(index).min(self.len()) } else { 0 }
    }

    fn line_end(&self, index: usize) -> usize {
        let len = self.len();
        if self.lines() { self.layout.line_end(index, len).min(len) } else { len }
    }

    pub fn key(&mut self, key: Key, mods: Modifiers) -> Outcome {
        *self.selection = self.selection.clamp(self.len());
        let caret = self.selection.caret;
        let lines = self.lines();
        let mut outcome = Outcome::default();
        match key {
            Key::SelectAll => self.select_all(),
            Key::Copy => outcome.clipboard = (!self.selection.is_empty()).then(|| self.selected_text()),
            Key::Cut if !self.selection.is_empty() => {
                outcome.clipboard = Some(self.selected_text());
                outcome.changed = self.delete_selected();
            }
            Key::Cut => {}
            Key::Backspace => {
                outcome.changed = self.delete_selected();
                if !outcome.changed && caret > 0 {
                    let from = if mods.ctrl { Words::new(&self.chars()).previous_boundary(caret) } else { caret - 1 };
                    self.set_range(from, caret);
                    outcome.changed = self.delete_selected();
                }
            }
            Key::Delete => {
                outcome.changed = self.delete_selected();
                if !outcome.changed && caret < self.len() {
                    self.set_range(caret, caret + 1);
                    outcome.changed = self.delete_selected();
                }
            }
            Key::Left => {
                let to = if mods.ctrl { Words::new(&self.chars()).previous_boundary(caret) } else { caret.saturating_sub(1) };
                self.move_to(to, mods.shift);
            }
            Key::Right => {
                let to = if mods.ctrl { Words::new(&self.chars()).next_boundary(caret) } else { caret + 1 };
                self.move_to(to, mods.shift);
            }
            Key::Home => self.move_to(self.line_start(caret), mods.shift),
            Key::End => self.move_to(self.line_end(caret), mods.shift),
            Key::Up if lines => self.move_to(self.layout.index_up(caret), mods.shift),
            Key::Down if lines => self.move_to(self.layout.index_down(caret, self.len()), mods.shift),
            Key::Up | Key::Down => {}
        }
        outcome
    }

    fn word_range_at_point(&self, x: f32, y: f32) -> Range<usize> {
        let chars = self.chars();
        if chars.is_empty() {
            return 0..0;
        }
        let words = Words::new(&chars);
        let under = self.layout.char_index_at(x, y);
        if let Some(placeholder) = under.and_then(|r| words.placeholder_at(r)) {
            return placeholder;
        }
        if let Some(r) = under.filter(|&r| chars.get(r).is_some_and(|&c| !words::is_separator(c))) {
            return words.range_at(r, Direction::Forward);
        }
        let caret = self.layout.caret_index_at(x, y);
        words.range_at_caret(caret, if caret == 0 { Direction::Forward } else { Direction::Backward })
    }

    pub fn press(&mut self, x: f32, y: f32, clicks: u32, shift: bool) -> Unit {
        let index = self.layout.caret_index_at(x, y);
        if shift {
            self.set_range(self.selection.anchor, index);
            return Unit::Character;
        }
        if clicks >= 3 {
            let line = self.layout.line_range_at(y);
            self.set_range(line.start, line.end);
            return Unit::Line(line);
        }
        if clicks == 2 {
            let word = self.word_range_at_point(x, y);
            self.set_range(word.start, word.end);
            return Unit::Word(word);
        }
        self.set_range(index, index);
        Unit::Character
    }

    fn select_from_anchor(&mut self, anchor: &Range<usize>, target: Range<usize>) {
        if target.end <= anchor.start || target.start < anchor.start {
            self.set_range(anchor.end, target.start);
        } else if target.start >= anchor.end || target.end > anchor.end {
            self.set_range(anchor.start, target.end);
        } else {
            self.set_range(anchor.start, anchor.end);
        }
    }

    pub fn drag(&mut self, x: f32, y: f32, unit: &Unit) {
        match unit {
            Unit::Character => {
                let index = self.layout.caret_index_at(x, y);
                self.set_range(self.selection.anchor, index);
            }
            Unit::Word(anchor) => {
                let caret = self.layout.caret_index_at(x, y);
                let chars = self.chars();
                let words = Words::new(&chars);
                if caret < anchor.start {
                    self.select_from_anchor(anchor, words.range_at_caret(caret, Direction::Backward));
                } else if caret > anchor.end {
                    self.select_from_anchor(anchor, words.range_at_caret(caret, Direction::Forward));
                } else {
                    self.set_range(anchor.start, anchor.end);
                }
            }
            Unit::Line(anchor) => {
                let line = self.layout.line_range_at(y);
                self.select_from_anchor(anchor, line);
            }
        }
    }
}

#[cfg(test)]
mod tests;
