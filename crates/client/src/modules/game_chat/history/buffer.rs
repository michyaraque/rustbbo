use std::collections::VecDeque;

use crate::modules::game_chat::bubble::{ChatKind, Likeness};
use crate::windows::words::{Author, ReadText};

pub const MAX_HISTORY_ENTRIES: usize = 1000;
pub const ENTRY_VERTICAL_OVERLAP: i32 = 8;

#[derive(Debug, Clone)]
pub struct ChatLine {
    pub room_id: i32,
    pub user_index: i32,
    pub name: String,
    pub figure: Option<Likeness>,
    pub color: Option<u32>,
    pub text_color: Option<u32>,
    pub text: String,
    pub style: i32,
    pub kind: ChatKind,
    pub font_scale: f64,
    pub ignore: Option<i32>,
    pub author: Author,
    pub read: ReadText,
}

#[derive(Debug, Clone)]
pub enum EntryKind {
    Chat(ChatLine),
    RoomChange { name: String },
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub kind: EntryKind,
    pub stamp: String,
    pub size: Option<EntrySize>,
    pub serial: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntrySize {
    pub height: i32,
    pub overlap_y: i32,
    pub width: i32,
}

impl EntrySize {
    fn advance(self) -> i32 {
        self.height - self.overlap_y - ENTRY_VERTICAL_OVERLAP
    }

    fn place(self, y: &mut i32) -> i32 {
        let at = *y - self.overlap_y;
        *y += self.advance();
        at
    }
}

#[derive(Debug, Default)]
pub struct HistoryBuffer {
    entries: VecDeque<Entry>,
    next: u64,
}

impl HistoryBuffer {
    pub fn push(&mut self, kind: EntryKind, stamp: String) {
        self.next += 1;
        self.entries.push_back(Entry { kind, stamp, size: None, serial: self.next });
        if self.entries.len() > MAX_HISTORY_ENTRIES {
            self.entries.pop_front();
        }
    }

    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn entries_mut(&mut self) -> impl Iterator<Item = &mut Entry> {
        self.entries.iter_mut()
    }

    pub fn last_measured(&self) -> bool {
        self.entries.back().is_some_and(|e| e.size.is_some())
    }

    pub fn total_height(&self) -> i32 {
        self.entries.iter().filter_map(|e| e.size).map(EntrySize::advance).sum()
    }

    pub fn layout_mut(&mut self, top_y: i32) -> impl Iterator<Item = (&mut Entry, i32)> {
        let mut y = -top_y;
        self.entries.iter_mut().filter_map(move |entry| entry.size.map(|size| (entry, size.place(&mut y))))
    }

    pub fn layout(&self, top_y: i32) -> impl Iterator<Item = (&Entry, i32)> {
        let mut y = -top_y;
        self.entries.iter().filter_map(move |entry| entry.size.map(|size| (entry, size.place(&mut y))))
    }
}

pub fn time_stamp(hour: i8, minute: i8, second: i8) -> String {
    format!("{hour:02}:{minute:02}:{second:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(buffer: &mut HistoryBuffer, height: i32, overlap_y: i32) {
        buffer.push(EntryKind::RoomChange { name: "room".into() }, String::new());
        if let Some(last) = buffer.entries.back_mut() {
            last.size = Some(EntrySize { height, overlap_y, width: 0 });
        }
    }

    #[test]
    fn entries_overlap_and_sum_their_advances() {
        let mut b = HistoryBuffer::default();
        change(&mut b, 30, 0);
        change(&mut b, 40, -2);
        assert_eq!(b.total_height(), (30 - 8) + (40 + 2 - 8));
        let ys: Vec<i32> = b.layout(10).map(|(_, y)| y).collect();
        assert_eq!(ys, [-10, -10 + 22 + 2]);
    }

    #[test]
    fn the_buffer_keeps_the_newest_thousand_entries() {
        let mut b = HistoryBuffer::default();
        for i in 0..MAX_HISTORY_ENTRIES + 5 {
            b.push(EntryKind::RoomChange { name: i.to_string() }, String::new());
        }
        assert_eq!(b.entries.len(), MAX_HISTORY_ENTRIES);
        assert!(matches!(&b.entries[0].kind, EntryKind::RoomChange { name } if name == "5"));
    }

    #[test]
    fn stamps_pad_to_two_digits() {
        assert_eq!(time_stamp(9, 5, 0), "09:05:00");
        assert_eq!(time_stamp(23, 59, 59), "23:59:59");
    }
}
