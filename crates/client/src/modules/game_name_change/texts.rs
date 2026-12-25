use std::sync::Arc;

use assets::gamedata::Gamedata;

use super::translations::translated;
use crate::content::localization::fill;
use crate::modules::game_chat::translate::engine::Language;

#[derive(Clone)]
pub struct Texts {
    pub gamedata: Arc<Gamedata>,
    pub language: Language,
}

impl Texts {
    pub fn get(&self, key: &str) -> String {
        self.gamedata.texts.get(key).unwrap_or_default()
    }

    pub fn or(&self, key: &str, fallback: &str, params: &[(&str, &str)]) -> String {
        let filled = |text: String| params.iter().fold(text, |text, (name, value)| fill(&text, name, value));
        let own = || translated(self.language, key).map_or_else(|| fallback.to_string(), |text| filled(text.to_string()));
        let Some(value) = self.gamedata.texts.get(key) else { return own() };
        let text = filled(value);
        if text.is_empty() || text == key || text == format!("${{{key}}}") { own() } else { text }
    }

    pub fn integer(&self, key: &str, default: i32) -> i32 {
        self.gamedata.variables.get(key).and_then(|v| v.trim().parse().ok()).unwrap_or(default)
    }

    pub fn property(&self, key: &str) -> String {
        self.gamedata.variables.get(key).unwrap_or_default()
    }

    pub fn activity_point_name(&self, kind: i32) -> String {
        crate::session::activity_points::name(kind, &self.gamedata)
    }
}
