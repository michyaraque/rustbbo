use assets::gamedata::Variables;

use crate::content::localization::fill;

pub fn text(texts: &Variables, key: &str) -> String {
    texts.get(key).unwrap_or_default()
}

pub fn text_with(texts: &Variables, key: &str, params: &[(&str, &str)]) -> String {
    params.iter().fold(text(texts, key), |text, (name, value)| fill(&text, name, value))
}
