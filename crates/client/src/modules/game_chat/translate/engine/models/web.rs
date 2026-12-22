use std::path::{Path, PathBuf};

use crate::modules::game_chat::translate::engine::Pair;

const UNAVAILABLE: &str = "not available in the browser";

pub fn cached(_root: &Path, _pair: Pair) -> bool {
    true
}

pub struct Models;

impl Models {
    pub fn new(_root: PathBuf) -> Self {
        Self
    }

    pub fn load(&mut self, _pair: Pair) -> Result<(), String> {
        Err(UNAVAILABLE.into())
    }

    pub fn translate(&mut self, _pair: Pair, _text: &str) -> Result<String, String> {
        Err(UNAVAILABLE.into())
    }
}
