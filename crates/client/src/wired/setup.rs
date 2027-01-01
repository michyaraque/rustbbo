use std::collections::{BTreeMap, BTreeSet};

use proto::messages::WiredKind;

use crate::scene::area_selection::Area;

const MOST_KEPT: usize = 1000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldValue {
    Choice { options: Vec<String>, chosen: Option<usize> },
    Marks { options: Vec<(String, bool)> },
    Number { text: String, least: String, most: String },
    Text { text: String, longest: usize },
    Variable { name: String, options: Vec<String> },
    NumberOrVariable { text: String, options: Vec<String> },
    Area(Option<Area>),
    Tiles { tiles: Vec<(i32, i32)>, reach: i32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    pub number: usize,
    pub title: String,
    pub value: FieldValue,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WiredSetup {
    pub furni: i32,
    pub kind: WiredKind,
    pub name: String,
    pub picks_furni: bool,
    pub picks_twice: bool,
    pub most_furni: usize,
    pub picked: Vec<i32>,
    pub picked_second: Vec<i32>,
    pub fields: Vec<Field>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldChange {
    Choose(usize),
    Mark(usize, bool),
    Write(String),
    Area(Option<Area>),
    Tiles(Vec<(i32, i32)>),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SetupChange {
    pub picked: Option<Vec<i32>>,
    pub picked_second: Option<Vec<i32>>,
    pub fields: Vec<(usize, FieldChange)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SetupOrder {
    Read { furni: i32 },
    Change { furni: i32, change: SetupChange },
}

#[derive(Debug, Default)]
pub struct WiredSetups {
    read: BTreeMap<i32, WiredSetup>,
    saved: BTreeMap<i32, Result<(), String>>,
    saving: BTreeSet<i32>,
    warned: BTreeMap<i32, String>,
}

impl WiredSetups {
    pub fn forget(&mut self) {
        *self = Self::default();
    }

    pub fn ask_again(&mut self, furni: i32, saves: bool) {
        if saves {
            self.saving.insert(furni);
        }
        self.read.remove(&furni);
        self.saved.remove(&furni);
        self.warned.remove(&furni);
    }

    pub fn warn(&mut self, furni: i32, text: String) {
        if self.warned.len() >= MOST_KEPT {
            self.warned.pop_first();
        }
        self.warned.insert(furni, text);
    }

    pub fn warning(&self, furni: i32) -> Option<&str> {
        self.warned.get(&furni).map(String::as_str)
    }

    pub fn arrived(&mut self, setup: WiredSetup) {
        if self.read.len() >= MOST_KEPT {
            self.read.pop_first();
        }
        self.read.insert(setup.furni, setup);
    }

    pub fn ended(&mut self, furni: i32, result: Result<(), String>) {
        if self.saved.len() >= MOST_KEPT {
            self.saved.pop_first();
        }
        self.saving.remove(&furni);
        self.saved.insert(furni, result);
    }

    pub fn of(&self, furni: i32) -> Option<&WiredSetup> {
        self.read.get(&furni)
    }

    pub fn is_settled(&self, furni: i32) -> bool {
        !self.saving.contains(&furni) && (self.read.contains_key(&furni) || self.saved.contains_key(&furni))
    }

    pub fn result(&self, furni: i32) -> Option<&Result<(), String>> {
        self.saved.get(&furni)
    }
}
