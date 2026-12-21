use assets::gamedata::{Gamedata, Variables};

#[derive(Clone, Copy)]
pub struct Config<'a> {
    texts: &'a Variables,
    variables: &'a Variables,
}

impl<'a> Config<'a> {
    pub fn new(texts: &'a Variables, variables: &'a Variables) -> Self {
        Self { texts, variables }
    }

    pub fn of(gamedata: &'a Gamedata) -> Self {
        Self::new(&gamedata.texts, &gamedata.variables)
    }

    pub fn text(&self, key: &str, fallback: &str) -> String {
        self.texts.get(key).unwrap_or_else(|| fallback.to_string())
    }

    pub fn flag(&self, key: &str) -> bool {
        self.variables.get(key).is_some_and(|v| matches!(v.to_ascii_lowercase().as_str(), "1" | "true"))
    }

    pub fn flag_unless_unset(&self, key: &str) -> bool {
        self.variables.get(key).is_none() || self.flag(key)
    }

    pub fn integer(&self, key: &str, default: i32) -> i32 {
        self.variables.get(key).and_then(|v| v.trim().parse().ok()).unwrap_or(default)
    }
}
