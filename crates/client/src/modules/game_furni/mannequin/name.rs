#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameState {
    Hint,
    Writing,
    Saved,
}

impl NameState {
    pub fn of_saved(name: &str) -> Self {
        if name.is_empty() { Self::Hint } else { Self::Saved }
    }

    pub fn color(self) -> &'static str {
        match self {
            Self::Hint => "0x777777",
            Self::Writing => "0x88aa88",
            Self::Saved => "0x000000",
        }
    }
}

pub fn typed_name<'t>(text: &'t str, hint: &str) -> &'t str {
    if text == hint { "" } else { text }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hint_is_never_a_name() {
        assert_eq!((typed_name("Name Your Outfit", "Name Your Outfit"), typed_name("Beach", "Name Your Outfit")), ("", "Beach"));
        assert_eq!((NameState::of_saved(""), NameState::of_saved("Beach")), (NameState::Hint, NameState::Saved));
    }
}
