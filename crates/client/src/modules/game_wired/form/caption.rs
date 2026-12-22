use crate::content::localization::Params;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Caption {
    Key(String),
    Raw(String),
    Params { key: String, params: Vec<(&'static str, String)> },
    Replaced { key: String, replacements: Vec<(String, String)> },
    Joined(Vec<Caption>),
    Filled { key: String, params: Vec<(&'static str, Caption)> },
}

impl Caption {
    pub fn key(key: impl Into<String>) -> Self {
        Self::Key(key.into())
    }

    pub fn params(key: impl Into<String>) -> Self {
        Self::Key(format!("wiredfurni.params.{}", key.into()))
    }

    pub fn localized<F: Fn(&str) -> Option<String>>(&self, text: &F) -> String {
        let named = |key: &String| text(key).unwrap_or_else(|| key.clone());
        match self {
            Self::Raw(raw) => raw.clone(),
            Self::Key(key) => named(key),
            Self::Replaced { key, replacements } => {
                replacements.iter().fold(named(key), |text, (from, to)| text.replace(from.as_str(), to))
            }
            Self::Joined(parts) => parts.iter().map(|p| p.localized(text)).collect::<Vec<_>>().join(" "),
            Self::Params { key, params } => params.iter().fold(named(key), |text, (name, value)| text.fill_param(name, value)),
            Self::Filled { key, params } => {
                params.iter().fold(named(key), |filled, (name, value)| filled.fill_param(name, &value.localized(text)))
            }
        }
    }
}
