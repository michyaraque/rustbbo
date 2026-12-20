use std::sync::Arc;

use assets::gamedata::Gamedata;

use crate::content::localization::fill;

#[derive(Clone)]
pub struct Texts(pub Arc<Gamedata>);

impl Texts {
    pub fn get(&self, key: &str) -> String {
        self.0.texts.get(key).unwrap_or_default()
    }

    pub fn or(&self, key: &str, fallback: &str, params: &[(&str, &str)]) -> String {
        let Some(value) = self.0.texts.get(key) else { return fallback.to_string() };
        let text = params.iter().fold(value, |text, (name, value)| fill(&text, name, value));
        if text.is_empty() || text == key || text == format!("${{{key}}}") { fallback.to_string() } else { text }
    }

    pub fn integer(&self, key: &str, default: i32) -> i32 {
        self.0.variables.get(key).and_then(|v| v.trim().parse().ok()).unwrap_or(default)
    }

    pub fn property(&self, key: &str) -> String {
        self.0.variables.get(key).unwrap_or_default()
    }

    pub fn activity_point_name(&self, kind: i32) -> String {
        crate::session::activity_points::name(kind, &self.0)
    }
}
