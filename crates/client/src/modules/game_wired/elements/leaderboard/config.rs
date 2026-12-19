use std::collections::BTreeMap;

use proto::messages::{LeaderboardColumn, LeaderboardLocation};

pub const NULL_VARIABLE_ID: &str = "0";
pub const OPERAND_LITERAL: i32 = 0;
pub const OPERAND_VARIABLE: i32 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filter {
    pub enabled: bool,
    pub variable_id: String,
    pub comparison: bool,
    pub operand: i32,
    pub operand_variable_id: String,
    pub literal: String,
}

impl Filter {
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            variable_id: NULL_VARIABLE_ID.into(),
            comparison: false,
            operand: OPERAND_LITERAL,
            operand_variable_id: NULL_VARIABLE_ID.into(),
            literal: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub title: String,
    pub description: String,
    pub columns: Vec<LeaderboardColumn>,
    pub sort_mode: i32,
    pub page_size_option: i32,
    pub filter: Filter,
    display_overrides: BTreeMap<String, String>,
    pub location: LeaderboardLocation,
}

impl Config {
    pub fn new(
        title: String,
        description: String,
        columns: Vec<LeaderboardColumn>,
        sort_mode: i32,
        filter: Filter,
        location: LeaderboardLocation,
    ) -> Self {
        Self { title, description, columns, sort_mode, page_size_option: 0, filter, display_overrides: BTreeMap::new(), location }
    }

    pub fn display_override_ids(&self) -> impl Iterator<Item = &str> {
        self.display_overrides.keys().map(String::as_str)
    }

    pub fn display_override(&self, variable_id: &str) -> Option<&str> {
        self.display_overrides.get(variable_id).map(String::as_str)
    }

    pub fn display_override_count(&self) -> usize {
        self.display_overrides.len()
    }

    pub fn set_display_overrides(&mut self, overrides: impl IntoIterator<Item = (String, String)>) {
        self.display_overrides = overrides.into_iter().filter(|(_, name)| !name.is_empty()).collect();
    }
}
