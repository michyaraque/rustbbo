use proto::messages::{LeaderboardColumn, LeaderboardLocation};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeaderboardDraft {
    pub title: String,
    pub description: String,
    pub columns: Vec<LeaderboardColumn>,
    pub sort_mode: i32,
    pub page_size_option: i32,
    pub location: LeaderboardLocation,
    pub choices: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeaderboardEdit {
    pub overlay_id: i32,
    pub revision: u64,
    pub draft: LeaderboardDraft,
    pub dragged: Option<LeaderboardLocation>,
}

impl LeaderboardEdit {
    pub fn published(&self) -> bool {
        self.overlay_id > 0
    }
}
