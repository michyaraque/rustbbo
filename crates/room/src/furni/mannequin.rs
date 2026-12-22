use proto::messages::StuffValues;

pub const FIGURE_KEY: &str = "FIGURE";
pub const GENDER_KEY: &str = "GENDER";
pub const NAME_KEY: &str = "OUTFIT_NAME";
pub(super) const AVATAR_TAG: &str = "avatar_image";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outfit {
    pub figure: Box<str>,
    pub gender: Box<str>,
}

impl Outfit {
    pub fn from_values(values: &StuffValues) -> Option<Self> {
        let figure = values.get(FIGURE_KEY).filter(|figure| !figure.is_empty())?;
        Some(Self { figure: figure.into(), gender: values.get(GENDER_KEY).unwrap_or_default().into() })
    }
}
