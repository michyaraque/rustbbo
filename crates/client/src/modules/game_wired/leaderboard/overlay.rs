use proto::messages::{LeaderboardDescriptor, LeaderboardRow};

use super::paging::{Paging, SERVER_CHUNK_SIZE};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Body {
    Loading,
    Available,
    NoEntries,
}

#[derive(Debug, Clone, Default)]
pub struct Chunk {
    pub loaded: bool,
    rows: Vec<LeaderboardRow>,
}

impl Chunk {
    pub fn apply(&mut self, rows: Vec<LeaderboardRow>) {
        self.rows = rows;
        self.loaded = true;
    }

    pub fn row(&self, index: usize) -> Option<&LeaderboardRow> {
        self.rows.get(index)
    }
}

pub struct Overlay {
    pub descriptor: LeaderboardDescriptor,
    pub selected: Option<String>,
    pub paging: Paging,
    chunks: Vec<(i32, Chunk)>,
    pub subscribed_variable: Option<String>,
    pub edited_entries: Option<i32>,
    pub dirty: bool,
}

impl Overlay {
    pub fn new(descriptor: LeaderboardDescriptor) -> Self {
        let paging = Paging::new(descriptor.entries_per_page() as i32);
        Self { descriptor, selected: None, paging, chunks: Vec::new(), subscribed_variable: None, edited_entries: None, dirty: true }
    }

    pub fn id(&self) -> i32 {
        self.descriptor.overlay_id
    }

    pub fn entries(&self) -> i32 {
        self.edited_entries.unwrap_or(self.descriptor.entries_per_page() as i32)
    }

    pub fn offers(&self, variable: &str) -> bool {
        self.descriptor.choices.iter().any(|c| c.variable_id == variable)
    }

    pub fn apply_descriptor(&mut self, descriptor: LeaderboardDescriptor) {
        self.descriptor = descriptor;
        self.dirty = true;
    }

    pub fn reset_query_scope(&mut self, selected: Option<String>) {
        self.selected = selected;
        self.paging.reset();
        self.chunks.clear();
        self.subscribed_variable = None;
        self.dirty = true;
    }

    pub fn replace_subscription(&mut self, mut chunks: Vec<i32>) -> bool {
        chunks.sort_unstable();
        if self.subscribed_variable == self.selected && self.paging.subscribed() == chunks.as_slice() {
            return false;
        }
        self.subscribed_variable = self.selected.clone();
        self.chunks.retain(|(index, _)| chunks.contains(index));
        for &index in &chunks {
            if !self.chunks.iter().any(|(i, _)| *i == index) {
                self.chunks.push((index, Chunk::default()));
            }
        }
        self.paging.replace_subscribed(chunks);
        true
    }

    pub fn clear_subscription(&mut self) {
        self.subscribed_variable = None;
        self.paging.replace_subscribed(Vec::new());
        self.chunks.clear();
        self.dirty = true;
    }

    pub fn chunk(&self, index: i32) -> Option<&Chunk> {
        self.chunks.iter().find(|(i, _)| *i == index).map(|(_, c)| c)
    }

    pub fn chunk_mut(&mut self, index: i32) -> Option<&mut Chunk> {
        self.chunks.iter_mut().find(|(i, _)| *i == index).map(|(_, c)| c)
    }

    pub fn has_requested(&self, index: i32) -> bool {
        self.paging.subscribed().contains(&index)
    }

    pub fn body(&self) -> Body {
        if self.selected.is_none() || (self.paging.total_known() && self.paging.total_count() == 0) {
            return Body::NoEntries;
        }
        let loaded = (self.paging.current_chunk()..=self.paging.last_chunk()).all(|i| self.chunk(i).is_some_and(|c| c.loaded));
        if loaded { Body::Available } else { Body::Loading }
    }

    pub fn row(&self, slot: usize) -> Option<&LeaderboardRow> {
        let index = self.paging.first_row() + slot as i32;
        if self.body() != Body::Available || slot as i32 >= self.paging.entries_per_page() || index >= self.paging.total_count() {
            return None;
        }
        self.chunk(index.div_euclid(SERVER_CHUNK_SIZE))?.row(index.rem_euclid(SERVER_CHUNK_SIZE) as usize)
    }
}
