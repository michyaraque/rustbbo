use assets::gamedata::Gamedata;

use crate::content::localization::fill;
use crate::modules::game_messenger::time::friendly_text;

const AGO: &str = ".ago";
const LARGEST_UNIT: f64 = 1.0;

#[derive(Clone, Copy)]
pub struct Texts<'a>(pub &'a Gamedata);

impl Texts<'_> {
    pub fn get(self, key: &str) -> String {
        self.0.texts.get(key).unwrap_or_else(|| key.to_owned())
    }

    pub fn with(self, key: &str, params: &[(&str, &str)]) -> String {
        let text = self.0.texts.get(key).unwrap_or_default();
        params.iter().fold(text, |text, (name, value)| fill(&text, name, value))
    }

    fn friendly(self, seconds: i32, suffix: &str) -> String {
        friendly_text(|key| self.0.texts.get(key).map(|text| fill(&text, "amount", "%amount%")), f64::from(seconds), suffix, LARGEST_UNIT)
    }

    pub fn ago(self, seconds: i32) -> String {
        self.friendly(seconds, AGO)
    }

    pub fn duration(self, seconds: i32) -> String {
        self.friendly(seconds, "")
    }

    pub fn error(self, operation: &str, reason: &str) -> String {
        if reason.is_empty() {
            return String::new();
        }
        let operation = self.get(&format!("groupforum.view.error.operation_{operation}"));
        self.with(&format!("groupforum.view.error.{reason}"), &[("operation", &operation)])
    }
}
