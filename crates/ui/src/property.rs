use crate::layout::Node;

pub const ASSET_URI: &str = "asset_uri";
pub const CARET: &str = "caret";
pub const TEXT_COLOR: &str = "text_color";
pub const DISPLAY_AS_PASSWORD: &str = "display_as_password";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Caret {
    Shown,
    Hidden,
}

impl Caret {
    pub fn when(focused: bool) -> Self {
        if focused { Self::Shown } else { Self::Hidden }
    }

    pub(crate) fn value(self) -> &'static str {
        match self {
            Self::Shown => "true",
            Self::Hidden => "false",
        }
    }
}

impl Node {
    pub fn image(&self) -> Option<&str> {
        self.var(ASSET_URI)
    }

    pub fn set_image(&mut self, asset: impl Into<Box<str>>) {
        self.vars.insert(ASSET_URI.into(), asset.into());
    }

    pub fn take_image(&mut self) -> Option<Box<str>> {
        self.vars.remove(ASSET_URI)
    }

    pub fn set_text_color(&mut self, color: impl Into<Box<str>>) {
        self.vars.insert(TEXT_COLOR.into(), color.into());
    }

    pub fn set_caret(&mut self, caret: Caret) {
        self.write_var(CARET, caret.value());
    }

    pub fn write_var(&mut self, key: &str, value: &str) {
        if self.var(key) != Some(value) {
            self.vars.insert(key.into(), value.into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_element_keeps_the_last_picture_it_was_given() {
        let mut node = Node::default();
        node.set_image("chair");
        node.set_image(format!("{}_big", "chair"));
        assert_eq!(node.image(), Some("chair_big"));
        assert_eq!((node.take_image().as_deref(), node.image()), (Some("chair_big"), None));
    }

    #[test]
    fn a_field_shows_its_caret_only_while_somebody_writes_in_it() {
        let mut node = Node::default();
        for (is_focused, value) in [(true, "true"), (false, "false")] {
            node.set_caret(Caret::when(is_focused));
            assert_eq!(node.var(CARET), Some(value));
        }
    }
}
